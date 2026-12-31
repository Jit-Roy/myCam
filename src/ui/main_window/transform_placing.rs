use eframe::egui::{self, Align, CornerRadius, FontFamily, FontId, Layout, Margin, RichText, ScrollArea, Stroke, vec2};

use crate::ui::theme::{self, Palette};

use super::MyCamApp;
use super::types::WidgetAuditRect;

impl MyCamApp {
    pub fn show_dock_panels(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, dock_h: f32) {
        let total_w = ui.available_width();
        let spacing = 8.0f32;
        let unit = ((total_w - spacing * 3.0) / 11.0).max(40.0);
        let w_scenes = unit * 2.0;
        let w_sources = unit * 3.0;
        let w_transform = unit * 3.0;
        let w_placing = (total_w - spacing * 3.0 - w_scenes - w_sources - w_transform).max(120.0);

        ui.allocate_ui_with_layout(
            vec2(total_w, dock_h),
            Layout::left_to_right(Align::TOP),
            |ui| {
                ui.spacing_mut().item_spacing.x = spacing;

                self.show_scenes_panel(ui, ctx, w_scenes, dock_h);
                self.show_sources_panel(ui, ctx, w_sources, dock_h);
                self.show_transform_panel(ui, ctx, w_transform, dock_h);
                self.show_placing_panel(ui, ctx, w_placing, dock_h);
            },
        );
    }

