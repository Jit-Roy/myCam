use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, Rect};

use crate::core::app_cache::{AppCacheManager, AppState, SettingsStateData, WindowStateData};
use crate::core::media_item::{ItemType, MediaItem, SPEED_PRESETS};
use crate::core::media_source::MediaSource;
use crate::core::virtualcam_ipc::{MyCamWriter, PumpLayer, PumpLayerSource, VcamSceneSnapshot};
use crate::ui::browser_dialog::DEFAULT_CSS;
use crate::ui::media_dialog::find_existing_start_dir;

use super::MyCamApp;
use super::types::ASPECT_PRESETS;

impl MyCamApp {
    /// Builds an immutable scene snapshot for the background `VcamPump` thread.
    pub fn build_vcam_snapshot(&self) -> VcamSceneSnapshot {
        let mut layers = Vec::new();
        if let Some(sc) = self.scene_manager.active_scene() {
            for item in &sc.items {
                let source = match item.item_type {
                    ItemType::Video => {
                        if let Some(ref handles) = item.active_handles {
                            PumpLayerSource::Video {
                                fallback: item.current_frame.clone(),
                                shared: Arc::clone(&handles.video_shared),
                            }
                        } else {
                            PumpLayerSource::Static(item.current_frame.clone())
                        }
                    }
                    ItemType::Browser => {
                        if let Some(ref dlg) = item.browser_dialog {
                            let (latest, seq) = dlg.clone_frame_source();
                            PumpLayerSource::Browser {
                                fallback: item.current_frame.clone(),
                                latest,
                                seq,
                            }
                        } else {
                            PumpLayerSource::Static(item.current_frame.clone())
                        }
                    }
                    ItemType::Photo => PumpLayerSource::Static(item.current_frame.clone()),
                };
                layers.push(PumpLayer {
                    id: item.id,
                    visible: item.visible,
                    pos_x: item.pos_x,
                    pos_y: item.pos_y,
                    width: item.width,
                    height: item.height,
                    rotation: item.rotation,
                    flip_h: item.flip_h,
                    flip_v: item.flip_v,
                    source,
                });
            }
        }
        VcamSceneSnapshot {
            canvas_w: self.canvas_w,
            canvas_h: self.canvas_h,
            fps: self.fps,
            is_live: self.is_live,
            is_frozen: self.is_output_frozen,
            revision: self.vcam_revision,
            layers,
        }
    }

    pub fn push_pump_snapshot(&mut self, bump_rev: bool) {
        if bump_rev {
            self.vcam_revision = self.vcam_revision.wrapping_add(1);
        }
        let snap = self.build_vcam_snapshot();
        self.vcam_pump.update_snapshot(snap);
    }

    pub fn apply_output_resolution(&mut self) {
        let (w, h) = ASPECT_PRESETS[self.aspect_index].resolutions[self.res_index];
        self.canvas_w = w;
        self.canvas_h = h;
        for scene in self.scene_manager.scenes.values_mut() {
            for item in &mut scene.items {
                item.canvas_w = w;
                item.canvas_h = h;
            }
            scene.dirty = true;
        }
        if self.config.enable_vcam_ipc {
            let old_writer = self.vcam_writer.take();
            let new_writer = Arc::new(MyCamWriter::new(w, h, self.fps));
            if new_writer.start() {
                if !self.is_live {
                    new_writer.write_standby_frame();
                } else if let Some(sc) = self.scene_manager.active_scene_mut() {
                    let bgr = sc.composite(w, h).to_vec();
                    new_writer.write_frame(&bgr, w, h);
                }
            }
            self.vcam_pump.set_writer(Some(Arc::clone(&new_writer)));
            self.vcam_writer = Some(new_writer);
            if let Some(old) = old_writer {
                old.stop();
            }
        }
        self.push_pump_snapshot(true);
    }

