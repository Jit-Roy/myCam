use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};

use base64::Engine as _;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_COLOR, COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC,
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2, ICoreWebView2Controller,
    ICoreWebView2Controller2, ICoreWebView2DevToolsProtocolEventReceivedEventArgs,
    ICoreWebView2Environment, ICoreWebView2NavigationCompletedEventArgs, ICoreWebView2_8,
};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DevToolsProtocolEventReceivedEventHandler,
    ExecuteScriptCompletedHandler, NavigationCompletedEventHandler, pwstr_from_str, take_pwstr,
};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DWM_WINDOW_CORNER_PREFERENCE, DWMWA_BORDER_COLOR, DWMWA_CLOAK,
    DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH,
    DEFAULT_QUALITY, DeleteObject, FF_DONTCARE, FW_BOLD, FW_NORMAL, HBRUSH, HFONT,
    OUT_DEFAULT_PRECIS, RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, RDW_UPDATENOW, RedrawWindow,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, CreateWindowExW, DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL,
    GWLP_USERDATA, GWLP_WNDPROC, GetClientRect, GetMessageW, GetSystemMetrics, HWND_NOTOPMOST,
    HWND_TOP, HWND_TOPMOST, IsIconic, IsZoomed, LoadCursorW, MSG, PostQuitMessage, RegisterClassW,
    SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowCursor, ShowWindow, TranslateMessage,
    WINDOW_STYLE, WM_SETFONT, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_THICKFRAME,
};
use windows_core::{HSTRING, Interface, PCWSTR};

use crate::core::media_item::FrameBuffer;

use super::interact::BrowserCmd;
use super::webview_wndproc::{IDC_ADDR_EDIT, addr_edit_subclass, webview_wndproc};
use super::{AUDIO_ROUTER_SHIM_TEMPLATE, DEFAULT_CSS};

pub const TITLEBAR_H: i32 = 38;

pub fn addr_bar_outer_rect(cw: i32) -> RECT {
    let left = 204;
    let right = (cw - 210).max(left + 80);
    RECT {
        left,
        top: 6,
        right,
        bottom: 32,
    }
}

pub fn header_button_rects(cw: i32) -> (RECT, RECT, RECT, RECT) {
    let addr_outer = addr_bar_outer_rect(cw);
    let reload_rc = RECT {
        left: addr_outer.right + 8,
        top: 6,
        right: addr_outer.right + 72,
        bottom: 32,
    };
    let cap_w = 42;
    let cap_h = TITLEBAR_H - 2;
    let min_rc = RECT {
        left: cw - cap_w * 3 - 1,
        top: 1,
        right: cw - cap_w * 2 - 1,
        bottom: 1 + cap_h,
    };
    let max_rc = RECT {
        left: cw - cap_w * 2 - 1,
        top: 1,
        right: cw - cap_w - 1,
        bottom: 1 + cap_h,
    };
    let close_rc = RECT {
        left: cw - cap_w - 1,
        top: 1,
        right: cw - 1,
        bottom: 1 + cap_h,
    };
    (reload_rc, min_rc, max_rc, close_rc)
}

pub struct WebViewHostState {
    pub name: String,
    pub url: String,
    pub render_w: i32,
    pub render_h: i32,
    pub custom_css: String,
    pub audio_device_name: String,
    pub muted: bool,
    pub interactive_visible: bool,
    pub hovered_btn: usize,
    pub pressed_btn: usize,

    pub hwnd: HWND,
    pub addr_hwnd: HWND,
    pub dark_brush: HBRUSH,
    pub body_brush: HBRUSH,
    pub input_brush: HBRUSH,
    pub border_brush: HBRUSH,
    pub ui_font: HFONT,
    pub ui_bold_font: HFONT,
    pub icon_font: HFONT,

    pub cmd_rx: mpsc::Receiver<BrowserCmd>,
    pub latest_frame: Arc<Mutex<Option<FrameBuffer>>>,
    pub navigated_url: Arc<Mutex<Option<String>>>,
    pub screencast_active_flag: Arc<AtomicBool>,
    pub interact_open_flag: Arc<AtomicBool>,
    pub decode_slot: Arc<(Mutex<Option<String>>, Condvar)>,
    pub decode_stop: Arc<AtomicBool>,

    pub controller: Option<ICoreWebView2Controller>,
    pub webview: Option<ICoreWebView2>,
}

