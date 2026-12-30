use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use base64::Engine as _;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_COLOR, CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2,
    ICoreWebView2Controller, ICoreWebView2Controller2,
    ICoreWebView2DevToolsProtocolEventReceivedEventArgs, ICoreWebView2Environment,
    ICoreWebView2NavigationCompletedEventArgs, ICoreWebView2_8,
};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DevToolsProtocolEventReceivedEventHandler,
    ExecuteScriptCompletedHandler, NavigationCompletedEventHandler, pwstr_from_str, take_pwstr,
};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, RECT};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, HBRUSH};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL, GetClientRect, GetMessageW,
    HWND_TOP, LoadCursorW, MSG, PostQuitMessage, RegisterClassW, SW_SHOW, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow,
    TranslateMessage, WINDOW_STYLE, WNDCLASSW, WS_BORDER, WS_CHILD, WS_CLIPCHILDREN,
    WS_CLIPSIBLINGS, WS_EX_TOOLWINDOW, WS_POPUP, WS_THICKFRAME, WS_VISIBLE,
};
use windows_core::{HSTRING, Interface, PCWSTR};

use crate::core::media_item::FrameBuffer;

use super::interact::BrowserCmd;
use super::webview_wndproc::{
    IDC_ADDR_EDIT, IDC_CLOSE_BTN, IDC_MAX_BTN, IDC_MIN_BTN, IDC_RELOAD_BTN, webview_wndproc,
};
use super::{AUDIO_ROUTER_SHIM_TEMPLATE, DEFAULT_CSS};

pub struct WebViewHostState {
    pub name: String,
    pub url: String,
    pub render_w: i32,
    pub render_h: i32,
    pub custom_css: String,
    pub audio_device_name: String,
    pub muted: bool,
    pub interactive_visible: bool,

    pub hwnd: HWND,
    pub addr_hwnd: HWND,
    pub reload_hwnd: HWND,
    pub min_hwnd: HWND,
    pub max_hwnd: HWND,
    pub close_hwnd: HWND,
    pub dark_brush: HBRUSH,
    pub input_brush: HBRUSH,

    pub cmd_rx: mpsc::Receiver<BrowserCmd>,
    pub latest_frame: Arc<Mutex<Option<FrameBuffer>>>,
    pub navigated_url: Arc<Mutex<Option<String>>>,
    pub screencast_active_flag: Arc<AtomicBool>,
    pub interact_open_flag: Arc<AtomicBool>,

    pub controller: Option<ICoreWebView2Controller>,
    pub webview: Option<ICoreWebView2>,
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

