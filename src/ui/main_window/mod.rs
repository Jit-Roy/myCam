pub mod actions;
pub mod audio_mixer;
pub mod audit;
pub mod cloak_dialog;
pub mod controls_panel;
pub mod media_bar;
pub mod scenes_panel;
pub mod sources_panel;
pub mod titlebar;
pub mod transform_placing;
pub mod types;

use std::collections::HashMap;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, CursorIcon, Frame, Layout, Margin, Pos2, Rect, ResizeDirection, ScrollArea, Vec2,
    ViewportCommand, vec2,
};

use crate::core::app_cache::AppCacheManager;
use crate::core::camera_cloak::{CameraCloak, DriverHealthReport};
use crate::core::media_item::{ItemType, MediaItem, SPEED_PRESETS};
use crate::core::media_source::{AudioDeviceInfo, MediaSource};
use crate::core::scene_model::SceneManager;
use crate::core::virtualcam_ipc::{MyCamWriter, VcamPump, VcamSceneSnapshot};
use crate::ui::browser_dialog::{BrowserPropertiesAction, BrowserPropertiesDialog};
use crate::ui::icon_provider::IconProvider;
use crate::ui::media_dialog::{MediaPropertiesAction, MediaPropertiesDialog};
use crate::ui::theme::{self, Palette};
use crate::ui::video_canvas::VideoCanvas;

pub use types::{
    ASPECT_PRESETS, CameraCloakDialogState, CloakAction, FPS_OPTIONS, MyCamAppConfig,
    UiAuditSnapshot,
};

pub struct MyCamApp {
    pub config: MyCamAppConfig,
    pub cache_manager: AppCacheManager,
    pub scene_manager: SceneManager,
    pub video_canvas: VideoCanvas,
    pub icons: IconProvider,

    pub canvas_w: u32,
    pub canvas_h: u32,
    pub fps: u32,
    pub aspect_index: usize,
    pub res_index: usize,
    pub is_live: bool,
    pub is_output_frozen: bool,
    pub is_all_playing: bool,
    pub repeat_loop: bool,
    pub speed_index: usize,
    pub camera_identity: String,
    pub driver_health: DriverHealthReport,

    pub audio_devices: Vec<AudioDeviceInfo>,
    pub selected_audio_idx: usize,
    pub(crate) audio_rx: Option<mpsc::Receiver<Vec<AudioDeviceInfo>>>,
    pub(crate) hw_cam_rx: Option<mpsc::Receiver<Vec<String>>>,
    pub(crate) driver_health_rx: Option<mpsc::Receiver<DriverHealthReport>>,
    pub(crate) cached_hw_cams: Vec<String>,
    pub(crate) disabled_cams: Vec<String>,

    pub vcam_writer: Option<Arc<MyCamWriter>>,
    pub vcam_pump: VcamPump,
    pub(crate) vcam_revision: u64,
    pub media_dialog: MediaPropertiesDialog,
    pub browser_dialog: BrowserPropertiesDialog,
    pub cloak_dialog: CameraCloakDialogState,

    pub is_maximized_state: bool,
    pub(crate) main_hwnd_raw: Option<isize>,
    pub(crate) modal_owner_disabled: bool,
    pub(crate) last_frame_push: Instant,
    pub(crate) last_state_save: Instant,
    pub(crate) last_file_check: Instant,
    pub(crate) is_seeking_drag: bool,
    pub(crate) seek_drag_ms: i64,

    pub tf_x: f64,
    pub tf_y: f64,
    pub tf_w: f64,
    pub tf_h: f64,
    pub tf_rot: f64,

    pub audit: UiAuditSnapshot,
    pub(crate) audit_runner: audit::AuditRunnerState,
}

