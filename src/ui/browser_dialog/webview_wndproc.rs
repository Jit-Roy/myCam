use std::ffi::c_void;
use std::sync::atomic::Ordering;

use webview2_com::pwstr_from_str;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BACKGROUND_MODE, BLACK_BRUSH, BeginPaint, CreatePen, CreateSolidBrush, DT_CENTER,
    DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW,
    EndPaint, FillRect, FrameRect, GetMonitorInfoW, GetStockObject, HBRUSH, HDC, HGDIOBJ,
    InvalidateRect, LineTo, MONITOR_DEFAULTTONEAREST, MONITORINFO, MoveToEx, MonitorFromRect,
    PAINTSTRUCT, PS_SOLID, RoundRect, ScreenToClient, SelectObject, SetBkColor, SetBkMode,
    SetTextColor, TRANSPARENT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DefWindowProcW, GWLP_USERDATA, GetClientRect, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION,
    HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, IDC_ARROW, IsZoomed, LoadCursorW,
    NCCALCSIZE_PARAMS, PostMessageW, SC_MINIMIZE, SW_MAXIMIZE, SW_RESTORE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOCOPYBITS, SWP_NOZORDER, SetCursor, SetWindowPos, ShowWindow, WM_CHAR,
    WM_CLOSE, WM_CREATE, WM_CTLCOLOREDIT, WM_DESTROY, WM_ERASEBKGND, WM_GETMINMAXINFO,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOVE, WM_NCACTIVATE, WM_NCCALCSIZE,
    WM_NCHITTEST, WM_NCPAINT, WM_PAINT, WM_SETCURSOR, WM_SIZE, WM_SYSCOMMAND, WM_TIMER, WNDPROC,
};
use windows_core::PCWSTR;

use super::interact::{IDT_ACK_TIMER, IDT_METER_TIMER, WM_APP_ACK, WM_APP_CMD};
use super::poll_webview_audio_meter;
use super::webview_host::{
    WebViewHostState, addr_bar_outer_rect, flush_screencast_ack, header_button_rects,
    layout_host_children, process_pending_cmds, release_interact_owner_link, sync_screencast_state,
};
use super::TITLEBAR_H;

pub const IDC_ADDR_EDIT: usize = 101;
pub const IDC_RELOAD_BTN: usize = 102;
pub const IDC_MAX_BTN: usize = 104;
pub const IDC_CLOSE_BTN: usize = 105;

const WM_MOUSELEAVE: u32 = 0x02A3;

fn pt_in_rect(rc: RECT, x: i32, y: i32) -> bool {
    x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom
}

fn hit_header_button(cw: i32, x: i32, y: i32) -> usize {
    let (reload_rc, max_rc, close_rc) = header_button_rects(cw);
    if pt_in_rect(close_rc, x, y) {
        IDC_CLOSE_BTN
    } else if pt_in_rect(max_rc, x, y) {
        IDC_MAX_BTN
    } else if pt_in_rect(reload_rc, x, y) {
        IDC_RELOAD_BTN
    } else {
        0
    }
}

pub unsafe extern "system" fn addr_edit_subclass(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        let orig_raw = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        let orig_proc: WNDPROC = if orig_raw != 0 {
            Some(std::mem::transmute::<
                isize,
                unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
            >(orig_raw))
        } else {
            None
        };

        if msg == WM_ERASEBKGND {
            let hdc = HDC(wparam.0 as *mut c_void);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let br = CreateSolidBrush(COLORREF(0x0008_0808));
            let _ = FillRect(hdc, &rc, br);
            let _ = DeleteObject(br.into());
            return LRESULT(1);
        }

        if msg == WM_KEYDOWN && wparam.0 == VK_RETURN.0 as usize {
            if let Ok(parent) = windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd) {
                let state_ptr = GetWindowLongPtrW(parent, GWLP_USERDATA) as *mut WebViewHostState;
                if !state_ptr.is_null() {
                    let st = &mut *state_ptr;
                    let len = GetWindowTextLengthW(hwnd);
                    if len > 0 {
                        let mut buf = vec![0u16; (len as usize) + 1];
                        let copied = GetWindowTextW(hwnd, &mut buf);
                        let mut url = String::from_utf16_lossy(&buf[..copied as usize])
                            .trim()
                            .to_string();
                        if !url.is_empty() {
                            if !url.contains("://")
                                && !url.starts_with("file://")
                                && !url.starts_with("about:")
                            {
                                url = format!("https://{url}");
                            }
                            st.url = url.clone();
                            if let Some(ref wv) = st.webview {
                                let w = pwstr_from_str(&url);
                                let _ = wv.Navigate(PCWSTR(w.as_ptr()));
                            }
                        }
                    }
                }
            }
            return LRESULT(0);
        }
        if msg == WM_CHAR && wparam.0 == VK_RETURN.0 as usize {
            return LRESULT(0);
        }

        CallWindowProcW(orig_proc, hwnd, msg, wparam, lparam)
    }
}

