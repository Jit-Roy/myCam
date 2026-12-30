use std::ffi::c_void;
use std::sync::atomic::Ordering;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, FillRect, HDC, PAINTSTRUCT, ScreenToClient, SetBkColor, SetTextColor,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GWLP_USERDATA, GetClientRect, GetWindowLongPtrW, HTCAPTION, IsZoomed,
    PostMessageW, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOZORDER, SetWindowPos, ShowWindow, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLOREDIT,
    WM_DESTROY, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_NCHITTEST, WM_PAINT, WM_SIZE,
};

use super::interact::WM_APP_CMD;
use super::webview_host::{WebViewHostState, layout_host_children, process_pending_cmds};

pub const IDC_ADDR_EDIT: usize = 101;
pub const IDC_RELOAD_BTN: usize = 102;
pub const IDC_MIN_BTN: usize = 103;
pub const IDC_MAX_BTN: usize = 104;
pub const IDC_CLOSE_BTN: usize = 105;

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
            WM_APP_CMD if !state_ptr.is_null() => {
                process_pending_cmds(state_ptr);
                LRESULT(0)
            }
            WM_SIZE if !state_ptr.is_null() => {
                layout_host_children(state_ptr);
                LRESULT(0)
            }
            WM_CLOSE if !state_ptr.is_null() => {
                let st = &mut *state_ptr;
                st.interactive_visible = false;
                st.interact_open_flag.store(false, Ordering::Relaxed);
                let _ = SetWindowPos(
                    st.hwnd,
                    None,
                    -16000,
                    -16000,
                    st.render_w.max(100),
                    st.render_h.max(100),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                let _ = ShowWindow(st.hwnd, SW_SHOWNOACTIVATE);
                layout_host_children(state_ptr);
                LRESULT(0)
            }
            WM_DESTROY => LRESULT(0),
            WM_ERASEBKGND => LRESULT(1),
            WM_CTLCOLOREDIT if !state_ptr.is_null() => {
                let hdc = HDC(wparam.0 as *mut c_void);
                SetTextColor(hdc, COLORREF(0x00F0_F0F0));
                SetBkColor(hdc, COLORREF(0x0014_1414));
                LRESULT((*state_ptr).input_brush.0 as isize)
            }
            WM_PAINT if !state_ptr.is_null() => {
                let st = &*state_ptr;
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let _ = FillRect(hdc, &rc, st.dark_brush);
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_COMMAND if !state_ptr.is_null() => {
                let cid = (wparam.0 & 0xFFFF) as usize;
                let st = &mut *state_ptr;
                match cid {
                    IDC_RELOAD_BTN => {
                        if let Some(ref wv) = st.webview {
                            let _ = wv.Reload();
                        }
                    }
                    IDC_MIN_BTN => {
                        let _ = ShowWindow(hwnd, SW_MINIMIZE);
                    }
                    IDC_MAX_BTN => {
                        let is_max = IsZoomed(hwnd).as_bool();
                        let _ = ShowWindow(hwnd, if is_max { SW_RESTORE } else { SW_MAXIMIZE });
                    }
                    IDC_CLOSE_BTN => {
                        let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_NCHITTEST => {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let mut pt = windows::Win32::Foundation::POINT { x, y };
                let _ = ScreenToClient(hwnd, &mut pt);
                if pt.y >= 0 && pt.y <= 32 {
                    return LRESULT(HTCAPTION as isize);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_GETMINMAXINFO => DefWindowProcW(hwnd, msg, wparam, lparam),
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