impl MyCamApp {
    pub fn new(ctx: &egui::Context, config: MyCamAppConfig) -> Self {
        theme::apply_obsidian_theme(ctx);

        let cache_manager = AppCacheManager::new(config.config_dir.clone());
        let saved_state = if config.enable_persistence {
            cache_manager.load_state()
        } else {
            None
        };

        let mut aspect_index = 0usize;
        let mut res_index = 1usize;
        let mut canvas_w = 1280u32;
        let mut canvas_h = 720u32;
        let mut fps = 30u32;
        let mut repeat_loop = true;
        let mut is_all_playing = true;
        let mut saved_audio_desc: Option<String> = None;
        let mut camera_identity = if config.enable_registry_writes {
            CameraCloak::get_current_name()
        } else {
            "OBS Virtual Camera".to_string()
        };

        let mut scene_manager = SceneManager::new();

        if let Some(ref st) = saved_state {
            repeat_loop = st.settings.repeat_loop;
            is_all_playing = st.settings.is_all_playing;
            saved_audio_desc = st.settings.audio_device_desc.clone();

            if config.enable_registry_writes
                && let Some(restored) =
                    AppCacheManager::restore_camera_identity(st.settings.camera_identity.as_deref())
            {
                camera_identity = restored;
            } else if let Some(ref id) = st.settings.camera_identity {
                camera_identity = id.clone();
            }

            if let Some(ref ak) = st.settings.aspect_ratio
                && let Some(idx) = ASPECT_PRESETS.iter().position(|a| a.key == ak)
            {
                aspect_index = idx;
            }
            if let Some(ref res_str) = st.settings.resolution {
                let clean_res = res_str.split('(').next().unwrap_or(res_str).replace(' ', "");
                let parts: Vec<&str> = clean_res.split('x').collect();
                if parts.len() == 2
                    && let (Ok(w), Ok(h)) = (
                        parts[0].trim().parse::<u32>(),
                        parts[1].trim().parse::<u32>(),
                    )
                {
                    if let Some(ridx) = ASPECT_PRESETS[aspect_index]
                        .resolutions
                        .iter()
                        .position(|&(rw, rh)| rw == w && rh == h)
                    {
                        res_index = ridx;
                    }
                    canvas_w = w;
                    canvas_h = h;
                }
            } else {
                let (rw, rh) = ASPECT_PRESETS[aspect_index].resolutions[res_index];
                canvas_w = rw;
                canvas_h = rh;
            }

            if let Some(ref fps_str) = st.settings.fps
                && let Ok(parsed) = fps_str.trim_end_matches("FPS").trim().parse::<u32>()
                && FPS_OPTIONS.contains(&parsed)
            {
                fps = parsed;
            }

            AppCacheManager::restore_scenes_into(
                &st.scene_collection,
                &mut scene_manager,
                canvas_w,
                canvas_h,
                is_all_playing,
            );
        } else {
            let (rw, rh) = ASPECT_PRESETS[aspect_index].resolutions[res_index];
            canvas_w = rw;
            canvas_h = rh;
            scene_manager.create_scene(Some("Scene 1"), true);
        }

        let mut video_canvas = VideoCanvas::new();
        if let Some(sc) = scene_manager.active_scene_mut() {
            sc.ensure_loaded();
            if let Some(top_item) = sc.items.last() {
                video_canvas.selected_item_id = Some(top_item.id);
            }
        }

        let vcam_writer = if config.enable_vcam_ipc {
            let w = Arc::new(MyCamWriter::new(canvas_w, canvas_h, fps));
            if w.start() {
                w.write_standby_frame();
            }
            Some(w)
        } else {
            None
        };
        let vcam_pump = VcamPump::start(
            vcam_writer.clone(),
            VcamSceneSnapshot {
                canvas_w,
                canvas_h,
                fps,
                is_live: false,
                is_frozen: false,
                revision: 1,
                layers: Vec::new(),
            },
        );

        let (audio_tx, audio_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = audio_tx.send(MediaSource::get_audio_devices());
        });

        let (hw_tx, hw_rx) = mpsc::channel();
        let (health_tx, health_rx) = mpsc::channel();
        let do_reg = config.enable_registry_writes;
        std::thread::spawn(move || {
            if do_reg {
                CameraCloak::ensure_stealth_applied();
                CameraCloak::sanitize_placeholder_image();
            }
            let _ = health_tx.send(CameraCloak::check_driver_health());
            let _ = hw_tx.send(CameraCloak::detect_hardware_cameras(false));
        });