    pub fn toggle_virtual_camera(&mut self) {
        self.is_live = !self.is_live;
        if !self.is_live {
            self.is_output_frozen = false;
        }
        let live = self.is_live;
        if let Some(sc) = self.scene_manager.active_scene_mut() {
            for item in &mut sc.items {
                if item.item_type == ItemType::Browser {
                    item.set_browser_live_mode(live);
                }
            }
        }
        if self.config.enable_vcam_ipc {
            if self.is_live {
                if self.vcam_writer.is_none() {
                    let w = Arc::new(MyCamWriter::new(self.canvas_w, self.canvas_h, self.fps));
                    let _ = w.start();
                    self.vcam_pump.set_writer(Some(Arc::clone(&w)));
                    self.vcam_writer = Some(w);
                }
                if let Some(sc) = self.scene_manager.active_scene_mut() {
                    let bgr = sc.composite(self.canvas_w, self.canvas_h).to_vec();
                    if let Some(ref writer) = self.vcam_writer {
                        writer.write_frame(&bgr, self.canvas_w, self.canvas_h);
                    }
                }
            } else if let Some(ref writer) = self.vcam_writer {
                writer.write_standby_frame();
            }
        }
        self.push_pump_snapshot(true);
    }

    pub fn toggle_output_freeze(&mut self) {
        if !self.is_live {
            self.is_output_frozen = false;
        } else {
            self.is_output_frozen = !self.is_output_frozen;
        }
        self.push_pump_snapshot(true);
    }

    pub fn toggle_item_lock(&mut self, item_id: u64) {
        if let Some(sc) = self.scene_manager.active_scene_mut()
            && let Some(item) = sc.find_item_mut(item_id)
        {
            item.locked = !item.locked;
            sc.dirty = true;
        }
        self.sync_transform_from_selection();
    }

    pub fn toggle_play_pause(&mut self) {
        self.is_all_playing = !self.is_all_playing;
        let play = self.is_all_playing;
        if let Some(sc) = self.scene_manager.active_scene_mut() {
            for item in &mut sc.items {
                if item.item_type == ItemType::Video {
                    item.set_playing(play);
                }
            }
        }
    }

    pub fn restart_video(&mut self) {
        if let Some(sc) = self.scene_manager.active_scene_mut() {
            let target_id = self.video_canvas.selected_item_id;
            for item in &mut sc.items {
                if item.item_type == ItemType::Video
                    && (target_id.is_none() || Some(item.id) == target_id)
                {
                    item.restart();
                    break;
                }
            }
        }
    }

    pub fn step_video(&mut self, delta_ms: i64) {
        let vid_id = self.active_or_selected_video().map(|v| v.id);
        if let Some(id) = vid_id
            && let Some(sc) = self.scene_manager.active_scene_mut()
            && let Some(item) = sc.find_item_mut(id)
        {
            item.step_ms(delta_ms);
        }
    }

    pub fn set_speed_index(&mut self, idx: usize) {
        self.speed_index = idx.min(SPEED_PRESETS.len() - 1);
        let speed = SPEED_PRESETS[self.speed_index];
        if let Some(sc) = self.scene_manager.active_scene_mut() {
            for item in &mut sc.items {
                if item.item_type == ItemType::Video {
                    item.set_playback_speed(speed);
                }
            }
        }
    }

    pub fn set_loop_all(&mut self, val: bool) {
        self.repeat_loop = val;
        for sc in self.scene_manager.scenes.values_mut() {
            for item in &mut sc.items {
                if item.item_type == ItemType::Video {
                    item.set_loop(val);
                }
            }
        }
    }

    pub fn fit_selected(&mut self) {
        let (cw, ch) = (self.canvas_w as f64, self.canvas_h as f64);
        let mut modified = false;
        if let Some(item) = self.target_transform_item_mut()
            && !item.locked
        {
            let aspect = if item.native_height > 0 {
                item.native_width as f64 / item.native_height as f64
            } else if item.height > 1.0 {
                item.width / item.height
            } else {
                16.0 / 9.0
            };
            let (nw, nh) = if cw / ch > aspect {
                (ch * aspect, ch)
            } else {
                (cw, cw / aspect)
            };
            item.width = nw.max(20.0);
            item.height = nh.max(20.0);
            item.pos_x = (cw - item.width) * 0.5;
            item.pos_y = (ch - item.height) * 0.5;
            modified = true;
        }
        if modified {
            if let Some(sc) = self.scene_manager.active_scene_mut() {
                sc.dirty = true;
            }
            self.sync_transform_from_selection();
        }
    }

