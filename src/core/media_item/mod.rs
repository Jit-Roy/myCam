//! Media Item Model (1:1 port of core/media_item.py)

pub mod lifecycle;
pub mod mf_decoder;
pub mod placeholder;
pub mod types;
pub mod wasapi_audio;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::core::media_source::{AudioDeviceInfo, PHOTO_EXTENSIONS, VIDEO_EXTENSIONS};
use crate::ui::browser_dialog::BrowserInteractDialog;

pub use placeholder::render_placeholder_frame;
pub use types::{
    ActiveVideoHandles, FrameBuffer, ItemType, MAX_SPEED, MIN_SPEED, MediaItemDict, MediaStatus,
    SPEED_PRESETS,
};

static NEXT_ITEM_ID: AtomicU64 = AtomicU64::new(1);

/// A single media layer in a myCam Scene.
pub struct MediaItem {
    pub id: u64,
    pub name: String,
    pub file_path: String,
    pub item_type: ItemType,
    pub browser_w: i32,
    pub browser_h: i32,
    pub custom_css: String,
    pub audio_device: Option<AudioDeviceInfo>,
    pub pending_audio_device_desc: Option<String>,
    pub canvas_w: u32,
    pub canvas_h: u32,

    pub pos_x: f64,
    pub pos_y: f64,
    pub width: f64,
    pub height: f64,
    pub native_width: u32,
    pub native_height: u32,
    pub rotation: f64,
    pub flip_h: bool,
    pub flip_v: bool,
    pub visible: bool,
    pub locked: bool,

    pub is_missing: bool,
    pub media_status: MediaStatus,
    pub media_loaded: bool,
    pub preserve_transform_on_load: bool,
    pub pending_time_ms: i64,

    pub current_frame: Option<Arc<FrameBuffer>>,

    pub video_fps: f64,
    pub total_frames: i64,
    pub duration_ms: i64,
    pub is_looping: bool,
    pub is_playing: bool,
    pub playback_speed: f64,
    pub is_muted: bool,
    pub volume: f32,

    pub(crate) meter_peak_l: f32,
    pub(crate) meter_peak_r: f32,
    pub(crate) meter_hold_l: f32,
    pub(crate) meter_hold_r: f32,
    pub(crate) meter_hold_at: Instant,

    pub(crate) active_handles: Option<ActiveVideoHandles>,
    pub browser_dialog: Option<BrowserInteractDialog>,
    pub(crate) last_browser_grab: Instant,
    pub(crate) status_dirty: bool,
    pub(crate) frame_dirty: bool,
}

impl MediaItem {
    pub fn clamp_speed(speed: f64) -> f64 {
        let v = if speed.is_finite() { speed } else { 1.0 };
        (v.clamp(MIN_SPEED, MAX_SPEED) * 100.0).round() / 100.0
    }

