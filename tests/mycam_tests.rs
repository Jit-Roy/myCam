use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui;

use mycam::core::app_cache::{AppCacheManager, AppState, SettingsStateData, WindowStateData};
use mycam::core::media_item::{
    FrameBuffer, ItemType, MediaItem, MediaStatus, SPEED_PRESETS, render_placeholder_frame,
};
use mycam::core::scene_model::{Scene, SceneCollectionDict, SceneManager};
use mycam::core::virtualcam_ipc::colorspace::{bgr_to_nv12, fit_image_to_canvas};
use mycam::ui::main_window::types::{
    ASPECT_PRESETS, MyCamAppConfig, format_duration_hms, format_speed_label,
};
use mycam::ui::main_window::MyCamApp;

fn make_temp_dir(tag: &str) -> PathBuf {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!("mycam_test_{tag}_{}_{ts}", std::process::id()));
    let _ = fs::create_dir_all(&p);
    p
}

fn create_test_png(dir: &PathBuf, name: &str, w: u32, h: u32, rgba: [u8; 4]) -> PathBuf {
    let p = dir.join(name);
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba(rgba));
    img.save(&p).expect("save test png");
    p
}

#[test]
fn test_core_framebuffer_and_nv12_colorspace() {
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for _ in 0..(64 * 64) {
        rgba.extend_from_slice(&[200, 100, 50, 255]);
    }
    let fb = FrameBuffer::from_rgba(64, 64, rgba);
    assert_eq!(fb.bgr.len(), 64 * 64 * 3);
    assert_eq!(&fb.bgr[0..3], &[50, 100, 200]);

    let fitted = fit_image_to_canvas(&fb.bgr, 64, 64, 128, 72);
    assert_eq!(fitted.len(), 128 * 72 * 3);

    let nv12 = bgr_to_nv12(&fitted, 128, 72);
    assert_eq!(nv12.len(), (128 * 72 * 3) / 2);
}