    pub fn stretch_selected(&mut self) {
        let (cw, ch) = (self.canvas_w as f64, self.canvas_h as f64);
        let mut modified = false;
        if let Some(item) = self.target_transform_item_mut()
            && !item.locked
        {
            item.pos_x = 0.0;
            item.pos_y = 0.0;
            item.width = cw;
            item.height = ch;
            modified = true;
        }
        if modified {
            if let Some(sc) = self.scene_manager.active_scene_mut() {
                sc.dirty = true;
            }
            self.sync_transform_from_selection();
        }
    }

    pub fn center_selected(&mut self) {
        let (cw, ch) = (self.canvas_w as f64, self.canvas_h as f64);
        let mut modified = false;
        if let Some(item) = self.target_transform_item_mut()
            && !item.locked
        {
            item.pos_x = (cw - item.width) * 0.5;
            item.pos_y = (ch - item.height) * 0.5;
            modified = true;
        }
        if modified {
            if let Some(sc) = self.scene_manager.active_scene_mut() {
                sc.dirty = true;
            }
            self.sync_transform_from_selection();
        }
    }

    pub fn center_h_selected(&mut self) {
        let cw = self.canvas_w as f64;
        let mut modified = false;
        if let Some(item) = self.target_transform_item_mut()
            && !item.locked
        {
            item.pos_x = (cw - item.width) * 0.5;
            modified = true;
        }
        if modified {
            if let Some(sc) = self.scene_manager.active_scene_mut() {
                sc.dirty = true;
            }
            self.sync_transform_from_selection();
        }
    }

    pub fn center_v_selected(&mut self) {
        let ch = self.canvas_h as f64;
        let mut modified = false;
        if let Some(item) = self.target_transform_item_mut()
            && !item.locked
        {
            item.pos_y = (ch - item.height) * 0.5;
            modified = true;
        }
        if modified {
            if let Some(sc) = self.scene_manager.active_scene_mut() {
                sc.dirty = true;
            }
            self.sync_transform_from_selection();
        }
    }

    pub fn flip_h_selected(&mut self) {
        let mut modified = false;
        if let Some(item) = self.target_transform_item_mut()
            && !item.locked
        {
            item.flip_h = !item.flip_h;
            modified = true;
        }
        if modified && let Some(sc) = self.scene_manager.active_scene_mut() {
            sc.dirty = true;
        }
    }

    pub fn flip_v_selected(&mut self) {
        let mut modified = false;
        if let Some(item) = self.target_transform_item_mut()
            && !item.locked
        {
            item.flip_v = !item.flip_v;
            modified = true;
        }
        if modified && let Some(sc) = self.scene_manager.active_scene_mut() {
            sc.dirty = true;
        }
    }

    pub fn add_scene(&mut self) {
        let name = self.scene_manager.create_scene(None, true);
        if let Some(sc) = self.scene_manager.scenes.get_mut(&name) {
            sc.ensure_loaded();
        }
        self.video_canvas.selected_item_id = self
            .scene_manager
            .active_scene()
            .and_then(|s| s.items.last().map(|i| i.id));
        self.sync_transform_from_selection();
        self.push_pump_snapshot(true);
    }

    pub fn remove_current_scene(&mut self) {
        if self.scene_manager.ordered_names.len() <= 1 {
            return;
        }
        if let Some(name) = self.scene_manager.active_scene_name.clone() {
            self.scene_manager.remove_scene(&name);
        }
        self.video_canvas
            .prune_unused_textures(self.scene_manager.active_scene());
        self.video_canvas.selected_item_id = self
            .scene_manager
            .active_scene()
            .and_then(|s| s.items.last().map(|i| i.id));
        self.sync_transform_from_selection();
        self.push_pump_snapshot(true);
    }

