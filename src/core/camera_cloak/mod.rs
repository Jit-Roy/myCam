//! Camera Identity & Cloaking Manager for myCam

pub mod registry;

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Registry::{
    HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE, KEY_WOW64_32KEY,
    KEY_WOW64_64KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, SendNotifyMessageW, WM_DEVICECHANGE};

use crate::core::get_base_dir;
use crate::core::virtualcam_ipc::release_stale_camera_locks;

use registry::{delete_reg_val, hex_to_bytes, read_reg_sz, write_reg_bin, write_reg_sz};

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

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DBT_DEVNODES_CHANGED: usize = 0x0007;

static CACHED_HW_CAMERAS: OnceLock<Mutex<Option<Vec<String>>>> = OnceLock::new();

fn hw_cache() -> &'static Mutex<Option<Vec<String>>> {
    CACHED_HW_CAMERAS.get_or_init(|| Mutex::new(None))
}

fn copy_bundled_asset_to_perm(dll_or_png: &str) -> String {
    let bundled = get_base_dir()
        .join("assets")
        .join("driver")
        .join(dll_or_png);
    let local_appdata = std::env::var("LOCALAPPDATA")
        .or_else(|_| std::env::var("APPDATA"))
        .unwrap_or_else(|_| ".".to_string());
    let perm_dir = PathBuf::from(local_appdata).join("myCamStudio").join("driver");
    let perm_path = perm_dir.join(dll_or_png);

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
    /// True when the essential per-user DirectShow / 64-bit COM virtual camera registration is ready.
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

impl CameraCloak {
    pub fn notify_system_device_change() {
        unsafe {
            let _ = SendNotifyMessageW(
                HWND_BROADCAST,
                WM_DEVICECHANGE,
                WPARAM(DBT_DEVNODES_CHANGED),
                LPARAM(0),
            );
        }
    }

    pub fn get_current_name() -> String {
        let hkcr_inst =
            format!(r"CLSID\{CLSID_VIDEO_DEVICE_CATEGORY}\Instance\{CLSID_OBS_VIRTUAL_CAM}");
        read_reg_sz(HKEY_CLASSES_ROOT, &hkcr_inst, Some("FriendlyName"))
            .unwrap_or_else(|| "myCam Virtual Camera".to_string())
    }

    pub fn set_name(name: &str, broadcast_if_unchanged: bool) -> bool {
        let clean_name = name.trim();
        if clean_name.is_empty() {
            return false;
        }

        let driver_64 = get_driver_path(true);
        let driver_32 = get_driver_path(false);

        let hkcu_clsid_64 =
            format!(r"Software\Classes\CLSID\{CLSID_OBS_VIRTUAL_CAM}\InprocServer32");
        let existing_drv = read_reg_sz(HKEY_CURRENT_USER, &hkcu_clsid_64, None).unwrap_or_default();
        let norm_existing = existing_drv.replace('/', "\\").to_lowercase();
        let norm_d64 = driver_64.replace('/', "\\").to_lowercase();
        let hkcu_inst = format!(
            r"Software\Classes\CLSID\{CLSID_VIDEO_DEVICE_CATEGORY}\Instance\{CLSID_OBS_VIRTUAL_CAM}"
        );
        let existing_inst_clsid =
            read_reg_sz(HKEY_CURRENT_USER, &hkcu_inst, Some("CLSID")).unwrap_or_default();
        if !norm_existing.is_empty()
            && norm_existing == norm_d64
            && existing_inst_clsid.eq_ignore_ascii_case(CLSID_OBS_VIRTUAL_CAM)
            && clean_name == Self::get_current_name()
        {
            if broadcast_if_unchanged {
                Self::notify_system_device_change();
            }
            return true;
        }

        let filter_data = hex_to_bytes(
            "02000000000020000100000000000000307069330800000000000000010000000000000000000000\
             307479330000000038000000480000007669647300001000800000AA00389B714E56313200001000800000AA00389B71",
        );

        let hkcu_clsid_32 =
            format!(r"Software\Classes\Wow6432Node\CLSID\{CLSID_OBS_VIRTUAL_CAM}\InprocServer32");
        if !write_reg_sz(
            HKEY_CURRENT_USER,
            &hkcu_clsid_64,
            None,
            &driver_64,
            KEY_SET_VALUE,
        ) || !write_reg_sz(
            HKEY_CURRENT_USER,
            &hkcu_clsid_64,
            Some("ThreadingModel"),
            "Both",
            KEY_SET_VALUE,
        ) || !write_reg_sz(
            HKEY_CURRENT_USER,
            &hkcu_clsid_32,
            None,
            &driver_32,
            KEY_SET_VALUE,
        ) || !write_reg_sz(
            HKEY_CURRENT_USER,
            &hkcu_clsid_32,
            Some("ThreadingModel"),
            "Both",
            KEY_SET_VALUE,
        ) {
            return false;
        }

        for prefix in [r"Software\Classes\CLSID", r"Software\Classes\Wow6432Node\CLSID"] {
            let p_inst = format!(
                r"{prefix}\{CLSID_VIDEO_DEVICE_CATEGORY}\Instance\{CLSID_OBS_VIRTUAL_CAM}"
            );
            let _ = write_reg_sz(
                HKEY_CURRENT_USER,
                &p_inst,
                Some("FriendlyName"),
                clean_name,
                KEY_SET_VALUE,
            );
            let _ = write_reg_sz(
                HKEY_CURRENT_USER,
                &p_inst,
                Some("CLSID"),
                CLSID_OBS_VIRTUAL_CAM,
                KEY_SET_VALUE,
            );
            let _ = write_reg_bin(
                HKEY_CURRENT_USER,
                &p_inst,
                "FilterData",
                &filter_data,
                KEY_SET_VALUE,
            );
            delete_reg_val(HKEY_CURRENT_USER, &p_inst, "DevicePath", KEY_SET_VALUE);
        }

        for (view, drv) in [(KEY_WOW64_64KEY, &driver_64), (KEY_WOW64_32KEY, &driver_32)] {
            let p_hklm_clsid =
                format!(r"SOFTWARE\Classes\CLSID\{CLSID_OBS_VIRTUAL_CAM}\InprocServer32");
            let sam = KEY_SET_VALUE | view;
            let _ = write_reg_sz(HKEY_LOCAL_MACHINE, &p_hklm_clsid, None, drv, sam);
            let _ = write_reg_sz(
                HKEY_LOCAL_MACHINE,
                &p_hklm_clsid,
                Some("ThreadingModel"),
                "Both",
                sam,
            );

            let path_inst = format!(
                r"SOFTWARE\Classes\CLSID\{CLSID_VIDEO_DEVICE_CATEGORY}\Instance\{CLSID_OBS_VIRTUAL_CAM}"
            );
            let _ = write_reg_sz(
                HKEY_LOCAL_MACHINE,
                &path_inst,
                Some("FriendlyName"),
                clean_name,
                sam,
            );
            let _ = write_reg_sz(
                HKEY_LOCAL_MACHINE,
                &path_inst,
                Some("CLSID"),
                CLSID_OBS_VIRTUAL_CAM,
                sam,
            );
            let _ = write_reg_bin(HKEY_LOCAL_MACHINE, &path_inst, "FilterData", &filter_data, sam);
            delete_reg_val(HKEY_LOCAL_MACHINE, &path_inst, "DevicePath", sam);
        }

        Self::notify_system_device_change();
        release_stale_camera_locks();
        println!("[CameraCloak] Virtual camera registered and cloaked as: '{clean_name}'");
        true
    }

    pub fn restore_default() -> bool {
        Self::set_name("myCam Virtual Camera", true)
    }

    pub fn get_cached_hardware_cameras() -> Option<Vec<String>> {
        hw_cache().lock().ok().and_then(|g| g.clone())
    }

    pub fn detect_hardware_cameras(force_refresh: bool) -> Vec<String> {
        if !force_refresh
            && let Some(cached) = Self::get_cached_hardware_cameras()
        {
            return cached;
        }

        let mut devices = Vec::new();
        let cmd = "Get-PnpDevice -Class Camera | Where-Object { $_.Status -eq 'OK' } | Select-Object -ExpandProperty FriendlyName";
        if let Ok(out) = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            && out.status.success()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let name = line.trim();
                let lower = name.to_lowercase();
                if !name.is_empty()
                    && !lower.contains("mycam")
                    && !lower.contains("pycam")
                    && !lower.contains("obs")
                    && !devices.iter().any(|d| d == name)
                {
                    devices.push(name.to_string());
                }
            }
        }

        if let Ok(mut g) = hw_cache().lock() {
            *g = Some(devices.clone());
        }
        devices
    }

    pub fn detect_disabled_cameras() -> Vec<String> {
        let mut disabled = Vec::new();
        let cmd = "Get-PnpDevice -Class Camera | Where-Object { $_.Status -ne 'OK' } | Select-Object -ExpandProperty FriendlyName";
        if let Ok(out) = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            && out.status.success()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let s = line.trim().to_lowercase();
                if !s.is_empty() {
                    disabled.push(s);
                }
            }
        }
        disabled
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

    /// Inspects driver DLL presence and DirectShow/COM registry entries.
    pub fn check_driver_health() -> DriverHealthReport {
        let driver_64 = get_driver_path(true);
        let driver_32 = get_driver_path(false);
        let dll64_ok = std::path::Path::new(&driver_64).is_file();
        let dll32_ok = std::path::Path::new(&driver_32).is_file();

        let hkcu_clsid_64 =
            format!(r"Software\Classes\CLSID\{CLSID_OBS_VIRTUAL_CAM}\InprocServer32");
        let reg_drv64 = read_reg_sz(HKEY_CURRENT_USER, &hkcu_clsid_64, None).unwrap_or_default();
        let norm = |p: &str| p.replace('/', "\\").to_lowercase();
        let hkcu_clsid_ok = !reg_drv64.is_empty()
            && std::path::Path::new(&reg_drv64).is_file()
            && (!dll64_ok || norm(&reg_drv64) == norm(&driver_64));

        let hkcu_inst = format!(
            r"Software\Classes\CLSID\{CLSID_VIDEO_DEVICE_CATEGORY}\Instance\{CLSID_OBS_VIRTUAL_CAM}"
        );
        let hkcr_inst =
            format!(r"CLSID\{CLSID_VIDEO_DEVICE_CATEGORY}\Instance\{CLSID_OBS_VIRTUAL_CAM}");
        let inst_clsid = read_reg_sz(HKEY_CURRENT_USER, &hkcu_inst, Some("CLSID"))
            .or_else(|| read_reg_sz(HKEY_CLASSES_ROOT, &hkcr_inst, Some("CLSID")))
            .unwrap_or_default();
        let friendly = read_reg_sz(HKEY_CURRENT_USER, &hkcu_inst, Some("FriendlyName"))
            .or_else(|| read_reg_sz(HKEY_CLASSES_ROOT, &hkcr_inst, Some("FriendlyName")))
            .unwrap_or_default();
        let directshow_ok =
            inst_clsid.eq_ignore_ascii_case(CLSID_OBS_VIRTUAL_CAM) && !friendly.trim().is_empty();

        let hklm_clsid = format!(r"SOFTWARE\Classes\CLSID\{CLSID_OBS_VIRTUAL_CAM}\InprocServer32");
        let hklm_drv = read_reg_sz(HKEY_LOCAL_MACHINE, &hklm_clsid, None).unwrap_or_default();
        let hklm_clsid_ok = !hklm_drv.is_empty() && std::path::Path::new(&hklm_drv).is_file();

        let active_name = if friendly.trim().is_empty() {
            Self::get_current_name()
        } else {
            friendly
        };

        let mut issues = Vec::new();
        if !dll64_ok {
            issues.push("64-bit mycam-module64.dll missing");
        }
        if !dll32_ok {
            issues.push("32-bit mycam-module32.dll missing");
        }
        if !hkcu_clsid_ok {
            issues.push("HKCU COM InprocServer32 path missing or stale");
        }
        if !directshow_ok {
            issues.push("DirectShow Video Capture category entry missing");
        }

        let detail = if issues.is_empty() {
            "All driver DLLs and DirectShow registration checks passed.".to_string()
        } else {
            issues.join("; ")
        };

        DriverHealthReport {
            checked: true,
            dll64_ok,
            dll32_ok,
            hkcu_clsid_ok,
            directshow_ok,
            hklm_clsid_ok,
            active_name,
            detail,
        }
    }

    /// Re-applies driver registration and broadcasts `WM_DEVICECHANGE`, then returns updated health.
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