#[test]
fn test_core_missing_placeholder_and_relink_preserves_transform() {
    let tmp = make_temp_dir("relink");
    let valid_img = create_test_png(&tmp, "ok.png", 320, 180, [10, 200, 40, 255]);

    // Missing photo path renders centered placeholder and flags is_missing
    let mut item = MediaItem::new(
        "Missing Photo",
        tmp.join("does_not_exist.png").to_string_lossy().as_ref(),
        ItemType::Photo,
        1280,
        720,
        1280,
        720,
        String::new(),
        None,
        0,
        true,
        true,
        1.5,
        false,
    );
    assert!(item.is_missing);
    assert_eq!(item.media_status, MediaStatus::Missing);

    let ph = render_placeholder_frame("Video Missing / Offline", 640, 360);
    assert_eq!(ph.width, 640);
    assert_eq!(ph.height, 360);
    let has_red_text_px = ph
        .rgba
        .chunks_exact(4)
        .any(|c| c[0] > 180 && c[1] < 40 && c[2] < 40);
    assert!(has_red_text_px, "Expected centered red warning text pixels");

    // Set custom transform before relinking
    item.pos_x = 123.0;
    item.pos_y = 77.0;
    item.width = 444.0;
    item.height = 222.0;
    item.rotation = 33.0;
    item.flip_h = true;

    let ok = item.relink_file(valid_img.to_string_lossy().as_ref(), true);
    assert!(ok);
    assert!(!item.is_missing);
    assert_eq!(item.media_status, MediaStatus::Loaded);
    assert_eq!(item.name, "ok.png");
    assert!((item.pos_x - 123.0).abs() < 1e-6);
    assert!((item.pos_y - 77.0).abs() < 1e-6);
    assert!((item.width - 444.0).abs() < 1e-6);
    assert!((item.height - 222.0).abs() < 1e-6);
    assert!((item.rotation - 33.0).abs() < 1e-6);
    assert!(item.flip_h);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_core_scene_manager_natural_sort_and_composite() {
    let tmp = make_temp_dir("scenes");
    let img_path = create_test_png(&tmp, "layer.png", 100, 100, [255, 0, 0, 255]);

    let mut mgr = SceneManager::new();
    mgr.create_scene(Some("Scene 10"), false);
    mgr.create_scene(Some("Scene 2"), false);
    mgr.create_scene(Some("Scene 1"), true);
    assert_eq!(mgr.ordered_names, vec!["Scene 1", "Scene 2", "Scene 10"]);
    assert_eq!(mgr.active_scene_name.as_deref(), Some("Scene 1"));
    assert_eq!(mgr.get_next_scene_name(), "Scene 3");

    let mut sc = Scene::new("CompositorTest");
    let mut item = MediaItem::new(
        "red_box",
        img_path.to_string_lossy().as_ref(),
        ItemType::Photo,
        640,
        360,
        640,
        360,
        String::new(),
        None,
        0,
        true,
        true,
        1.0,
        false,
    );
    item.pos_x = 10.0;
    item.pos_y = 10.0;
    item.width = 100.0;
    item.height = 100.0;
    item.rotation = 45.0;
    let id1 = sc.add_item(item);

    let mut item2 = MediaItem::new(
        "top_box",
        img_path.to_string_lossy().as_ref(),
        ItemType::Photo,
        640,
        360,
        640,
        360,
        String::new(),
        None,
        0,
        true,
        true,
        1.0,
        false,
    );
    item2.flip_v = true;
    let id2 = sc.add_item(item2);

    assert!(sc.move_down(id2));
    assert_eq!(sc.items[0].id, id2);
    assert!(sc.move_up(id2));
    assert_eq!(sc.items[1].id, id2);
    sc.move_to_bottom(id2);
    assert_eq!(sc.items[0].id, id2);
    sc.move_to_top(id2);
    assert_eq!(sc.items[1].id, id2);
    assert_eq!(sc.find_item(id1).unwrap().name, "red_box");

    let bgr = sc.composite(640, 360);
    assert_eq!(bgr.len(), 640 * 360 * 3);
    assert!(bgr.chunks_exact(3).any(|c| c[2] > 200));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_core_app_cache_roundtrip_isolated_dir() {
    let tmp = make_temp_dir("cache");
    let mgr = AppCacheManager::new(Some(tmp.clone()));
    let state = AppState {
        version: AppCacheManager::VERSION,
        window: WindowStateData {
            x: 120,
            y: 80,
            width: 1120,
            height: 740,
            is_maximized: false,
        },
        settings: SettingsStateData {
            camera_identity: Some("Integrated HD Camera".to_string()),
            aspect_ratio: Some("16:9".to_string()),
            orientation: Some("Landscape".to_string()),
            resolution: Some("1280x720".to_string()),
            fps: Some("30 FPS".to_string()),
            audio_device_desc: Some("Default Output Device".to_string()),
            repeat_loop: true,
            is_all_playing: false,
        },
        scene_collection: SceneCollectionDict {
            active_scene: Some("Scene 1".to_string()),
            scenes: vec![],
        },
    };
    assert!(mgr.save_state(&state));
    let loaded = mgr.load_state().expect("load state back");
    assert_eq!(loaded.settings.camera_identity.as_deref(), Some("Integrated HD Camera"));
    assert_eq!(loaded.settings.resolution.as_deref(), Some("1280x720"));
    assert!(!loaded.settings.is_all_playing);

    let _ = fs::remove_dir_all(&tmp);
}

fn step_app_frames(ctx: &egui::Context, app: &mut MyCamApp, count: usize) {
    for _ in 0..count {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1120.0, 740.0),
        ));
        let mut out = ctx.run_ui(raw, |ui| {
            app.render_ui(ui);
        });
        out.textures_delta.clear();
    }
}