    pub fn switch_scene(&mut self, name: &str) {
        if self.scene_manager.set_active_scene(name, self.is_all_playing) {
            self.video_canvas
                .prune_unused_textures(self.scene_manager.active_scene());
            self.video_canvas.selected_item_id = self
                .scene_manager
                .active_scene()
                .and_then(|s| s.items.last().map(|i| i.id));
            self.sync_transform_from_selection();
            self.push_pump_snapshot(true);
        }
    }

    pub fn add_media_file_path(&mut self, path_str: &str) {
        let item_type = if MediaItem::is_photo_ext(path_str) {
            ItemType::Photo
        } else {
            ItemType::Video
        };
        let name = std::path::Path::new(path_str)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Media")
            .to_string();
        let dev = self.audio_devices.get(self.selected_audio_idx).cloned();
        let speed = SPEED_PRESETS[self.speed_index];
        let mut item = MediaItem::new(
            name,
            path_str,
            item_type,
            self.canvas_w,
            self.canvas_h,
            1280,
            720,
            DEFAULT_CSS.to_string(),
            dev,
            0,
            self.is_all_playing,
            self.repeat_loop,
            speed,
            false,
        );
        item.ensure_loaded(self.is_all_playing);
        let id = item.id;
        if let Some(sc) = self.scene_manager.active_scene_mut() {
            sc.add_item(item);
        }
        self.video_canvas.selected_item_id = Some(id);
        self.sync_transform_from_selection();
    }

    pub fn pick_and_add_media(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .set_title("Select Media File (Video or Image)")
            .add_filter(
                "Media Files",
                &[
                    "mp4", "mkv", "avi", "mov", "webm", "flv", "wmv", "m4v", "ts", "png", "jpg",
                    "jpeg", "bmp", "webp", "gif", "tiff",
                ],
            )
            .add_filter("All Files", &["*"]);
        if let Some(sel) = self.selected_item()
            && let Some(dir) = find_existing_start_dir(&sel.file_path)
        {
            dialog = dialog.set_directory(dir);
        }
        if let Some(chosen) = dialog.pick_file() {
            self.add_media_file_path(&chosen.to_string_lossy());
        }
    }

    pub fn add_or_update_browser_source(
        &mut self,
        edit_item_id: Option<u64>,
        url: String,
        width: i32,
        height: i32,
        custom_css: String,
    ) {
        if let Some(id) = edit_item_id {
            if let Some(sc) = self.scene_manager.active_scene_mut()
                && let Some(item) = sc.find_item_mut(id)
            {
                item.update_browser_settings(&url, width, height, &custom_css);
                sc.dirty = true;
            }
            return;
        }
        let dev = self.audio_devices.get(self.selected_audio_idx).cloned();
        let mut item = MediaItem::new(
            url.clone(),
            url,
            ItemType::Browser,
            self.canvas_w,
            self.canvas_h,
            width,
            height,
            custom_css,
            dev,
            0,
            true,
            true,
            1.0,
            false,
        );
        item.ensure_loaded(true);
        item.set_browser_live_mode(self.is_live);
        let id = item.id;
        if let Some(sc) = self.scene_manager.active_scene_mut() {
            sc.add_item(item);
        }
        self.video_canvas.selected_item_id = Some(id);
        self.sync_transform_from_selection();
    }

    pub fn remove_item(&mut self, item_id: u64) {
        if let Some(sc) = self.scene_manager.active_scene_mut() {
            sc.remove_item_by_id(item_id);
            if self.video_canvas.selected_item_id == Some(item_id) {
                self.video_canvas.selected_item_id = sc.items.last().map(|i| i.id);
            }
        }
        self.video_canvas
            .prune_unused_textures(self.scene_manager.active_scene());
        self.sync_transform_from_selection();
    }

    pub fn move_selected_up(&mut self) {
        if let Some(sel_id) = self.video_canvas.selected_item_id
            && let Some(sc) = self.scene_manager.active_scene_mut()
        {
            sc.move_up(sel_id);
        }
    }

    pub fn move_selected_down(&mut self) {
        if let Some(sel_id) = self.video_canvas.selected_item_id
            && let Some(sc) = self.scene_manager.active_scene_mut()
        {
            sc.move_down(sel_id);
        }
    }

