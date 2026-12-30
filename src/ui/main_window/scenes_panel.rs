use eframe::egui::{self, Align, CornerRadius, FontId, Layout, Margin, ScrollArea, Sense, pos2, vec2};

use crate::ui::theme::{self, Palette};

use super::MyCamApp;
use super::types::WidgetAuditRect;

impl MyCamApp {
    pub fn show_scenes_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, w: f32, h: f32) {
        let resp = ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::LEFT), |ui| {
            theme::panel_card_frame(Margin::same(10)).show(ui, |ui| {
                ui.set_width((w - 20.0).max(80.0));
                ui.set_height((h - 20.0).max(140.0));
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);

                let icon = self.icons.sized(ctx, "film", 14);
                theme::section_header_row(ui, icon, "SCENES");

                let list_h = (ui.available_height() - 32.0).max(60.0);
                let inner_w = ui.available_width();
                let mut switch_target = None;

                ScrollArea::vertical()
                    .id_salt("scenes_scroll")
                    .max_height(list_h)
                    .max_width(inner_w)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let names = self.scene_manager.ordered_names.clone();
                        let active = self.scene_manager.active_scene_name.clone();
                        self.audit.scenes = names.clone();
                        self.audit.active_scene = active.clone();

                        for name in names {
                            let is_sel = active.as_deref() == Some(&name);
                            let row_w = ui.available_width();
                            let max_chars = ((row_w - 32.0) / 5.5).max(12.0) as usize;
                            let shown = theme::elide_right(&name, max_chars);
                            let (row_rect, row_resp) =
                                ui.allocate_exact_size(vec2(row_w, 26.0), Sense::click());
                            if is_sel || row_resp.hovered() {
                                ui.painter().rect(
                                    row_rect,
                                    CornerRadius::same(4),
                                    if is_sel {
                                        Palette::LIST_SEL_BG
                                    } else {
                                        Palette::LIST_HOVER_BG
                                    },
                                    eframe::egui::Stroke::new(
                                        1.0,
                                        if is_sel {
                                            Palette::HOVER_BORDER
                                        } else {
                                            Palette::CARD_BORDER
                                        },
                                    ),
                                    eframe::egui::StrokeKind::Inside,
                                );
                            }
                            if let Some(tex) = self.icons.get(ctx, "film", 13) {
                                ui.painter().image(
                                    tex,
                                    eframe::egui::Rect::from_min_size(
                                        pos2(row_rect.min.x + 7.0, row_rect.center().y - 6.5),
                                        vec2(13.0, 13.0),
                                    ),
                                    eframe::egui::Rect::from_min_max(
                                        pos2(0.0, 0.0),
                                        pos2(1.0, 1.0),
                                    ),
                                    eframe::egui::Color32::WHITE,
                                );
                            }
                            ui.painter().text(
                                pos2(row_rect.min.x + 26.0, row_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                shown,
                                FontId::new(12.5, egui::FontFamily::Proportional),
                                if is_sel {
                                    Palette::TEXT_WHITE
                                } else {
                                    Palette::TEXT_PRIMARY
                                },
                            );
                            if row_resp.clicked() {
                                switch_target = Some(name);
                            }
                        }
                    });
                if let Some(target) = switch_target {
                    self.switch_scene(&target);
                }

                let can_remove = self.scene_manager.ordered_names.len() > 1;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let bw = ((ui.available_width() - 6.0) * 0.5).max(40.0);
                    let plus_icon = self.icons.sized(ctx, "plus", 12);
                    let add_r = theme::icon_text_button(
                        ui,
                        vec2(bw, 26.0),
                        plus_icon,
                        "Add",
                        false,
                        true,
                        false,
                    );
                    if add_r.clicked() {
                        self.add_scene();
                    }

                    let trash_icon = self.icons.sized(ctx, "trash", 12);
                    let rem_r = theme::icon_text_button(
                        ui,
                        vec2(bw, 26.0),
                        trash_icon,
                        "Remove",
                        false,
                        can_remove,
                        false,
                    );
                    if rem_r.clicked() && can_remove {
                        self.remove_current_scene();
                    }

                    self.audit.widgets.insert(
                        "add_scene_btn".into(),
                        WidgetAuditRect::capture(add_r.rect, true, "Add"),
                    );
                    self.audit.widgets.insert(
                        "remove_scene_btn".into(),
                        WidgetAuditRect::capture(rem_r.rect, can_remove, "Remove"),
                    );
                });
            });
        });
        self.audit.widgets.insert(
            "scenes_panel".into(),
            WidgetAuditRect::capture(resp.response.rect, true, "SCENES"),
        );
    }
}
