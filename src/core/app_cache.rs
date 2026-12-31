//! Application Cache & State Persistence Manager (1:1 port of core/app_cache.py)
//! Mirrors %LOCALAPPDATA%\myCamStudio\app_state.json atomically with .tmp staging and .bak fallback.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::core::camera_cloak::CameraCloak;
use crate::core::media_item::{ItemType, MediaItem};
use crate::core::scene_model::SceneCollectionDict;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WindowStateData {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    #[serde(default)]
    pub is_maximized: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SettingsStateData {
    pub camera_identity: Option<String>,
    pub aspect_ratio: Option<String>,
    pub orientation: Option<String>,
    pub resolution: Option<String>,
    pub fps: Option<String>,
    pub audio_device_desc: Option<String>,
    #[serde(default = "default_true")]
    pub repeat_loop: bool,
    #[serde(default = "default_true")]
    pub is_all_playing: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppState {
    #[serde(default = "default_version")]
    pub version: u32,
    pub window: WindowStateData,
    pub settings: SettingsStateData,
    pub scene_collection: SceneCollectionDict,
}

fn default_true() -> bool {
    true
}
fn default_version() -> u32 {
    1
}

/// Returns %LOCALAPPDATA%\myCamStudio with automatic migration from legacy folders.
pub fn get_default_config_dir() -> PathBuf {
    let local_appdata = std::env::var("LOCALAPPDATA")
        .or_else(|_| std::env::var("APPDATA"))
        .unwrap_or_else(|_| ".".to_string());
    let target_dir = PathBuf::from(&local_appdata).join("myCamStudio");
    let _ = fs::create_dir_all(&target_dir);

    let roaming = std::env::var("APPDATA").unwrap_or_default();
    let legacy_dirs = [
        Some(PathBuf::from(&local_appdata).join("PyCamStudio")),
        if !roaming.is_empty() {
            Some(PathBuf::from(&roaming).join("PyCamStudio"))
        } else {
            None
        },
        if !roaming.is_empty() {
            Some(PathBuf::from(&roaming).join("DecoyStudio"))
        } else {
            None
        },
        Some(PathBuf::from(&local_appdata).join("DecoyStudio")),
    ];

    for leg in legacy_dirs.into_iter().flatten() {
        if leg.exists() {
            for fname in ["app_state.json", "app_state.json.bak"] {
                let src = leg.join(fname);
                let dst = target_dir.join(fname);
                if src.exists() && !dst.exists() {
                    let _ = fs::copy(&src, &dst);
                }
            }
        }
    }
    target_dir
}

pub struct AppCacheManager {
    pub config_dir: PathBuf,
    pub state_file: PathBuf,
    pub backup_file: PathBuf,
    pub temp_file: PathBuf,
}

impl AppCacheManager {
    pub const VERSION: u32 = 1;

    pub fn new(config_dir: Option<PathBuf>) -> Self {
        let dir = config_dir.unwrap_or_else(get_default_config_dir);
        Self {
            state_file: dir.join("app_state.json"),
            backup_file: dir.join("app_state.json.bak"),
            temp_file: dir.join("app_state.json.tmp"),
            config_dir: dir,
        }
    }

    pub fn save_state(&self, state: &AppState) -> bool {
        self.write_atomic(state)
    }

    pub fn load_state(&self) -> Option<AppState> {
        for fp in [&self.state_file, &self.backup_file] {
            if fp.exists() {
                match fs::read_to_string(fp) {
                    Ok(content) => match serde_json::from_str::<AppState>(&content) {
                        Ok(parsed) => return Some(parsed),
                        Err(e) => eprintln!("[AppCache] Warning: Failed to parse '{}': {e}", fp.display()),
                    },
                    Err(e) => eprintln!("[AppCache] Warning: Failed to read '{}': {e}", fp.display()),
                }
            }
        }
        None
    }

    fn write_atomic(&self, data: &AppState) -> bool {
        let Ok(json_text) = serde_json::to_string_pretty(data) else {
            return false;
        };
        if fs::create_dir_all(&self.config_dir).is_err() {
            return false;
        }
        let Ok(mut file) = fs::File::create(&self.temp_file) else {
            return false;
        };
        use std::io::Write;
        if file.write_all(json_text.as_bytes()).is_err() || file.sync_all().is_err() {
            drop(file);
            let _ = fs::remove_file(&self.temp_file);
            return false;
        }
        drop(file);

        if self.state_file.exists()
            && fs::metadata(&self.state_file).map(|m| m.len() > 0).unwrap_or(false)
        {
            let _ = fs::copy(&self.state_file, &self.backup_file);
        }

        if let Err(e) = fs::rename(&self.temp_file, &self.state_file) {
            eprintln!("[AppCache] Atomic write failed: {e}");
            let _ = fs::remove_file(&self.temp_file);
            return false;
        }
        true
    }

    /// Reconstructs lazy-load MediaItems into SceneManager cleanly from saved SceneCollectionDict.
    pub fn restore_scenes_into(
        col: &SceneCollectionDict,
        scene_manager: &mut crate::core::scene_model::SceneManager,
        canvas_w: u32,
        canvas_h: u32,
        is_all_playing: bool,
    ) {
        if col.scenes.is_empty() {
            return;
        }
        scene_manager.clear();

        for sc_data in &col.scenes {
            let name = if sc_data.name.trim().is_empty() {
                "Scene"
            } else {
                sc_data.name.as_str()
            };
            let sc_name = scene_manager.create_scene(Some(name), false);
            for it_data in &sc_data.items {
                if it_data.file_path.is_empty() {
                    continue;
                }
                let item_type = ItemType::from_str(&it_data.item_type);
                let item_name = if it_data.name.is_empty() {
                    if item_type == ItemType::Browser {
                        it_data.file_path.clone()
                    } else {
                        std::path::Path::new(&it_data.file_path)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&it_data.file_path)
                            .to_string()
                    }
                } else {
                    it_data.name.clone()
                };

                let mut item = MediaItem::new(
                    item_name,
                    &it_data.file_path,
                    item_type,
                    canvas_w,
                    canvas_h,
                    it_data.browser_w,
                    it_data.browser_h,
                    it_data.custom_css.clone(),
                    None,
                    it_data.time_ms,
                    it_data.is_playing,
                    it_data.is_looping,
                    it_data.playback_speed,
                    true,
                );
                item.pos_x = it_data.pos_x;
                item.pos_y = it_data.pos_y;
                item.width = it_data.width;
                item.height = it_data.height;
                item.rotation = it_data.rotation;
                item.flip_h = it_data.flip_h;
                item.flip_v = it_data.flip_v;
                item.visible = it_data.visible;
                item.locked = it_data.locked;
                item.is_muted = it_data.is_muted;
                item.volume = it_data.volume.clamp(0.0, 1.0);
                item.pending_audio_device_desc = it_data.audio_device_desc.clone();
                item.preserve_transform_on_load = true;

                if let Some(sc) = scene_manager.scenes.get_mut(&sc_name) {
                    sc.add_item(item);
                }
            }
        }

        if let Some(ref saved_active) = col.active_scene
            && scene_manager.scenes.contains_key(saved_active)
        {
            scene_manager.active_scene_name = Some(saved_active.clone());
        } else {
            scene_manager.active_scene_name = scene_manager.ordered_names.first().cloned();
        }
        let _ = is_all_playing;
    }

    /// Applies saved camera identity silently when different from registry.
    pub fn restore_camera_identity(saved_identity: Option<&str>) -> Option<String> {
        if let Some(id) = saved_identity
            && !id.trim().is_empty()
        {
            if CameraCloak::get_current_name() != id {
                CameraCloak::set_name(id, false);
            }
            return Some(id.to_string());
        }
        None
    }

    /// EnsureWindowOnScreen validation matching Qt availableGeometry intersection check.
    pub fn ensure_window_on_screen(mut x: i32, mut y: i32, mut w: i32, mut h: i32) -> (i32, i32, i32, i32) {
        use windows::Win32::Foundation::{LPARAM, RECT};
        use windows::Win32::Graphics::Gdi::{
            EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
        };
        use windows_core::BOOL;

        w = w.max(960);
        h = h.max(620);

        let mut monitors: Vec<RECT> = Vec::new();
        unsafe extern "system" fn mon_cb(
            hmon: HMONITOR,
            _hdc: HDC,
            _rect: *mut RECT,
            lparam: LPARAM,
        ) -> BOOL {
            unsafe {
                let vec = &mut *(lparam.0 as *mut Vec<RECT>);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                    vec.push(mi.rcWork);
                }
                BOOL(1)
            }
        }
        unsafe {
            let _ = EnumDisplayMonitors(
                None,
                None,
                Some(mon_cb),
                LPARAM(&mut monitors as *mut Vec<RECT> as isize),
            );
        }

        let mut visible = false;
        for m in &monitors {
            let ix0 = x.max(m.left);
            let iy0 = y.max(m.top);
            let ix1 = (x + w).min(m.right);
            let iy1 = (y + h).min(m.bottom);
            if ix1 - ix0 >= 120 && iy1 - iy0 >= 60 {
                visible = true;
                break;
            }
        }

        if !visible && let Some(primary) = monitors.first() {
            let avail_w = (primary.right - primary.left).max(960);
            let avail_h = (primary.bottom - primary.top).max(620);
            w = w.min(avail_w);
            h = h.min(avail_h);
            x = primary.left + (avail_w - w) / 2;
            y = primary.top + (avail_h - h) / 2;
        }
        (x, y, w, h)
    }
}
