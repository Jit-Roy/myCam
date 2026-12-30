use std::os::windows::ffi::OsStrExt;

use windows::Win32::System::Registry::{
    HKEY, KEY_READ, REG_BINARY, REG_OPTION_NON_VOLATILE, REG_SAM_FLAGS, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::core::PCWSTR;

pub fn to_wide_null(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn read_reg_sz(root: HKEY, subkey: &str, value_name: Option<&str>) -> Option<String> {
    unsafe {
        let sk = to_wide_null(subkey);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(root, PCWSTR(sk.as_ptr()), Some(0), KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let vn = value_name.map(to_wide_null);
        let vn_ptr = vn
            .as_ref()
            .map(|v| PCWSTR(v.as_ptr()))
            .unwrap_or(PCWSTR::null());
        let mut bytes_len = 0u32;
        if RegQueryValueExW(hkey, vn_ptr, None, None, None, Some(&mut bytes_len)).is_err()
            || bytes_len == 0
        {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u8; bytes_len as usize];
        let ok = RegQueryValueExW(
            hkey,
            vn_ptr,
            None,
            None,
            Some(buf.as_mut_ptr()),
            Some(&mut bytes_len),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if !ok || bytes_len < 2 {
            return None;
        }
        let u16_slice =
            std::slice::from_raw_parts(buf.as_ptr() as *const u16, (bytes_len as usize) / 2);
        let end = u16_slice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(u16_slice.len());
        Some(String::from_utf16_lossy(&u16_slice[..end]))
    }
}

pub fn write_reg_sz(
    root: HKEY,
    subkey: &str,
    value_name: Option<&str>,
    data: &str,
    sam: REG_SAM_FLAGS,
) -> bool {
    unsafe {
        let sk = to_wide_null(subkey);
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(
            root,
            PCWSTR(sk.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            sam,
            None,
            &mut hkey,
            None,
        )
        .is_err()
        {
            return false;
        }
        let vn = value_name.map(to_wide_null);
        let vn_ptr = vn
            .as_ref()
            .map(|v| PCWSTR(v.as_ptr()))
            .unwrap_or(PCWSTR::null());
        let wide_val = to_wide_null(data);
        let raw_bytes =
            std::slice::from_raw_parts(wide_val.as_ptr() as *const u8, wide_val.len() * 2);
        let res = RegSetValueExW(hkey, vn_ptr, Some(0), REG_SZ, Some(raw_bytes)).is_ok();
        let _ = RegCloseKey(hkey);
        res
    }
}

pub fn write_reg_bin(
    root: HKEY,
    subkey: &str,
    value_name: &str,
    data: &[u8],
    sam: REG_SAM_FLAGS,
) -> bool {
    unsafe {
        let sk = to_wide_null(subkey);
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(
            root,
            PCWSTR(sk.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            sam,
            None,
            &mut hkey,
            None,
        )
        .is_err()
        {
            return false;
        }
        let vn = to_wide_null(value_name);
        let res = RegSetValueExW(hkey, PCWSTR(vn.as_ptr()), Some(0), REG_BINARY, Some(data)).is_ok();
        let _ = RegCloseKey(hkey);
        res
    }
}

pub fn delete_reg_val(root: HKEY, subkey: &str, value_name: &str, sam: REG_SAM_FLAGS) {
    unsafe {
        let sk = to_wide_null(subkey);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(root, PCWSTR(sk.as_ptr()), Some(0), sam, &mut hkey).is_ok() {
            let vn = to_wide_null(value_name);
            let _ = RegDeleteValueW(hkey, PCWSTR(vn.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
    }
}

pub fn hex_to_bytes(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .filter_map(|i| hex.get(i..i + 2).and_then(|s| u8::from_str_radix(s, 16).ok()))
        .collect()
}