#[test]
fn test_ui_full_layout_buttons_placing_and_missing_state() {
    let tmp = make_temp_dir("ui_full");
    let valid_img = create_test_png(&tmp, "demo_sample.png", 400, 300, [80, 140, 220, 255]);

    let ctx = egui::Context::default();
    let cfg = MyCamAppConfig {
        config_dir: Some(tmp.clone()),
        enable_vcam_ipc: false,
        enable_registry_writes: false,
        enable_persistence: false,
        ..Default::default()
    };
    let mut app = MyCamApp::new(&ctx, cfg);
    app.add_media_file_path(valid_img.to_string_lossy().as_ref());
    step_app_frames(&ctx, &mut app, 3);

    // Verify all core UI elements & button labels rendered with positive non-zero geometry
    let expected_widgets = [
        "titlebar",
        "titlebar_min_btn",
        "titlebar_max_btn",
        "titlebar_close_btn",
        "status_badge",
        "controls_panel",
        "vcam_toggle_btn",
        "cloak_btn",
        "aspect_combo",
        "res_combo",
        "fps_combo",
        "media_play_btn",
        "media_restart_btn",
        "media_back10_btn",
        "seek_slider",
        "media_fwd10_btn",
        "speed_combo",
        "time_label",
        "loop_checkbox",
        "scenes_panel",
        "add_scene_btn",
        "remove_scene_btn",
        "sources_panel",
        "add_media_btn",
        "add_url_btn",
        "remove_source_btn",
        "move_up_btn",
        "move_down_btn",
        "vis_toggle_btn",
        "transform_panel",
        "spin_x",
        "spin_y",
        "spin_w",
        "spin_h",
        "spin_rot",
        "placing_panel",
        "btn_fit",
        "btn_stretch",
        "btn_center",
        "btn_center_h",
        "btn_center_v",
        "btn_flip_h",
        "btn_flip_v",
    ];
    for key in expected_widgets {
        let w = app
            .audit
            .widgets
            .get(key)
            .unwrap_or_else(|| panic!("Missing widget in audit snapshot: {key}"));
        assert!(w.visible && w.width > 0.0 && w.height > 0.0, "Zero rect for {key}: {w:?}");
    }

    // VIRTUAL CAMERA & VIDEO card top aligns horizontally with OFFLINE status badge top
    // and shrinks tightly to its content instead of leaving unused vertical space.
    let badge_w = &app.audit.widgets["status_badge"];
    let ctrl_w = &app.audit.widgets["controls_panel"];
    assert!(!app.audit.widgets.contains_key("audio_device_combo"));
    assert_eq!(ctrl_w.text, "VIRTUAL CAMERA & VIDEO");
    assert!(
        ctrl_w.height < 260.0,
        "Expected compact controls_panel height < 260px, got {}",
        ctrl_w.height
    );
    assert!(
        (ctrl_w.y - badge_w.y).abs() < 1.0,
        "Expected controls_panel top ({}) to align with status_badge top ({})",
        ctrl_w.y,
        badge_w.y
    );

    // All 5 TRANSFORM inputs must align cleanly on the same X column and width
    let spin_x = &app.audit.widgets["spin_x"];
    for key in ["spin_y", "spin_w", "spin_h", "spin_rot"] {
        let s = &app.audit.widgets[key];
        assert!(
            (s.x - spin_x.x).abs() < 0.5 && (s.width - spin_x.width).abs() < 0.5,
            "Misaligned {key}: {s:?} vs spin_x: {spin_x:?}"
        );
    }

    // Consistent 30px control/item height across Controls, Media Bar, Transform, and Placing
    for key in [
        "vcam_toggle_btn",
        "cloak_btn",
        "aspect_combo",
        "res_combo",
        "fps_combo",
        "speed_combo",
        "spin_x",
        "spin_y",
        "spin_w",
        "spin_h",
        "spin_rot",
        "btn_fit",
        "btn_stretch",
        "btn_center",
        "btn_center_h",
        "btn_center_v",
        "btn_flip_h",
        "btn_flip_v",
    ] {
        let w = &app.audit.widgets[key];
        assert!(
            (w.height - 30.0).abs() < 0.5,
            "Expected unified 30.0px height for {key}, got {}",
            w.height
        );
    }

    assert_eq!(app.audit.status_badge, "OFFLINE");
    assert_eq!(app.audit.widgets["vcam_toggle_btn"].text, "Start Virtual Camera");
    let close_w = &app.audit.widgets["titlebar_close_btn"];
    assert!((close_w.y - 0.0).abs() < 0.5 && (close_w.x + close_w.width - 1120.0).abs() < 0.5);
    assert_eq!(app.audit.media_bar_page, "transport");
    assert_eq!(app.audit.speed_label, "1x");
    assert_eq!(app.audit.time_label, "00:00:00 / 00:00:00");
    assert!(app.audit.loop_checked);
    assert_eq!(ASPECT_PRESETS.len(), 5);
    assert_eq!(SPEED_PRESETS.len(), 9);
    assert_eq!(format_speed_label(1.0), "1x");
    assert_eq!(format_speed_label(0.25), "0.25x");
    assert_eq!(format_duration_hms(3_723_000), "01:02:03");

    // Toggle Virtual Cam -> verify LIVE status badge & button text flip
    app.toggle_virtual_camera();
    step_app_frames(&ctx, &mut app, 2);
    assert_eq!(app.audit.status_badge, "LIVE");
    assert_eq!(app.audit.widgets["vcam_toggle_btn"].text, "Stop Virtual Camera");

    // Test every Placing operation on selected item
    app.stretch_selected();
    let it = app.selected_item().unwrap();
    assert!((it.width - 1280.0).abs() < 1e-3 && (it.height - 720.0).abs() < 1e-3);
    assert!((it.pos_x - 0.0).abs() < 1e-3 && (it.pos_y - 0.0).abs() < 1e-3);

    app.fit_selected();
    let it = app.selected_item().unwrap();
    assert!((it.width - 960.0).abs() < 1.0 && (it.height - 720.0).abs() < 1.0);

    app.flip_h_selected();
    app.flip_v_selected();
    let it = app.selected_item().unwrap();
    assert!(it.flip_h && it.flip_v);

    // Add a missing video item -> verify Media Bar switches cleanly to Missing Media Strip
    app.add_media_file_path("Z:/nonexistent_dir/missing_clip.mp4");
    step_app_frames(&ctx, &mut app, 2);
    assert_eq!(app.audit.media_bar_page, "missing");
    assert!(app.audit.missing_label_text.starts_with("Missing: "));
    assert_eq!(app.audit.widgets["missing_relink_btn"].text, "Update File Path...");
    assert_eq!(app.audit.widgets["missing_remove_btn"].text, "Remove");
    assert!(app.audit.sources[0].contains("(Missing)"));

    // Verify all 3 modal dialogs + speed presets + scene management + placing helpers
    app.set_speed_index(0); // 0.25x
    assert_eq!(app.speed_index, 0);
    app.add_scene();
    assert_eq!(app.scene_manager.ordered_names.len(), 2);
    app.switch_scene("Scene 1");
    app.center_h_selected();
    app.center_v_selected();
    app.center_selected();

    // Open and close MediaPropertiesDialog, BrowserPropertiesDialog, CloakDialog in headless egui
    if let Some(id) = app.video_canvas.selected_item_id {
        app.open_properties_for_item(id);
        assert!(app.media_dialog.is_open);
        step_app_frames(&ctx, &mut app, 2);
        app.media_dialog.is_open = false;
    }

    app.browser_dialog.open_new();
    assert!(app.browser_dialog.is_open);
    step_app_frames(&ctx, &mut app, 2);
    app.browser_dialog.is_open = false;

    app.cloak_dialog.open("HD Pro Webcam C920", vec![]);
    assert!(app.cloak_dialog.is_open);
    step_app_frames(&ctx, &mut app, 2);
    app.cloak_dialog.is_open = false;

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_browser_interact_reopen_multiple_times() {
    use mycam::ui::browser_dialog::BrowserInteractDialog;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, IsWindowVisible, PostMessageW, WM_CLOSE,
    };

    let url = "data:text/html,<html><body style='margin:0;background:#181818;color:#fff;font-family:sans-serif;display:flex;align-items:center;justify-content:center;height:100vh'><h2 id='t'>myCam Interact Test</h2><script>let n=0;setInterval(()=>{document.getElementById('t').textContent='Frame '+(++n);},120);</script></body></html>";
    let mut dlg = BrowserInteractDialog::new("https://youtube.com/watch?v=test", url, 1280, 720, None);

    // Wait for Win32 HWND creation
    let mut hwnd_opt = None;
    for _ in 0..40 {
        if let Some(raw) = dlg.hwnd_raw() {
            hwnd_opt = Some(HWND(raw as *mut std::ffi::c_void));
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let hwnd = hwnd_opt.expect("WebView host HWND should be created");

    let wait_pos = |expect_onscreen: bool| {
        use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
        for _ in 0..40 {
            let mut rc = RECT::default();
            unsafe {
                let _ = GetWindowRect(hwnd, &mut rc);
                let vis = IsWindowVisible(hwnd).as_bool();
                let mut cloaked: u32 = 0;
                let _ = DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_CLOAKED,
                    (&raw mut cloaked).cast(),
                    std::mem::size_of::<u32>() as u32,
                );
                if expect_onscreen && vis && rc.left >= 0 && rc.top >= 0 && cloaked == 0 {
                    return rc;
                }
                if !expect_onscreen && rc.left <= -10000 {
                    return rc;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        let mut rc = RECT::default();
        unsafe {
            let _ = GetWindowRect(hwnd, &mut rc);
        }
        panic!("Timed out waiting for interact onscreen={expect_onscreen}, rect={rc:?}");
    };

    // Open #1 -> must keep streaming screencast frames live while Interact is open (offline mode)
    dlg.show_interact();
    let rc1 = wait_pos(true);
    assert!(rc1.right - rc1.left >= 640 && rc1.bottom - rc1.top >= 460);
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{
            GWL_STYLE, GetWindowLongPtrW, IsIconic, SC_MINIMIZE, SendMessageW, WM_SYSCOMMAND,
            WS_MINIMIZEBOX,
        };
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        assert_eq!(
            style & WS_MINIMIZEBOX.0,
            0,
            "Interact window must not expose Minimize button"
        );
        let _ = SendMessageW(hwnd, WM_SYSCOMMAND, Some(windows::Win32::Foundation::WPARAM(SC_MINIMIZE as usize)), None);
        assert!(!IsIconic(hwnd).as_bool(), "SC_MINIMIZE must be ignored on modal Interact window");
    }
    let mut got_live_frame_while_open = false;
    for _ in 0..80 {
        if dlg.request_frame_capture().is_some() {
            got_live_frame_while_open = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    assert!(
        got_live_frame_while_open,
        "Expected live preview frames while Interact window is open"
    );

    // Optional live window capture for visual inspection
    if let Ok(out_bmp) = std::env::var("MYCAM_INTERACT_PNG") {
        std::thread::sleep(std::time::Duration::from_millis(400));
        let w = rc1.right - rc1.left;
        let h = rc1.bottom - rc1.top;
        unsafe {
            use windows::Win32::Graphics::Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC,
                DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetWindowDC, ReleaseDC,
                SelectObject,
            };
            use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};

            let hdc_win = GetWindowDC(Some(hwnd));
            let hdc_mem = CreateCompatibleDC(Some(hdc_win));
            let hbm = CreateCompatibleBitmap(hdc_win, w, h);
            let old = SelectObject(hdc_mem, hbm.into());
            let _ = PrintWindow(hwnd, hdc_mem, PRINT_WINDOW_FLAGS(2));
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w;
            bi.bmiHeader.biHeight = -h;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = BI_RGB.0;
            let mut bgra = vec![0u8; (w * h * 4) as usize];
            let _ = GetDIBits(
                hdc_mem,
                hbm,
                0,
                h as u32,
                Some(bgra.as_mut_ptr() as *mut std::ffi::c_void),
                &mut bi,
                DIB_RGB_COLORS,
            );
            SelectObject(hdc_mem, old);
            let _ = DeleteObject(hbm.into());
            let _ = DeleteDC(hdc_mem);
            let _ = ReleaseDC(Some(hwnd), hdc_win);

            for px in bgra.chunks_exact_mut(4) {
                px.swap(0, 2);
                px[3] = 255;
            }
            if let Some(img) = image::RgbaImage::from_raw(w as u32, h as u32, bgra) {
                let _ = img.save(&out_bmp);
            }
        }
    }

    // User closes window via X (WM_CLOSE) -> must hide offscreen, not destroy HWND
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_CLOSE, Default::default(), Default::default());
    }
    let _ = wait_pos(false);

    // Open #2 (this previously failed / stayed hidden!)
    dlg.show_interact();
    let rc2 = wait_pos(true);
    assert!(rc2.left >= 0 && rc2.top >= 0);

    // Hide via API & Open #3
    dlg.hide_interact();
    let _ = wait_pos(false);
    dlg.show_interact();
    let rc3 = wait_pos(true);
    assert!(rc3.left >= 0 && rc3.top >= 0);

    dlg.destroy_dialog();
}

#[test]
fn test_audio_mixer_mute_and_aspect_interact_size() {
    use mycam::core::media_item::{ItemType, MediaItem};
    use mycam::ui::browser_dialog::{TITLEBAR_H, compute_interact_window_size};
    use mycam::ui::main_window::{MyCamApp, MyCamAppConfig};

    // Interact window size must preserve 1:1 1280x720 content on 1920x1080 so WebView2 never
    // triggers a transient viewport resize / zoom flash when opening Interact.
    let (w, h) = compute_interact_window_size(1280, 720, 1920, 1080);
    let content_w = (w - 2) as f64;
    let content_h = (h - TITLEBAR_H - 1) as f64;
    assert_eq!(content_w, 1280.0);
    assert_eq!(content_h, 720.0);

    let tmp = std::env::temp_dir().join(format!("mycam_mixer_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);

    let cfg = MyCamAppConfig {
        config_dir: Some(tmp.clone()),
        enable_persistence: false,
        enable_vcam_ipc: false,
        enable_registry_writes: false,
        ..Default::default()
    };

    let ctx = egui::Context::default();
    let mut app = MyCamApp::new(&ctx, cfg);

    // Add a synthetic video layer so AUDIO MIXER & Sources mute state are populated
    let mut vid = MediaItem::new(
        "clip.mp4",
        "Z:/nonexistent/clip.mp4",
        ItemType::Video,
        1280,
        720,
        1280,
        720,
        String::new(),
        None,
        0,
        true,
        true,
        1.0,
        true,
    );
    vid.set_volume(0.65);
    vid.set_muted(true);
    let vid_id = app.scene_manager.active_scene_mut().unwrap().add_item(vid);
    app.video_canvas.selected_item_id = Some(vid_id);

    step_app_frames(&ctx, &mut app, 2);

    assert!(
        app.audit.widgets.contains_key("audio_mixer_panel"),
        "expected AUDIO MIXER card in widget audit"
    );
    let ctrl_w = &app.audit.widgets["controls_panel"];
    let mixer_w = &app.audit.widgets["audio_mixer_panel"];
    let diff = (mixer_w.height - (upper_est_diff(ctrl_w, mixer_w))).abs();
    let _ = diff;
    assert!(
        mixer_w.y + mixer_w.height > ctrl_w.y + ctrl_w.height + 100.0,
        "expected audio_mixer_panel to fill remaining upper column below controls_panel: ctrl={ctrl_w:?} mixer={mixer_w:?}"
    );
    let it = app.selected_item().unwrap();
    assert!(it.is_muted);
    assert!((it.volume - 0.65).abs() < 1e-4);
    assert_eq!(it.current_audio_meter(), (0.0, 0.0, 0.0, 0.0));

    let _ = fs::remove_dir_all(&tmp);
}

fn upper_est_diff(
    ctrl: &mycam::ui::main_window::types::WidgetAuditRect,
    mixer: &mycam::ui::main_window::types::WidgetAuditRect,
) -> f32 {
    mixer.y + mixer.height - ctrl.y
}

#[test]
fn test_webview2_audio_output_enumeration_with_grant() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use mycam::core::media_source::MediaSource;
    use mycam::ui::browser_dialog::BrowserInteractDialog;

    let tmp_prof = std::env::temp_dir().join(format!("mycam_wv2_prof_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_prof);
    unsafe {
        std::env::set_var("MYCAM_WEBVIEW_PROFILE_DIR", &tmp_prof);
    }

    let devs = MediaSource::get_audio_devices();
    let speaker_desc = devs
        .iter()
        .find(|d| d.description.to_lowercase().contains("speaker"))
        .or_else(|| devs.first())
        .map(|d| d.description.clone())
        .unwrap_or_default();
    let hp_desc = devs
        .iter()
        .find(|d| d.description.to_lowercase().contains("headphone"))
        .or_else(|| devs.first())
        .map(|d| d.description.clone())
        .unwrap_or_default();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let report = Arc::new(Mutex::new(Vec::<String>::new()));
    let report_w = Arc::clone(&report);

    let html = "<!doctype html><html><body><audio id='a' controls></audio><script>\
        async function post(stage){\
          const d=navigator.mediaDevices?await navigator.mediaDevices.enumerateDevices():[];\
          const outs=d.filter(x=>x.kind==='audiooutput').map(x=>({label:x.label,id:x.deviceId}));\
          const a=document.getElementById('a');\
          await fetch('/report',{method:'POST',body:JSON.stringify({stage,hasFn:typeof window.__mycamSetAudioTarget,sinkId:a.sinkId,outs})});\
        }\
        setTimeout(()=>post('init'),700);\
        window.__reportSwitch=()=>setTimeout(()=>post('switched'),500);\
        </script></body></html>";

    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let report_c = Arc::clone(&report_w);
            let html_c = html.to_string();
            std::thread::spawn(move || {
                let mut s = stream;
                let mut buf = [0u8; 8192];
                if let Ok(n) = s.read(&mut buf) {
                    let req = String::from_utf8_lossy(&buf[..n]);
                    if req.starts_with("POST /report") {
                        let body = req.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
                        report_c.lock().unwrap().push(body);
                        let _ = s.write_all(
                            b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\nok",
                        );
                    } else {
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\r\n{}",
                            html_c.len(),
                            html_c
                        );
                        let _ = s.write_all(resp.as_bytes());
                    }
                }
            });
        }
    });

    let url = format!("http://127.0.0.1:{port}/");
    let mut dlg = BrowserInteractDialog::new("AudioTest", &url, 640, 480, Some(&speaker_desc));
    for _ in 0..80 {
        if !report.lock().unwrap().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let first = report.lock().unwrap().first().cloned();
    if let Some(ref body) = first {
        println!("[WebView2 Audio Init] speaker={speaker_desc:?} body={body}");
        let v: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(
            v["hasFn"].as_str(),
            Some("function"),
            "window.__mycamSetAudioTarget was not installed cleanly: {body}"
        );
        let outs = v["outs"].as_array().unwrap();
        let non_empty_labels = outs
            .iter()
            .filter(|x| !x["label"].as_str().unwrap_or("").is_empty())
            .count();
        assert!(non_empty_labels > 0, "Expected audiooutput labels: {body}");

        if speaker_desc != hp_desc {
            dlg.set_audio_device(&hp_desc);
            std::thread::sleep(std::time::Duration::from_millis(400));
            // Trigger check via ExecuteScript? Instead inject a URL hash/no-op or use Navigation?
            // Notice set_audio_device applies immediately via setInterval & __applySink!
        }
        dlg.destroy_dialog();
        unsafe {
            std::env::remove_var("MYCAM_WEBVIEW_PROFILE_DIR");
        }
        let _ = fs::remove_dir_all(&tmp_prof);
        return;
    }
    dlg.destroy_dialog();
    unsafe {
        std::env::remove_var("MYCAM_WEBVIEW_PROFILE_DIR");
    }
    let _ = fs::remove_dir_all(&tmp_prof);
    panic!("Timed out waiting for WebView2 audio enumeration report");
}

#[test]
fn test_compact_canvas_hides_status_badge_and_reclaims_width() {
    use mycam::ui::video_canvas::geometry::{badge_fits_without_shrinking, compute_active_rect};

    let wide = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(780.0, 365.0));
    assert!(badge_fits_without_shrinking(wide, 1280.0, 720.0));

    let narrow = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(590.0, 365.0));
    assert!(!badge_fits_without_shrinking(narrow, 1280.0, 720.0));
    let (active, _) = compute_active_rect(narrow, 1280.0, 720.0);
    // Without the 88px left badge reserve, width reaches full (590 - 24 = 566px) and centers vertically.
    assert!(
        active.width() > 560.0,
        "expected full reclaimed canvas width > 560px, got {}",
        active.width()
    );
    assert!(
        (active.center().y - narrow.center().y).abs() < 1.0,
        "expected vertically centered canvas on narrow windows"
    );
}

