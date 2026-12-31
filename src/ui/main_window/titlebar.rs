use eframe::egui::{
    self, Color32, CornerRadius, FontId, Id, Rect, Sense, Stroke, Vec2, ViewportCommand, pos2,
    vec2,
};

use crate::ui::theme::Palette;

use super::MyCamApp;
use super::types::WidgetAuditRect;

/// Width reserved at the top-right for the three 46px caption buttons (`Minimize`, `Maximize`, `Close`).
pub const CAPTION_BUTTONS_WIDTH: f32 = 138.0;
pub const TITLEBAR_HEIGHT: f32 = 32.0;

/// Finds the primary visible top-level `myCam` HWND on the current UI thread.
pub fn find_main_window_hwnd() -> Option<isize> {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumThreadWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongPtrW,
        GetWindowTextLengthW, IsWindowVisible, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };
    use windows_core::BOOL;

    unsafe extern "system" fn find_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || GetWindow(hwnd, GW_OWNER).is_ok() {
                return BOOL(1);
            }
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if (ex_style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0)) != 0
                || GetWindowTextLengthW(hwnd) <= 0
            {
                return BOOL(1);
            }
            let slot = &mut *(lparam.0 as *mut Option<isize>);
            *slot = Some(hwnd.0 as isize);
            BOOL(0)
        }
    }

    let mut found: Option<isize> = None;
    unsafe {
        let tid = GetCurrentThreadId();
        let _ = EnumThreadWindows(
            tid,
            Some(find_proc),
            LPARAM(&raw mut found as isize),
        );
    }
    found
}

pub fn set_window_modal_disabled(hwnd_raw: isize, disabled: bool) {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
    use windows::Win32::UI::WindowsAndMessaging::{BringWindowToTop, SetForegroundWindow};

    if hwnd_raw == 0 {
        return;
    }
    unsafe {
        let hwnd = HWND(hwnd_raw as *mut c_void);
        let _ = EnableWindow(hwnd, !disabled);
        if !disabled {
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

#[derive(Clone, Copy)]
enum CaptionKind {
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn paint_codicon_caption(
    painter: &egui::Painter,
    rect: Rect,
    kind: CaptionKind,
    hovered: bool,
    bg_under: Color32,
) {
    let icon_col = if hovered {
        Color32::WHITE
    } else {
        Color32::from_rgb(0xCC, 0xCC, 0xCC)
    };
    let stroke = Stroke::new(1.0, icon_col);
    // Align center onto pixel grid for razor-sharp 1px horizontal/vertical strokes matching VS Code.
    let cx = rect.center().x.round() + 0.5;
    let cy = rect.center().y.round() + 0.5;

    match kind {
        CaptionKind::Minimize => {
            painter.line_segment([pos2(cx - 5.0, cy), pos2(cx + 5.0, cy)], stroke);
        }
        CaptionKind::Maximize => {
            let box_rect = Rect::from_min_max(pos2(cx - 5.0, cy - 5.0), pos2(cx + 4.0, cy + 4.0));
            painter.rect_stroke(
                box_rect,
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        CaptionKind::Restore => {
            // Back window frame peeking top and right (+2px up/right), matching VS Code/Antigravity restore icon.
            let back_rect = Rect::from_min_max(pos2(cx - 3.0, cy - 5.0), pos2(cx + 4.0, cy + 2.0));
            painter.rect_stroke(
                back_rect,
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Middle,
            );
            // Front window frame filled behind so back lines are occluded cleanly.
            let front_rect =
                Rect::from_min_max(pos2(cx - 5.0, cy - 3.0), pos2(cx + 2.0, cy + 4.0));
            painter.rect_filled(front_rect, CornerRadius::same(1), bg_under);
            painter.rect_stroke(
                front_rect,
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        CaptionKind::Close => {
            let stroke_x = Stroke::new(1.15, icon_col);
            painter.line_segment(
                [pos2(cx - 5.0, cy - 5.0), pos2(cx + 4.0, cy + 4.0)],
                stroke_x,
            );
            painter.line_segment(
                [pos2(cx + 4.0, cy - 5.0), pos2(cx - 5.0, cy + 4.0)],
                stroke_x,
            );
        }
    }
}

impl MyCamApp {
    pub fn show_titlebar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let full_w = ui.available_width();
        let (bar_rect, bar_resp) =
            ui.allocate_exact_size(Vec2::new(full_w, TITLEBAR_HEIGHT), Sense::click_and_drag());

        ui.painter().rect_filled(bar_rect, 0.0, Palette::TITLEBAR_BG);
        ui.painter().line_segment(
            [
                pos2(bar_rect.min.x, bar_rect.max.y),
                pos2(bar_rect.max.x, bar_rect.max.y),
            ],
            Stroke::new(1.0, Palette::TITLEBAR_BORDER),
        );

        let btn_w = 46.0f32;
        let btn_h = TITLEBAR_HEIGHT;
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
            pos2(bar_rect.min.x + 6.0, bar_rect.min.y + 4.0),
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

        // Full button rectangles right up to the top-right window corner (Fitts's law).
        let min_resp = ui.interact(min_rect, Id::unique("title_min_btn"), Sense::click());
        let max_resp = ui.interact(max_rect, Id::unique("title_max_btn"), Sense::click());
        let close_resp = ui.interact(close_rect, Id::unique("title_close_btn"), Sense::click());

        let paint_cap = |rect: Rect, kind: CaptionKind, hovered: bool, is_close: bool| {
            let bg = if hovered {
                if is_close {
                    Palette::CLOSE_HOVER_BG
                } else {
                    Color32::from_rgb(0x24, 0x24, 0x24)
                }
            } else {
                Palette::TITLEBAR_BG
            };
            if hovered {
                ui.painter().rect_filled(rect, 0.0, bg);
            }
            paint_codicon_caption(ui.painter(), rect, kind, hovered, bg);
        };

        paint_cap(min_rect, CaptionKind::Minimize, min_resp.hovered(), false);
        paint_cap(
            max_rect,
            if self.is_maximized_state {
                CaptionKind::Restore
            } else {
                CaptionKind::Maximize
            },
            max_resp.hovered(),
            false,
        );
        paint_cap(close_rect, CaptionKind::Close, close_resp.hovered(), true);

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