        let mut placeholder_devs = Vec::new();
        if let Some(ref desc) = saved_audio_desc {
            placeholder_devs.push(AudioDeviceInfo::from_name(
                desc.clone(),
                desc.clone(),
                false,
            ));
        } else {
            placeholder_devs.push(AudioDeviceInfo::from_name(
                "default".to_string(),
                "Default Output Device".to_string(),
                true,
            ));
        }

        let mut app = Self {
            config,
            cache_manager,
            scene_manager,
            video_canvas,
            icons: IconProvider::new(),
            canvas_w,
            canvas_h,
            fps,
            aspect_index,
            res_index,
            is_live: false,
            is_output_frozen: false,
            is_all_playing,
            repeat_loop,
            speed_index: 3,
            camera_identity,
            driver_health: DriverHealthReport::default(),
            audio_devices: placeholder_devs,
            selected_audio_idx: 0,
            audio_rx: Some(audio_rx),
            hw_cam_rx: Some(hw_rx),
            driver_health_rx: Some(health_rx),
            cached_hw_cams: Vec::new(),
            disabled_cams: Vec::new(),
            vcam_writer,
            vcam_pump,
            vcam_revision: 1,
            media_dialog: MediaPropertiesDialog::default(),
            browser_dialog: BrowserPropertiesDialog::default(),
            cloak_dialog: CameraCloakDialogState::default(),
            is_maximized_state: false,
            main_hwnd_raw: None,
            modal_owner_disabled: false,
            last_frame_push: Instant::now(),
            last_state_save: Instant::now(),
            last_file_check: Instant::now(),
            is_seeking_drag: false,
            seek_drag_ms: 0,
            tf_x: 0.0,
            tf_y: 0.0,
            tf_w: 0.0,
            tf_h: 0.0,
            tf_rot: 0.0,
            audit: UiAuditSnapshot::default(),
            audit_runner: audit::AuditRunnerState::default(),
        };
        let seed_paths = app.config.seed_media.clone();
        for p in seed_paths {
            app.add_media_file_path(&p);
        }
        app.sync_transform_from_selection();
        app.push_pump_snapshot(true);
        app
    }

    pub fn selected_item(&self) -> Option<&MediaItem> {
        let sel_id = self.video_canvas.selected_item_id?;
        self.scene_manager.active_scene()?.find_item(sel_id)
    }

    pub fn selected_item_mut(&mut self) -> Option<&mut MediaItem> {
        let sel_id = self.video_canvas.selected_item_id?;
        self.scene_manager.active_scene_mut()?.find_item_mut(sel_id)
    }

    pub fn target_transform_item_mut(&mut self) -> Option<&mut MediaItem> {
        if self.video_canvas.selected_item_id.is_none()
            && let Some(top_id) = self
                .scene_manager
                .active_scene()
                .and_then(|s| s.items.last().map(|i| i.id))
        {
            self.video_canvas.selected_item_id = Some(top_id);
        }
        self.selected_item_mut()
    }

    pub fn active_or_selected_video(&self) -> Option<&MediaItem> {
        let sc = self.scene_manager.active_scene()?;
        if let Some(sel) = self.selected_item()
            && sel.item_type == ItemType::Video
        {
            return Some(sel);
        }
        sc.items
            .iter()
            .rev()
            .find(|i| i.item_type == ItemType::Video)
    }

    pub fn selected_or_active_missing_item(&self) -> Option<(u64, String)> {
        let sc = self.scene_manager.active_scene()?;
        if let Some(sel) = self.selected_item()
            && sel.is_missing
        {
            return Some((sel.id, sel.file_path.clone()));
        }
        sc.items
            .iter()
            .rev()
            .find(|item| item.is_missing)
            .map(|item| (item.id, item.file_path.clone()))
    }

    pub fn sync_transform_from_selection(&mut self) {
        let info = self.selected_item().map(|item| {
            (
                item.pos_x,
                item.pos_y,
                item.width,
                item.height,
                item.rotation,
                item.item_type == ItemType::Video,
                item.playback_speed,
            )
        });
        if let Some((px, py, w, h, rot, is_vid, speed)) = info {
            self.tf_x = px;
            self.tf_y = py;
            self.tf_w = w;
            self.tf_h = h;
            self.tf_rot = rot;
            if is_vid
                && let Some(idx) = SPEED_PRESETS
                    .iter()
                    .position(|&s| (s - speed).abs() < 0.01)
            {
                self.speed_index = idx;
            }
        } else {
            self.tf_x = 0.0;
            self.tf_y = 0.0;
            self.tf_w = 0.0;
            self.tf_h = 0.0;
            self.tf_rot = 0.0;
        }
    }

    pub fn render_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.main_hwnd_raw.is_none() {
            self.main_hwnd_raw = titlebar::find_main_window_hwnd();
        }
        let any_interact_open = self.scene_manager.scenes.values().any(|s| {
            s.items.iter().any(|i| {
                i.item_type == ItemType::Browser
                    && i.browser_dialog.as_ref().is_some_and(|d| d.is_interact_open())
            })
        });
        if any_interact_open && !self.modal_owner_disabled {
            if let Some(hwnd) = self.main_hwnd_raw {
                titlebar::set_window_modal_disabled(hwnd, true);
                self.modal_owner_disabled = true;
            }
        } else if !any_interact_open && self.modal_owner_disabled {
            if let Some(hwnd) = self.main_hwnd_raw {
                titlebar::set_window_modal_disabled(hwnd, false);
            }
            self.modal_owner_disabled = false;
        }

        self.poll_background_results();
        self.step_media_and_vcam();
        self.handle_shortcuts(&ctx);

        self.audit.window_title = "myCam - Virtual Camera Studio".to_string();
        let content_rect = ui.max_rect();
        self.audit.window_width = content_rect.width();
        self.audit.window_height = content_rect.height();

        if let Some(mx) = ctx.input(|i| i.viewport().maximized) {
            self.is_maximized_state = mx;
        }
        if !self.is_maximized_state {
            self.handle_window_resize_edges(&ctx, content_rect);
        }

        let outer_frame = Frame::new().fill(Palette::WINDOW_BG).inner_margin(Margin::ZERO);
        egui::CentralPanel::default()
            .frame(outer_frame)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                self.show_titlebar(ui);

                Frame::new()
                    .fill(Palette::WINDOW_BG)
                    .inner_margin(Margin {
                        left: 14,
                        right: 14,
                        top: 10,
                        bottom: 12,
                    })
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);

                        let rem_h = ui.available_height();
                        let usable = (rem_h - 60.0).max(180.0);
                        let dock_h = (usable * 0.405).clamp(150.0, 278.0);
                        let upper_h = (usable - dock_h).max(160.0);

                        let dt_secs = ctx.input(|i| i.stable_dt.clamp(0.001, 0.1));
                        let mut scene_items_meta: HashMap<u64, (ItemType, bool, bool, bool)> =
                            HashMap::new();
                        if let Some(sc) = self.scene_manager.active_scene_mut() {
                            for item in &mut sc.items {
                                if matches!(item.item_type, ItemType::Video | ItemType::Browser) {
                                    item.update_audio_meter(dt_secs);
                                }
                                scene_items_meta.insert(
                                    item.id,
                                    (item.item_type, item.is_missing, item.is_muted, item.locked),
                                );
                            }
                        }

                        let mut canvas_action: Option<(String, Option<u64>)> = None;
                        ui.allocate_ui_with_layout(
                            vec2(ui.available_width(), upper_h),
                            Layout::left_to_right(Align::TOP),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                let total_row_w = ui.available_width();
                                let right_w = (total_row_w * 0.28).clamp(250.0, 340.0);
                                let canvas_w = (total_row_w - right_w - 10.0).max(160.0);
                                ui.allocate_ui_with_layout(
                                    vec2(canvas_w, upper_h),
                                    Layout::top_down(Align::LEFT),
                                    |ui| {
                                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                                        let canvas_area = egui::Rect::from_min_size(
                                            ui.cursor().min,
                                            vec2(canvas_w, upper_h),
                                        );
                                        let active_scene = self.scene_manager.active_scene_mut();
                                        let cout = self.video_canvas.show(
                                            ui,
                                            active_scene,
                                            self.canvas_w,
                                            self.canvas_h,
                                            |ui, target_id| {
                                                Self::populate_canvas_context_menu(
                                                    ui,
                                                    &ctx,
                                                    &mut self.icons,
                                                    target_id,
                                                    &scene_items_meta,
                                                    &mut canvas_action,
                                                );
                                            },
                                        );
                                        let show_badge =
                                            crate::ui::video_canvas::geometry::badge_fits_without_shrinking(
                                                canvas_area,
                                                self.canvas_w as f32,
                                                self.canvas_h as f32,
                                            );
                                        if show_badge {
                                            let badge_rect = egui::Rect::from_min_size(
                                                canvas_area.min,
                                                vec2(82.0, 28.0),
                                            );
                                            ui.scope_builder(
                                                egui::UiBuilder::new().max_rect(badge_rect),
                                                |ui| {
                                                    self.show_header_row(ui);
                                                },
                                            );
                                        } else {
                                            self.audit.widgets.remove("status_badge");
                                        }
                                        if cout.selection_changed || cout.scene_modified {
                                            self.sync_transform_from_selection();
                                        }
                                        if cout.scene_modified {
                                            self.push_pump_snapshot(true);
                                        }
                                        if let Some(relink_id) = cout.relink_requested {
                                            canvas_action =
                                                Some(("relink".into(), Some(relink_id)));
                                        }
                                    },
                                );
                                ui.allocate_ui_with_layout(
                                    vec2(right_w, upper_h),
                                    Layout::top_down(Align::LEFT),
                                    |ui| {
                                        if upper_h < 360.0 {
                                            ScrollArea::vertical()
                                                .id_salt("right_column_scroll")
                                                .max_height(upper_h)
                                                .max_width(right_w)
                                                .auto_shrink([false, false])
                                                .show(ui, |ui| {
                                                    let cw = ui.available_width().max(180.0);
                                                    ui.spacing_mut().item_spacing.y = 10.0;
                                                    self.show_controls_panel(ui, &ctx, cw);
                                                    let mixer_h = ui.available_height().max(170.0);
                                                    self.show_audio_mixer_panel(ui, &ctx, cw, mixer_h);
                                                });
                                        } else {
                                            ui.spacing_mut().item_spacing.y = 10.0;
                                            self.show_controls_panel(ui, &ctx, right_w);
                                            let mixer_h = ui.available_height().max(80.0);
                                            self.show_audio_mixer_panel(ui, &ctx, right_w, mixer_h);
                                        }
                                    },
                                );
                            },
                        );

                        if let Some((act, tid)) = canvas_action {
                            self.dispatch_canvas_action(&act, tid);
                        }

                        self.show_media_bar(ui, &ctx);
                        self.show_dock_panels(ui, &ctx, dock_h);
                    });
            });

        self.process_dialogs(&ctx);
        self.step_audit_and_screenshots(&ctx);

        let interact_open_offline = !self.is_live
            && self
                .scene_manager
                .active_scene()
                .map(|s| {
                    s.items.iter().any(|i| {
                        i.item_type == ItemType::Browser
                            && i.browser_dialog.as_ref().is_some_and(|d| d.is_open)
                    })
                })
                .unwrap_or(false);

        if interact_open_offline {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64(1.0 / (self.fps.max(15) as f64)));
        }
    }

    fn handle_window_resize_edges(&self, ctx: &egui::Context, win_rect: Rect) {
        let edge = 5.0f32;
        let corner = 12.0f32;
        let (hover_pos, pressed) =
            ctx.input(|i| (i.pointer.hover_pos(), i.pointer.primary_pressed()));
        let Some(p) = hover_pos else {
            return;
        };

        // Never hijack cursor or resize clicks away from top-right Minimize / Maximize / Close buttons.
        if p.x >= win_rect.max.x - titlebar::CAPTION_BUTTONS_WIDTH
            && p.y <= win_rect.min.y + titlebar::TITLEBAR_HEIGHT
        {
            return;
        }

        let detect = |pt: Pos2| -> Option<(ResizeDirection, CursorIcon)> {
            let near_left = pt.x <= win_rect.min.x + edge;
            let near_right = pt.x >= win_rect.max.x - edge;
            let near_top = pt.y <= win_rect.min.y + edge;
            let near_bottom = pt.y >= win_rect.max.y - edge;
            let in_left_c = pt.x <= win_rect.min.x + corner;
            let in_right_c = pt.x >= win_rect.max.x - corner;
            let in_top_c = pt.y <= win_rect.min.y + corner;
            let in_bottom_c = pt.y >= win_rect.max.y - corner;

            if (near_top && in_left_c) || (near_left && in_top_c) {
                Some((ResizeDirection::NorthWest, CursorIcon::ResizeNwSe))
            } else if (near_top && in_right_c) || (near_right && in_top_c) {
                Some((ResizeDirection::NorthEast, CursorIcon::ResizeNeSw))
            } else if (near_bottom && in_left_c) || (near_left && in_bottom_c) {
                Some((ResizeDirection::SouthWest, CursorIcon::ResizeNeSw))
            } else if (near_bottom && in_right_c) || (near_right && in_bottom_c) {
                Some((ResizeDirection::SouthEast, CursorIcon::ResizeNwSe))
            } else if near_top {
                Some((ResizeDirection::North, CursorIcon::ResizeNorth))
            } else if near_bottom {
                Some((ResizeDirection::South, CursorIcon::ResizeSouth))
            } else if near_left {
                Some((ResizeDirection::West, CursorIcon::ResizeWest))
            } else if near_right {
                Some((ResizeDirection::East, CursorIcon::ResizeEast))
            } else {
                None
            }
        };

        if let Some((dir, icon)) = detect(p) {
            ctx.set_cursor_icon(icon);
            if pressed {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
        }
    }

    fn populate_canvas_context_menu(
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        icons: &mut crate::ui::icon_provider::IconProvider,
        target_id: Option<u64>,
        meta: &HashMap<u64, (ItemType, bool, bool, bool)>,
        canvas_action: &mut Option<(String, Option<u64>)>,
    ) {
        theme::configure_context_menu(ui);

        if let Some(tid) = target_id
            && let Some(&(itype, is_miss, is_muted, is_locked)) = meta.get(&tid)
        {
            if itype == ItemType::Browser {
                if theme::context_menu_item(ui, icons.sized(ctx, "interact", 14), "Interact", None).clicked() {
                    *canvas_action = Some(("interact".into(), Some(tid)));
                    ui.close();
                }
            } else {
                let lbl = if is_miss {
                    "Update File Path..."
                } else {
                    "Replace File..."
                };
                let relink_icon = if is_miss {
                    "alert"
                } else if itype == ItemType::Photo {
                    "image"
                } else {
                    "film"
                };
                if theme::context_menu_item(ui, icons.sized(ctx, relink_icon, 14), lbl, None).clicked() {
                    *canvas_action = Some(("relink".into(), Some(tid)));
                    ui.close();
                }
            }
            if theme::context_menu_item(ui, icons.sized(ctx, "sliders", 14), "Properties...", None).clicked() {
                *canvas_action = Some(("props".into(), Some(tid)));
                ui.close();
            }
            if matches!(itype, ItemType::Video | ItemType::Browser) {
                let mute_lbl = if is_muted { "Unmute" } else { "Mute" };
                let mute_ico = if is_muted { "volume-2" } else { "volume-x" };
                if theme::context_menu_item(ui, icons.sized(ctx, mute_ico, 14), mute_lbl, None).clicked() {
                    *canvas_action = Some(("mute".into(), Some(tid)));
                    ui.close();
                }
            }
            let lock_lbl = if is_locked { "Unlock Layer" } else { "Lock Layer" };
            let lock_ico = if is_locked { "unlock" } else { "lock" };
            if theme::context_menu_item(ui, icons.sized(ctx, lock_ico, 14), lock_lbl, None)
                .clicked()
            {
                *canvas_action = Some(("lock".into(), Some(tid)));
                ui.close();
            }
            theme::context_menu_separator(ui);
        }
        for (icon_name, lbl, cmd) in [
            ("flip-h", "Flip Horizontal", "flip_h"),
            ("flip-v", "Flip Vertical", "flip_v"),
        ] {
            if theme::context_menu_item(ui, icons.sized(ctx, icon_name, 14), lbl, None).clicked() {
                *canvas_action = Some((cmd.into(), target_id));
                ui.close();
            }
        }
        theme::context_menu_separator(ui);
        for (icon_name, lbl, sc, cmd) in [
            ("fit", "Fit to screen", Some("Ctrl+F"), "fit"),
            ("stretch", "Stretch to screen", Some("Ctrl+S"), "stretch"),
            ("center", "Center to screen", Some("Ctrl+D"), "center"),
            ("center-v", "Center Vertically", None, "center_v"),
            ("center-h", "Center Horizontally", None, "center_h"),
        ] {
            if theme::context_menu_item(ui, icons.sized(ctx, icon_name, 14), lbl, sc).clicked() {
                *canvas_action = Some((cmd.into(), target_id));
                ui.close();
            }
        }
    }

    fn dispatch_canvas_action(&mut self, act: &str, tid: Option<u64>) {
        match (act, tid) {
            ("interact", Some(id)) => self.open_interact_for_item(id),
            ("props", Some(id)) => self.open_properties_for_item(id),
            ("mute", Some(id)) => {
                if let Some(sc) = self.scene_manager.active_scene_mut()
                    && let Some(item) = sc.find_item_mut(id)
                {
                    let next = !item.is_muted;
                    item.set_muted(next);
                    sc.dirty = true;
                }
            }
            ("lock", Some(id)) => self.toggle_item_lock(id),
            ("relink", Some(id)) => self.relink_item_via_picker(id),
            ("flip_h", _) => self.flip_h_selected(),
            ("flip_v", _) => self.flip_v_selected(),
            ("fit", _) => self.fit_selected(),
            ("stretch", _) => self.stretch_selected(),
            ("center", _) => self.center_selected(),
            ("center_v", _) => self.center_v_selected(),
            ("center_h", _) => self.center_h_selected(),
            _ => {}
        }
    }

    fn process_dialogs(&mut self, ctx: &egui::Context) {
        if let MediaPropertiesAction::Apply {
            item_id,
            new_path,
            is_loop,
        } = self.media_dialog.show(ctx, &mut self.icons)
        {
            if let Some(sc) = self.scene_manager.active_scene_mut()
                && let Some(item) = sc.find_item_mut(item_id)
            {
                item.set_loop(is_loop);
                if !new_path.is_empty() && new_path != item.file_path {
                    item.relink_file(&new_path, true);
                }
                sc.dirty = true;
            }
            self.sync_transform_from_selection();
        }

        if let BrowserPropertiesAction::Apply {
            edit_item_id,
            url,
            width,
            height,
            custom_css,
        } = self.browser_dialog.show(ctx, &mut self.icons)
        {
            self.add_or_update_browser_source(edit_item_id, url, width, height, custom_css);
        }

        match self.show_cloak_dialog(ctx) {
            CloakAction::Apply(name) => {
                if !name.is_empty() {
                    if self.config.enable_registry_writes {
                        let _ = CameraCloak::set_name(&name, true);
                        self.camera_identity = CameraCloak::get_current_name();
                        self.driver_health = CameraCloak::check_driver_health();
                    } else {
                        self.camera_identity = name;
                    }
                }
            }
            CloakAction::RestoreDefault => {
                if self.config.enable_registry_writes {
                    let _ = CameraCloak::restore_default();
                    self.camera_identity = CameraCloak::get_current_name();
                    self.driver_health = CameraCloak::check_driver_health();
                } else {
                    self.camera_identity = "OBS Virtual Camera".to_string();
                }
            }
            CloakAction::RepairDriver => {
                if self.config.enable_registry_writes {
                    let cur = self.camera_identity.clone();
                    self.driver_health = CameraCloak::repair_driver(&cur);
                    self.camera_identity = self.driver_health.active_name.clone();
                } else {
                    self.driver_health = CameraCloak::check_driver_health();
                }
            }
            CloakAction::Cancel | CloakAction::None => {}
        }
    }
}

impl eframe::App for MyCamApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render_ui(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.modal_owner_disabled
            && let Some(hwnd) = self.main_hwnd_raw
        {
            titlebar::set_window_modal_disabled(hwnd, false);
            self.modal_owner_disabled = false;
        }
        self.save_app_state(None);
        self.vcam_pump.shutdown();
        self.scene_manager.clear();
        if let Some(ref writer) = self.vcam_writer {
            writer.stop();
        }
    }
}
