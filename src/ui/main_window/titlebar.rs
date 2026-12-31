use eframe::egui::{self, CornerRadius, FontId, Sense, Stroke, vec2};

use crate::ui::theme::Palette;

use super::MyCamApp;
use super::types::WidgetAuditRect;

/// Applies native OS dark titlebar theming where supported (Win32 DWM `#000000` caption on Windows;
/// macOS and Linux rely on the OS compositor's dark theme and native titlebar buttons).
#[cfg(target_os = "windows")]
pub fn apply_native_dark_titlebar() {
    use std::ffi::c_void;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DwmSetWindowAttribute,
    };
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumThreadWindows, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetWindow, GetWindowLongPtrW,
        GetWindowTextLengthW, IsWindowVisible, WS_CAPTION, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };
    use windows_core::BOOL;

    unsafe extern "system" fn enum_proc(hwnd: HWND, _lparam: LPARAM) -> BOOL {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || GetWindow(hwnd, GW_OWNER).is_ok() {
                return BOOL(1);
            }
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            if (ex_style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0)) != 0
                || (style & WS_CAPTION.0) != WS_CAPTION.0
                || GetWindowTextLengthW(hwnd) <= 0
            {
                return BOOL(1);
            }

            let dark_mode: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&raw const dark_mode).cast::<c_void>(),
                std::mem::size_of::<i32>() as u32,
            );
            // COLORREF is 0x00BBGGRR: #000000 caption, #C8C8C8 title text, #141414 border
            let caption_color: u32 = 0x0000_0000;
            let text_color: u32 = 0x00C8_C8C8;
            let border_color: u32 = 0x0014_1414;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR,
                (&raw const caption_color).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_TEXT_COLOR,
                (&raw const text_color).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                (&raw const border_color).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
            BOOL(1)
        }
    }

    unsafe {
        let tid = GetCurrentThreadId();
        let _ = EnumThreadWindows(tid, Some(enum_proc), LPARAM(0));
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_native_dark_titlebar() {}

impl MyCamApp {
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