    pub fn is_video_ext(path: &str) -> bool {
        Path::new(path)
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| VIDEO_EXTENSIONS.contains(&s.to_lowercase().as_str()))
            .unwrap_or(false)
    }

    pub fn is_photo_ext(path: &str) -> bool {
        Path::new(path)
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| PHOTO_EXTENSIONS.contains(&s.to_lowercase().as_str()))
            .unwrap_or(false)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: impl Into<String>,
        file_path: impl Into<String>,
        item_type: ItemType,
        canvas_w: u32,
        canvas_h: u32,
        browser_w: i32,
        browser_h: i32,
        custom_css: String,
        audio_device: Option<AudioDeviceInfo>,
        initial_time_ms: i64,
        initial_playing: bool,
        initial_loop: bool,
        initial_speed: f64,
        lazy_load: bool,
    ) -> Self {
        let fp = file_path.into();
        let is_missing_shell =
            lazy_load && matches!(item_type, ItemType::Photo | ItemType::Video) && !Path::new(&fp).exists();

        let mut item = Self {
            id: NEXT_ITEM_ID.fetch_add(1, Ordering::Relaxed),
            name: name.into(),
            file_path: fp,
            item_type,
            browser_w,
            browser_h,
            custom_css,
            audio_device,
            pending_audio_device_desc: None,
            canvas_w: canvas_w.max(2),
            canvas_h: canvas_h.max(2),
            pos_x: 0.0,
            pos_y: 0.0,
            width: 640.0,
            height: 360.0,
            native_width: 640,
            native_height: 360,
            rotation: 0.0,
            flip_h: false,
            flip_v: false,
            visible: true,
            locked: false,
            is_missing: is_missing_shell,
            media_status: if is_missing_shell {
                MediaStatus::Missing
            } else {
                MediaStatus::Loaded
            },
            media_loaded: false,
            preserve_transform_on_load: false,
            pending_time_ms: initial_time_ms.max(0),
            current_frame: None,
            video_fps: 30.0,
            total_frames: 0,
            duration_ms: 0,
            is_looping: initial_loop,
            is_playing: initial_playing,
            playback_speed: Self::clamp_speed(initial_speed),
            is_muted: false,
            volume: 1.0,
            meter_peak_l: 0.0,
            meter_peak_r: 0.0,
            meter_hold_l: 0.0,
            meter_hold_r: 0.0,
            meter_hold_at: Instant::now(),
            active_handles: None,
            browser_dialog: None,
            last_browser_grab: Instant::now() - Duration::from_secs(10),
            status_dirty: false,
            frame_dirty: false,
        };

        if !lazy_load {
            item.load_media(canvas_w, canvas_h, false, true);
        }
        item
    }

    pub fn ensure_loaded(&mut self, autoplay: bool) {
        if self.media_loaded {
            return;
        }
        let preserve = self.preserve_transform_on_load;
        self.load_media(self.canvas_w, self.canvas_h, preserve, autoplay);
    }

    pub fn take_status_dirty(&mut self) -> bool {
        let v = self.status_dirty;
        self.status_dirty = false;
        v
    }

    pub fn update_frame(&mut self) -> bool {
        if self.item_type != ItemType::Video || !self.media_loaded || self.is_missing || !self.is_playing {
            return false;
        }
        let Some(ref mut handles) = self.active_handles else {
            return false;
        };

        if handles.video_shared.file_deleted.load(Ordering::Relaxed) {
            self.mark_missing();
            return true;
        }

        if !handles.video_shared.is_playing.load(Ordering::Relaxed) {
            self.is_playing = false;
            return false;
        }

        let seq = handles.video_shared.frame_seq.load(Ordering::Acquire);
        if seq > handles.last_consumed_seq
            && let Ok(lf) = handles.video_shared.latest_frame.lock()
            && let Some(ref fb) = *lf
        {
            handles.last_consumed_seq = seq;
            self.current_frame = Some(Arc::clone(fb));
            self.frame_dirty = true;
            return true;
        }
        false
    }

    pub fn update_browser_frame(&mut self) -> bool {
        if self.item_type != ItemType::Browser || !self.media_loaded {
            return false;
        }
        let Some(ref mut dlg) = self.browser_dialog else {
            return false;
        };

        if let Some(new_url) = dlg.take_navigated_url() {
            self.file_path = new_url;
        }

        let interval = if dlg.screencast_active() {
            Duration::from_millis(28)
        } else if dlg.is_open {
            Duration::from_millis(80)
        } else {
            Duration::from_millis(40)
        };
        if self.last_browser_grab.elapsed() < interval {
            return false;
        }
        self.last_browser_grab = Instant::now();

        if let Some(fb) = dlg.request_frame_capture() {
            self.current_frame = Some(fb);
            self.frame_dirty = true;
            return true;
        }
        false
    }

    pub fn set_playing(&mut self, play: bool) {
        self.is_playing = play;
        if let Some(ref handles) = self.active_handles
            && !self.is_missing
        {
            handles.video_shared.is_playing.store(play, Ordering::SeqCst);
            handles.audio_shared.is_playing.store(play, Ordering::SeqCst);
        }
    }

    pub fn pause_for_scene_switch(&mut self) {
        if let Some(ref handles) = self.active_handles
            && !self.is_missing
        {
            handles.video_shared.is_playing.store(false, Ordering::SeqCst);
            handles.audio_shared.is_playing.store(false, Ordering::SeqCst);
        }
    }

    pub fn resume_for_scene_switch(&mut self, global_playing: bool) {
        if !self.media_loaded {
            self.ensure_loaded(global_playing);
        }
        if self.item_type == ItemType::Video && !self.is_missing {
            let play = self.is_playing && global_playing;
            if let Some(ref handles) = self.active_handles {
                handles.video_shared.is_playing.store(play, Ordering::SeqCst);
                handles.audio_shared.is_playing.store(play, Ordering::SeqCst);
            }
        }
    }

    pub fn set_loop(&mut self, loop_val: bool) {
        self.is_looping = loop_val;
        if let Some(ref handles) = self.active_handles {
            handles.video_shared.is_looping.store(loop_val, Ordering::SeqCst);
            handles.audio_shared.is_looping.store(loop_val, Ordering::SeqCst);
        }
    }

    pub fn set_playback_speed(&mut self, speed: f64) {
        self.playback_speed = Self::clamp_speed(speed);
        if let Some(ref handles) = self.active_handles
            && !self.is_missing
        {
            let bits = self.playback_speed.to_bits();
            handles.video_shared.speed_bits.store(bits, Ordering::SeqCst);
            handles.audio_shared.speed_bits.store(bits, Ordering::SeqCst);
        }
    }

    pub fn check_file_exists(&mut self) -> bool {
        if self.item_type == ItemType::Browser {
            return true;
        }
        let exists = Path::new(&self.file_path).exists();
        if !exists && !self.is_missing {
            if self.media_loaded {
                self.mark_missing();
            } else {
                self.is_missing = true;
                self.media_status = MediaStatus::Missing;
                self.status_dirty = true;
            }
        }
        exists
    }

    pub fn get_duration_ms(&self) -> i64 {
        if self.item_type != ItemType::Video || self.is_missing {
            return 0;
        }
        self.duration_ms.max(0)
    }

    pub fn get_time_ms(&self) -> i64 {
        if self.item_type != ItemType::Video || self.is_missing {
            return 0;
        }
        if !self.media_loaded {
            return self.pending_time_ms;
        }
        if let Some(ref handles) = self.active_handles {
            return handles.video_shared.current_time_ms.load(Ordering::Relaxed).max(0);
        }
        0
    }

    pub fn seek_ms(&mut self, mut time_ms: i64) {
        if self.item_type != ItemType::Video || self.is_missing {
            return;
        }
        if !self.media_loaded {
            self.pending_time_ms = time_ms.max(0);
            return;
        }
        let dur = self.get_duration_ms();
        time_ms = if dur > 0 {
            time_ms.clamp(0, dur)
        } else {
            time_ms.max(0)
        };
        if let Some(ref handles) = self.active_handles {
            handles.video_shared.current_time_ms.store(time_ms, Ordering::SeqCst);
            handles.video_shared.seek_req_ms.store(time_ms, Ordering::SeqCst);
            handles.audio_shared.seek_req_ms.store(time_ms, Ordering::SeqCst);
            handles.audio_shared.audio_clock_active.store(false, Ordering::SeqCst);
        }
        self.frame_dirty = true;
    }

    pub fn restart(&mut self) {
        self.seek_ms(0);
        if !self.is_playing {
            self.set_playing(true);
        }
    }

    pub fn step_ms(&mut self, delta_ms: i64) {
        let cur = self.get_time_ms();
        self.seek_ms(cur + delta_ms);
    }

    pub fn set_audio_device(&mut self, device: AudioDeviceInfo) {
        if let Some(ref handles) = self.active_handles
            && let Ok(mut d) = handles.audio_shared.device_id.lock()
        {
            *d = Some(device.id.clone());
            handles.audio_shared.device_changed.store(true, Ordering::SeqCst);
        }
        if let Some(ref mut dlg) = self.browser_dialog {
            dlg.set_audio_device(&device.description);
        }
        self.pending_audio_device_desc = Some(device.description.clone());
        self.audio_device = Some(device);
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        if let Some(ref handles) = self.active_handles {
            handles.audio_shared.volume_bits.store(self.volume.to_bits(), Ordering::SeqCst);
        }
        if let Some(ref mut dlg) = self.browser_dialog {
            dlg.set_volume(self.volume);
        }
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.is_muted = muted;
        if let Some(ref handles) = self.active_handles {
            handles.audio_shared.is_muted.store(muted, Ordering::SeqCst);
        }
        if let Some(ref mut dlg) = self.browser_dialog {
            dlg.set_muted(muted);
        }
    }

    /// Updates OBS-style ballistic L/R audio levels & peak hold indicators for this frame.
    pub fn update_audio_meter(&mut self, dt_secs: f32) {
        let (raw_l, raw_r) = if self.is_muted || !self.visible {
            (0.0, 0.0)
        } else {
            match self.item_type {
                ItemType::Video => {
                    if self.is_playing
                        && !self.is_missing
                        && let Some(ref handles) = self.active_handles
                    {
                        let l = f32::from_bits(handles.audio_shared.peak_l_bits.load(Ordering::Relaxed))
                            .clamp(0.0, 1.0);
                        let r = f32::from_bits(handles.audio_shared.peak_r_bits.load(Ordering::Relaxed))
                            .clamp(0.0, 1.0);
                        (l, r)
                    } else {
                        (0.0, 0.0)
                    }
                }
                ItemType::Browser => {
                    if let Some(ref dlg) = self.browser_dialog {
                        let lvl = (dlg.audio_level() * self.volume).clamp(0.0, 1.0);
                        // Add tiny stereo width shimmer only while active audio is flowing
                        if lvl > 0.002 {
                            let phase = self.last_browser_grab.elapsed().subsec_nanos() as f32 * 0.000_000_01;
                            let jitter = (phase.sin() * 0.035).clamp(-0.04, 0.04);
                            ((lvl + jitter).clamp(0.0, 1.0), (lvl - jitter).clamp(0.0, 1.0))
                        } else {
                            (0.0, 0.0)
                        }
                    } else {
                        (0.0, 0.0)
                    }
                }
                ItemType::Photo => (0.0, 0.0),
            }
        };

        let decay = (-dt_secs * 9.5).exp();
        self.meter_peak_l = if raw_l >= self.meter_peak_l {
            raw_l
        } else {
            raw_l + (self.meter_peak_l - raw_l) * decay
        };
        self.meter_peak_r = if raw_r >= self.meter_peak_r {
            raw_r
        } else {
            raw_r + (self.meter_peak_r - raw_r) * decay
        };

        if self.meter_peak_l >= self.meter_hold_l || self.meter_peak_r >= self.meter_hold_r {
            self.meter_hold_l = self.meter_hold_l.max(self.meter_peak_l);
            self.meter_hold_r = self.meter_hold_r.max(self.meter_peak_r);
            self.meter_hold_at = Instant::now();
        } else if self.meter_hold_at.elapsed() > Duration::from_millis(1200) {
            let hold_decay = (-dt_secs * 2.5).exp();
            self.meter_hold_l *= hold_decay;
            self.meter_hold_r *= hold_decay;
        }
    }

    pub fn current_audio_meter(&self) -> (f32, f32, f32, f32) {
        (
            self.meter_peak_l,
            self.meter_peak_r,
            self.meter_hold_l,
            self.meter_hold_r,
        )
    }

    pub fn open_interact_window(&mut self) {
        self.open_interact_window_owned(None);
    }

    pub fn open_interact_window_owned(&mut self, owner_hwnd: Option<isize>) {
        if let Some(ref mut dlg) = self.browser_dialog {
            dlg.show_interact_with_owner(owner_hwnd);
        }
    }

    pub fn set_browser_live_mode(&mut self, live: bool) {
        if let Some(ref mut dlg) = self.browser_dialog {
            dlg.set_live_mode(live);
        }
    }

    pub fn update_browser_settings(&mut self, url: &str, w: i32, h: i32, custom_css: &str) {
        self.file_path = url.to_string();
        self.browser_w = w.max(100);
        self.browser_h = h.max(100);
        self.native_width = self.browser_w as u32;
        self.native_height = self.browser_h as u32;
        self.custom_css = custom_css.to_string();
        if let Some(ref mut dlg) = self.browser_dialog {
            dlg.update_settings(url, self.browser_w, self.browser_h, custom_css);
        }
        self.frame_dirty = true;
    }

    pub fn close(&mut self) {
        self.release_media_handles();
        if let Some(ref mut dlg) = self.browser_dialog {
            dlg.destroy_dialog();
        }
        self.browser_dialog = None;
    }

    pub fn local_to_canvas(&self, lx: f64, ly: f64) -> (f64, f64) {
        let cx = self.pos_x + self.width / 2.0;
        let cy = self.pos_y + self.height / 2.0;
        let rx = lx - self.width / 2.0;
        let ry = ly - self.height / 2.0;
        let rad = self.rotation.to_radians();
        let (s, c) = rad.sin_cos();
        (cx + rx * c - ry * s, cy + rx * s + ry * c)
    }

    pub fn canvas_to_local(&self, px: f64, py: f64) -> (f64, f64) {
        let cx = self.pos_x + self.width / 2.0;
        let cy = self.pos_y + self.height / 2.0;
        let dx = px - cx;
        let dy = py - cy;
        let rad = (-self.rotation).to_radians();
        let (s, c) = rad.sin_cos();
        (dx * c - dy * s + self.width / 2.0, dx * s + dy * c + self.height / 2.0)
    }

    pub fn to_dict(&self) -> MediaItemDict {
        MediaItemDict {
            name: self.name.clone(),
            file_path: self.file_path.clone(),
            item_type: self.item_type.as_str().to_string(),
            pos_x: self.pos_x,
            pos_y: self.pos_y,
            width: self.width,
            height: self.height,
            rotation: self.rotation,
            flip_h: self.flip_h,
            flip_v: self.flip_v,
            visible: self.visible,
            locked: self.locked,
            is_looping: self.is_looping,
            is_playing: self.is_playing,
            playback_speed: self.playback_speed,
            time_ms: if self.item_type == ItemType::Video {
                self.get_time_ms()
            } else {
                0
            },
            browser_w: self.browser_w,
            browser_h: self.browser_h,
            custom_css: self.custom_css.clone(),
            is_muted: self.is_muted,
            volume: self.volume,
            audio_device_desc: self
                .audio_device
                .as_ref()
                .map(|d| d.description.clone())
                .or_else(|| self.pending_audio_device_desc.clone()),
        }
    }
}

impl Drop for MediaItem {
    fn drop(&mut self) {
        self.close();
    }
}
