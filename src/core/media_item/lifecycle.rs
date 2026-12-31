use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64};
use std::sync::{Arc, Mutex};

use crate::ui::browser_dialog::BrowserInteractDialog;

use super::MediaItem;
use super::placeholder::render_placeholder_frame;
use super::types::{
    ActiveVideoHandles, FrameBuffer, ItemType, MediaStatus, SharedAudioState, VideoWorkerShared,
};

fn start_platform_video_backend(
    file_path: &str,
    init_ms: i64,
    playback_speed: f64,
    should_play: bool,
    is_looping: bool,
    is_muted: bool,
    volume: f32,
    device_id: Option<String>,
) -> Option<(u32, u32, f64, i64, Option<FrameBuffer>, i64, ActiveVideoHandles)> {
    use super::mf_decoder::{open_video_reader, read_next_video_frame, spawn_video_thread};
    use super::wasapi_audio::spawn_audio_thread;

    let (reader, w, h, fps, duration_ms, default_stride) =
        unsafe { open_video_reader(file_path, init_ms) }?;

    let mut init_pts = init_ms;
    let mut initial_fb = None;
    if let Ok(Some((fb, pts))) = unsafe { read_next_video_frame(&reader, w, h, default_stride) } {
        initial_fb = Some(fb);
        if init_ms > 0 {
            init_pts = pts.max(init_ms);
        }
    }
    drop(reader);

    let (video_shared, audio_shared) = create_shared_video_audio_state(
        init_pts,
        playback_speed,
        should_play,
        is_looping,
        is_muted,
        volume,
        device_id,
    );

    let audio_thread = spawn_audio_thread(file_path.to_string(), Arc::clone(&audio_shared), init_pts);
    let video_thread = spawn_video_thread(
        file_path.to_string(),
        Arc::clone(&video_shared),
        Arc::clone(&audio_shared),
        init_pts,
        fps,
    );

    Some((
        w,
        h,
        fps,
        duration_ms,
        initial_fb,
        init_pts,
        ActiveVideoHandles {
            video_shared,
            audio_shared,
            video_thread: Some(video_thread),
            audio_thread: Some(audio_thread),
            last_consumed_seq: 0,
        },
    ))
}

fn create_shared_video_audio_state(
    init_pts: i64,
    playback_speed: f64,
    should_play: bool,
    is_looping: bool,
    is_muted: bool,
    volume: f32,
    device_id: Option<String>,
) -> (Arc<VideoWorkerShared>, Arc<SharedAudioState>) {
    let audio_shared = Arc::new(SharedAudioState {
        speed_bits: AtomicU64::new(playback_speed.to_bits()),
        is_playing: AtomicBool::new(should_play),
        is_looping: AtomicBool::new(is_looping),
        is_muted: AtomicBool::new(is_muted),
        volume_bits: AtomicU32::new(volume.to_bits()),
        audio_pos_ms: AtomicI64::new(init_pts),
        audio_clock_active: AtomicBool::new(false),
        stop_flag: AtomicBool::new(false),
        seek_req_ms: AtomicI64::new(-1),
        device_id: Mutex::new(device_id),
        device_changed: AtomicBool::new(false),
        peak_l_bits: AtomicU32::new(0),
        peak_r_bits: AtomicU32::new(0),
    });
    let video_shared = Arc::new(VideoWorkerShared {
        latest_frame: Mutex::new(None),
        frame_seq: AtomicU64::new(0),
        current_time_ms: AtomicI64::new(init_pts),
        is_playing: AtomicBool::new(should_play),
        is_looping: AtomicBool::new(is_looping),
        speed_bits: AtomicU64::new(playback_speed.to_bits()),
        seek_req_ms: AtomicI64::new(-1),
        stop_flag: AtomicBool::new(false),
        file_deleted: AtomicBool::new(false),
    });
    (video_shared, audio_shared)
}

impl MediaItem {
    pub(crate) fn release_media_handles(&mut self) {
        if let Some(handles) = self.active_handles.take() {
            handles.shutdown();
        }
    }

    pub(crate) fn build_placeholder_frame(&mut self, text: &str, w: u32, h: u32) {
        self.current_frame = Some(Arc::new(render_placeholder_frame(text, w, h)));
    }

