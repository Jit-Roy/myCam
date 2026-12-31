use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use serde::{Deserialize, Serialize};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;

pub const MIN_SPEED: f64 = 0.25;
pub const MAX_SPEED: f64 = 4.0;
pub const SPEED_PRESETS: &[f64] = &[0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemType {
    Photo,
    Video,
    Browser,
}

impl ItemType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ItemType::Photo => "photo",
            ItemType::Video => "video",
            ItemType::Browser => "browser",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "video" => ItemType::Video,
            "browser" => ItemType::Browser,
            _ => ItemType::Photo,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaStatus {
    Loaded,
    Missing,
    Error,
}

impl MediaStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            MediaStatus::Loaded => "loaded",
            MediaStatus::Missing => "missing",
            MediaStatus::Error => "error",
        }
    }
}

#[derive(Clone, Debug)]
pub struct FrameBuffer {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub bgr: Vec<u8>,
}

impl FrameBuffer {
    pub fn from_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        let px_count = (width * height) as usize;
        let mut bgr = Vec::with_capacity(px_count * 3);
        for chunk in rgba.chunks_exact(4).take(px_count) {
            bgr.push(chunk[2]);
            bgr.push(chunk[1]);
            bgr.push(chunk[0]);
        }
        Self {
            width,
            height,
            rgba,
            bgr,
        }
    }

    pub fn from_rgb(width: u32, height: u32, rgb: &[u8]) -> Self {
        let px_count = (width * height) as usize;
        let mut rgba = Vec::with_capacity(px_count * 4);
        for chunk in rgb.chunks_exact(3).take(px_count) {
            rgba.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
        }
        Self {
            width,
            height,
            rgba,
            bgr: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MediaItemDict {
    pub name: String,
    pub file_path: String,
    pub item_type: String,
    pub pos_x: f64,
    pub pos_y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub rotation: f64,
    #[serde(default)]
    pub flip_h: bool,
    #[serde(default)]
    pub flip_v: bool,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "default_true")]
    pub is_looping: bool,
    #[serde(default = "default_true")]
    pub is_playing: bool,
    #[serde(default = "default_one")]
    pub playback_speed: f64,
    #[serde(default)]
    pub time_ms: i64,
    #[serde(default = "default_1280")]
    pub browser_w: i32,
    #[serde(default = "default_720")]
    pub browser_h: i32,
    #[serde(default)]
    pub custom_css: String,
    #[serde(default)]
    pub is_muted: bool,
    #[serde(default = "default_one_f32")]
    pub volume: f32,
    #[serde(default)]
    pub audio_device_desc: Option<String>,
}

fn default_true() -> bool {
    true
}
fn default_one() -> f64 {
    1.0
}
fn default_one_f32() -> f32 {
    1.0
}
fn default_1280() -> i32 {
    1280
}
fn default_720() -> i32 {
    720
}

pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn propvariant_to_i64(pv: &PROPVARIANT) -> i64 {
    i64::try_from(pv).unwrap_or(0)
}

pub fn int64_to_propvariant(val_100ns: i64) -> PROPVARIANT {
    PROPVARIANT::from(val_100ns)
}

pub struct SharedAudioState {
    pub speed_bits: AtomicU64,
    pub is_playing: AtomicBool,
    pub is_looping: AtomicBool,
    pub is_muted: AtomicBool,
    pub volume_bits: AtomicU32,
    pub audio_pos_ms: AtomicI64,
    pub audio_clock_active: AtomicBool,
    pub stop_flag: AtomicBool,
    pub seek_req_ms: AtomicI64,
    pub device_id: Mutex<Option<String>>,
    pub device_changed: AtomicBool,
    pub peak_l_bits: AtomicU32,
    pub peak_r_bits: AtomicU32,
}

pub struct VideoWorkerShared {
    pub latest_frame: Mutex<Option<Arc<FrameBuffer>>>,
    pub frame_seq: AtomicU64,
    pub current_time_ms: AtomicI64,
    pub is_playing: AtomicBool,
    pub is_looping: AtomicBool,
    pub speed_bits: AtomicU64,
    pub seek_req_ms: AtomicI64,
    pub stop_flag: AtomicBool,
    pub file_deleted: AtomicBool,
}

pub struct ActiveVideoHandles {
    pub video_shared: Arc<VideoWorkerShared>,
    pub audio_shared: Arc<SharedAudioState>,
    pub video_thread: Option<JoinHandle<()>>,
    pub audio_thread: Option<JoinHandle<()>>,
    pub last_consumed_seq: u64,
}

impl ActiveVideoHandles {
    pub fn shutdown(mut self) {
        self.video_shared.stop_flag.store(true, Ordering::SeqCst);
        self.audio_shared.stop_flag.store(true, Ordering::SeqCst);
        if let Some(h) = self.video_thread.take() {
            let _ = h.join();
        }
        if let Some(h) = self.audio_thread.take() {
            let _ = h.join();
        }
    }
}