fn extract_session_id(json: &str) -> Option<i64> {
    let key = "\"sessionId\"";
    let pos = json.rfind(key).or_else(|| json.find(key))?;
    let rest = json[pos + key.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let digits: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    digits.parse::<i64>().ok()
}

pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn build_css_js(css: &str) -> String {
    let encoded = serde_json::to_string(css).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        "(function(){{let s=document.getElementById('__mycam_css');if(!s){{s=document.createElement('style');s.id='__mycam_css';(document.head||document.documentElement).appendChild(s);}}s.textContent={encoded};}})();"
    )
}

fn build_audio_js(device_desc: &str, muted: bool) -> String {
    let escaped = device_desc.replace('\\', "\\\\").replace('"', "\\\"");
    AUDIO_ROUTER_SHIM_TEMPLATE
        .replace("__SINK_ID__", "")
        .replace("__TARGET_LABEL__", &escaped)
        .replace("__MUTED__", if muted { "true" } else { "false" })
}

#[allow(clippy::too_many_arguments)]
pub fn run_webview_thread(
    name: String,
    url: String,
    render_w: i32,
    render_h: i32,
    audio_device_name: Option<String>,
    cmd_rx: mpsc::Receiver<BrowserCmd>,
    latest_frame: Arc<Mutex<Option<FrameBuffer>>>,
    navigated_url: Arc<Mutex<Option<String>>>,
    screencast_active_flag: Arc<AtomicBool>,
    interact_open_flag: Arc<AtomicBool>,
    thread_hwnd: Arc<Mutex<Option<isize>>>,
) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        let hinstance: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let class_name = to_wide_null("myCamWebViewHost");

        let dark_brush = CreateSolidBrush(COLORREF(0x0000_0000));
        let body_brush = CreateSolidBrush(COLORREF(0x000C_0C0C));
        let input_brush = CreateSolidBrush(COLORREF(0x0008_0808));
        let border_brush = CreateSolidBrush(COLORREF(0x0022_2222));

        let wc = WNDCLASSW {
            lpfnWndProc: Some(webview_wndproc),
            hInstance: hinstance,
            hbrBackground: dark_brush,
            hCursor: LoadCursorW(None, windows::Win32::UI::WindowsAndMessaging::IDC_ARROW)
                .unwrap_or_default(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let make_font = |face: &str, h: i32, weight: i32| {
            let wf = to_wide_null(face);
            CreateFontW(
                h,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                DEFAULT_QUALITY,
                (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                PCWSTR(wf.as_ptr()),
            )
        };
        let ui_font = make_font("Times New Roman", 15, FW_NORMAL.0 as i32);
        let ui_bold_font = make_font("Times New Roman", 15, FW_BOLD.0 as i32);
        let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
        let has_fluent = std::path::Path::new(&win_dir)
            .join("Fonts")
            .join("SegoeIcons.ttf")
            .is_file();
        let icon_font = make_font(
            if has_fluent {
                "Segoe Fluent Icons"
            } else {
                "Segoe MDL2 Assets"
            },
            13,
            FW_NORMAL.0 as i32,
        );

        let title = to_wide_null(&format!("Interact - {name}"));
        let hwnd = match CreateWindowExW(
            WS_EX_TOOLWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            -16000,
            -16000,
            render_w.clamp(640, 960),
            render_h.clamp(420, 620) + TITLEBAR_H,
            None,
            None,
            Some(hinstance),
            None,
        ) {
            Ok(h) => h,
            Err(_) => {
                let _ = DeleteObject(dark_brush.into());
                let _ = DeleteObject(body_brush.into());
                let _ = DeleteObject(input_brush.into());
                let _ = DeleteObject(border_brush.into());
                let _ = DeleteObject(ui_font.into());
                let _ = DeleteObject(ui_bold_font.into());
                let _ = DeleteObject(icon_font.into());
                CoUninitialize();
                return;
            }
        };

        // Enable Windows 11 dark frame, 1px #222222 border, rounded corners, and disable DWM transition flash.
        // Do NOT call DwmExtendFrameIntoClientArea here (it causes DWM to draw a white top caption bar).
        let dark_val: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark_val).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let no_trans: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&raw const no_trans).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let border_col: u32 = 0x0022_2222;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&raw const border_col).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let corner: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner).cast(),
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );

        if let Ok(mut guard) = thread_hwnd.lock() {
            *guard = Some(hwnd.0 as isize);
        }

        let edit_class = to_wide_null("EDIT");
        let addr_w = to_wide_null(&url);
        let addr_hwnd = CreateWindowExW(
            Default::default(),
            PCWSTR(edit_class.as_ptr()),
            PCWSTR(addr_w.as_ptr()),
            WS_CHILD | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            0,
            0,
            100,
            20,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                IDC_ADDR_EDIT as *mut c_void,
            )),
            Some(hinstance),
            None,
        )
        .unwrap_or_default();
        let _ = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
            addr_hwnd,
            WM_SETFONT,
            Some(windows::Win32::Foundation::WPARAM(ui_font.0 as usize)),
            Some(windows::Win32::Foundation::LPARAM(1)),
        );
        let orig_edit = SetWindowLongPtrW(
            addr_hwnd,
            GWLP_WNDPROC,
            addr_edit_subclass as *const () as usize as isize,
        );
        SetWindowLongPtrW(addr_hwnd, GWLP_USERDATA, orig_edit);

        let decode_slot = Arc::new((Mutex::new(None::<String>), Condvar::new()));
        let decode_stop = Arc::new(AtomicBool::new(false));
        let dec_slot_w = Arc::clone(&decode_slot);
        let dec_stop_w = Arc::clone(&decode_stop);
        let dec_latest_w = Arc::clone(&latest_frame);
        let dec_flag_w = Arc::clone(&screencast_active_flag);
        let decoder_handle = std::thread::Builder::new()
            .name(format!("mycam-wvdec-{}", name))
            .spawn(move || {
                loop {
                    let payload = {
                        let (lock, cvar) = &*dec_slot_w;
                        let Ok(mut guard) = lock.lock() else {
                            break;
                        };
                        while guard.is_none() && !dec_stop_w.load(Ordering::Relaxed) {
                            let Ok(g) = cvar.wait(guard) else {
                                return;
                            };
                            guard = g;
                        }
                        if dec_stop_w.load(Ordering::Relaxed) && guard.is_none() {
                            break;
                        }
                        guard.take()
                    };
                    let Some(json_str) = payload else {
                        continue;
                    };
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&json_str)
                        && let Some(b64) = val.get("data").and_then(|v| v.as_str())
                        && let Ok(raw_bytes) =
                            base64::engine::general_purpose::STANDARD.decode(b64)
                        && let Ok(img) = image::load_from_memory(&raw_bytes)
                    {
                        let rgba = img.into_rgba8();
                        let fb =
                            FrameBuffer::from_rgba(rgba.width(), rgba.height(), rgba.into_raw());
                        if let Ok(mut guard) = dec_latest_w.lock() {
                            *guard = Some(fb);
                        }
                        dec_flag_w.store(true, Ordering::Relaxed);
                    }
                }
            })
            .ok();

        let mut state = Box::new(WebViewHostState {
            name: name.clone(),
            url: url.clone(),
            render_w,
            render_h,
            custom_css: DEFAULT_CSS.to_string(),
            audio_device_name: audio_device_name.unwrap_or_default(),
            muted: false,
            interactive_visible: false,
            hovered_btn: 0,
            pressed_btn: 0,
            hwnd,
            addr_hwnd,
            dark_brush,
            body_brush,
            input_brush,
            border_brush,
            ui_font,
            ui_bold_font,
            icon_font,
            cmd_rx,
            latest_frame,
            navigated_url,
            screencast_active_flag,
            interact_open_flag,
            decode_slot,
            decode_stop,
            controller: None,
            webview: None,
        });

        let state_ptr: *mut WebViewHostState = &mut *state;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        layout_host_children(state_ptr);
        init_webview2(state_ptr);
        process_pending_cmds(state_ptr);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        state.decode_stop.store(true, Ordering::Relaxed);
        state.decode_slot.1.notify_all();
        if let Some(h) = decoder_handle {
            let _ = h.join();
        }

        if let Ok(mut guard) = thread_hwnd.lock() {
            *guard = None;
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let _ = DeleteObject(state.dark_brush.into());
        let _ = DeleteObject(state.body_brush.into());
        let _ = DeleteObject(state.input_brush.into());
        let _ = DeleteObject(state.border_brush.into());
        let _ = DeleteObject(state.ui_font.into());
        let _ = DeleteObject(state.ui_bold_font.into());
        let _ = DeleteObject(state.icon_font.into());
        drop(state);
        CoUninitialize();
    }
}

