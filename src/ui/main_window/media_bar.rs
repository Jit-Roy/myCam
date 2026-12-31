use eframe::egui::{
    self, Align, CornerRadius, FontId, Frame, Layout, Margin, Rect, RichText, Sense, Stroke, pos2,
    vec2,
};

use crate::core::media_item::SPEED_PRESETS;
use crate::ui::theme::{self, Palette};

use super::MyCamApp;
use super::types::{WidgetAuditRect, format_duration_hms, format_speed_label};

impl MyCamApp {
    pub fn show_media_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let missing_info = self.selected_or_active_missing_item();

        if let Some((missing_id, missing_path)) = missing_info {
            self.audit.media_bar_page = "missing".to_string();
            let display = format!("Missing: {}", theme::elide_middle(&missing_path, 58));
            self.audit.missing_label_text = display.clone();

            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 30.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if let Some((tex, sz)) = self.icons.sized(ctx, "alert", 14) {
                        ui.image((tex, sz));
                    }

                    let relink_w = 132.0f32;
                    let remove_w = 72.0f32;
                    let lbl_w = (ui.available_width() - relink_w - remove_w - 16.0).max(120.0);

                    let lbl_resp = Frame::new()
                        .fill(Palette::SURFACE_ALT_BG)
                        .stroke(Stroke::new(1.0, Palette::MISSING_BORDER))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.set_width((lbl_w - 16.0).max(80.0));
                            ui.set_height(18.0);
                            ui.with_layout(
                                Layout::centered_and_justified(egui::Direction::LeftToRight),
                                |ui| {
                                    ui.label(
                                        RichText::new(&display)
                                            .size(12.0)
                                            .color(Palette::TEXT_MISSING_PATH),
                                    );
                                },
                            );
                        });

                    let relink_resp = theme::icon_text_button(
                        ui,
                        vec2(relink_w, theme::CONTROL_HEIGHT),
                        None,
                        "Update File Path...",
                        false,
                        true,
                        false,
                    );
                    if relink_resp.clicked() {
                        self.open_properties_for_item(missing_id);
                    }

                    let remove_resp = theme::icon_text_button(
                        ui,
                        vec2(remove_w, theme::CONTROL_HEIGHT),
                        None,
                        "Remove",
                        false,
                        true,
                        false,
                    );
                    if remove_resp.clicked() {
                        self.remove_item(missing_id);
                    }

                    self.audit.widgets.insert(
                        "missing_path_label".into(),
                        WidgetAuditRect::capture(lbl_resp.response.rect, true, display),
                    );
                    self.audit.widgets.insert(
                        "missing_relink_btn".into(),
                        WidgetAuditRect::capture(
                            relink_resp.rect,
                            true,
                            "Update File Path...",
                        ),
                    );
                    self.audit.widgets.insert(
                        "missing_remove_btn".into(),
                        WidgetAuditRect::capture(remove_resp.rect, true, "Remove"),
                    );
                },
            );
            return;
        }

        // Page 0: Video / Media Transport Controls
        self.audit.media_bar_page = "transport".to_string();
        let active_video = self.active_or_selected_video().map(|v| {
            (
                v.id,
                v.is_playing,
                v.get_time_ms(),
                v.get_duration_ms(),
                v.playback_speed,
            )
        });
        let has_video = active_video.is_some();
        let (vid_id, is_playing, cur_ms, dur_ms, _cur_speed) = active_video
            .unwrap_or((0, self.is_all_playing, 0, 0, SPEED_PRESETS[self.speed_index]));

        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 30.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                let play_icon_name = if self.is_all_playing && (is_playing || !has_video) {
                    "pause"
                } else {
                    "play"
                };
                let play_icon = self.icons.sized(ctx, play_icon_name, 13);
                let play_resp = theme::icon_text_button(
                    ui,
                    vec2(30.0, theme::CONTROL_HEIGHT),
                    play_icon,
                    "",
                    false,
                    has_video,
                    false,
                );
                if play_resp.clicked() && has_video {
                    self.toggle_play_pause();
                }

                let restart_icon = self.icons.sized(ctx, "restart", 13);
                let restart_resp = theme::icon_text_button(
                    ui,
                    vec2(30.0, theme::CONTROL_HEIGHT),
                    restart_icon,
                    "",
                    false,
                    has_video,
                    false,
                );
                if restart_resp.clicked() && has_video {
                    self.restart_video();
                }

                let back_resp = theme::icon_text_button(
                    ui,
                    vec2(42.0, theme::CONTROL_HEIGHT),
                    None,
                    "-10s",
                    false,
                    has_video,
                    false,
                );
                if back_resp.clicked() && has_video {
                    self.step_video(-10_000);
                }

                let time_text = format!(
                    "{} / {}",
                    format_duration_hms(if self.is_seeking_drag {
                        self.seek_drag_ms
                    } else {
                        cur_ms
                    }),
                    format_duration_hms(dur_ms)
                );
                let fwd_w = 42.0f32;
                let speed_w = 72.0f32;
                let time_w = 136.0f32;
                let loop_w = 112.0f32;
                let right_reserved = fwd_w + speed_w + time_w + loop_w + 4.0 * 8.0 + 6.0;
                let slider_w = (ui.available_width() - right_reserved).max(80.0);

                let (slider_rect, slider_resp) = ui.allocate_exact_size(
                    vec2(slider_w, theme::CONTROL_HEIGHT),
                    Sense::click_and_drag(),
                );
                let track_rect = Rect::from_center_size(
                    slider_rect.center(),
                    vec2(slider_rect.width().max(10.0), 4.0),
                );
                let track_bg = if has_video {
                    eframe::egui::Color32::from_rgb(0x20, 0x20, 0x20)
                } else {
                    eframe::egui::Color32::from_rgb(0x15, 0x15, 0x15)
                };
                ui.painter()
                    .rect_filled(track_rect, CornerRadius::same(2), track_bg);

                let shown_ms = if self.is_seeking_drag {
                    self.seek_drag_ms
                } else {
                    cur_ms
                };
                let frac = if dur_ms > 0 {
                    (shown_ms as f32 / dur_ms as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let fill_rect = Rect::from_min_max(
                    track_rect.min,
                    pos2(track_rect.min.x + track_rect.width() * frac, track_rect.max.y),
                );
                let fill_col = if has_video {
                    Palette::ACCENT_WHITE
                } else {
                    eframe::egui::Color32::from_rgb(0x15, 0x15, 0x15)
                };
                ui.painter().rect_filled(fill_rect, CornerRadius::same(2), fill_col);
                let knob_x = track_rect.min.x + track_rect.width() * frac;
                let knob_hovered = has_video && slider_resp.hovered();
                let knob_col = if knob_hovered {
                    Palette::ACCENT_WHITE_HOVER
                } else {
                    Palette::ACCENT_WHITE
                };
                let knob_r = if knob_hovered { 7.0 } else { 6.0 };
                ui.painter()
                    .circle_filled(pos2(knob_x, track_rect.center().y), knob_r, knob_col);

                if has_video && dur_ms > 0 {
                    if (slider_resp.clicked() || slider_resp.dragged())
                        && let Some(ptr) = slider_resp.interact_pointer_pos()
                    {
                        self.is_seeking_drag = true;
                        let f = ((ptr.x - track_rect.min.x) / track_rect.width().max(1.0))
                            .clamp(0.0, 1.0);
                        self.seek_drag_ms = (f as f64 * dur_ms as f64) as i64;
                    }
                    if slider_resp.drag_stopped() || slider_resp.clicked() {
                        let target_ms = self.seek_drag_ms;
                        self.is_seeking_drag = false;
                        if let Some(sc) = self.scene_manager.active_scene_mut()
                            && let Some(item) = sc.find_item_mut(vid_id)
                        {
                            item.seek_ms(target_ms);
                        }
                    }
                } else {
                    self.is_seeking_drag = false;
                }

                let fwd_resp = theme::icon_text_button(
                    ui,
                    vec2(fwd_w, theme::CONTROL_HEIGHT),
                    None,
                    "+10s",
                    false,
                    has_video,
                    false,
                );
                if fwd_resp.clicked() && has_video {
                    self.step_video(10_000);
                }

                let cur_speed_lbl = format_speed_label(SPEED_PRESETS[self.speed_index]);
                let mut new_speed_idx = None;
                let chevron = self.icons.sized(ctx, "chevron-dropdown", 10);
                let speed_resp = theme::styled_combo(
                    ui,
                    "speed_combo",
                    vec2(speed_w, theme::CONTROL_HEIGHT),
                    &cur_speed_lbl,
                    chevron,
                    |ui| {
                        for (i, &spd) in SPEED_PRESETS.iter().enumerate() {
                            if ui
                                .selectable_label(i == self.speed_index, format_speed_label(spd))
                                .clicked()
                            {
                                new_speed_idx = Some(i);
                            }
                        }
                    },
                );
                if let Some(i) = new_speed_idx {
                    self.set_speed_index(i);
                }

                let time_bg = if has_video {
                    Palette::SURFACE_ALT_BG
                } else {
                    Palette::SURFACE_DISABLED
                };
                let time_fg = if has_video {
                    Palette::TEXT_WHITE
                } else {
                    Palette::TEXT_TIME_DIM
                };
                let time_frame = Frame::new()
                    .fill(time_bg)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_width((time_w - 16.0).max(96.0));
                        ui.set_height(18.0);
                        ui.centered_and_justified(|ui| {
                            ui.label(
                                RichText::new(&time_text)
                                    .font(FontId::new(11.5, theme::consolas_family()))
                                    .color(time_fg),
                            );
                        });
                    });

                let mut loop_val = self.repeat_loop;
                let check_icon = self.icons.sized(ctx, "check", 12);
                let loop_resp =
                    theme::obsidian_checkbox(ui, check_icon, &mut loop_val, "Repeat / Loop");
                if loop_val != self.repeat_loop {
                    self.set_loop_all(loop_val);
                }

                self.audit.speed_label = cur_speed_lbl.clone();
                self.audit.time_label = time_text.clone();
                self.audit.loop_checked = self.repeat_loop;

                self.audit.widgets.insert(
                    "media_play_btn".into(),
                    WidgetAuditRect::capture(play_resp.rect, has_video, play_icon_name),
                );
                self.audit.widgets.insert(
                    "media_restart_btn".into(),
                    WidgetAuditRect::capture(restart_resp.rect, has_video, "Restart"),
                );
                self.audit.widgets.insert(
                    "media_back10_btn".into(),
                    WidgetAuditRect::capture(back_resp.rect, has_video, "-10s"),
                );
                self.audit.widgets.insert(
                    "seek_slider".into(),
                    WidgetAuditRect::capture(slider_rect, has_video, "Seek"),
                );
                self.audit.widgets.insert(
                    "media_fwd10_btn".into(),
                    WidgetAuditRect::capture(fwd_resp.rect, has_video, "+10s"),
                );
                self.audit.widgets.insert(
                    "speed_combo".into(),
                    WidgetAuditRect::capture(speed_resp.rect, true, cur_speed_lbl),
                );
                self.audit.widgets.insert(
                    "time_label".into(),
                    WidgetAuditRect::capture(time_frame.response.rect, true, time_text),
                );
                self.audit.widgets.insert(
                    "loop_checkbox".into(),
                    WidgetAuditRect::capture(loop_resp.rect, true, "Repeat / Loop"),
                );
            },
        );
    }
}
