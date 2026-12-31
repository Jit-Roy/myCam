use eframe::egui::{
    self, Align, Color32, CornerRadius, FontFamily, FontId, Layout, Margin, ScrollArea, Sense,
    Stroke, pos2, vec2,
};

use crate::core::media_item::ItemType;
use crate::ui::theme::{self, Palette};

use super::MyCamApp;
use super::types::WidgetAuditRect;

const MIN_DB: f32 = -60.0;

#[derive(Clone)]
struct AudioChannelSnapshot {
    id: u64,
    item_type: ItemType,
    name: String,
    selected: bool,
    is_muted: bool,
    volume: f32,
    meter: (f32, f32, f32, f32),
    audio_device_id: Option<String>,
    audio_device_label: String,
}

fn linear_to_db(amp: f32) -> f32 {
    if amp <= 0.000_01 {
        MIN_DB
    } else {
        (20.0 * amp.log10()).clamp(MIN_DB, 0.0)
    }
}

fn db_to_norm(db: f32) -> f32 {
    ((db - MIN_DB) / -MIN_DB).clamp(0.0, 1.0)
}

fn format_db(amp: f32, is_muted: bool) -> String {
    if is_muted {
        return "MUTED".to_string();
    }
    if amp <= 0.001 {
        return "-inf dB".to_string();
    }
    let db = linear_to_db(amp);
    format!("{db:.1} dB")
}

/// Paints a single horizontal segmented OBS-style meter bar with green/yellow/red zones and peak hold.
fn paint_meter_channel(
    painter: &egui::Painter,
    rect: egui::Rect,
    norm_level: f32,
    norm_hold: f32,
    muted: bool,
) {
    let segs = 28usize;
    let gap = 1.5f32;
    let total_gap = gap * (segs as f32 - 1.0);
    let seg_w = ((rect.width() - total_gap) / segs as f32).max(1.0);

    for i in 0..segs {
        let t0 = i as f32 / segs as f32;
        let t_mid = (i as f32 + 0.5) / segs as f32;
        let seg_x = rect.min.x + i as f32 * (seg_w + gap);
        let seg_rect = egui::Rect::from_min_size(pos2(seg_x, rect.min.y), vec2(seg_w, rect.height()));

        let lit = norm_level > t0 + 0.005;
        let zone_col = if muted {
            if lit {
                Color32::from_rgb(0x4a, 0x4a, 0x4a)
            } else {
                Color32::from_rgb(0x16, 0x16, 0x16)
            }
        } else if t_mid < 0.66 {
            // -60 dB to -20 dB: crisp green
            if lit {
                Color32::from_rgb(0x2e, 0xcc, 0x71)
            } else {
                Color32::from_rgb(0x10, 0x26, 0x18)
            }
        } else if t_mid < 0.85 {
            // -20 dB to -9 dB: warning amber
            if lit {
                Color32::from_rgb(0xf1, 0xc4, 0x0f)
            } else {
                Color32::from_rgb(0x28, 0x22, 0x0b)
            }
        } else {
            // -9 dB to 0 dB: peak crimson
            if lit {
                Color32::from_rgb(0xe7, 0x4c, 0x3c)
            } else {
                Color32::from_rgb(0x2a, 0x12, 0x10)
            }
        };

        painter.rect_filled(seg_rect, CornerRadius::same(1), zone_col);
    }

    if !muted && norm_hold > 0.015 {
        let hx = (rect.min.x + norm_hold * rect.width()).clamp(rect.min.x + 1.0, rect.max.x - 1.5);
        let hold_col = if norm_hold >= 0.85 {
            Color32::from_rgb(0xff, 0x6b, 0x5c)
        } else if norm_hold >= 0.66 {
            Color32::from_rgb(0xff, 0xe0, 0x66)
        } else {
            Palette::TEXT_WHITE
        };
        painter.line_segment(
            [pos2(hx, rect.min.y - 0.5), pos2(hx, rect.max.y + 0.5)],
            Stroke::new(1.5, hold_col),
        );
    }
}