        let wc = WNDCLASSW {
            lpfnWndProc: Some(webview_wndproc),
            hInstance: hinstance,
            hCursor: LoadCursorW(None, windows::Win32::UI::WindowsAndMessaging::IDC_ARROW)
                .unwrap_or_default(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let dark_brush = CreateSolidBrush(COLORREF(0x0000_0000));
        let input_brush = CreateSolidBrush(COLORREF(0x0014_1414));

        let title = to_wide_null(&format!("Interact: {name}"));
        let hwnd = match CreateWindowExW(
            WS_EX_TOOLWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS | WS_THICKFRAME,
            -16000,
            -16000,
            render_w.max(640),
            render_h.max(400) + 88,
            None,
            None,
            Some(hinstance),
            None,
        ) {
            Ok(h) => h,
            Err(_) => {
                let _ = DeleteObject(dark_brush.into());
                let _ = DeleteObject(input_brush.into());
                CoUninitialize();
                return;
            }
        };

        if let Ok(mut guard) = thread_hwnd.lock() {
            *guard = Some(hwnd.0 as isize);
        }

        let edit_class = to_wide_null("EDIT");
        let btn_class = to_wide_null("BUTTON");
        let url_w = to_wide_null(&url);
        let create_ctrl = |cls: &Vec<u16>, txt: &str, style: WINDOW_STYLE, id: usize| {
            let txt_w = to_wide_null(txt);
            CreateWindowExW(
                Default::default(),
                PCWSTR(cls.as_ptr()),
                PCWSTR(txt_w.as_ptr()),
                style,
                0,
                0,
                44,
                28,
                Some(hwnd),
                Some(windows::Win32::UI::WindowsAndMessaging::HMENU(id as *mut c_void)),
                Some(hinstance),
                None,
            )
            .unwrap_or_default()
        };

        let addr_hwnd = create_ctrl(
            &edit_class,
            &url,
            WS_CHILD | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            IDC_ADDR_EDIT,
        );
        let _ = url_w;
        let reload_hwnd = create_ctrl(&btn_class, "Reload", WS_CHILD | WS_VISIBLE, IDC_RELOAD_BTN);
        let min_hwnd = create_ctrl(&btn_class, "-", WS_CHILD | WS_VISIBLE, IDC_MIN_BTN);
        let max_hwnd = create_ctrl(&btn_class, "[]", WS_CHILD | WS_VISIBLE, IDC_MAX_BTN);
        let close_hwnd = create_ctrl(&btn_class, "X", WS_CHILD | WS_VISIBLE, IDC_CLOSE_BTN);

        let mut state = Box::new(WebViewHostState {
            name: name.clone(),
            url: url.clone(),
            render_w,
            render_h,
            custom_css: DEFAULT_CSS.to_string(),
            audio_device_name: audio_device_name.unwrap_or_default(),
            muted: false,
            interactive_visible: false,
            hwnd,
            addr_hwnd,
            reload_hwnd,
            min_hwnd,
            max_hwnd,
            close_hwnd,
            dark_brush,
            input_brush,
            cmd_rx,
            latest_frame,
            navigated_url,
            screencast_active_flag,
            interact_open_flag,
            controller: None,
            webview: None,
        });

        let state_ptr: *mut WebViewHostState = &mut *state;
        SetWindowLongPtrW(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            state_ptr as isize,
        );

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        layout_host_children(state_ptr);
        init_webview2(state_ptr);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if let Ok(mut guard) = thread_hwnd.lock() {
            *guard = None;
        }
        SetWindowLongPtrW(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            0,
        );
        let _ = DeleteObject(state.dark_brush.into());
        let _ = DeleteObject(state.input_brush.into());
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
                                A: 0,
                                R: 0,
                                G: 0,
                                B: 0,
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
        let params_bg = pwstr_from_str("{\"color\":{\"r\":0,\"g\":0,\"b\":0,\"a\":0}}");
        let dummy_cb = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        let _ = wv.CallDevToolsProtocolMethod(
            PCWSTR(method_bg.as_ptr()),
            PCWSTR(params_bg.as_ptr()),
            &dummy_cb,
        );

        let evt_name = pwstr_from_str("Page.screencastFrame");
        if let Ok(receiver) = wv.GetDevToolsProtocolEventReceiver(PCWSTR(evt_name.as_ptr())) {
            let latest_frame = Arc::clone(&st.latest_frame);
            let sc_flag = Arc::clone(&st.screencast_active_flag);
            let wv_weak = wv.clone();
            let frame_handler = DevToolsProtocolEventReceivedEventHandler::create(Box::new(
                move |_, args: Option<ICoreWebView2DevToolsProtocolEventReceivedEventArgs>| {
                    let Some(args) = args else {
                        return Ok(());
                    };
                    let mut raw_pwstr = windows_core::PWSTR::null();
                    if args.ParameterObjectAsJson(&mut raw_pwstr).is_ok() {
                        let json_str = take_pwstr(raw_pwstr);
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&json_str) {
                            if let Some(sid) = val.get("sessionId").and_then(|v| v.as_i64()) {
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
                            if let Some(b64) = val.get("data").and_then(|v| v.as_str())
                                && let Ok(raw_bytes) =
                                    base64::engine::general_purpose::STANDARD.decode(b64)
                                && let Ok(img) = image::load_from_memory(&raw_bytes)
                            {
                                let rgba = img.into_rgba8();
                                let fb = FrameBuffer::from_rgba(
                                    rgba.width(),
                                    rgba.height(),
                                    rgba.into_raw(),
                                );
                                if let Ok(mut guard) = latest_frame.lock() {
                                    *guard = Some(fb);
                                }
                                sc_flag.store(true, Ordering::Relaxed);
                            }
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
            "{{\"format\":\"jpeg\",\"quality\":85,\"maxWidth\":{},\"maxHeight\":{},\"everyNthFrame\":1}}",
            st.render_w.max(100),
            st.render_h.max(100)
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
            let _ = SetWindowPos(st.min_hwnd, Some(HWND_TOP), cw - 132, 0, 44, 32, flags);
            let _ = SetWindowPos(st.max_hwnd, Some(HWND_TOP), cw - 88, 0, 44, 32, flags);
            let _ = SetWindowPos(st.close_hwnd, Some(HWND_TOP), cw - 44, 0, 44, 32, flags);
            let _ = SetWindowPos(st.addr_hwnd, Some(HWND_TOP), 10, 37, (cw - 102).max(80), 26, flags);
            let _ = SetWindowPos(st.reload_hwnd, Some(HWND_TOP), cw - 82, 37, 72, 26, flags);

            if let Some(ref ctrl) = st.controller {
                let web_top = 68;
                let web_bottom = (ch - 20).max(web_top + 40);
                let _ = ctrl.SetBounds(RECT {
                    left: 0,
                    top: web_top,
                    right: cw,
                    bottom: web_bottom,
                });
            }
        } else if let Some(ref ctrl) = st.controller {
            let _ = ctrl.SetBounds(RECT {
                left: 0,
                top: 0,
                right: st.render_w.max(100),
                bottom: st.render_h.max(100),
            });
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
                    let w = st.render_w.clamp(640, 1280);
                    let h = (st.render_h + 88).clamp(420, 820);
                    let _ = SetWindowPos(st.hwnd, None, 140, 90, w, h, SWP_NOZORDER);
                    let _ = ShowWindow(st.hwnd, SW_SHOW);
                    layout_host_children(state_ptr);
                }
                BrowserCmd::HideInteract => {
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