unsafe fn init_webview2(state_ptr: *mut WebViewHostState) {
    let data_dir = crate::core::app_cache::get_default_config_dir().join("webview_profile");
    let _ = std::fs::create_dir_all(&data_dir);
    let data_w = HSTRING::from(data_dir.to_string_lossy().as_ref());

    let env_handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
        move |res, env: Option<ICoreWebView2Environment>| {
            if res.is_err() {
                return Ok(());
            }
            let Some(env) = env else {
                return Ok(());
            };
            let st = unsafe { &*state_ptr };
            let hwnd = st.hwnd;
            let ctrl_handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                move |res2, controller: Option<ICoreWebView2Controller>| {
                    if res2.is_err() {
                        return Ok(());
                    }
                    let Some(controller) = controller else {
                        return Ok(());
                    };
                    unsafe {
                        let st = &mut *state_ptr;
                        if let Ok(ctrl2) = controller.cast::<ICoreWebView2Controller2>() {
                            let _ = ctrl2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                                A: 255,
                                R: 12,
                                G: 12,
                                B: 12,
                            });
                        }
                        if let Ok(wv) = controller.CoreWebView2() {
                            setup_webview_callbacks(state_ptr, &wv);
                            let nav_w = pwstr_from_str(&st.url);
                            let _ = wv.Navigate(PCWSTR(nav_w.as_ptr()));
                            let _ = controller.SetIsVisible(true);
                            st.webview = Some(wv);
                        }
                        st.controller = Some(controller);
                        layout_host_children(state_ptr);
                    }
                    Ok(())
                },
            ));
            unsafe {
                let _ = env.CreateCoreWebView2Controller(hwnd, &ctrl_handler);
            }
            Ok(())
        },
    ));

    unsafe {
        let _ = CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            PCWSTR(data_w.as_ptr()),
            None,
            &env_handler,
        );
    }
}