/// Interactive horizontal volume fader matching OBS Studio's sleek dark fader aesthetic.
fn volume_fader_slider(ui: &mut egui::Ui, width: f32, val: &mut f32, muted: bool) -> bool {
    let height = 20.0f32;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    let mut changed = false;

    if (resp.clicked() || resp.dragged())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let pad = 6.0f32;
        let usable = (rect.width() - pad * 2.0).max(1.0);
        let new_v = ((pos.x - (rect.min.x + pad)) / usable).clamp(0.0, 1.0);
        if (new_v - *val).abs() > 0.002 {
            *val = new_v;
            changed = true;
        }
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let pad = 6.0f32;
        let track_w = (rect.width() - pad * 2.0).max(1.0);
        let cy = rect.center().y;
        let track_rect = egui::Rect::from_min_size(
            pos2(rect.min.x + pad, cy - 2.0),
            vec2(track_w, 4.0),
        );
        painter.rect_filled(track_rect, CornerRadius::same(2), Color32::from_rgb(0x1c, 0x1c, 0x1c));

        let fill_w = track_w * (*val).clamp(0.0, 1.0);
        let fill_col = if muted {
            Color32::from_rgb(0x55, 0x55, 0x55)
        } else {
            Palette::ACCENT_WHITE
        };
        if fill_w > 0.5 {
            let fill_rect =
                egui::Rect::from_min_size(track_rect.min, vec2(fill_w, 4.0));
            painter.rect_filled(fill_rect, CornerRadius::same(2), fill_col);
        }

        let kx = track_rect.min.x + fill_w;
        let radius = if resp.hovered() || resp.dragged() { 5.5 } else { 4.8 };
        painter.circle(
            pos2(kx, cy),
            radius,
            fill_col,
            Stroke::new(1.0, Palette::ACCENT_BLACK),
        );
    }

    let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    changed
}