unsafe fn paint_header_button(
    hdc: HDC,
    st: &WebViewHostState,
    cid: usize,
    rc: RECT,
) {
    unsafe {
        let hovered = st.hovered_btn == cid;
        let pressed = st.pressed_btn == cid;
        let is_close = cid == IDC_CLOSE_BTN;
        let is_reload = cid == IDC_RELOAD_BTN;

        let bg_rgb: u32 = if is_close {
            if pressed {
                0x001E_10C4 // #c4101e
            } else if hovered {
                0x0023_11E8 // #e81123
            } else {
                0x0000_0000
            }
        } else if is_reload {
            if pressed {
                0x0012_1212
            } else if hovered {
                0x0028_2828
            } else {
                0x001A_1A1A
            }
        } else if pressed {
            0x0016_1616
        } else if hovered {
            0x0024_2424
        } else {
            0x0000_0000
        };

        let bg_brush = CreateSolidBrush(COLORREF(bg_rgb));
        if is_reload {
            let border_col = if hovered { 0x0044_4444 } else { 0x0030_3030 };
            let pen = CreatePen(PS_SOLID, 1, COLORREF(border_col));
            let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
            let old_br = SelectObject(hdc, HGDIOBJ(bg_brush.0));
            let _ = RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, 6, 6);
            SelectObject(hdc, old_br);
            SelectObject(hdc, old_pen);
            let _ = DeleteObject(pen.into());
        } else {
            let _ = FillRect(hdc, &rc, bg_brush);
        }
        let _ = DeleteObject(bg_brush.into());

        let old_bk = SetBkMode(hdc, TRANSPARENT);
        let old_tc = SetTextColor(
            hdc,
            COLORREF(if hovered { 0x00FF_FFFF } else { 0x00CC_CCCC }),
        );
        if is_reload {
            let old_font = SelectObject(hdc, HGDIOBJ(st.ui_bold_font.0));
            let mut wide: Vec<u16> = "Reload".encode_utf16().collect();
            let mut text_rc = rc;
            let _ = DrawTextW(
                hdc,
                &mut wide,
                &mut text_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(hdc, old_font);
        } else {
            let icon_col = if hovered {
                COLORREF(0x00FF_FFFF)
            } else {
                COLORREF(0x00CC_CCCC)
            };
            let pen = CreatePen(PS_SOLID, 1, icon_col);
            let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
            let cx = (rc.left + rc.right) / 2;
            let cy = (rc.top + rc.bottom) / 2;
            if is_close {
                let _ = MoveToEx(hdc, cx - 4, cy - 4, None);
                let _ = LineTo(hdc, cx + 5, cy + 5);
                let _ = MoveToEx(hdc, cx + 4, cy - 4, None);
                let _ = LineTo(hdc, cx - 5, cy + 5);
            } else if IsZoomed(st.hwnd).as_bool() {
                // VS Code / Antigravity crisp Restore icon (two overlapping squares)
                let back_pen = CreatePen(PS_SOLID, 1, icon_col);
                let _ = SelectObject(hdc, HGDIOBJ(back_pen.0));
                let _ = MoveToEx(hdc, cx - 2, cy - 4, None);
                let _ = LineTo(hdc, cx + 4, cy - 4);
                let _ = LineTo(hdc, cx + 4, cy + 2);
                let _ = SelectObject(hdc, HGDIOBJ(pen.0));
                let _ = DeleteObject(back_pen.into());

                let _ = MoveToEx(hdc, cx - 4, cy - 2, None);
                let _ = LineTo(hdc, cx + 2, cy - 2);
                let _ = LineTo(hdc, cx + 2, cy + 4);
                let _ = LineTo(hdc, cx - 4, cy + 4);
                let _ = LineTo(hdc, cx - 4, cy - 2);
            } else {
                // VS Code / Antigravity crisp Maximize square
                let _ = MoveToEx(hdc, cx - 4, cy - 4, None);
                let _ = LineTo(hdc, cx + 4, cy - 4);
                let _ = LineTo(hdc, cx + 4, cy + 4);
                let _ = LineTo(hdc, cx - 4, cy + 4);
                let _ = LineTo(hdc, cx - 4, cy - 4);
            }
            SelectObject(hdc, old_pen);
            let _ = DeleteObject(pen.into());
        }
        SetTextColor(hdc, old_tc);
        SetBkMode(hdc, BACKGROUND_MODE(old_bk as u32));
    }
}

