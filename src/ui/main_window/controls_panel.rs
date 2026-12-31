use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, Sense, Stroke, vec2};

use crate::core::camera_cloak::CameraCloak;
use crate::ui::theme::{self, ButtonStyle, Palette};

use super::MyCamApp;
use super::types::{ASPECT_PRESETS, FPS_OPTIONS, WidgetAuditRect};

impl MyCamApp {
    pub fn show_controls_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, panel_w: f32) {
        let card_resp = theme::panel_card_frame(Margin::symmetric(14, 12)).show(ui, |ui| {
            ui.set_width((panel_w - 30.0).max(160.0));
            ui.spacing_mut().item_spacing = vec2(8.0, 7.0);

            let sliders_icon = self.icons.sized(ctx, "sliders", 14);
            let health_lbl = self.driver_health.summary_label();
            let healthy = self.driver_health.is_healthy();
            let dot_col = if !self.driver_health.checked {
                Palette::TEXT_MUTED
            } else if healthy {
                Color32::from_rgb(0x4a, 0xde, 0x80)
            } else if !self.driver_health.dll64_ok {
                Color32::from_rgb(0xef, 0x44, 0x44)
            } else {
                Color32::from_rgb(0xf5, 0x9e, 0x0b)
            };
            ui.horizontal(|ui| {
                theme::section_header_row(ui, sliders_icon, "VIRTUAL CAMERA & VIDEO");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let pill_font = egui::FontId::new(10.0, egui::FontFamily::Proportional);
                    let txt_w = ui
                        .painter()
                        .layout_no_wrap(health_lbl.to_string(), pill_font.clone(), Color32::WHITE)
                        .size()
                        .x;
                    let pill_w = (txt_w + 22.0).max(74.0);
                    let (pill_rect, pill_resp) =
                        ui.allocate_exact_size(vec2(pill_w, 18.0), Sense::hover());
                    ui.painter().rect(
                        pill_rect,
                        CornerRadius::same(9),
                        Palette::SURFACE_ALT_BG,
                        Stroke::new(1.0, Palette::WIDGET_BORDER),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().circle_filled(
                        egui::pos2(pill_rect.min.x + 8.0, pill_rect.center().y),
                        3.0,
                        dot_col,
                    );
                    ui.painter().text(
                        egui::pos2(pill_rect.min.x + 15.0, pill_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        health_lbl,
                        pill_font,
                        if healthy {
                            Palette::TEXT_SECONDARY
                        } else {
                            Palette::TEXT_WHITE
                        },
                    );
                    let detail_tip = self.driver_health.detail.clone();
                    let _ = pill_resp.on_hover_text(detail_tip);
                    self.audit.driver_health_label = health_lbl.to_string();
                    self.audit.widgets.insert(
                        "driver_health_pill".into(),
                        WidgetAuditRect::capture(pill_rect, true, health_lbl),
                    );
                });
            });

            let full_w = ui.available_width();
            let (vcam_text, vcam_icon_name) = if self.is_live {
                ("Stop Virtual Camera", "camera-dark")
            } else {
                ("Start Virtual Camera", "camera")
            };
            let vcam_icon = self.icons.sized(ctx, vcam_icon_name, 16);
            let vcam_resp = theme::styled_icon_text_button(
                ui,
                vec2(full_w, theme::CONTROL_HEIGHT),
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

            let freeze_text = if self.is_output_frozen {
                "Frozen"
            } else {
                "Freeze Output"
            };
            let pause_icon = self.icons.sized(ctx, "pause", 13);
            let freeze_resp = theme::styled_icon_text_button(
                ui,
                vec2(full_w, theme::CONTROL_HEIGHT),
                pause_icon,
                freeze_text,
                ButtonStyle::Primary,
                self.is_live && self.is_output_frozen,
                self.is_live,
                false,
            );
            let freeze_resp = if self.is_live {
                freeze_resp
                    .on_hover_text("Freeze Virtual Camera output while editing scenes or sources")
            } else {
                freeze_resp.on_hover_text("Start Virtual Camera first to freeze the live frame")
            };
            self.audit.is_output_frozen = self.is_output_frozen;
            self.audit.widgets.insert(
                "freeze_toggle_btn".into(),
                WidgetAuditRect::capture(freeze_resp.rect, self.is_live, freeze_text),
            );
            if freeze_resp.clicked() && self.is_live {
                self.toggle_output_freeze();
            }

            let cloak_label =
                format!("Identity: {}", theme::elide_right(&self.camera_identity, 26));
            let shield_icon = self.icons.sized(ctx, "shield", 14);
            let cloak_resp = theme::styled_icon_text_button(
                ui,
                vec2(full_w, theme::CONTROL_HEIGHT),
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
                if self.config.enable_registry_writes {
                    if self.cached_hw_cams.is_empty() {
                        self.cached_hw_cams = CameraCloak::detect_hardware_cameras(false);
                    }
                    self.driver_health = CameraCloak::check_driver_health();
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

            ui.horizontal(|ui| {
                let gap = 6.0f32;
                ui.spacing_mut().item_spacing.x = gap;
                let row_w = ui.available_width();
                let inner_avail = (row_w - gap * 2.0).max(160.0);
                let aspect_w = (inner_avail * 0.24).floor().clamp(56.0, 74.0);
                let fps_w = (inner_avail * 0.28).floor().clamp(68.0, 86.0);
                let res_w = (inner_avail - aspect_w - fps_w).max(76.0);

                let cur_aspect_key = ASPECT_PRESETS[self.aspect_index].key;
                let mut new_aspect_idx = None;
                let chevron = self.icons.sized(ctx, "chevron-dropdown", 10);
                let aspect_resp = theme::styled_combo_with_popup_width(
                    ui,
                    "aspect_combo",
                    vec2(aspect_w, theme::CONTROL_HEIGHT),
                    aspect_w.max(156.0),
                    cur_aspect_key,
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

                let res_list = ASPECT_PRESETS[self.aspect_index].resolutions;
                if self.res_index >= res_list.len() {
                    self.res_index = 0;
                }
                let aspect_key = ASPECT_PRESETS[self.aspect_index].key;
                let (cw, ch) = res_list[self.res_index];
                let res_label = format!("{cw} x {ch}");
                let mut new_res = None;
                let chevron = self.icons.sized(ctx, "chevron-dropdown", 10);
                let res_resp = theme::styled_combo_with_popup_width(
                    ui,
                    "res_combo",
                    vec2(res_w, theme::CONTROL_HEIGHT),
                    res_w.max(144.0),
                    &res_label,
                    chevron,
                    |ui| {
                        for (i, &(w, h)) in res_list.iter().enumerate() {
                            let lbl = format!("{w} x {h}");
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
                    vec2(fps_w, theme::CONTROL_HEIGHT),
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

                self.audit.aspect_key = aspect_key.to_string();
                self.audit.canvas_w = self.canvas_w;
                self.audit.canvas_h = self.canvas_h;
                self.audit.fps = self.fps;
                self.audit.widgets.insert(
                    "aspect_combo".into(),
                    WidgetAuditRect::capture(aspect_resp.rect, true, cur_aspect_key),
                );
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
            WidgetAuditRect::capture(card_resp.response.rect, true, "VIRTUAL CAMERA & VIDEO"),
        );
    }
}