unsafe fn setup_webview_callbacks(state_ptr: *mut WebViewHostState, wv: &ICoreWebView2) {
    unsafe {
        let st = &*state_ptr;

        let method_bg = pwstr_from_str("Emulation.setDefaultBackgroundColorOverride");
        let params_bg = pwstr_from_str("{\"color\":{\"r\":12,\"g\":12,\"b\":12,\"a\":1}}");
        let dummy_cb = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        let _ = wv.CallDevToolsProtocolMethod(
            PCWSTR(method_bg.as_ptr()),
            PCWSTR(params_bg.as_ptr()),
            &dummy_cb,
        );

        let evt_name = pwstr_from_str("Page.screencastFrame");
        if let Ok(receiver) = wv.GetDevToolsProtocolEventReceiver(PCWSTR(evt_name.as_ptr())) {
            let dec_slot = Arc::clone(&st.decode_slot);
            let wv_weak = wv.clone();
            let frame_handler = DevToolsProtocolEventReceivedEventHandler::create(Box::new(
                move |_, args: Option<ICoreWebView2DevToolsProtocolEventReceivedEventArgs>| {
                    let Some(args) = args else {
                        return Ok(());
                    };
                    let mut raw_pwstr = windows_core::PWSTR::null();
                    if args.ParameterObjectAsJson(&mut raw_pwstr).is_ok() {
                        let json_str = take_pwstr(raw_pwstr);
                        if let Some(sid) = extract_session_id(&json_str) {
                            let ack_m = pwstr_from_str("Page.screencastFrameAck");
                            let ack_p = pwstr_from_str(&format!("{{\"sessionId\":{sid}}}"));
                            let cb = CallDevToolsProtocolMethodCompletedHandler::create(
                                Box::new(|_, _| Ok(())),
                            );
                            let _ = wv_weak.CallDevToolsProtocolMethod(
                                PCWSTR(ack_m.as_ptr()),
                                PCWSTR(ack_p.as_ptr()),
                                &cb,
                            );
                        }
                        if let Ok(mut guard) = dec_slot.0.lock() {
                            *guard = Some(json_str);
                            dec_slot.1.notify_one();
                        }
                    }
                    Ok(())
                },
            ));
            let mut token: i64 = 0;
            let _ = receiver.add_DevToolsProtocolEventReceived(&frame_handler, &mut token);
        }

        let sc_m = pwstr_from_str("Page.startScreencast");
        let sc_p = pwstr_from_str(&format!(
            "{{\"format\":\"jpeg\",\"quality\":75,\"maxWidth\":{},\"maxHeight\":{},\"everyNthFrame\":2}}",
            st.render_w.clamp(100, 1920),
            st.render_h.clamp(100, 1080)
        ));
        let sc_cb = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        let _ = wv.CallDevToolsProtocolMethod(PCWSTR(sc_m.as_ptr()), PCWSTR(sc_p.as_ptr()), &sc_cb);

        let nav_url_arc = Arc::clone(&st.navigated_url);
        let addr_hwnd = st.addr_hwnd;
        let nav_handler = NavigationCompletedEventHandler::create(Box::new(
            move |sender: Option<ICoreWebView2>, _: Option<ICoreWebView2NavigationCompletedEventArgs>| {
                if let Some(wv) = sender {
                    let mut uri_p = windows_core::PWSTR::null();
                    if wv.Source(&mut uri_p).is_ok() {
                        let s = take_pwstr(uri_p);
                        if !s.is_empty() && s != "about:blank" {
                            if let Ok(mut g) = nav_url_arc.lock() {
                                *g = Some(s.clone());
                            }
                            let w = to_wide_null(&s);
                            let _ = SetWindowTextW(addr_hwnd, PCWSTR(w.as_ptr()));
                        }
                    }
                    let st = &*state_ptr;
                    let css_js = pwstr_from_str(&build_css_js(&st.custom_css));
                    let cb1 = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                    let _ = wv.ExecuteScript(PCWSTR(css_js.as_ptr()), &cb1);

                    let audio_js =
                        pwstr_from_str(&build_audio_js(&st.audio_device_name, st.muted));
                    let cb2 = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                    let _ = wv.ExecuteScript(PCWSTR(audio_js.as_ptr()), &cb2);
                }
                Ok(())
            },
        ));
        let mut nav_token: i64 = 0;
        let _ = wv.add_NavigationCompleted(&nav_handler, &mut nav_token);
    }
}