impl MyCamApp {
    pub fn show_audio_mixer_panel(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        w: f32,
        h: f32,
    ) {
        let sel_id = self.video_canvas.selected_item_id;
        let default_dev_label = self
            .audio_devices
            .get(self.selected_audio_idx)
            .map(|d| d.display_label.clone())
            .unwrap_or_else(|| "Default Output Device".to_string());
        let channels: Vec<AudioChannelSnapshot> = self
            .scene_manager
            .active_scene()
            .and_then(|sc| sel_id.and_then(|sid| sc.find_item(sid)))
            .filter(|it| matches!(it.item_type, ItemType::Video | ItemType::Browser))
            .map(|it| {
                let (dev_id, dev_lbl) = if let Some(ref d) = it.audio_device {
                    (Some(d.id.clone()), d.display_label.clone())
                } else if let Some(ref pd) = it.pending_audio_device_desc {
                    (None, pd.clone())
                } else {
                    (None, default_dev_label.clone())
                };
                vec![AudioChannelSnapshot {
                    id: it.id,
                    item_type: it.item_type,
                    name: it.name.clone(),
                    selected: true,
                    is_muted: it.is_muted,
                    volume: it.volume,
                    meter: it.current_audio_meter(),
                    audio_device_id: dev_id,
                    audio_device_label: dev_lbl,
                }]
            })
            .unwrap_or_default();

        let mut select_id: Option<u64> = None;
        let mut toggle_mute_id: Option<u64> = None;
        let mut volume_update: Option<(u64, f32)> = None;
        let mut device_update: Option<(u64, usize)> = None;

        let resp = ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::LEFT), |ui| {
            theme::panel_card_frame(Margin::symmetric(14, 10)).show(ui, |ui| {
                ui.set_width((w - 30.0).max(120.0));
                ui.set_min_height((h - 22.0).max(70.0));
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);

                let icon = self.icons.sized(ctx, "volume-2", 14);
                theme::section_header_row(ui, icon, "AUDIO MIXER");

                let inner_w = ui.available_width();
                let list_h = ui.available_height().max(50.0);

                ScrollArea::vertical()
                    .id_salt("audio_mixer_scroll")
                    .max_height(list_h)
                    .max_width(inner_w)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if channels.is_empty() {
                            let top_pad = ((list_h - 38.0) * 0.42).max(10.0);
                            ui.add_space(top_pad);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    egui::RichText::new("No active audio source")
                                        .size(12.0)
                                        .color(Palette::TEXT_DIM),
                                );
                                ui.add_space(2.0);
                                ui.label(
                                    egui::RichText::new("Select a Video or URL source")
                                        .size(11.0)
                                        .color(Palette::TEXT_DARK),
                                );
                            });
                            return;
                        }

                        // Leave 6px safety margin under list_h so normal/maximized sizes across
                        // 100%/125%/150% DPI never trigger a spurious vertical scrollbar;
                        // only tiny resized windows (< 118px list height) enable scrolling.
                        let strip_w = ui.available_width();
                        let strip_target_h = (list_h - 6.0).max(112.0);
                        let inner_strip_h = (strip_target_h - 20.0).max(92.0);
                        let show_dev_lbl = inner_strip_h >= 136.0;
                        let ctrl_h = if inner_strip_h >= 122.0 {
                            theme::CONTROL_HEIGHT
                        } else {
                            26.0
                        };
                        let fixed_blocks_h =
                            16.0 + 23.0 + ctrl_h + ctrl_h + if show_dev_lbl { 22.0 } else { 0.0 };
                        let v_gap = ((inner_strip_h - fixed_blocks_h) / 3.0).clamp(4.0, 26.0);

                        for ch in &channels {
                            let card_bg = Color32::from_rgb(0x13, 0x13, 0x13);
                            let card_border = Palette::CARD_BORDER;

                            egui::Frame::new()
                                .fill(card_bg)
                                .stroke(Stroke::new(1.0, card_border))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.set_width((strip_w - 28.0).max(90.0));
                                    ui.set_min_height((inner_strip_h - 2.0).max(88.0));
                                    ui.spacing_mut().item_spacing = vec2(4.0, 0.0);

                                    // Header: icon + source name (clickable to select) + live dB readout
                                    let hdr_w = ui.available_width();
                                    let (hdr_rect, hdr_resp) =
                                        ui.allocate_exact_size(vec2(hdr_w, 16.0), Sense::click());
                                    if hdr_resp.clicked() {
                                        select_id = Some(ch.id);
                                    }
                                    if ui.is_rect_visible(hdr_rect) {
                                        let ico_name = if ch.item_type == ItemType::Browser {
                                            "globe"
                                        } else {
                                            "film"
                                        };
                                        if let Some(tex) = self.icons.get(ctx, ico_name, 12) {
                                            ui.painter().image(
                                                tex,
                                                egui::Rect::from_min_size(
                                                    pos2(hdr_rect.min.x, hdr_rect.center().y - 6.0),
                                                    vec2(12.0, 12.0),
                                                ),
                                                egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                                Color32::WHITE,
                                            );
                                        }

                                        let max_peak = ch.meter.0.max(ch.meter.1);
                                        let db_txt = format_db(max_peak, ch.is_muted);
                                        let db_col = if ch.is_muted {
                                            Color32::from_rgb(0xe0, 0x6c, 0x75)
                                        } else if max_peak > 0.002 {
                                            Palette::TEXT_SECONDARY
                                        } else {
                                            Palette::TEXT_DIM
                                        };
                                        ui.painter().text(
                                            pos2(hdr_rect.max.x, hdr_rect.center().y),
                                            egui::Align2::RIGHT_CENTER,
                                            &db_txt,
                                            FontId::new(10.5, FontFamily::Monospace),
                                            db_col,
                                        );

                                        let max_name_chars = ((hdr_w - 78.0) / 6.2).max(8.0) as usize;
                                        let shown_name = theme::elide_right(&ch.name, max_name_chars);
                                        ui.painter().text(
                                            pos2(hdr_rect.min.x + 17.0, hdr_rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            shown_name,
                                            FontId::new(12.0, FontFamily::Proportional),
                                            if ch.selected {
                                                Palette::TEXT_WHITE
                                            } else {
                                                Palette::TEXT_PRIMARY
                                            },
                                        );
                                    }

                                    ui.add_space(v_gap);

                                    // Dual stereo OBS-style animated VU meter + tick labels
                                    let meter_w = ui.available_width();
                                    let (m_rect, _) =
                                        ui.allocate_exact_size(vec2(meter_w, 23.0), Sense::hover());
                                    if ui.is_rect_visible(m_rect) {
                                        let painter = ui.painter();
                                        let bar_box = egui::Rect::from_min_size(
                                            m_rect.min,
                                            vec2(m_rect.width(), 12.0),
                                        );
                                        painter.rect(
                                            bar_box,
                                            CornerRadius::same(2),
                                            Color32::from_rgb(0x08, 0x08, 0x08),
                                            Stroke::new(1.0, Color32::from_rgb(0x1e, 0x1e, 0x1e)),
                                            egui::StrokeKind::Inside,
                                        );

                                        let inner = bar_box.shrink(2.0);
                                        let ch_h = ((inner.height() - 1.5) * 0.5).max(2.0);
                                        let l_rect = egui::Rect::from_min_size(
                                            inner.min,
                                            vec2(inner.width(), ch_h),
                                        );
                                        let r_rect = egui::Rect::from_min_size(
                                            pos2(inner.min.x, inner.min.y + ch_h + 1.5),
                                            vec2(inner.width(), ch_h),
                                        );

                                        let nl = db_to_norm(linear_to_db(ch.meter.0));
                                        let nr = db_to_norm(linear_to_db(ch.meter.1));
                                        let hl = db_to_norm(linear_to_db(ch.meter.2));
                                        let hr = db_to_norm(linear_to_db(ch.meter.3));
                                        paint_meter_channel(painter, l_rect, nl, hl, ch.is_muted);
                                        paint_meter_channel(painter, r_rect, nr, hr, ch.is_muted);

                                        // OBS dB scale ticks
                                        for (db_val, lbl) in [
                                            (-60.0f32, "-60"),
                                            (-45.0, "-45"),
                                            (-30.0, "-30"),
                                            (-20.0, "-20"),
                                            (-9.0, "-9"),
                                            (0.0, "0"),
                                        ] {
                                            let norm = db_to_norm(db_val);
                                            let tx = inner.min.x + norm * inner.width();
                                            let align = if norm < 0.05 {
                                                egui::Align2::LEFT_BOTTOM
                                            } else if norm > 0.95 {
                                                egui::Align2::RIGHT_BOTTOM
                                            } else {
                                                egui::Align2::CENTER_BOTTOM
                                            };
                                            painter.text(
                                                pos2(tx, m_rect.max.y),
                                                align,
                                                lbl,
                                                FontId::new(9.0, FontFamily::Proportional),
                                                Palette::TEXT_DARK,
                                            );
                                        }
                                    }

                                    ui.add_space(v_gap);

                                    // Controls: Volume slider + Mute button + %
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let mute_w = ctrl_h;
                                        let pct_w = 36.0f32;
                                        let slider_w = (ui.available_width() - mute_w - pct_w - 12.0).max(40.0);

                                        let mut vol = ch.volume;
                                        if volume_fader_slider(ui, slider_w, &mut vol, ch.is_muted) {
                                            volume_update = Some((ch.id, vol));
                                        }

                                        ui.allocate_ui_with_layout(
                                            vec2(pct_w, ctrl_h),
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                ui.label(
                                                    egui::RichText::new(format!("{}%", (ch.volume * 100.0).round() as i32))
                                                        .size(11.0)
                                                        .color(Palette::TEXT_MUTED),
                                                );
                                            },
                                        );

                                        let mute_icon = if ch.is_muted { "volume-x" } else { "volume-2" };
                                        let mute_r = theme::icon_text_button(
                                            ui,
                                            vec2(mute_w, ctrl_h),
                                            self.icons.sized(ctx, mute_icon, 14),
                                            "",
                                            ch.is_muted,
                                            true,
                                            false,
                                        );
                                        if mute_r.clicked() {
                                            toggle_mute_id = Some(ch.id);
                                        }
                                    });

                                    ui.add_space(v_gap);

                                    // Per-source Output Device selector (Video & Browser streams only)
                                    if show_dev_lbl {
                                        ui.label(
                                            egui::RichText::new("Output Device:")
                                                .size(11.5)
                                                .strong()
                                                .color(Palette::TEXT_MUTED),
                                        );
                                        ui.add_space(3.0);
                                    }
                                    let out_w = ui.available_width();
                                    let max_dev_chars = ((out_w - 28.0) / 6.0).max(16.0) as usize;
                                    let out_lbl = theme::elide_right(&ch.audio_device_label, max_dev_chars);
                                    let chevron = self.icons.sized(ctx, "chevron-dropdown", 10);
                                    let combo_id = format!("mixer_audio_dev_{}", ch.id);
                                    let _ = theme::styled_combo(
                                        ui,
                                        &combo_id,
                                        vec2(out_w, ctrl_h),
                                        &out_lbl,
                                        chevron,
                                        |ui| {
                                            for (idx, dev) in self.audio_devices.iter().enumerate() {
                                                let is_cur = ch.audio_device_id.as_deref() == Some(&dev.id)
                                                    || (ch.audio_device_id.is_none() && idx == self.selected_audio_idx);
                                                if ui
                                                    .selectable_label(is_cur, &dev.display_label)
                                                    .clicked()
                                                {
                                                    device_update = Some((ch.id, idx));
                                                }
                                            }
                                        },
                                    );

                                    let strip_rem = ui.available_height();
                                    if strip_rem > 0.0 {
                                        ui.allocate_space(vec2(1.0, strip_rem));
                                    }
                                });
                        }
                    });
                let rem = ui.available_height();
                if rem > 0.0 {
                    ui.allocate_space(vec2(1.0, rem));
                }
            });
        });

        self.audit.widgets.insert(
            "audio_mixer_panel".into(),
            WidgetAuditRect::capture(resp.response.rect, true, "AUDIO MIXER"),
        );

        if let Some(id) = select_id {
            self.video_canvas.selected_item_id = Some(id);
            self.sync_transform_from_selection();
        }
        if let Some((id, dev_idx)) = device_update
            && let Some(chosen) = self.audio_devices.get(dev_idx).cloned()
            && let Some(sc) = self.scene_manager.active_scene_mut()
            && let Some(item) = sc.find_item_mut(id)
        {
            item.set_audio_device(chosen);
            sc.dirty = true;
        }
        if let Some((id, vol)) = volume_update
            && let Some(sc) = self.scene_manager.active_scene_mut()
            && let Some(item) = sc.find_item_mut(id)
        {
            item.set_volume(vol);
            if vol > 0.005 && item.is_muted {
                item.set_muted(false);
            }
            sc.dirty = true;
        }
        if let Some(id) = toggle_mute_id
            && let Some(sc) = self.scene_manager.active_scene_mut()
            && let Some(item) = sc.find_item_mut(id)
        {
            let next = !item.is_muted;
            item.set_muted(next);
            sc.dirty = true;
        }
    }
}
