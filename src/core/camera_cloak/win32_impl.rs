use std::os::windows::process::CommandExt;
use std::process::Command;

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Registry::{
    HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE, KEY_WOW64_32KEY,
    KEY_WOW64_64KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, SendNotifyMessageW, WM_DEVICECHANGE};

use crate::core::virtualcam_ipc::release_stale_camera_locks;

use super::registry::{delete_reg_val, hex_to_bytes, read_reg_sz, write_reg_bin, write_reg_sz};
use super::{
    CLSID_OBS_VIRTUAL_CAM, CLSID_VIDEO_DEVICE_CATEGORY, DriverHealthReport, get_driver_path,
    hw_cache,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DBT_DEVNODES_CHANGED: usize = 0x0007;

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
        && clean_name == get_current_name()
    {
        if broadcast_if_unchanged {
            notify_system_device_change();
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

    notify_system_device_change();
    release_stale_camera_locks();
    println!("[CameraCloak] Virtual camera registered and cloaked as: '{clean_name}'");
    true
}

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
        get_current_name()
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

pub fn detect_hardware_cameras(force_refresh: bool) -> Vec<String> {
    if !force_refresh
        && let Some(cached) = super::CameraCloak::get_cached_hardware_cameras()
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
