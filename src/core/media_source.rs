//! Media Source Manager (1:1 port of core/media_source.py)
//! Handles Windows audio output device enumeration (MMDevice/WASAPI) and unified media helper APIs.

use std::path::Path;

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, STGM_READ};

/// Describes a Windows audio output endpoint (equivalent to PySide6.QtMultimedia.QAudioDevice).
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

pub struct MediaSource {
    pub current_path: Option<String>,
    pub media_type: String,
    pub is_looping: bool,
    pub is_paused: bool,
    pub video_fps: f64,
    pub video_total_frames: i64,
    pub total_duration_ms: i64,
    pub audio_device: Option<AudioDeviceInfo>,
    pub volume: f32,
    pub muted: bool,
}

impl Default for MediaSource {
    fn default() -> Self {
        Self {
            current_path: None,
            media_type: "none".to_string(),
            is_looping: true,
            is_paused: false,
            video_fps: 30.0,
            video_total_frames: 0,
            total_duration_ms: 0,
            audio_device: Self::find_preferred_audio_device(),
            volume: 1.0,
            muted: false,
        }
    }
}

unsafe fn read_device_info(dev: &IMMDevice, default_id: Option<&str>) -> Option<AudioDeviceInfo> {
    unsafe {
        let id_pwstr = dev.GetId().ok()?;
        let id = id_pwstr.to_string().unwrap_or_default();
        windows::Win32::System::Com::CoTaskMemFree(Some(id_pwstr.0 as *const _));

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
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_file(&mut self, file_path: &str) -> bool {
        let p = Path::new(file_path);
        if !p.exists() {
            eprintln!("[MediaSource] File not found: {file_path}");
            return false;
        }
        let ext = p
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();
        if PHOTO_EXTENSIONS.contains(&ext.as_str()) {
            self.media_type = "photo".to_string();
        } else {
            self.media_type = "video".to_string();
        }
        self.current_path = Some(file_path.to_string());
        self.is_paused = false;
        true
    }

    pub fn play(&mut self) {
        self.is_paused = false;
    }

    pub fn pause(&mut self) {
        self.is_paused = true;
    }

    pub fn stop(&mut self) {
        self.is_paused = true;
    }

    pub fn set_loop(&mut self, is_loop: bool) {
        self.is_looping = is_loop;
    }

    pub fn set_audio_device(&mut self, device: AudioDeviceInfo) {
        println!("[MediaSource] Audio output device set to: {}", device.description);
        self.audio_device = Some(device);
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    /// Enumerate all active Windows audio output render devices cleanly via MMDevice API.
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
                    windows::Win32::System::Com::CoTaskMemFree(Some(pw.0 as *const _));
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
