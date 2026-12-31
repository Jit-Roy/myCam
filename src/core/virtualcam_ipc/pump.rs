//! Background ticker thread driving Virtual Camera output independently of GUI repaints.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::core::media_item::FrameBuffer;
use crate::core::media_item::types::VideoWorkerShared;
use crate::core::scene_model::compositor::blit_frame_onto_canvas;

use super::MyCamWriter;

const STANDBY_HEARTBEAT: Duration = Duration::from_millis(500);

#[derive(Clone)]
pub enum PumpLayerSource {
    Static(Option<Arc<FrameBuffer>>),
    Video {
        fallback: Option<Arc<FrameBuffer>>,
        shared: Arc<VideoWorkerShared>,
    },
    Browser {
        fallback: Option<Arc<FrameBuffer>>,
        latest: Arc<Mutex<Option<Arc<FrameBuffer>>>>,
        seq: Arc<AtomicU64>,
    },
}

#[derive(Clone)]
pub struct PumpLayer {
    pub id: u64,
    pub visible: bool,
    pub pos_x: f64,
    pub pos_y: f64,
    pub width: f64,
    pub height: f64,
    pub rotation: f64,
    pub flip_h: bool,
    pub flip_v: bool,
    pub source: PumpLayerSource,
}

#[derive(Clone)]
pub struct VcamSceneSnapshot {
    pub canvas_w: u32,
    pub canvas_h: u32,
    pub fps: u32,
    pub is_live: bool,
    pub is_frozen: bool,
    pub revision: u64,
    pub layers: Vec<PumpLayer>,
}

impl Default for VcamSceneSnapshot {
    fn default() -> Self {
        Self {
            canvas_w: 1280,
            canvas_h: 720,
            fps: 30,
            is_live: false,
            is_frozen: false,
            revision: 0,
            layers: Vec::new(),
        }
    }
}

struct PumpSharedState {
    stop: bool,
    writer: Option<Arc<MyCamWriter>>,
    snapshot: Arc<VcamSceneSnapshot>,
}