    pub(crate) fn mark_missing(&mut self) {
        self.release_media_handles();
        self.total_frames = 0;
        self.duration_ms = 0;
        self.is_missing = true;
        self.media_status = MediaStatus::Missing;
        let (msg, h) = match self.item_type {
            ItemType::Video => ("Video Missing / Offline", 360),
            _ => ("Image Load Failed", 480),
        };
        self.build_placeholder_frame(msg, 640, h);
        self.frame_dirty = true;
        self.status_dirty = true;
    }

    pub fn load_media(
        &mut self,
        canvas_w: u32,
        canvas_h: u32,
        preserve_transform: bool,
        autoplay: bool,
    ) {
        self.media_loaded = true;
        self.preserve_transform_on_load = false;
        self.canvas_w = canvas_w.max(2);
        self.canvas_h = canvas_h.max(2);

        match self.item_type {
            ItemType::Photo => {
                let exists = Path::new(&self.file_path).exists();
                if exists && let Ok(img) = image::open(&self.file_path) {
                    let rgba_img = img.to_rgba8();
                    let (w, h) = rgba_img.dimensions();
                    let (w, h) = (w.max(1), h.max(1));
                    self.is_missing = false;
                    self.media_status = MediaStatus::Loaded;
                    self.native_width = w;
                    self.native_height = h;
                    if !preserve_transform {
                        let scale = ((canvas_w as f64 * 0.7) / w as f64)
                            .min((canvas_h as f64 * 0.7) / h as f64)
                            .min(1.0);
                        self.width = w as f64 * scale;
                        self.height = h as f64 * scale;
                        self.pos_x = (canvas_w as f64 - self.width) / 2.0;
                        self.pos_y = (canvas_h as f64 - self.height) / 2.0;
                    }
                    self.current_frame = Some(Arc::new(FrameBuffer::from_rgba(w, h, rgba_img.into_raw())));
                } else {
                    self.is_missing = true;
                    self.media_status = if !exists {
                        MediaStatus::Missing
                    } else {
                        MediaStatus::Error
                    };
                    let (w, h) = (640, 480);
                    self.native_width = w;
                    self.native_height = h;
                    if !preserve_transform {
                        let scale = ((canvas_w as f64 * 0.7) / w as f64)
                            .min((canvas_h as f64 * 0.7) / h as f64)
                            .min(1.0);
                        self.width = w as f64 * scale;
                        self.height = h as f64 * scale;
                        self.pos_x = (canvas_w as f64 - self.width) / 2.0;
                        self.pos_y = (canvas_h as f64 - self.height) / 2.0;
                    }
                    self.build_placeholder_frame("Image Load Failed", w, h);
                }
            }
            ItemType::Video => {
                self.release_media_handles();
                let exists = Path::new(&self.file_path).exists();
                let init_ms = self.pending_time_ms;
                let should_play = self.is_playing && autoplay;
                let dev_id = self.audio_device.as_ref().map(|d| d.id.clone());
                if exists
                    && let Some((w, h, fps, duration_ms, initial_fb, _init_pts, handles)) =
                        start_platform_video_backend(
                            &self.file_path,
                            init_ms,
                            self.playback_speed,
                            should_play,
                            self.is_looping,
                            self.is_muted,
                            self.volume,
                            dev_id,
                        )
                {
                    self.is_missing = false;
                    self.media_status = MediaStatus::Loaded;
                    self.video_fps = fps;
                    self.duration_ms = duration_ms;
                    self.total_frames = ((duration_ms as f64 / 1000.0) * fps).round() as i64;
                    self.native_width = w;
                    self.native_height = h;
                    if !preserve_transform {
                        let scale = ((canvas_w as f64 * 0.7) / w as f64)
                            .min((canvas_h as f64 * 0.7) / h as f64)
                            .min(1.0);
                        self.width = w as f64 * scale;
                        self.height = h as f64 * scale;
                        self.pos_x = (canvas_w as f64 - self.width) / 2.0;
                        self.pos_y = (canvas_h as f64 - self.height) / 2.0;
                    }
                    if let Some(fb) = initial_fb {
                        self.current_frame = Some(Arc::new(fb));
                    }
                    self.active_handles = Some(handles);
                    self.pending_time_ms = 0;
                } else {
                    self.total_frames = 0;
                    self.duration_ms = 0;
                    self.is_missing = true;
                    self.media_status = if !exists {
                        MediaStatus::Missing
                    } else {
                        MediaStatus::Error
                    };
                    let (w, h) = (640, 360);
                    self.native_width = w;
                    self.native_height = h;
                    if !preserve_transform {
                        self.width = w as f64;
                        self.height = h as f64;
                        self.pos_x = (canvas_w as f64 - self.width) / 2.0;
                        self.pos_y = (canvas_h as f64 - self.height) / 2.0;
                    }
                    self.build_placeholder_frame("Video Missing / Offline", w, h);
                }
            }
            ItemType::Browser => {
                if self.custom_css.is_empty() {
                    self.custom_css = crate::ui::browser_dialog::DEFAULT_CSS.to_string();
                } else {
                    self.custom_css = self
                        .custom_css
                        .replace("overflow: hidden;", "")
                        .replace("overflow: hidden", "")
                        .replace("overflow:hidden;", "")
                        .replace("overflow:hidden", "")
                        .trim()
                        .to_string();
                }

                let nw = self.browser_w.max(100) as u32;
                let nh = self.browser_h.max(100) as u32;
                self.native_width = nw;
                self.native_height = nh;
                if !preserve_transform {
                    let scale = ((canvas_w as f64 * 0.7) / nw as f64)
                        .min((canvas_h as f64 * 0.7) / nh as f64)
                        .min(1.0);
                    self.width = nw as f64 * scale;
                    self.height = nh as f64 * scale;
                    self.pos_x = (canvas_w as f64 - self.width) / 2.0;
                    self.pos_y = (canvas_h as f64 - self.height) / 2.0;
                }

                let mut dlg = BrowserInteractDialog::new(
                    &self.name,
                    &self.file_path,
                    self.browser_w,
                    self.browser_h,
                    self.audio_device.as_ref().map(|d| d.description.as_str()),
                );
                if !self.custom_css.is_empty() {
                    dlg.inject_css(&self.custom_css);
                }
                if self.is_muted {
                    dlg.set_muted(true);
                }
                if (self.volume - 1.0).abs() > 0.001 {
                    dlg.set_volume(self.volume);
                }
                self.browser_dialog = Some(dlg);

                let mut rgba = vec![0u8; (nw * nh * 4) as usize];
                for px in rgba.chunks_exact_mut(4) {
                    px[3] = 0;
                }
                self.current_frame = Some(Arc::new(FrameBuffer::from_rgba(nw, nh, rgba)));
            }
        }
    }