    pub fn toggle_item_visibility(&mut self, item_id: u64) {
        if let Some(sc) = self.scene_manager.active_scene_mut()
            && let Some(item) = sc.find_item_mut(item_id)
        {
            item.visible = !item.visible;
            sc.dirty = true;
        }
    }

    pub fn open_interact_for_item(&mut self, item_id: u64) {
        if self.main_hwnd_raw.is_none() {
            self.main_hwnd_raw = super::titlebar::find_main_window_hwnd();
        }
        let owner = self.main_hwnd_raw;
        if let Some(sc) = self.scene_manager.active_scene_mut()
            && let Some(item) = sc.find_item_mut(item_id)
        {
            item.open_interact_window_owned(owner);
        }
        if let Some(hwnd) = owner
            && !self.modal_owner_disabled
        {
            super::titlebar::set_window_modal_disabled(hwnd, true);
            self.modal_owner_disabled = true;
        }
    }

    pub fn open_properties_for_item(&mut self, item_id: u64) {
        let info = self
            .scene_manager
            .active_scene()
            .and_then(|s| s.find_item(item_id))
            .map(|i| {
                (
                    i.name.clone(),
                    i.item_type,
                    i.file_path.clone(),
                    i.is_looping,
                    i.browser_w,
                    i.browser_h,
                    i.custom_css.clone(),
                )
            });
        if let Some((name, itype, path, is_loop, bw, bh, css)) = info {
            if itype == ItemType::Browser {
                self.browser_dialog.open_edit(item_id, &path, bw, bh, &css);
            } else {
                self.media_dialog
                    .open_for_item(item_id, &name, itype, &path, is_loop);
            }
        }
    }

    pub fn relink_item_via_picker(&mut self, item_id: u64) {
        let cur_path = self
            .scene_manager
            .active_scene()
            .and_then(|s| s.find_item(item_id))
            .map(|i| i.file_path.clone())
            .unwrap_or_default();
        let mut dialog = rfd::FileDialog::new()
            .set_title("Update File Path")
            .add_filter(
                "Media Files",
                &[
                    "mp4", "mkv", "avi", "mov", "webm", "flv", "wmv", "m4v", "ts", "png", "jpg",
                    "jpeg", "bmp", "webp", "gif", "tiff",
                ],
            )
            .add_filter("All Files", &["*"]);
        if let Some(dir) = find_existing_start_dir(&cur_path) {
            dialog = dialog.set_directory(dir);
        }
        if let Some(chosen) = dialog.pick_file() {
            let new_path = chosen.to_string_lossy().to_string();
            if let Some(sc) = self.scene_manager.active_scene_mut()
                && let Some(item) = sc.find_item_mut(item_id)
            {
                item.relink_file(&new_path, true);
                sc.dirty = true;
            }
            self.sync_transform_from_selection();
        }
    }

    pub fn save_app_state(&self, win_rect: Option<Rect>) {
        if !self.config.enable_persistence {
            return;
        }
        let w = win_rect.map(|r| r.width() as i32).unwrap_or(1120);
        let h = win_rect.map(|r| r.height() as i32).unwrap_or(720);
        let x = win_rect.map(|r| r.min.x as i32).unwrap_or(100);
        let y = win_rect.map(|r| r.min.y as i32).unwrap_or(80);

        let audio_desc = self
            .audio_devices
            .get(self.selected_audio_idx)
            .map(|d| d.description.clone());

        let state = AppState {
            version: AppCacheManager::VERSION,
            window: WindowStateData {
                x,
                y,
                width: w.max(960),
                height: h.max(620),
                is_maximized: self.is_maximized_state,
            },
            settings: SettingsStateData {
                camera_identity: Some(self.camera_identity.clone()),
                aspect_ratio: Some(ASPECT_PRESETS[self.aspect_index].key.to_string()),
                orientation: Some("Landscape".to_string()),
                resolution: Some(format!("{}x{}", self.canvas_w, self.canvas_h)),
                fps: Some(format!("{} FPS", self.fps)),
                audio_device_desc: audio_desc,
                repeat_loop: self.repeat_loop,
                is_all_playing: self.is_all_playing,
            },
            scene_collection: self.scene_manager.to_dict(),
        };
        self.cache_manager.save_state(&state);
    }

