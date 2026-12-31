use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Id, Key, Layout, Margin, RichText, Stroke, Vec2,
    vec2,
};

use crate::core::camera_cloak::POPULAR_PRESETS;
use crate::ui::theme::{self, Palette};

use super::MyCamApp;
use super::types::CloakAction;

impl MyCamApp {
    pub fn show_cloak_dialog(&mut self, ctx: &egui::Context) -> CloakAction {
        if !self.cloak_dialog.is_open {
            return CloakAction::None;
        }
        let mut action = CloakAction::None;
        let mut still_open = self.cloak_dialog.is_open;
        let modal_frame = Frame::new()
            .fill(Palette::CARD_BG)
            .stroke(Stroke::new(1.0, Palette::WIDGET_BORDER))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::ZERO);

        egui::Modal::new(Id::unique("camera_cloak_dialog"))
            .backdrop_color(Color32::from_rgba_unmultiplied(0, 0, 0, 150))
            .frame(modal_frame)
            .show(ctx, |ui| {
                ui.set_width(500.0);
                ui.set_max_width(500.0);
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                if theme::dialog_titlebar(ui, "Virtual Camera Identity", 500.0).clicked() {
                    still_open = false;
                    action = CloakAction::Cancel;
                }

                Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin::symmetric(18, 14))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(8.0, 10.0);

                        if !self.cloak_dialog.disabled_warning_cams.is_empty() {
                            Frame::new()
                                .fill(Palette::SURFACE_ALT_BG)
                                .stroke(Stroke::new(1.0, Palette::WIDGET_BORDER))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(Margin::same(8))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "Warning: Disabled camera detected: {}",
                                            self.cloak_dialog.disabled_warning_cams.join(", ")
                                        ))
                                        .size(11.5)
                                        .color(Palette::TEXT_SECONDARY),
                                    );
                                });
                        }

                        ui.label(
                            RichText::new("Websites and video platforms inspect the device label returned by WebRTC. Disguising your virtual camera as a standard physical webcam prevents websites and detection algorithms from flagging virtual studio software.")
                                .size(12.0)
                                .color(Palette::TEXT_MUTED),
                        );

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Currently Active Name:")
                                    .size(12.5)
                                    .color(Palette::TEXT_SECONDARY),
                            );
                            Frame::new()
                                .fill(Palette::STATUS_OK_BG)
                                .stroke(Stroke::new(1.0, Palette::STATUS_OK_BORDER))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(Margin::symmetric(8, 3))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(&self.cloak_dialog.current_name)
                                            .size(12.0)
                                            .strong()
                                            .color(Palette::TEXT_WHITE),
                                    );
                                });
                        });

                        ui.label(
                            RichText::new("Select a Realistic Preset:")
                                .size(12.5)
                                .color(Palette::TEXT_SECONDARY),
                        );
                        let preset_w = ui.available_width();
                        let cur_p = POPULAR_PRESETS
                            .get(self.cloak_dialog.preset_index)
                            .copied()
                            .unwrap_or("Custom Camera Name...");
                        let chevron = self.icons.sized(ctx, "chevron-dropdown", 10);
                        theme::styled_combo(
                            ui,
                            "cloak_preset_combo",
                            vec2(preset_w, theme::CONTROL_HEIGHT),
                            cur_p,
                            chevron,
                            |ui| {
                                for (i, &p) in POPULAR_PRESETS.iter().enumerate() {
                                    if ui
                                        .selectable_label(i == self.cloak_dialog.preset_index, p)
                                        .clicked()
                                    {
                                        self.cloak_dialog.preset_index = i;
                                        self.cloak_dialog.custom_edit = p.to_string();
                                    }
                                }
                                let custom_idx = POPULAR_PRESETS.len();
                                if ui
                                    .selectable_label(
                                        self.cloak_dialog.preset_index == custom_idx,
                                        "Custom Camera Name...",
                                    )
                                    .clicked()
                                {
                                    self.cloak_dialog.preset_index = custom_idx;
                                }
                            },
                        );

                        ui.label(
                            RichText::new("Camera Display Name (FriendlyName):")
                                .size(12.5)
                                .color(Palette::TEXT_SECONDARY),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.cloak_dialog.custom_edit)
                                .desired_width(preset_w)
                                .min_size(vec2(preset_w, theme::CONTROL_HEIGHT)),
                        );

                        Frame::new()
                            .fill(Palette::SURFACE_ALT_BG)
                            .stroke(Stroke::new(1.0, Palette::WIDGET_BORDER))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width((preset_w - 20.0).max(200.0));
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
                                    let (dot_rect, _) =
                                        ui.allocate_exact_size(vec2(10.0, 14.0), egui::Sense::hover());
                                    ui.painter()
                                        .circle_filled(dot_rect.center(), 4.0, dot_col);
                                    ui.label(
                                        RichText::new(format!(
                                            "Driver Health: {}",
                                            self.driver_health.summary_label()
                                        ))
                                        .size(12.0)
                                        .strong()
                                        .color(Palette::TEXT_PRIMARY),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui
                                            .add_sized(
                                                vec2(106.0, 24.0),
                                                theme::dark_button("Repair Driver"),
                                            )
                                            .clicked()
                                        {
                                            action = CloakAction::RepairDriver;
                                        }
                                    });
                                });
                                ui.label(
                                    RichText::new(&self.driver_health.detail)
                                        .size(11.0)
                                        .color(Palette::TEXT_MUTED),
                                );
                            });

                        Frame::new()
                            .fill(Palette::SURFACE_ALT_BG)
                            .stroke(Stroke::new(1.0, Palette::SUBTLE_BORDER))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width((preset_w - 20.0).max(200.0));
                                ui.label(
                                    RichText::new("Instant Live Update: 'Apply Name' registers the identity directly into Windows and immediately broadcasts system notifications (WM_DEVICECHANGE). Browsers (Chrome, Edge) update live.\n\nNote: myCam Studio does NOT need to be restarted. If your browser website was already open, simply refresh the webpage (F5) or re-select the camera in the website settings to bind to the new identity.")
                                        .size(11.5)
                                        .color(Palette::TEXT_MUTED),
                                );
                            });

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add_sized(vec2(128.0, 30.0), theme::dark_button("Restore myCam"))
                                .clicked()
                            {
                                still_open = false;
                                action = CloakAction::RestoreDefault;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add_sized(
                                        vec2(116.0, 30.0),
                                        theme::primary_white_button("Apply Name"),
                                    )
                                    .clicked()
                                {
                                    still_open = false;
                                    action = CloakAction::Apply(
                                        self.cloak_dialog.custom_edit.trim().to_string(),
                                    );
                                }
                            });
                        });
                    });
            });

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            still_open = false;
            action = CloakAction::Cancel;
        }
        self.cloak_dialog.is_open = still_open;
        action
    }
}