    pub fn show_transform_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, w: f32, h: f32) {
        let has_sel = self.selected_item().is_some();
        let sel_locked = self.selected_item().is_some_and(|i| i.locked);
        let editable = has_sel && !sel_locked;
        let resp = ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::LEFT), |ui| {
            theme::panel_card_frame(Margin::symmetric(10, 8)).show(ui, |ui| {
                ui.set_width((w - 22.0).max(120.0));
                ui.set_height((h - 18.0).max(80.0));
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);

                let icon = self.icons.sized(ctx, "maximize", 14);
                theme::section_header_row(ui, icon, "TRANSFORM");

                let list_h = ui.available_height().max(24.0);
                let inner_w = ui.available_width();
                let mut changed = false;

                ScrollArea::vertical()
                    .id_salt("transform_scroll")
                    .max_height(list_h)
                    .max_width(inner_w)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let lbl_w = 56.0f32;
                        let spin_w = (ui.available_width() - lbl_w - ui.spacing().item_spacing.x).max(60.0);

                        let mut row_spin = |key: &str,
                                            label: &str,
                                            val: &mut f64,
                                            range: std::ops::RangeInclusive<f64>,
                                            speed: f64,
                                            suffix: &str| {
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    vec2(lbl_w, theme::CONTROL_HEIGHT),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.set_min_size(vec2(lbl_w, theme::CONTROL_HEIGHT));
                                        ui.label(
                                            RichText::new(label)
                                                .size(12.5)
                                                .color(Palette::TEXT_PRIMARY),
                                        );
                                    },
                                );
                                let r = if editable {
                                    let mut dv = egui::DragValue::new(val)
                                        .range(range)
                                        .speed(speed)
                                        .min_decimals(2)
                                        .max_decimals(2)
                                        .min_size(vec2(spin_w, theme::CONTROL_HEIGHT));
                                    if !suffix.is_empty() {
                                        dv = dv.suffix(suffix);
                                    }
                                    let resp = ui.add_sized(vec2(spin_w, theme::CONTROL_HEIGHT), dv);
                                    if resp.changed() {
                                        changed = true;
                                    }
                                    resp
                                } else {
                                    let (box_rect, resp) = ui.allocate_exact_size(
                                        vec2(spin_w, theme::CONTROL_HEIGHT),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect(
                                        box_rect,
                                        CornerRadius::same(4),
                                        if sel_locked {
                                            Palette::SURFACE_DISABLED
                                        } else {
                                            Palette::SURFACE_BG
                                        },
                                        Stroke::new(1.0, Palette::INPUT_BORDER),
                                        egui::StrokeKind::Inside,
                                    );
                                    let txt = format!("{:.2}{suffix}", *val);
                                    ui.painter().text(
                                        box_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        txt,
                                        FontId::new(12.5, FontFamily::Proportional),
                                        if sel_locked {
                                            Palette::TEXT_MUTED
                                        } else {
                                            Palette::TEXT_WHITE
                                        },
                                    );
                                    resp
                                };
                                self.audit.widgets.insert(
                                    key.to_string(),
                                    WidgetAuditRect::capture(
                                        r.rect,
                                        editable,
                                        format!("{label} {:.2}{suffix}", *val),
                                    ),
                                );
                            });
                        };

                        row_spin("spin_x", "Pos X:", &mut self.tf_x, -4000.0..=4000.0, 10.0, "");
                        row_spin("spin_y", "Pos Y:", &mut self.tf_y, -4000.0..=4000.0, 10.0, "");
                        row_spin("spin_w", "Width:", &mut self.tf_w, 10.0..=7680.0, 20.0, "");
                        row_spin("spin_h", "Height:", &mut self.tf_h, 10.0..=4320.0, 20.0, "");
                        row_spin("spin_rot", "Rotation:", &mut self.tf_rot, 0.0..=360.0, 5.0, "°");
                    });

                if changed && !sel_locked {
                    let (x, y, ww, hh, rot) =
                        (self.tf_x, self.tf_y, self.tf_w, self.tf_h, self.tf_rot);
                    if let Some(item) = self.selected_item_mut() {
                        item.pos_x = x;
                        item.pos_y = y;
                        item.width = ww.max(10.0);
                        item.height = hh.max(10.0);
                        item.rotation = rot;
                    }
                    if let Some(sc) = self.scene_manager.active_scene_mut() {
                        sc.dirty = true;
                    }
                }
                self.audit.transform_values =
                    [self.tf_x, self.tf_y, self.tf_w, self.tf_h, self.tf_rot];
            });
        });
        self.audit.widgets.insert(
            "transform_panel".into(),
            WidgetAuditRect::capture(resp.response.rect, true, "TRANSFORM"),
        );
    }

    pub fn show_placing_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, w: f32, h: f32) {
        let mut clicked_action: Option<&'static str> = None;

        let resp = ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::LEFT), |ui| {
            theme::panel_card_frame(Margin::symmetric(10, 8)).show(ui, |ui| {
                ui.set_width((w - 22.0).max(120.0));
                ui.set_height((h - 18.0).max(80.0));
                ui.spacing_mut().item_spacing = vec2(4.0, 3.0);

                let icon = self.icons.sized(ctx, "stretch", 14);
                theme::section_header_row(ui, icon, "PLACING");

                let list_h = ui.available_height().max(24.0);
                let inner_w = ui.available_width();
                let buttons: [(&'static str, &'static str, &'static str); 7] = [
                    ("btn_fit", "fit", "Fit to screen"),
                    ("btn_stretch", "stretch", "Stretch to screen"),
                    ("btn_center", "center", "Center to screen"),
                    ("btn_center_h", "center-h", "Center Horizontally"),
                    ("btn_center_v", "center-v", "Center Vertically"),
                    ("btn_flip_h", "flip-h", "Flip Horizontal"),
                    ("btn_flip_v", "flip-v", "Flip Vertical"),
                ];

                ScrollArea::vertical()
                    .id_salt("placing_scroll")
                    .max_height(list_h)
                    .max_width(inner_w)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let bw = ui.available_width();
                        let btn_h = theme::CONTROL_HEIGHT;
                        let sel_locked = self.selected_item().is_some_and(|i| i.locked);
                        let placing_enabled = !sel_locked;
                        for (key, icon_name, label) in buttons {
                            let ico = self.icons.sized(ctx, icon_name, 13);
                            let r = theme::icon_text_button(
                                ui,
                                vec2(bw, btn_h),
                                ico,
                                label,
                                false,
                                placing_enabled,
                                false,
                            );
                            if r.clicked() && placing_enabled {
                                clicked_action = Some(key);
                            }
                            self.audit.widgets.insert(
                                key.into(),
                                WidgetAuditRect::capture(r.rect, placing_enabled, label),
                            );
                        }
                    });
            });
        });

        self.audit.widgets.insert(
            "placing_panel".into(),
            WidgetAuditRect::capture(resp.response.rect, true, "PLACING"),
        );

        match clicked_action {
            Some("btn_fit") => self.fit_selected(),
            Some("btn_stretch") => self.stretch_selected(),
            Some("btn_center") => self.center_selected(),
            Some("btn_center_h") => self.center_h_selected(),
            Some("btn_center_v") => self.center_v_selected(),
            Some("btn_flip_h") => self.flip_h_selected(),
            Some("btn_flip_v") => self.flip_v_selected(),
            _ => {}
        }
    }
}