    pub fn poll_background_results(&mut self) {
        if let Some(ref rx) = self.audio_rx
            && let Ok(devs) = rx.try_recv()
        {
            if !devs.is_empty() {
                let prev_desc = self
                    .audio_devices
                    .get(self.selected_audio_idx)
                    .map(|d| d.description.clone());
                self.audio_devices = devs;
                if let Some(ref pd) = prev_desc
                    && let Some(idx) = self
                        .audio_devices
                        .iter()
                        .position(|d| d.description == *pd)
                {
                    self.selected_audio_idx = idx;
                } else if let Some(pref) = MediaSource::find_preferred_audio_device()
                    && let Some(idx) = self
                        .audio_devices
                        .iter()
                        .position(|d| d.id == pref.id)
                {
                    self.selected_audio_idx = idx;
                } else {
                    self.selected_audio_idx = 0;
                }

                if let Some(selected_dev) = self.audio_devices.get(self.selected_audio_idx).cloned()
                {
                    for sc in self.scene_manager.scenes.values_mut() {
                        for item in &mut sc.items {
                            if !matches!(item.item_type, ItemType::Video | ItemType::Browser) {
                                continue;
                            }
                            if let Some(ref wanted_desc) = item.pending_audio_device_desc {
                                let resolved = self
                                    .audio_devices
                                    .iter()
                                    .find(|d| d.description == *wanted_desc)
                                    .cloned()
                                    .unwrap_or_else(|| selected_dev.clone());
                                item.set_audio_device(resolved);
                            } else if item.audio_device.is_none() {
                                item.set_audio_device(selected_dev.clone());
                            }
                        }
                    }
                }
            }
            self.audio_rx = None;
        }

        if let Some(ref rx) = self.hw_cam_rx
            && let Ok(cams) = rx.try_recv()
        {
            self.cached_hw_cams = cams;
            self.hw_cam_rx = None;
        }

        if let Some(ref rx) = self.driver_health_rx
            && let Ok(rep) = rx.try_recv()
        {
            self.driver_health = rep;
            self.driver_health_rx = None;
        }
    }

    pub fn step_media_and_vcam(&mut self) {
        let interval = Duration::from_secs_f64(1.0 / (self.fps.max(1) as f64));
        if self.last_frame_push.elapsed() < interval {
            return;
        }
        self.last_frame_push = Instant::now();

        let mut push_scene_update = false;
        if let Some(sc) = self.scene_manager.active_scene_mut() {
            let (_video_changed, status_changed) = sc.update_all_videos();
            if sc.dirty || status_changed {
                sc.dirty = false;
                push_scene_update = true;
            }
        }

        if self.last_file_check.elapsed() >= Duration::from_secs(2) {
            self.last_file_check = Instant::now();
            if let Some(sc) = self.scene_manager.active_scene_mut() {
                for item in &mut sc.items {
                    if matches!(item.item_type, ItemType::Photo | ItemType::Video) {
                        let _ = item.check_file_exists();
                        if item.take_status_dirty() {
                            sc.dirty = true;
                        }
                    }
                }
                if sc.dirty {
                    sc.dirty = false;
                    push_scene_update = true;
                }
            }
        }

        if push_scene_update {
            self.push_pump_snapshot(true);
        }

        if self.config.enable_persistence
            && self.last_state_save.elapsed() >= Duration::from_secs(30)
        {
            self.last_state_save = Instant::now();
            self.save_app_state(None);
        }
    }

    pub fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::CTRL, Key::F))) {
            self.fit_selected();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::CTRL, Key::S))) {
            self.stretch_selected();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::CTRL, Key::D))) {
            self.center_selected();
        }
        if ctx.input(|i| i.key_pressed(Key::Space)) {
            self.toggle_play_pause();
        }
    }
}