pub unsafe fn layout_host_children(state_ptr: *mut WebViewHostState) {
    unsafe {
        let st = &*state_ptr;
        let mut rc = RECT::default();
        let _ = GetClientRect(st.hwnd, &mut rc);
        let cw = (rc.right - rc.left).max(200);
        let ch = (rc.bottom - rc.top).max(160);

        if st.interactive_visible {
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            let addr_outer = addr_bar_outer_rect(cw);
            let _ = ShowWindow(st.addr_hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                st.addr_hwnd,
                Some(HWND_TOP),
                addr_outer.left + 8,
                9,
                (addr_outer.right - addr_outer.left - 16).max(60),
                20,
                flags,
            );

            if let Some(ref ctrl) = st.controller {
                let _ = ctrl.SetBounds(RECT {
                    left: 1,
                    top: TITLEBAR_H,
                    right: (cw - 1).max(10),
                    bottom: (ch - 1).max(TITLEBAR_H + 40),
                });
            }
        } else {
            let _ = ShowWindow(st.addr_hwnd, SW_HIDE);
            if let Some(ref ctrl) = st.controller {
                let _ = ctrl.SetBounds(RECT {
                    left: 0,
                    top: 0,
                    right: st.render_w.max(100),
                    bottom: st.render_h.max(100),
                });
            }
        }
    }
}

