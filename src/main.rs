#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use eframe::egui::ViewportBuilder;

use mycam::core::app_cache::AppCacheManager;
use mycam::ui::icon_provider::load_app_window_icon;
use mycam::ui::main_window::{MyCamApp, MyCamAppConfig};

#[cfg(target_os = "windows")]
fn set_app_user_model_id() {
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    use windows_core::PCWSTR;
    let app_id: Vec<u16> = "myCamStudio.myCam.1.0\0".encode_utf16().collect();
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(app_id.as_ptr()));
    }
}

#[cfg(not(target_os = "windows"))]
fn set_app_user_model_id() {}

fn install_crash_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let log_dir = mycam::core::app_cache::get_default_config_dir();
        let _ = std::fs::create_dir_all(&log_dir);
        let crash_path = log_dir.join("crash.log");
        let msg = format!("[myCam Panic]\n{}\n", info);
        let _ = std::fs::write(&crash_path, msg);
        eprintln!("[myCam] Crash log written to: {}", crash_path.display());
        default_hook(info);
    }));
}

fn parse_cli_args() -> MyCamAppConfig {
    let mut cfg = MyCamAppConfig::default();
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--ui-audit" => {
                if i + 1 < args.len() {
                    cfg.headless_audit_output = Some(PathBuf::from(&args[i + 1]));
                    cfg.enable_vcam_ipc = false;
                    cfg.enable_registry_writes = false;
                    i += 1;
                }
            }
            "--config-dir" => {
                if i + 1 < args.len() {
                    cfg.config_dir = Some(PathBuf::from(&args[i + 1]));
                    i += 1;
                }
            }
            "--screenshot-dir" => {
                if i + 1 < args.len() {
                    cfg.screenshot_dir = Some(PathBuf::from(&args[i + 1]));
                    cfg.enable_vcam_ipc = false;
                    cfg.enable_registry_writes = false;
                    i += 1;
                }
            }
            "--seed-media" => {
                if i + 1 < args.len() {
                    cfg.seed_media.push(args[i + 1].clone());
                    i += 1;
                }
            }
            "--seed-missing" => {
                if i + 1 < args.len() {
                    cfg.seed_missing = Some(args[i + 1].clone());
                    i += 1;
                }
            }
            "--window-size" => {
                if i + 1 < args.len() {
                    let parts: Vec<&str> = args[i + 1].split('x').collect();
                    if parts.len() == 2
                        && let (Ok(w), Ok(h)) = (parts[0].parse::<f32>(), parts[1].parse::<f32>())
                    {
                        cfg.window_size_override = Some((w.max(960.0), h.max(620.0)));
                    }
                    i += 1;
                }
            }
            "--no-ipc" => {
                cfg.enable_vcam_ipc = false;
                cfg.enable_registry_writes = false;
            }
            "--no-persist" => {
                cfg.enable_persistence = false;
            }
            _ => {}
        }
        i += 1;
    }
    cfg
}

fn main() -> eframe::Result<()> {
    mycam::ui::browser_dialog::interact::ensure_webview2_browser_args();
    set_app_user_model_id();
    install_crash_hook();

    let cfg = parse_cli_args();

    // Load saved window bounds cleanly without blocking on subsystems
    let cache = AppCacheManager::new(cfg.config_dir.clone());
    let saved_win = if cfg.enable_persistence {
        cache.load_state().map(|s| s.window)
    } else {
        None
    };

    let (init_x, init_y, mut init_w, mut init_h, mut init_max) = if let Some(w) = saved_win {
        let (ax, ay, aw, ah) =
            AppCacheManager::ensure_window_on_screen(w.x, w.y, w.width, w.height);
        (Some(ax as f32), Some(ay as f32), aw as f32, ah as f32, w.is_maximized)
    } else {
        (None, None, 1120.0, 740.0, false)
    };
    if let Some((ow, oh)) = cfg.window_size_override {
        init_w = ow;
        init_h = oh;
        init_max = false;
    }

    let mut viewport = ViewportBuilder::default()
        .with_title("myCam - Virtual Camera Studio")
        .with_decorations(false)
        .with_inner_size([init_w.max(760.0), init_h.max(520.0)])
        .with_min_inner_size([760.0, 520.0])
        .with_maximized(init_max);

    if let (Some(x), Some(y)) = (init_x, init_y) {
        viewport = viewport.with_position([x, y]);
    }
    if let Some(icon) = load_app_window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let native_options = eframe::NativeOptions {
        viewport,
        centered: init_x.is_none(),
        ..Default::default()
    };

    eframe::run_native(
        "myCam - Virtual Camera Studio",
        native_options,
        Box::new(move |cc| Ok(Box::new(MyCamApp::new(&cc.egui_ctx, cfg)))),
    )
}
