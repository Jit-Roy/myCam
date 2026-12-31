use eframe::egui::{
    self, Color32, CornerRadius, FontId, Id, Rect, Sense, Stroke, Vec2, ViewportCommand, pos2,
    vec2,
};

use crate::ui::theme::{self, Palette};

use super::MyCamApp;
use super::types::WidgetAuditRect;

impl MyCamApp {
    pub fn show_titlebar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let full_w = ui.available_width();
        let (bar_rect, bar_resp) =
            ui.allocate_exact_size(Vec2::new(full_w, 32.0), Sense::click_and_drag());

        ui.painter().rect_filled(bar_rect, 0.0, Palette::TITLEBAR_BG);
        ui.painter().line_segment(
            [
                pos2(bar_rect.min.x, bar_rect.max.y),
                pos2(bar_rect.max.x, bar_rect.max.y),
            ],
            Stroke::new(1.0, Palette::TITLEBAR_BORDER),
        );

        let btn_w = 46.0f32;
        let btn_h = 32.0f32;
        let close_rect = Rect::from_min_size(
            pos2(bar_rect.max.x - btn_w, bar_rect.min.y),
            vec2(btn_w, btn_h),
        );
        let max_rect = Rect::from_min_size(
            pos2(bar_rect.max.x - btn_w * 2.0, bar_rect.min.y),
            vec2(btn_w, btn_h),
        );
        let min_rect = Rect::from_min_size(
            pos2(bar_rect.max.x - btn_w * 3.0, bar_rect.min.y),
            vec2(btn_w, btn_h),
        );

        let drag_zone = Rect::from_min_max(
            pos2(bar_rect.min.x + 6.0, bar_rect.min.y + 6.0),
            pos2(min_rect.min.x, bar_rect.max.y),
        );
        if bar_resp.drag_started()
            && let Some(pos) = ctx.input(|i| i.pointer.press_origin())
            && drag_zone.contains(pos)
        {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if bar_resp.double_clicked()
            && let Some(pos) = bar_resp.interact_pointer_pos()
            && drag_zone.contains(pos)
        {
            self.is_maximized_state = !self.is_maximized_state;
            ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized_state));
        }

        let icon_pos = pos2(bar_rect.min.x + 12.0, bar_rect.center().y - 8.0);
        if let Some(tex) = self.icons.get(&ctx, "app_icon", 16) {
            ui.painter().image(
                tex,
                Rect::from_min_size(icon_pos, vec2(16.0, 16.0)),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        ui.painter().text(
            pos2(bar_rect.min.x + 34.0, bar_rect.center().y),
            egui::Align2::LEFT_CENTER,
            "myCam - Virtual Camera Studio",
            FontId::new(12.0, egui::FontFamily::Proportional),
            Palette::TEXT_SECONDARY,
        );

        let edge_pad = 6.0f32;
        let top_hit = bar_rect.min.y + edge_pad;
        let right_hit = bar_rect.max.x - edge_pad;
        let min_resp = ui.interact(
            Rect::from_min_max(pos2(min_rect.min.x, top_hit), min_rect.max),
            Id::unique("title_min_btn"),
            Sense::click(),
        );
        let max_resp = ui.interact(
            Rect::from_min_max(pos2(max_rect.min.x, top_hit), max_rect.max),
            Id::unique("title_max_btn"),
            Sense::click(),
        );
        let close_resp = ui.interact(
            Rect::from_min_max(pos2(close_rect.min.x, top_hit), pos2(right_hit, close_rect.max.y)),
            Id::unique("title_close_btn"),
            Sense::click(),
        );

        let paint_cap = |rect: Rect, glyph: &str, hovered: bool, is_close: bool| {
            if hovered {
                ui.painter().rect_filled(
                    rect,
                    0.0,
                    if is_close {
                        Palette::CLOSE_HOVER_BG
                    } else {
                        Palette::CAPTION_HOVER_BG
                    },
                );
            }
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                glyph,
                FontId::new(10.0, theme::win_icons_family()),
                Color32::WHITE,
            );
        };

        paint_cap(min_rect, "\u{E921}", min_resp.hovered(), false);
        let max_glyph = if self.is_maximized_state {
            "\u{E923}"
        } else {
            "\u{E922}"
        };
        paint_cap(max_rect, max_glyph, max_resp.hovered(), false);
        paint_cap(close_rect, "\u{E8BB}", close_resp.hovered(), true);

        if min_resp.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        if max_resp.clicked() {
            self.is_maximized_state = !self.is_maximized_state;
            ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized_state));
        }
        if close_resp.clicked() {
            self.save_app_state(None);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        self.audit.widgets.insert(
            "titlebar".into(),
            WidgetAuditRect::capture(bar_rect, true, "myCam - Virtual Camera Studio"),
        );
        self.audit.widgets.insert(
            "titlebar_min_btn".into(),
            WidgetAuditRect::capture(min_rect, true, "Minimize"),
        );
        self.audit.widgets.insert(
            "titlebar_max_btn".into(),
            WidgetAuditRect::capture(max_rect, true, "Maximize"),
        );
        self.audit.widgets.insert(
            "titlebar_close_btn".into(),
            WidgetAuditRect::capture(close_rect, true, "Close"),
        );
    }

    pub fn show_header_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (text, bg, border, fg) = if self.is_live && self.is_output_frozen {
                (
                    "FROZEN",
                    Palette::SURFACE_PRIMARY_BTN,
                    Palette::ACCENT_WHITE,
                    Palette::ACCENT_WHITE,
                )
            } else if self.is_live {
                (
                    "LIVE",
                    Palette::ACCENT_WHITE,
                    Palette::ACCENT_WHITE,
                    Palette::ACCENT_BLACK,
                )
            } else {
                (
                    "OFFLINE",
                    Palette::SURFACE_ALT_BG,
                    Palette::WIDGET_BORDER,
                    Palette::TEXT_DIM,
                )
            };
            let (rect, _) = ui.allocate_exact_size(vec2(78.0, 26.0), Sense::hover());
            ui.painter().rect(
                rect,
                CornerRadius::same(4),
                bg,
                Stroke::new(1.0, border),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                FontId::new(11.0, egui::FontFamily::Proportional),
                fg,
            );
            self.audit.status_badge = text.to_string();
            self.audit.is_live = self.is_live;
            self.audit.is_output_frozen = self.is_output_frozen;
            self.audit.widgets.insert(
                "status_badge".into(),
                WidgetAuditRect::capture(rect, true, text),
            );
        });
    }
}