pub unsafe fn process_pending_cmds(state_ptr: *mut WebViewHostState) {
    unsafe {
        let st = &mut *state_ptr;
        while let Ok(cmd) = st.cmd_rx.try_recv() {
            match cmd {
                BrowserCmd::ShowInteract => {
                    st.interactive_visible = true;
                    st.hovered_btn = 0;
                    st.pressed_btn = 0;
                    let cloak: i32 = 1;
                    let _ = DwmSetWindowAttribute(
                        st.hwnd,
                        DWMWA_CLOAK,
                        (&raw const cloak).cast(),
                        std::mem::size_of::<i32>() as u32,
                    );
                    if IsIconic(st.hwnd).as_bool() || IsZoomed(st.hwnd).as_bool() {
                        let _ = ShowWindow(st.hwnd, SW_RESTORE);
                    }
                    let w = st.render_w.clamp(640, 960);
                    let h = (st.render_h.clamp(420, 620) + TITLEBAR_H).clamp(460, 680);
                    let scr_w = GetSystemMetrics(SM_CXSCREEN).max(800);
                    let scr_h = GetSystemMetrics(SM_CYSCREEN).max(600);
                    let x = ((scr_w - w) / 2).max(20);
                    let y = ((scr_h - h) / 2).max(20);

                    let _ = SetWindowPos(
                        st.hwnd,
                        Some(HWND_TOPMOST),
                        x,
                        y,
                        w,
                        h,
                        SWP_SHOWWINDOW | SWP_NOACTIVATE,
                    );
                    layout_host_children(state_ptr);
                    let _ = RedrawWindow(
                        Some(st.hwnd),
                        None,
                        None,
                        RDW_INVALIDATE | RDW_ERASE | RDW_UPDATENOW | RDW_ALLCHILDREN,
                    );
                    let uncloak: i32 = 0;
                    let _ = DwmSetWindowAttribute(
                        st.hwnd,
                        DWMWA_CLOAK,
                        (&raw const uncloak).cast(),
                        std::mem::size_of::<i32>() as u32,
                    );
                    let _ = SetWindowPos(
                        st.hwnd,
                        Some(HWND_NOTOPMOST),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                    );
                    let _ = ShowWindow(st.hwnd, SW_SHOW);
                    let _ = BringWindowToTop(st.hwnd);
                    let _ = SetForegroundWindow(st.hwnd);
                    if let Some(ref ctrl) = st.controller {
                        let _ = ctrl.SetIsVisible(true);
                        let _ = ctrl.NotifyParentWindowPositionChanged();
                        let _ = ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                    } else {
                        let _ = SetFocus(Some(st.hwnd));
                    }
                    // Ensure WebView thread cursor display counter is never suppressed below 0
                    if ShowCursor(true) > 0 {
                        let _ = ShowCursor(false);
                    }
                }
                BrowserCmd::HideInteract => {
                    st.interactive_visible = false;
                    st.hovered_btn = 0;
                    st.pressed_btn = 0;
                    st.interact_open_flag.store(false, Ordering::Relaxed);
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
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                    let _ = ShowWindow(st.hwnd, SW_SHOWNOACTIVATE);
                    layout_host_children(state_ptr);
                }
                BrowserCmd::Navigate(u) => {
                    st.url = u.clone();
                    if let Some(ref wv) = st.webview {
                        let w = pwstr_from_str(&u);
                        let _ = wv.Navigate(PCWSTR(w.as_ptr()));
                    }
                }
                BrowserCmd::InjectCss(css) => {
                    st.custom_css = css.clone();
                    if let Some(ref wv) = st.webview {
                        let js = pwstr_from_str(&build_css_js(&css));
                        let cb = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                        let _ = wv.ExecuteScript(PCWSTR(js.as_ptr()), &cb);
                    }
                }
                BrowserCmd::UpdateSettings {
                    url,
                    width,
                    height,
                    custom_css,
                } => {
                    let url_changed = st.url != url;
                    st.url = url.clone();
                    st.render_w = width.clamp(100, 7680);
                    st.render_h = height.clamp(100, 4320);
                    st.custom_css = custom_css.clone();
                    layout_host_children(state_ptr);
                    if let Some(ref wv) = st.webview {
                        if url_changed {
                            let w = pwstr_from_str(&url);
                            let _ = wv.Navigate(PCWSTR(w.as_ptr()));
                        }
                        let js = pwstr_from_str(&build_css_js(&custom_css));
                        let cb = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                        let _ = wv.ExecuteScript(PCWSTR(js.as_ptr()), &cb);
                    }
                }
                BrowserCmd::SetAudioDevice(desc) => {
                    st.audio_device_name = desc.clone();
                    if let Some(ref wv) = st.webview {
                        let js = pwstr_from_str(&build_audio_js(&desc, st.muted));
                        let cb = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                        let _ = wv.ExecuteScript(PCWSTR(js.as_ptr()), &cb);
                    }
                }
                BrowserCmd::SetMuted(muted) => {
                    st.muted = muted;
                    if let Some(ref wv) = st.webview
                        && let Ok(wv8) = wv.cast::<ICoreWebView2_8>()
                    {
                        let _ = wv8.SetIsMuted(muted);
                    }
                }
                BrowserCmd::Destroy => {
                    if let Some(ctrl) = st.controller.take() {
                        let _ = ctrl.Close();
                    }
                    st.webview = None;
                    let _ = DestroyWindow(st.hwnd);
                    PostQuitMessage(0);
                    return;
                }
            }
        }
    }
}
