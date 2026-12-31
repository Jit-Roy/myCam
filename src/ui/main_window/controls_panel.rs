use eframe::egui::{self, Align, Layout, Margin, RichText, vec2};

use crate::core::camera_cloak::CameraCloak;
use crate::ui::theme::{self, ButtonStyle, Palette};

use super::MyCamApp;
use super::types::{ASPECT_PRESETS, FPS_OPTIONS, WidgetAuditRect};

impl MyCamApp {
    pub fn show_controls_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, height: f32) {
        let panel_w = 340.0f32;
        ui.allocate_ui_with_layout(
            vec2(panel_w, height),
            Layout::top_down(Align::LEFT),
            |ui| {
                let card_resp = theme::panel_card_frame(Margin::symmetric(16, 14)).show(ui, |ui| {
                    ui.set_width(panel_w - 32.0);
                    ui.set_min_height((height - 28.0).max(250.0));
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);

                    let sliders_icon = self.icons.sized(ctx, "sliders", 14);
                    theme::section_header_row(ui, sliders_icon, "CONTROLS & OUTPUT");

                    let (vcam_text, vcam_icon_name) = if self.is_live {
                        ("Stop Virtual Camera", "camera-dark")
                    } else {
                        ("Start Virtual Camera", "camera")
                    };
                    let vcam_icon = self.icons.sized(ctx, vcam_icon_name, 16);
                    let vcam_resp = theme::styled_icon_text_button(
                        ui,
                        vec2(ui.available_width(), theme::CONTROL_HEIGHT),
                        vcam_icon,
                        vcam_text,
                        ButtonStyle::Primary,
                        self.is_live,
                        true,
                        false,
                    );
                    self.audit.widgets.insert(
                        "vcam_toggle_btn".into(),
                        WidgetAuditRect::capture(vcam_resp.rect, true, vcam_text),
                    );
                    if vcam_resp.clicked() {
                        self.toggle_virtual_camera();
                    }

                    let cloak_label =
                        format!("Identity: {}", theme::elide_right(&self.camera_identity, 26));
                    let shield_icon = self.icons.sized(ctx, "shield", 14);
                    let cloak_resp = theme::styled_icon_text_button(
                        ui,
                        vec2(ui.available_width(), theme::CONTROL_HEIGHT),
                        shield_icon,
                        &cloak_label,
                        ButtonStyle::Identity,
                        false,
                        true,
                        false,
                    );
                    self.audit.camera_identity = self.camera_identity.clone();
                    self.audit.widgets.insert(
                        "cloak_btn".into(),
                        WidgetAuditRect::capture(cloak_resp.rect, true, &cloak_label),
                    );
                    if cloak_resp.clicked() {
                        if self.cached_hw_cams.is_empty() && self.config.enable_registry_writes {
                            self.cached_hw_cams = CameraCloak::detect_hardware_cameras(false);
                        }
                        self.disabled_cams = if self.config.enable_registry_writes {
                            CameraCloak::detect_disabled_cameras()
                        } else {
                            Vec::new()
                        };
                        let cur_id = self.camera_identity.clone();
                        self.cloak_dialog
                            .open(&cur_id, self.disabled_cams.clone());
                    }

                    ui.label(
                        RichText::new("Audio Output Device:")
                            .size(11.5)
                            .strong()
                            .color(Palette::TEXT_MUTED),
                    );
                    let cur_audio_label = self
                        .audio_devices
                        .get(self.selected_audio_idx)
                        .map(|d| theme::elide_right(&d.display_label, 38))
                        .unwrap_or_else(|| "Default Output Device".to_string());
                    let audio_w = ui.available_width();
                    let chevron = self.icons.sized(ctx, "chevron-dropdown", 10);
                    let audio_resp = theme::styled_combo(
                        ui,
                        "audio_device_combo",
                        vec2(audio_w, 30.0),
                        &cur_audio_label,
                        chevron,
                        |ui| {
                            let mut changed_idx = None;
                            for (i, dev) in self.audio_devices.iter().enumerate() {
                                if ui
                                    .selectable_label(
                                        i == self.selected_audio_idx,
                                        &dev.display_label,
                                    )
                                    .clicked()
                                {
                                    changed_idx = Some(i);
                                }
                            }
                            if let Some(i) = changed_idx {
                                self.selected_audio_idx = i;
                                let chosen = self.audio_devices[i].clone();
                                for sc in self.scene_manager.scenes.values_mut() {
                                    for item in &mut sc.items {
                                        item.set_audio_device(chosen.clone());
                                    }
                                }
                            }
                        },
                    );
                    self.audit.widgets.insert(
                        "audio_device_combo".into(),
                        WidgetAuditRect::capture(audio_resp.rect, true, cur_audio_label),
                    );

                    ui.label(
                        RichText::new("Aspect Ratio:")
                            .size(11.5)
                            .strong()
                            .color(Palette::TEXT_MUTED),
                    );
                    let cur_aspect_label = ASPECT_PRESETS[self.aspect_index].label;
                    let aspect_w = ui.available_width();
                    let mut new_aspect_idx = None;
                    let chevron = self.icons.sized(ctx, "chevron-dropdown", 10);
                    let aspect_resp = theme::styled_combo(
                        ui,
                        "aspect_combo",
                        vec2(aspect_w, 30.0),
                        cur_aspect_label,
                        chevron,
                        |ui| {
                            for (i, preset) in ASPECT_PRESETS.iter().enumerate() {
                                if ui
                                    .selectable_label(i == self.aspect_index, preset.label)
                                    .clicked()
                                {
                                    new_aspect_idx = Some(i);
                                }
                            }
                        },
                    );
                    if let Some(i) = new_aspect_idx {
                        self.aspect_index = i;
                        let count = ASPECT_PRESETS[i].resolutions.len();
                        if self.res_index >= count {
                            self.res_index = 0;
                        }
                        self.apply_output_resolution();
                    }
                    self.audit.aspect_key = ASPECT_PRESETS[self.aspect_index].key.to_string();
                    self.audit.widgets.insert(
                        "aspect_combo".into(),
                        WidgetAuditRect::capture(aspect_resp.rect, true, cur_aspect_label),
                    );

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let row_w = ui.available_width();
                        let res_w = ((row_w - 10.0) * 0.60).floor();
                        let fps_w = (row_w - 10.0 - res_w).max(80.0);

                        let res_list = ASPECT_PRESETS[self.aspect_index].resolutions;
                        if self.res_index >= res_list.len() {
                            self.res_index = 0;
                        }
                        let aspect_key = ASPECT_PRESETS[self.aspect_index].key;
                        let (cw, ch) = res_list[self.res_index];
                        let res_label = format!("{cw} x {ch} ({aspect_key})");
                        let mut new_res = None;
                        let chevron = self.icons.sized(ctx, "chevron-dropdown", 10);
                        let res_resp = theme::styled_combo(
                            ui,
                            "res_combo",
                            vec2(res_w, 30.0),
                            &res_label,
                            chevron,
                            |ui| {
                                for (i, &(w, h)) in res_list.iter().enumerate() {
                                    let lbl = format!("{w} x {h} ({aspect_key})");
                                    if ui.selectable_label(i == self.res_index, lbl).clicked() {
                                        new_res = Some(i);
                                    }
                                }
                            },
                        );
                        if let Some(i) = new_res {
                            self.res_index = i;
                            self.apply_output_resolution();
                        }

                        let fps_label = format!("{} FPS", self.fps);
                        let mut new_fps = None;
                        let chevron = self.icons.sized(ctx, "chevron-dropdown", 10);
                        let fps_resp = theme::styled_combo(
                            ui,
                            "fps_combo",
                            vec2(fps_w, 30.0),
                            &fps_label,
                            chevron,
                            |ui| {
                                for &f in FPS_OPTIONS {
                                    if ui
                                        .selectable_label(f == self.fps, format!("{f} FPS"))
                                        .clicked()
                                    {
                                        new_fps = Some(f);
                                    }
                                }
                            },
                        );
                        if let Some(f) = new_fps {
                            self.fps = f;
                            self.apply_output_resolution();
                        }

                        self.audit.canvas_w = self.canvas_w;
                        self.audit.canvas_h = self.canvas_h;
                        self.audit.fps = self.fps;
                        self.audit.widgets.insert(
                            "res_combo".into(),
                            WidgetAuditRect::capture(res_resp.rect, true, res_label),
                        );
                        self.audit.widgets.insert(
                            "fps_combo".into(),
                            WidgetAuditRect::capture(fps_resp.rect, true, fps_label),
                        );
                    });
                });
                self.audit.widgets.insert(
                    "controls_panel".into(),
                    WidgetAuditRect::capture(card_resp.response.rect, true, "CONTROLS & OUTPUT"),
                );
            },
        );
    }
}
