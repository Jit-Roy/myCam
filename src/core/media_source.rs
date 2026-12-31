//! Media Source Helpers
//! Handles Windows audio output device enumeration (MMDevice/WASAPI) and supported extensions.

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    STGM_READ,
};

/// Describes a Windows audio output endpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub description: String,
    pub display_label: String,
    pub is_virtual_cable: bool,
    pub is_default: bool,
}

impl AudioDeviceInfo {
    pub fn from_name(id: String, description: String, is_default: bool) -> Self {
        let lower = description.to_lowercase();
        let is_virtual = lower.contains("cable") || lower.contains("virtual");
        let display_label = if is_virtual {
            format!("{description} [Virtual Cable]")
        } else {
            description.clone()
        };
        Self {
            id,
            description,
            display_label,
            is_virtual_cable: is_virtual,
            is_default,
        }
    }
}

pub const PHOTO_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "bmp", "webp", "gif", "tiff"];
pub const VIDEO_EXTENSIONS: &[&str] = &["mp4", "mkv", "avi", "mov", "webm", "flv", "wmv", "m4v", "ts"];

pub struct MediaSource;

unsafe fn read_device_info(dev: &IMMDevice, default_id: Option<&str>) -> Option<AudioDeviceInfo> {
    unsafe {
        let id_pwstr = dev.GetId().ok()?;
        let id = id_pwstr.to_string().unwrap_or_default();
        CoTaskMemFree(Some(id_pwstr.0 as *const _));

        let store = dev.OpenPropertyStore(STGM_READ).ok()?;
        let prop = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
        let desc = prop.to_string();
        let is_default = default_id.map(|d| d == id).unwrap_or(false);
        if desc.trim().is_empty() {
            return None;
        }
        Some(AudioDeviceInfo::from_name(id, desc, is_default))
    }
}

impl MediaSource {
    /// Enumerate active Windows audio output render devices via MMDevice/WASAPI.
    pub fn get_audio_devices() -> Vec<AudioDeviceInfo> {
        let mut out = Vec::new();
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            else {
                return out;
            };

            let default_id = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .ok()
                .and_then(|d| {
                    let pw = d.GetId().ok()?;
                    let s = pw.to_string().ok();
                    CoTaskMemFree(Some(pw.0 as *const _));
                    s
                });

            if let Ok(collection) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
                && let Ok(count) = collection.GetCount()
            {
                for i in 0..count {
                    if let Ok(dev) = collection.Item(i)
                        && let Some(info) = read_device_info(&dev, default_id.as_deref())
                    {
                        out.push(info);
                    }
                }
            }
        }
        out
    }

    /// Find virtual audio cable device if present, otherwise default device.
    pub fn find_preferred_audio_device() -> Option<AudioDeviceInfo> {
        let devs = Self::get_audio_devices();
        if let Some(vc) = devs.iter().find(|d| d.is_virtual_cable) {
            return Some(vc.clone());
        }
        if let Some(def) = devs.iter().find(|d| d.is_default) {
            return Some(def.clone());
        }
        devs.into_iter().next()
    }
}