/// Manages a background thread that keeps Virtual Camera shared memory fed even when minimized.
pub struct VcamPump {
    shared: Arc<(Mutex<PumpSharedState>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

impl VcamPump {
    /// Spawns the `myCamVcamPump` background worker thread with an optional initial writer.
    pub fn start(writer: Option<Arc<MyCamWriter>>, initial_snapshot: VcamSceneSnapshot) -> Self {
        let shared = Arc::new((
            Mutex::new(PumpSharedState {
                stop: false,
                writer,
                snapshot: Arc::new(initial_snapshot),
            }),
            Condvar::new(),
        ));
        let worker_shared = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("myCamVcamPump".into())
            .spawn(move || run_pump_loop(worker_shared))
            .ok();
        Self { shared, thread }
    }

    pub fn set_writer(&self, writer: Option<Arc<MyCamWriter>>) {
        if let Ok(mut st) = self.shared.0.lock() {
            st.writer = writer;
            self.shared.1.notify_all();
        }
    }

    pub fn update_snapshot(&self, snapshot: VcamSceneSnapshot) {
        if let Ok(mut st) = self.shared.0.lock() {
            st.snapshot = Arc::new(snapshot);
            self.shared.1.notify_all();
        }
    }

    pub fn shutdown(&mut self) {
        if let Ok(mut st) = self.shared.0.lock() {
            st.stop = true;
            st.writer = None;
            self.shared.1.notify_all();
        }
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}

impl Drop for VcamPump {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn layer_source_seq(source: &PumpLayerSource) -> u64 {
    match source {
        PumpLayerSource::Static(_) => 0,
        PumpLayerSource::Video { shared, .. } => shared.frame_seq.load(Ordering::Acquire),
        PumpLayerSource::Browser { seq, .. } => seq.load(Ordering::Acquire),
    }
}

fn resolve_layer_frame(source: &PumpLayerSource) -> Option<Arc<FrameBuffer>> {
    match source {
        PumpLayerSource::Static(fb) => fb.as_ref().map(Arc::clone),
        PumpLayerSource::Video { fallback, shared } => shared
            .latest_frame
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(Arc::clone))
            .or_else(|| fallback.as_ref().map(Arc::clone)),
        PumpLayerSource::Browser {
            fallback, latest, ..
        } => latest
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(Arc::clone))
            .or_else(|| fallback.as_ref().map(Arc::clone)),
    }
}

fn composite_snapshot(
    snap: &VcamSceneSnapshot,
    rgba_buf: &mut Vec<u8>,
    bgr_buf: &mut Vec<u8>,
    buf_size: &mut (u32, u32),
) {
    let w = snap.canvas_w.max(2);
    let h = snap.canvas_h.max(2);
    let rgba_len = (w * h * 4) as usize;
    let bgr_len = (w * h * 3) as usize;
    if *buf_size != (w, h) || rgba_buf.len() != rgba_len {
        rgba_buf.resize(rgba_len, 0);
        bgr_buf.resize(bgr_len, 0);
        *buf_size = (w, h);
    }

    bgr_buf.fill(0);
    for px in rgba_buf.chunks_exact_mut(4) {
        px[0] = 0;
        px[1] = 0;
        px[2] = 0;
        px[3] = 255;
    }

    for layer in &snap.layers {
        if !layer.visible || layer.width <= 0.0 || layer.height <= 0.0 {
            continue;
        }
        let Some(fb) = resolve_layer_frame(&layer.source) else {
            continue;
        };
        if fb.width == 0 || fb.height == 0 {
            continue;
        }
        blit_frame_onto_canvas(
            rgba_buf,
            bgr_buf,
            w,
            h,
            layer.pos_x,
            layer.pos_y,
            layer.width,
            layer.height,
            layer.rotation,
            layer.flip_h,
            layer.flip_v,
            &fb,
        );
    }
}

fn run_pump_loop(shared: Arc<(Mutex<PumpSharedState>, Condvar)>) {
    let (lock, cvar) = &*shared;
    let mut rgba_buf = Vec::new();
    let mut bgr_buf = Vec::new();
    let mut buf_size = (0u32, 0u32);

    let mut last_live_rev = u64::MAX;
    let mut last_standby_rev = u64::MAX;
    let mut last_standby_at: Option<Instant> = None;
    let mut last_source_seqs: HashMap<u64, u64> = HashMap::new();
    let mut next_live_deadline = Instant::now();

    loop {
        let (writer_opt, snap) = {
            let Ok(guard) = lock.lock() else {
                break;
            };
            if guard.stop {
                break;
            }
            (guard.writer.clone(), Arc::clone(&guard.snapshot))
        };

        let Some(writer) = writer_opt.filter(|w| w.is_active()) else {
            let Ok(guard) = lock.lock() else {
                break;
            };
            if !guard.stop {
                let _ = cvar.wait_timeout(guard, Duration::from_millis(120));
            }
            continue;
        };

        let wait_dur = if !snap.is_live {
            last_live_rev = u64::MAX;
            last_source_seqs.clear();

            let standby_due = snap.revision != last_standby_rev
                || last_standby_at
                    .map(|t| t.elapsed() >= STANDBY_HEARTBEAT)
                    .unwrap_or(true);
            if standby_due {
                writer.write_standby_frame();
                last_standby_at = Some(Instant::now());
                last_standby_rev = snap.revision;
            }

            let elapsed = last_standby_at.map(|t| t.elapsed()).unwrap_or_default();
            STANDBY_HEARTBEAT.saturating_sub(elapsed).max(Duration::from_millis(10))
        } else {
            last_standby_at = None;
            let frame_interval =
                Duration::from_secs_f64(1.0 / snap.fps.max(1) as f64).max(Duration::from_millis(4));

            if snap.is_frozen && writer.has_live_frame() {
                writer.repeat_last_frame();
            } else {
                let mut needs_recomposite =
                    snap.revision != last_live_rev || !writer.has_live_frame();
                for layer in &snap.layers {
                    if !layer.visible {
                        continue;
                    }
                    let seq = layer_source_seq(&layer.source);
                    if last_source_seqs.get(&layer.id).copied() != Some(seq) {
                        needs_recomposite = true;
                        break;
                    }
                }

                if needs_recomposite {
                    composite_snapshot(&snap, &mut rgba_buf, &mut bgr_buf, &mut buf_size);
                    writer.write_frame(&bgr_buf, snap.canvas_w, snap.canvas_h);
                    last_live_rev = snap.revision;
                    last_source_seqs.clear();
                    for layer in &snap.layers {
                        if layer.visible {
                            last_source_seqs.insert(layer.id, layer_source_seq(&layer.source));
                        }
                    }
                } else {
                    writer.repeat_last_frame();
                }
            }

            let now = Instant::now();
            if next_live_deadline <= now {
                next_live_deadline = now + frame_interval;
            } else if next_live_deadline.saturating_duration_since(now) > frame_interval * 2 {
                next_live_deadline = now + frame_interval;
            }
            next_live_deadline.saturating_duration_since(now)
        };

        let Ok(guard) = lock.lock() else {
            break;
        };
        if guard.stop {
            break;
        }
        // Wake immediately if revision or live/freeze state changed while we composited.
        if guard.snapshot.revision == snap.revision
            && guard.snapshot.is_live == snap.is_live
            && guard.snapshot.is_frozen == snap.is_frozen
        {
            let _ = cvar.wait_timeout(guard, wait_dur);
        }
    }
}