pub unsafe extern "system" fn webview_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        let raw_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        let state_ptr = raw_ptr as *mut WebViewHostState;

        match msg {
            WM_CREATE => LRESULT(0),
            WM_NCCALCSIZE => {
                // Remove standard Windows titlebar & thick frame so client area covers the whole window cleanly.
                if wparam.0 != 0 {
                    let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                    if IsZoomed(hwnd).as_bool() {
                        let monitor =
                            MonitorFromRect(&params.rgrc[0], MONITOR_DEFAULTTONEAREST);
                        let mut mi = MONITORINFO {
                            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                            ..Default::default()
                        };
                        if GetMonitorInfoW(monitor, &mut mi).as_bool() {
                            params.rgrc[0] = mi.rcWork;
                        }
                    }
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_NCACTIVATE => LRESULT(1),
            WM_NCPAINT => LRESULT(0),
            WM_MOVE if !state_ptr.is_null() => {
                let st = &*state_ptr;
                if st.interactive_visible
                    && let Some(ref ctrl) = st.controller
                {
                    let _ = ctrl.NotifyParentWindowPositionChanged();
                }
                LRESULT(0)
            }
            WM_SETCURSOR if !state_ptr.is_null() => {
                let target = HWND(wparam.0 as *mut c_void);
                let hit = (lparam.0 & 0xFFFF) as u16 as i32;
                if hit == HTCLIENT as i32 && target == hwnd {
                    if let Ok(cur) = LoadCursorW(None, IDC_ARROW) {
                        let _ = SetCursor(Some(cur));
                    }
                    return LRESULT(1);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_APP_CMD if !state_ptr.is_null() => {
                process_pending_cmds(state_ptr);
                LRESULT(0)
            }
            WM_APP_ACK if !state_ptr.is_null() => {
                flush_screencast_ack(state_ptr);
                LRESULT(0)
            }
            WM_TIMER if !state_ptr.is_null() && wparam.0 == IDT_ACK_TIMER => {
                flush_screencast_ack(state_ptr);
                LRESULT(0)
            }
            WM_TIMER if !state_ptr.is_null() && wparam.0 == IDT_METER_TIMER => {
                poll_webview_audio_meter(state_ptr);
                LRESULT(0)
            }
            WM_SIZE if !state_ptr.is_null() => {
                layout_host_children(state_ptr);
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_CLOSE if !state_ptr.is_null() => {
                let st = &mut *state_ptr;
                st.interactive_visible = false;
                st.hovered_btn = 0;
                st.pressed_btn = 0;
                st.interact_open_flag.store(false, Ordering::Release);
                if IsZoomed(st.hwnd).as_bool() {
                    let _ = ShowWindow(st.hwnd, SW_RESTORE);
                }
                let _ = SetWindowPos(
                    st.hwnd,
                    None,
                    -16000,
                    -16000,
                    st.render_w.max(100),
                    st.render_h.max(100),
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS,
                );
                let _ = ShowWindow(st.hwnd, SW_SHOWNOACTIVATE);
                release_interact_owner_link(st);
                layout_host_children(state_ptr);
                if let Some(ref ctrl) = st.controller {
                    let _ = ctrl.NotifyParentWindowPositionChanged();
                }
                sync_screencast_state(st, true);
                LRESULT(0)
            }
            WM_SYSCOMMAND if (wparam.0 & 0xFFF0) == SC_MINIMIZE as usize => LRESULT(0),
            WM_DESTROY => LRESULT(0),
            WM_ERASEBKGND => {
                let hdc = HDC(wparam.0 as *mut c_void);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                if !state_ptr.is_null() {
                    let st = &*state_ptr;
                    if st.interactive_visible {
                        let top_rc = RECT {
                            left: rc.left,
                            top: rc.top,
                            right: rc.right,
                            bottom: TITLEBAR_H.min(rc.bottom),
                        };
                        let _ = FillRect(hdc, &top_rc, st.dark_brush);
                        if rc.bottom > TITLEBAR_H {
                            let body_rc = RECT {
                                left: rc.left,
                                top: TITLEBAR_H,
                                right: rc.right,
                                bottom: rc.bottom,
                            };
                            let _ = FillRect(hdc, &body_rc, st.body_brush);
                        }
                    } else {
                        let _ = FillRect(hdc, &rc, st.body_brush);
                    }
                } else {
                    let black = HBRUSH(GetStockObject(BLACK_BRUSH).0);
                    let _ = FillRect(hdc, &rc, black);
                }
                LRESULT(1)
            }
            WM_CTLCOLOREDIT if !state_ptr.is_null() => {
                let hdc = HDC(wparam.0 as *mut c_void);
                SetTextColor(hdc, COLORREF(0x00E0_E0E0));
                SetBkColor(hdc, COLORREF(0x0008_0808));
                LRESULT((*state_ptr).input_brush.0 as isize)
            }
            WM_MOUSEMOVE if !state_ptr.is_null() => {
                let st = &mut *state_ptr;
                if st.interactive_visible {
                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    let hit = hit_header_button(rc.right - rc.left, x, y);
                    if st.hovered_btn != hit {
                        st.hovered_btn = hit;
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        let _ = TrackMouseEvent(&mut tme);
                        let bar_rc = RECT {
                            left: 0,
                            top: 0,
                            right: rc.right,
                            bottom: TITLEBAR_H,
                        };
                        let _ = InvalidateRect(Some(hwnd), Some(&bar_rc), false);
                    }
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE if !state_ptr.is_null() => {
                let st = &mut *state_ptr;
                if st.hovered_btn != 0 || st.pressed_btn != 0 {
                    st.hovered_btn = 0;
                    st.pressed_btn = 0;
                    let bar_rc = RECT {
                        left: 0,
                        top: 0,
                        right: 4096,
                        bottom: TITLEBAR_H,
                    };
                    let _ = InvalidateRect(Some(hwnd), Some(&bar_rc), false);
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN if !state_ptr.is_null() => {
                let st = &mut *state_ptr;
                if st.interactive_visible {
                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    let hit = hit_header_button(rc.right - rc.left, x, y);
                    if hit != 0 {
                        st.pressed_btn = hit;
                        let bar_rc = RECT {
                            left: 0,
                            top: 0,
                            right: rc.right,
                            bottom: TITLEBAR_H,
                        };
                        let _ = InvalidateRect(Some(hwnd), Some(&bar_rc), false);
                        return LRESULT(0);
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_LBUTTONUP if !state_ptr.is_null() => {
                let st = &mut *state_ptr;
                if st.interactive_visible {
                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    let hit = hit_header_button(rc.right - rc.left, x, y);
                    let was_pressed = st.pressed_btn;
                    st.pressed_btn = 0;
                    let bar_rc = RECT {
                        left: 0,
                        top: 0,
                        right: rc.right,
                        bottom: TITLEBAR_H,
                    };
                    let _ = InvalidateRect(Some(hwnd), Some(&bar_rc), false);

                    if was_pressed != 0 && was_pressed == hit {
                        match hit {
                            IDC_RELOAD_BTN => {
                                if let Some(ref wv) = st.webview {
                                    let _ = wv.Reload();
                                }
                            }
                            IDC_MAX_BTN => {
                                let is_max = IsZoomed(hwnd).as_bool();
                                let _ = ShowWindow(hwnd, if is_max { SW_RESTORE } else { SW_MAXIMIZE });
                                let _ = InvalidateRect(Some(hwnd), Some(&bar_rc), false);
                            }
                            IDC_CLOSE_BTN => {
                                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                            }
                            _ => {}
                        }
                        return LRESULT(0);
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_PAINT if !state_ptr.is_null() => {
                let st = &*state_ptr;
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);

                let _ = FillRect(hdc, &rc, st.body_brush);

                if st.interactive_visible {
                    let cw = rc.right - rc.left;
                    let bar_rc = RECT {
                        left: rc.left,
                        top: rc.top,
                        right: rc.right,
                        bottom: TITLEBAR_H,
                    };
                    let _ = FillRect(hdc, &bar_rc, st.dark_brush);

                    // 1px bottom titlebar border (#1c1c1c)
                    let div_pen = CreatePen(PS_SOLID, 1, COLORREF(0x001C_1C1C));
                    let old_pen = SelectObject(hdc, HGDIOBJ(div_pen.0));
                    let _ = MoveToEx(hdc, rc.left, TITLEBAR_H - 1, None);
                    let _ = LineTo(hdc, rc.right, TITLEBAR_H - 1);
                    SelectObject(hdc, old_pen);
                    let _ = DeleteObject(div_pen.into());

                    // Title text ("Interact: <name>")
                    let old_bk = SetBkMode(hdc, TRANSPARENT);
                    let old_tc = SetTextColor(hdc, COLORREF(0x00FF_FFFF));
                    let old_font = SelectObject(hdc, HGDIOBJ(st.ui_bold_font.0));
                    let title_text = format!("Interact: {}", st.name);
                    let mut wide_title: Vec<u16> = title_text.encode_utf16().collect();
                    let mut title_rc = RECT {
                        left: 12,
                        top: 0,
                        right: 196,
                        bottom: TITLEBAR_H - 1,
                    };
                    let _ = DrawTextW(
                        hdc,
                        &mut wide_title,
                        &mut title_rc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                    SelectObject(hdc, old_font);
                    SetTextColor(hdc, old_tc);
                    SetBkMode(hdc, BACKGROUND_MODE(old_bk as u32));

                    // Rounded dark address bar frame (#080808 fill, 1px #282828 border)
                    let addr_outer = addr_bar_outer_rect(cw);
                    let ab_pen = CreatePen(PS_SOLID, 1, COLORREF(0x0028_2828));
                    let old_pen = SelectObject(hdc, HGDIOBJ(ab_pen.0));
                    let old_br = SelectObject(hdc, HGDIOBJ(st.input_brush.0));
                    let _ = RoundRect(
                        hdc,
                        addr_outer.left,
                        addr_outer.top,
                        addr_outer.right,
                        addr_outer.bottom,
                        6,
                        6,
                    );
                    SelectObject(hdc, old_br);
                    SelectObject(hdc, old_pen);
                    let _ = DeleteObject(ab_pen.into());

                    // Custom Obsidian Reload + Caption Buttons
                    let (reload_rc, max_rc, close_rc) = header_button_rects(cw);
                    paint_header_button(hdc, st, IDC_RELOAD_BTN, reload_rc);
                    paint_header_button(hdc, st, IDC_MAX_BTN, max_rc);
                    paint_header_button(hdc, st, IDC_CLOSE_BTN, close_rc);

                    // 1px outer frame border (#222222)
                    let _ = FrameRect(hdc, &rc, st.border_brush);
                }

                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_NCHITTEST if !state_ptr.is_null() => {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let mut pt = POINT { x, y };
                let _ = ScreenToClient(hwnd, &mut pt);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let cw = rc.right - rc.left;

                if pt.y >= 0 && pt.y < TITLEBAR_H && hit_header_button(cw, pt.x, pt.y) != 0 {
                    return LRESULT(HTCLIENT as isize);
                }

                let border = 6;
                let on_left = pt.x < border;
                let on_right = pt.x >= rc.right - border;
                let on_top = pt.y < border;
                let on_bottom = pt.y >= rc.bottom - border;

                if !IsZoomed(hwnd).as_bool() {
                    if on_top && on_left {
                        return LRESULT(HTTOPLEFT as isize);
                    }
                    if on_top && on_right {
                        return LRESULT(HTTOPRIGHT as isize);
                    }
                    if on_bottom && on_left {
                        return LRESULT(HTBOTTOMLEFT as isize);
                    }
                    if on_bottom && on_right {
                        return LRESULT(HTBOTTOMRIGHT as isize);
                    }
                    if on_left {
                        return LRESULT(HTLEFT as isize);
                    }
                    if on_right {
                        return LRESULT(HTRIGHT as isize);
                    }
                    if on_top {
                        return LRESULT(HTTOP as isize);
                    }
                    if on_bottom {
                        return LRESULT(HTBOTTOM as isize);
                    }
                }
                if pt.y >= 0 && pt.y < TITLEBAR_H {
                    return LRESULT(HTCAPTION as isize);
                }
                LRESULT(HTCLIENT as isize)
            }
            WM_GETMINMAXINFO => DefWindowProcW(hwnd, msg, wparam, lparam),
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
