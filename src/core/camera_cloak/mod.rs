//! Camera Identity & Cloaking Manager for myCam

#[cfg(target_os = "windows")]
pub mod registry;
#[cfg(target_os = "windows")]
mod win32_impl;

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;

use crate::core::app_cache::get_default_config_dir;
use crate::core::get_base_dir;

pub const CLSID_VIDEO_DEVICE_CATEGORY: &str = "{860BB310-5D01-11d0-BD3B-00A0C911CE86}";
pub const CLSID_OBS_VIRTUAL_CAM: &str = "{A3FCE0F5-3493-419F-958A-ABA1250EC20B}";

pub const POPULAR_PRESETS: &[&str] = &[
    "HD Pro Webcam C920",
    "Integrated HD Camera",
    "HD User Facing Camera",
    "Logitech Webcam C930e",
    "FHD Camera",
    "USB Video Device",
    "myCam Virtual Camera",
];

static CACHED_HW_CAMERAS: OnceLock<Mutex<Option<Vec<String>>>> = OnceLock::new();

pub(crate) fn hw_cache() -> &'static Mutex<Option<Vec<String>>> {
    CACHED_HW_CAMERAS.get_or_init(|| Mutex::new(None))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriverHealthReport {
    pub checked: bool,
    pub dll64_ok: bool,
    pub dll32_ok: bool,
    pub hkcu_clsid_ok: bool,
    pub directshow_ok: bool,
    pub hklm_clsid_ok: bool,
    pub active_name: String,
    pub detail: String,
}

impl Default for DriverHealthReport {
    fn default() -> Self {
        Self {
            checked: false,
            dll64_ok: false,
            dll32_ok: false,
            hkcu_clsid_ok: false,
            directshow_ok: false,
            hklm_clsid_ok: false,
            active_name: "myCam Virtual Camera".to_string(),
            detail: "Checking virtual camera driver...".to_string(),
        }
    }
}

impl DriverHealthReport {
    /// True when the essential OS virtual camera driver / device registration is ready.
    pub fn is_healthy(&self) -> bool {
        self.checked && self.dll64_ok && self.hkcu_clsid_ok && self.directshow_ok
    }

    pub fn summary_label(&self) -> &'static str {
        if !self.checked {
            "Checking..."
        } else if self.is_healthy() {
            "Driver Ready"
        } else if !self.dll64_ok {
            "DLL Missing"
        } else {
            "Needs Repair"
        }
    }
}

fn copy_bundled_asset_to_perm(file_name: &str) -> String {
    let bundled = get_base_dir()
        .join("assets")
        .join("driver")
        .join(file_name);
    let perm_dir = get_default_config_dir().join("driver");
    let perm_path = perm_dir.join(file_name);

    if bundled.exists() {
        if fs::create_dir_all(&perm_dir).is_ok() {
            let bundled_len = fs::metadata(&bundled).map(|m| m.len()).unwrap_or(0);
            let perm_len = fs::metadata(&perm_path).map(|m| m.len()).unwrap_or(u64::MAX);
            if (!perm_path.exists() || bundled_len != perm_len)
                && fs::copy(&bundled, &perm_path).is_err()
            {
                return bundled.to_string_lossy().into_owned();
            }
            return perm_path.to_string_lossy().into_owned();
        }
        return bundled.to_string_lossy().into_owned();
    }

    if perm_path.exists() {
        return perm_path.to_string_lossy().into_owned();
    }
    bundled.to_string_lossy().into_owned()
}

pub fn get_driver_path(is_64bit: bool) -> String {
    copy_bundled_asset_to_perm(if is_64bit {
        "mycam-module64.dll"
    } else {
        "mycam-module32.dll"
    })
}

pub fn get_placeholder_path() -> String {
    copy_bundled_asset_to_perm("placeholder.png")
}

pub struct CameraCloak;

impl CameraCloak {
    pub fn notify_system_device_change() {
        win32_impl::notify_system_device_change();
    }

    pub fn get_current_name() -> String {
        win32_impl::get_current_name()
    }

    pub fn set_name(name: &str, broadcast_if_unchanged: bool) -> bool {
        win32_impl::set_name(name, broadcast_if_unchanged)
    }

    pub fn restore_default() -> bool {
        Self::set_name("myCam Virtual Camera", true)
    }

    pub fn get_cached_hardware_cameras() -> Option<Vec<String>> {
        hw_cache().lock().ok().and_then(|g| g.clone())
    }

    pub fn detect_hardware_cameras(force_refresh: bool) -> Vec<String> {
        win32_impl::detect_hardware_cameras(force_refresh)
    }

    pub fn detect_disabled_cameras() -> Vec<String> {
        win32_impl::detect_disabled_cameras()
    }

    /// Inspects OS virtual camera driver/plugin presence and registration entries.
    pub fn check_driver_health() -> DriverHealthReport {
        win32_impl::check_driver_health()
    }

    /// Re-applies driver registration and broadcasts device updates, then returns updated health.
    pub fn repair_driver(current_name: &str) -> DriverHealthReport {
        Self::sanitize_placeholder_image();
        let target = if current_name.trim().is_empty() {
            "myCam Virtual Camera"
        } else {
            current_name.trim()
        };
        Self::set_name(target, true);
        Self::check_driver_health()
    }

    pub fn sanitize_placeholder_image() {
        let ph_str = get_placeholder_path();
        let ph_path = PathBuf::from(&ph_str);
        if !ph_path.exists() {
            return;
        }
        let Ok(meta) = fs::metadata(&ph_path) else {
            return;
        };
        let mtime_ns = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut stamp = format!("{}_{}", meta.len(), mtime_ns);
        let stamp_path = ph_path
            .parent()
            .map(|d| d.join(".placeholder_verified"))
            .unwrap_or_else(|| PathBuf::from(".placeholder_verified"));

        if stamp_path.exists()
            && let Ok(saved) = fs::read_to_string(&stamp_path)
            && saved.trim() == stamp
        {
            return;
        }

        if let Ok(dyn_img) = image::open(&ph_path) {
            let w = dyn_img.width();
            let h = dyn_img.height();
            if w % 2 != 0 || h % 2 != 0 || (w, h) != (1920, 1080) {
                let resized =
                    dyn_img.resize_exact(1920, 1080, image::imageops::FilterType::Lanczos3);
                if resized.save(&ph_path).is_ok() {
                    println!(
                        "[CameraCloak] Sanitized placeholder image from ({w}x{h}) to 1920x1080."
                    );
                    if let Ok(new_meta) = fs::metadata(&ph_path) {
                        let new_mt = new_meta
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                            .map(|d| d.as_nanos())
                            .unwrap_or(0);
                        stamp = format!("{}_{}", new_meta.len(), new_mt);
                    }
                }
            }
            let _ = fs::write(&stamp_path, &stamp);
        }
    }

    pub fn ensure_stealth_applied() {
        Self::sanitize_placeholder_image();
        let current = Self::get_current_name();
        let target =
            if current.trim().is_empty() || current.eq_ignore_ascii_case("obs virtual camera") {
                "myCam Virtual Camera".to_string()
            } else {
                current
            };
        Self::set_name(&target, false);
    }
}