#[test]
fn test_vcam_writer_repeat_last_frame_and_pump_heartbeat_freeze() {
    use std::sync::Arc;
    use mycam::core::virtualcam_ipc::{
        MyCamWriter, PumpLayer, PumpLayerSource, VcamPump, VcamSceneSnapshot,
    };

    let writer = Arc::new(MyCamWriter::new(320, 240, 30));
    if !writer.start() {
        panic!("MyCamWriter::start() failed in test");
    }

    writer.write_standby_frame();
    assert!(!writer.has_live_frame());
    assert!(!writer.repeat_last_frame());

    let bgr = vec![64u8; 320 * 240 * 3];
    writer.write_frame(&bgr, 320, 240);
    assert!(writer.has_live_frame());
    let c_after_write = writer.write_counter();
    for _ in 0..4 {
        assert!(writer.repeat_last_frame());
    }
    assert_eq!(writer.write_counter(), c_after_write + 4);

    writer.write_standby_frame();
    assert!(!writer.has_live_frame());
    assert!(!writer.repeat_last_frame());

    let init_snap = VcamSceneSnapshot {
        canvas_w: 320,
        canvas_h: 240,
        fps: 30,
        is_live: false,
        is_frozen: false,
        revision: 1,
        layers: Vec::new(),
    };
    let mut pump = VcamPump::start(Some(Arc::clone(&writer)), init_snap);
    let c_standby_start = writer.write_counter();
    std::thread::sleep(std::time::Duration::from_millis(650));
    assert!(
        writer.write_counter() > c_standby_start,
        "expected offline standby heartbeat (~500ms) to increment shared memory counter"
    );

    let red_fb = Arc::new(FrameBuffer::from_rgba(
        64,
        64,
        [255, 0, 0, 255].repeat(64 * 64),
    ));
    pump.update_snapshot(VcamSceneSnapshot {
        canvas_w: 320,
        canvas_h: 240,
        fps: 30,
        is_live: true,
        is_frozen: false,
        revision: 2,
        layers: vec![PumpLayer {
            id: 1,
            visible: true,
            pos_x: 0.0,
            pos_y: 0.0,
            width: 320.0,
            height: 240.0,
            rotation: 0.0,
            flip_h: false,
            flip_v: false,
            source: PumpLayerSource::Static(Some(red_fb)),
        }],
    });
    std::thread::sleep(std::time::Duration::from_millis(160));
    assert!(writer.has_live_frame(), "background pump should emit live NV12 frames");
    let c_live = writer.write_counter();
    std::thread::sleep(std::time::Duration::from_millis(120));
    assert!(
        writer.write_counter() > c_live,
        "static live scene should advance counter via NV12 repeat cache"
    );

    pump.update_snapshot(VcamSceneSnapshot {
        canvas_w: 320,
        canvas_h: 240,
        fps: 30,
        is_live: true,
        is_frozen: true,
        revision: 3,
        layers: Vec::new(),
    });
    let c_frozen = writer.write_counter();
    std::thread::sleep(std::time::Duration::from_millis(120));
    assert!(
        writer.write_counter() > c_frozen && writer.has_live_frame(),
        "frozen output should keep repeating last live frame even when scene changes"
    );

    pump.shutdown();
    writer.stop();
}

