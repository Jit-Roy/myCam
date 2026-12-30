use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Layout, Margin, Rect, ScrollArea, Sense, pos2,
    vec2,
};

use crate::core::media_item::ItemType;
use crate::ui::theme::{self, Palette};

use super::MyCamApp;
use super::types::WidgetAuditRect;

impl MyCamApp {
    pub fn show_sources_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, w: f32, h: f32) {
        let mut action_to_run: Option<(String, u64)> = None;

        let resp = ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::LEFT), |ui| {
            theme::panel_card_frame(Margin::same(10)).show(ui, |ui| {
                ui.set_width((w - 20.0).max(120.0));
                ui.set_height((h - 20.0).max(140.0));
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);

                let icon = self.icons.sized(ctx, "image", 14);
                theme::section_header_row(ui, icon, "SOURCES (LAYERS)");

                let list_h = (ui.available_height() - 32.0).max(60.0);
                let inner_w = ui.available_width();

                let mut display_rows = Vec::new();
                if let Some(sc) = self.scene_manager.active_scene() {
                    for item in sc.items.iter().rev() {
                        let mut label = item.name.clone();
                        if item.is_missing {
                            label.push_str(" (Missing)");
                        } else if !item.visible {
                            label.push_str(" (Hidden)");
                        }
                        let icon_name = if item.is_missing {
                            "alert"
                        } else {
                            match item.item_type {
                                ItemType::Browser => "globe",
                                ItemType::Photo => "image",
                                ItemType::Video => "film",
                            }
                        };
                        display_rows.push((
                            item.id,
                            label,
                            icon_name,
                            item.item_type,
                            item.is_missing,
                            item.visible,
                        ));
                    }
                }
                self.audit.sources = display_rows.iter().map(|r| r.1.clone()).collect();
                self.audit.selected_source_index = self
                    .video_canvas
                    .selected_item_id
                    .and_then(|sid| display_rows.iter().position(|r| r.0 == sid));

                ScrollArea::vertical()
                    .id_salt("sources_scroll")
                    .max_height(list_h)
                    .max_width(inner_w)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let sel_id = self.video_canvas.selected_item_id;
                        for (id, label, icon_name, itype, is_missing, visible) in &display_rows {
                            let is_sel = sel_id == Some(*id);
                            let row_w = ui.available_width();
                            let font = FontId::new(12.5, egui::FontFamily::Proportional);
                            let max_text_w = (row_w - 34.0).max(40.0);
                            let mut shown = label.clone();
                            let full_w = ui
                                .painter()
                                .layout_no_wrap(shown.clone(), font.clone(), Color32::WHITE)
                                .size()
                                .x;
                            if full_w > max_text_w {
                                let mut chars: Vec<char> = label.chars().collect();
                                while !chars.is_empty() {
                                    chars.pop();
                                    let cand: String =
                                        chars.iter().collect::<String>() + "...";
                                    let cw = ui
                                        .painter()
                                        .layout_no_wrap(cand.clone(), font.clone(), Color32::WHITE)
                                        .size()
                                        .x;
                                    if cw <= max_text_w {
                                        shown = cand;
                                        break;
                                    }
                                }
                            }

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

                            if let Some(tex) = self.icons.get(ctx, icon_name, 14) {
                                let iret = Rect::from_min_size(
                                    pos2(row_rect.min.x + 6.0, row_rect.center().y - 7.0),
                                    vec2(14.0, 14.0),
                                );
                                ui.painter().image(
                                    tex,
                                    iret,
                                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }

                            let text_col = if *is_missing {
                                Palette::STATUS_MISSING_TEXT
                            } else if is_sel {
                                Palette::TEXT_WHITE
                            } else {
                                Palette::TEXT_PRIMARY
                            };
                            ui.painter().text(
                                pos2(row_rect.min.x + 26.0, row_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                shown,
                                FontId::new(12.5, egui::FontFamily::Proportional),
                                text_col,
                            );

                            if row_resp.clicked() {
                                action_to_run = Some(("select".to_string(), *id));
                            }
                            if row_resp.double_clicked() {
                                action_to_run = Some((
                                    if *itype == ItemType::Browser {
                                        "interact"
                                    } else {
                                        "props"
                                    }
                                    .to_string(),
                                    *id,
                                ));
                            }
                            row_resp.context_menu(|ui| {
                                if *itype == ItemType::Browser {
                                    if ui.button("Interact").clicked() {
                                        action_to_run = Some(("interact".to_string(), *id));
                                        ui.close();
                                    }
                                    if ui.button("Properties...").clicked() {
                                        action_to_run = Some(("props".to_string(), *id));
                                        ui.close();
                                    }
                                } else {
                                    let relink_lbl = if *is_missing {
                                        "Update File Path..."
                                    } else {
                                        "Replace File..."
                                    };
                                    if ui.button(relink_lbl).clicked() {
                                        action_to_run = Some(("relink".to_string(), *id));
                                        ui.close();
                                    }
                                    if ui.button("Reload").clicked() {
                                        action_to_run = Some(("reload".to_string(), *id));
                                        ui.close();
                                    }
                                    if ui.button("Properties...").clicked() {
                                        action_to_run = Some(("props".to_string(), *id));
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                let vis_lbl = if *visible { "Hide" } else { "Show" };
                                if ui.button(vis_lbl).clicked() {
                                    action_to_run = Some(("vis".to_string(), *id));
                                    ui.close();
                                }
                                if ui.button("Move Up").clicked() {
                                    action_to_run = Some(("up".to_string(), *id));
                                    ui.close();
                                }
                                if ui.button("Move Down").clicked() {
                                    action_to_run = Some(("down".to_string(), *id));
                                    ui.close();
                                }
                                if ui.button("Remove").clicked() {
                                    action_to_run = Some(("remove".to_string(), *id));
                                    ui.close();
                                }
                            });
                        }
                    });

                let has_sel = self.video_canvas.selected_item_id.is_some();
                let sel_visible = self.selected_item().map(|i| i.visible).unwrap_or(true);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let icon_btn_w = 24.0f32;
                    let fixed_w = icon_btn_w * 4.0 + 4.0 * 5.0;
                    let flex_w = ((ui.available_width() - fixed_w) * 0.5).max(64.0);

                    let add_media_r = theme::icon_text_button(
                        ui,
                        vec2(flex_w, 26.0),
                        self.icons.sized(ctx, "plus", 12),
                        "Add Media",
                        false,
                        true,
                        false,
                    );
                    if add_media_r.clicked() {
                        action_to_run = Some(("add_media".to_string(), 0));
                    }

                    let add_url_r = theme::icon_text_button(
                        ui,
                        vec2(flex_w, 26.0),
                        self.icons.sized(ctx, "globe", 12),
                        "Add URL",
                        false,
                        true,
                        false,
                    );
                    if add_url_r.clicked() {
                        action_to_run = Some(("add_url".to_string(), 0));
                    }

                    let rem_r = theme::icon_text_button(
                        ui,
                        vec2(icon_btn_w, 26.0),
                        self.icons.sized(ctx, "trash", 13),
                        "",
                        false,
                        has_sel,
                        false,
                    );
                    if rem_r.clicked()
                        && let Some(sid) = self.video_canvas.selected_item_id
                    {
                        action_to_run = Some(("remove".to_string(), sid));
                    }

                    let up_r = theme::icon_text_button(
                        ui,
                        vec2(icon_btn_w, 26.0),
                        self.icons.sized(ctx, "chevron-up", 13),
                        "",
                        false,
                        has_sel,
                        false,
                    );
                    if up_r.clicked() {
                        action_to_run = Some(("up_sel".to_string(), 0));
                    }

                    let down_r = theme::icon_text_button(
                        ui,
                        vec2(icon_btn_w, 26.0),
                        self.icons.sized(ctx, "chevron-down", 13),
                        "",
                        false,
                        has_sel,
                        false,
                    );
                    if down_r.clicked() {
                        action_to_run = Some(("down_sel".to_string(), 0));
                    }

                    let eye_name = if sel_visible { "eye" } else { "eye-off" };
                    let vis_r = theme::icon_text_button(
                        ui,
                        vec2(icon_btn_w, 26.0),
                        self.icons.sized(ctx, eye_name, 13),
                        "",
                        false,
                        has_sel,
                        false,
                    );
                    if vis_r.clicked()
                        && let Some(sid) = self.video_canvas.selected_item_id
                    {
                        action_to_run = Some(("vis".to_string(), sid));
                    }

                    self.audit.widgets.insert(
                        "add_media_btn".into(),
                        WidgetAuditRect::capture(add_media_r.rect, true, "Add Media"),
                    );
                    self.audit.widgets.insert(
                        "add_url_btn".into(),
                        WidgetAuditRect::capture(add_url_r.rect, true, "Add URL"),
                    );
                    self.audit.widgets.insert(
                        "remove_source_btn".into(),
                        WidgetAuditRect::capture(rem_r.rect, has_sel, "Remove"),
                    );
                    self.audit.widgets.insert(
                        "move_up_btn".into(),
                        WidgetAuditRect::capture(up_r.rect, has_sel, "Move Up"),
                    );
                    self.audit.widgets.insert(
                        "move_down_btn".into(),
                        WidgetAuditRect::capture(down_r.rect, has_sel, "Move Down"),
                    );
                    self.audit.widgets.insert(
                        "vis_toggle_btn".into(),
                        WidgetAuditRect::capture(vis_r.rect, has_sel, "Toggle Visibility"),
                    );
                });
            });
        });

        self.audit.widgets.insert(
            "sources_panel".into(),
            WidgetAuditRect::capture(resp.response.rect, true, "SOURCES (LAYERS)"),
        );

        if let Some((act, id)) = action_to_run {
            match act.as_str() {
                "select" => {
                    self.video_canvas.selected_item_id = Some(id);
                    self.sync_transform_from_selection();
                }
                "interact" => {
                    if let Some(sc) = self.scene_manager.active_scene_mut()
                        && let Some(item) = sc.find_item_mut(id)
                    {
                        item.open_interact_window();
                    }
                }
                "props" => self.open_properties_for_item(id),
                "relink" => self.relink_item_via_picker(id),
                "reload" => {
                    if let Some(sc) = self.scene_manager.active_scene_mut()
                        && let Some(item) = sc.find_item_mut(id)
                    {
                        let _ = item.reload_media();
                        sc.dirty = true;
                    }
                }
                "vis" => self.toggle_item_visibility(id),
                "up" => {
                    if let Some(sc) = self.scene_manager.active_scene_mut() {
                        sc.move_up(id);
                    }
                }
                "down" => {
                    if let Some(sc) = self.scene_manager.active_scene_mut() {
                        sc.move_down(id);
                    }
                }
                "up_sel" => self.move_selected_up(),
                "down_sel" => self.move_selected_down(),
                "remove" => self.remove_item(id),
                "add_media" => self.pick_and_add_media(),
                "add_url" => self.browser_dialog.open_new(),
                _ => {}
            }
        }
    }
}