    pub fn relink_file(&mut self, new_path: &str, update_name: bool) -> bool {
        if self.item_type == ItemType::Browser || new_path.trim().is_empty() {
            return false;
        }
        let saved = (
            self.pos_x,
            self.pos_y,
            self.width,
            self.height,
            self.rotation,
            self.flip_h,
            self.flip_v,
            self.is_looping,
            self.playback_speed,
            self.is_playing,
            self.is_muted,
            self.volume,
        );

        self.release_media_handles();

        if Self::is_video_ext(new_path) {
            self.item_type = ItemType::Video;
        } else if Self::is_photo_ext(new_path) {
            self.item_type = ItemType::Photo;
        }

        self.file_path = new_path.to_string();
        if update_name
            && let Some(fname) = Path::new(new_path).file_name().and_then(|s| s.to_str())
            && !fname.is_empty()
        {
            self.name = fname.to_string();
        }

        self.pending_time_ms = 0;
        self.is_looping = saved.7;
        self.playback_speed = saved.8;
        self.is_playing = saved.9;
        self.is_muted = saved.10;
        self.volume = saved.11;

        let preserve = saved.2 > 0.0 && saved.3 > 0.0;
        self.load_media(self.canvas_w, self.canvas_h, preserve, true);
        if preserve {
            self.pos_x = saved.0;
            self.pos_y = saved.1;
            self.width = saved.2;
            self.height = saved.3;
        }
        self.rotation = saved.4;
        self.flip_h = saved.5;
        self.flip_v = saved.6;

        self.frame_dirty = true;
        self.status_dirty = true;
        !self.is_missing
    }

    pub fn reload_media(&mut self) -> bool {
        if self.item_type == ItemType::Browser {
            return true;
        }
        let cur_ms = if self.item_type == ItemType::Video && !self.is_missing {
            self.get_time_ms()
        } else {
            0
        };
        let path_clone = self.file_path.clone();
        let ok = self.relink_file(&path_clone, false);
        if ok && cur_ms > 0 && self.item_type == ItemType::Video {
            self.seek_ms(cur_ms);
        }
        ok
    }
}