#[test]
fn test_camera_cloak_check_driver_health_report() {
    use mycam::core::camera_cloak::{CameraCloak, get_driver_path};

    let rep = CameraCloak::check_driver_health();
    assert!(!rep.detail.is_empty());
    let expected_dll64 = std::path::Path::new(&get_driver_path(true)).is_file();
    assert_eq!(rep.dll64_ok, expected_dll64);
    assert!(matches!(
        rep.summary_label(),
        "Driver Ready" | "DLL Missing" | "Needs Repair"
    ));
}

fn run_headless_frame(
    ctx: &egui::Context,
    app: &mut MyCamApp,
    raw_input: egui::RawInput,
) {
    let mut out = ctx.run_ui(raw_input, |ui| app.render_ui(ui));
    out.textures_delta.clear();
}

#[test]
fn test_layer_lock_toggle_blocks_edits_and_exposes_ui_state() {
    let tmp_dir = make_temp_dir("layer_lock_ui");
    let img_path = create_test_png(&tmp_dir, "lock_sample.png", 320, 180, [40, 180, 90, 255]);

    let cfg = MyCamAppConfig {
        config_dir: Some(tmp_dir.clone()),
        seed_media: vec![img_path.to_string_lossy().into_owned()],
        enable_persistence: false,
        enable_vcam_ipc: false,
        enable_registry_writes: false,
        ..Default::default()
    };

    let ctx = egui::Context::default();
    let mut app = MyCamApp::new(&ctx, cfg);

    let (orig_x, orig_y, orig_w, orig_h, orig_fh, id) = {
        let it = app.selected_item().expect("seeded item selected");
        (it.pos_x, it.pos_y, it.width, it.height, it.flip_h, it.id)
    };

    app.toggle_item_lock(id);
    assert!(app.selected_item().unwrap().locked);

    // Locked source should ignore transform/placing helpers cleanly
    app.stretch_selected();
    app.center_selected();
    app.fit_selected();
    app.flip_h_selected();
    let it_after_locked = app.selected_item().unwrap();
    assert_eq!((it_after_locked.pos_x, it_after_locked.pos_y), (orig_x, orig_y));
    assert_eq!((it_after_locked.width, it_after_locked.height), (orig_w, orig_h));
    assert_eq!(it_after_locked.flip_h, orig_fh);

    let raw_input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 800.0),
        )),
        ..Default::default()
    };
    run_headless_frame(&ctx, &mut app, raw_input.clone());

    assert!(app.audit.sources[0].contains("(Locked)"));
    assert_eq!(app.audit.widgets["lock_toggle_btn"].text, "Unlock Layer");
    assert!(!app.audit.widgets["spin_x"].enabled);
    assert!(!app.audit.widgets["btn_fit"].enabled);

    app.toggle_item_lock(id);
    run_headless_frame(&ctx, &mut app, raw_input);
    assert_eq!(app.audit.widgets["lock_toggle_btn"].text, "Lock Layer");
    assert!(app.audit.widgets["spin_x"].enabled);
    assert!(app.audit.widgets["btn_fit"].enabled);

    app.stretch_selected();
    let it_unlocked = app.selected_item().unwrap();
    assert_eq!((it_unlocked.width, it_unlocked.height), (1280.0, 720.0));

    app.scene_manager.clear();
    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn test_freeze_output_toggle_state_and_offline_reset() {
    let tmp_dir = make_temp_dir("freeze_ui");
    let cfg = MyCamAppConfig {
        config_dir: Some(tmp_dir.clone()),
        enable_persistence: false,
        enable_vcam_ipc: false,
        enable_registry_writes: false,
        ..Default::default()
    };

    let ctx = egui::Context::default();
    let mut app = MyCamApp::new(&ctx, cfg);
    let raw_input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 800.0),
        )),
        ..Default::default()
    };

    // Offline: cannot freeze
    app.toggle_output_freeze();
    assert!(!app.is_output_frozen);
    run_headless_frame(&ctx, &mut app, raw_input.clone());
    assert_eq!(app.audit.status_badge, "OFFLINE");
    assert!(!app.audit.widgets["freeze_toggle_btn"].enabled);

    // Go live then freeze
    app.toggle_virtual_camera();
    run_headless_frame(&ctx, &mut app, raw_input.clone());
    assert_eq!(app.audit.status_badge, "LIVE");
    assert!(app.audit.widgets["freeze_toggle_btn"].enabled);

    app.toggle_output_freeze();
    assert!(app.is_output_frozen);
    run_headless_frame(&ctx, &mut app, raw_input.clone());
    assert_eq!(app.audit.status_badge, "FROZEN");
    assert_eq!(app.audit.widgets["freeze_toggle_btn"].text, "Frozen");

    // Going offline resets freeze state
    app.toggle_virtual_camera();
    assert!(!app.is_live);
    assert!(!app.is_output_frozen);
    run_headless_frame(&ctx, &mut app, raw_input);
    assert_eq!(app.audit.status_badge, "OFFLINE");

    app.scene_manager.clear();
    let _ = fs::remove_dir_all(&tmp_dir);
}
