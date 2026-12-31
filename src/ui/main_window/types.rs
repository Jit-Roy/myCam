use std::collections::BTreeMap;
use std::path::PathBuf;

use eframe::egui::Rect;
use serde::{Deserialize, Serialize};

use crate::core::camera_cloak::POPULAR_PRESETS;

#[derive(Clone, Copy, Debug)]
pub struct AspectPreset {
    pub key: &'static str,
    pub label: &'static str,
    pub resolutions: &'static [(u32, u32)],
}

pub const ASPECT_PRESETS: &[AspectPreset] = &[
    AspectPreset {
        key: "16:9",
        label: "16:9 (Widescreen)",
        resolutions: &[(1920, 1080), (1280, 720), (854, 480)],
    },
    AspectPreset {
        key: "9:16",
        label: "9:16 (Vertical)",
        resolutions: &[(1080, 1920), (720, 1280), (480, 854)],
    },
    AspectPreset {
        key: "1:1",
        label: "1:1 (Square)",
        resolutions: &[(1080, 1080), (720, 720), (480, 480)],
    },
    AspectPreset {
        key: "4:3",
        label: "4:3 (Standard)",
        resolutions: &[(1440, 1080), (1024, 768), (640, 480)],
    },
    AspectPreset {
        key: "3:4",
        label: "3:4 (Vertical)",
        resolutions: &[(1080, 1440), (768, 1024), (480, 640)],
    },
];

pub const FPS_OPTIONS: &[u32] = &[30, 60];

pub fn format_speed_label(speed: f64) -> String {
    if (speed - speed.round()).abs() < 1e-6 {
        format!("{}x", speed.round() as i64)
    } else {
        let s = format!("{speed:.2}");
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        format!("{trimmed}x")
    }
}

pub fn format_duration_hms(ms: i64) -> String {
    let total_secs = ms.max(0) / 1000;
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

#[derive(Clone, Debug)]
pub struct MyCamAppConfig {
    pub config_dir: Option<PathBuf>,
    pub enable_vcam_ipc: bool,
    pub enable_registry_writes: bool,
    pub enable_persistence: bool,
    pub headless_audit_output: Option<PathBuf>,
    pub screenshot_dir: Option<PathBuf>,
    pub seed_media: Vec<String>,
    pub seed_missing: Option<String>,
    pub window_size_override: Option<(f32, f32)>,
}

impl Default for MyCamAppConfig {
    fn default() -> Self {
        Self {
            config_dir: None,
            enable_vcam_ipc: true,
            enable_registry_writes: true,
            enable_persistence: true,
            headless_audit_output: None,
            screenshot_dir: None,
            seed_media: Vec::new(),
            seed_missing: None,
            window_size_override: None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WidgetAuditRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub visible: bool,
    pub enabled: bool,
    pub text: String,
}

impl WidgetAuditRect {
    pub fn capture(rect: Rect, enabled: bool, text: impl Into<String>) -> Self {
        Self {
            x: rect.min.x,
            y: rect.min.y,
            width: rect.width(),
            height: rect.height(),
            visible: rect.width() > 0.0 && rect.height() > 0.0,
            enabled,
            text: text.into(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UiAuditSnapshot {
    pub window_title: String,
    pub window_width: f32,
    pub window_height: f32,
    pub status_badge: String,
    pub is_live: bool,
    pub is_output_frozen: bool,
    pub driver_health_label: String,
    pub aspect_key: String,
    pub canvas_w: u32,
    pub canvas_h: u32,
    pub fps: u32,
    pub camera_identity: String,
    pub media_bar_page: String,
    pub missing_label_text: String,
    pub speed_label: String,
    pub time_label: String,
    pub loop_checked: bool,
    pub scenes: Vec<String>,
    pub active_scene: Option<String>,
    pub sources: Vec<String>,
    pub selected_source_index: Option<usize>,
    pub transform_values: [f64; 5],
    pub widgets: BTreeMap<String, WidgetAuditRect>,
}

#[derive(Clone, Debug)]
pub struct CameraCloakDialogState {
    pub is_open: bool,
    pub current_name: String,
    pub preset_index: usize,
    pub custom_edit: String,
    pub disabled_warning_cams: Vec<String>,
}

impl Default for CameraCloakDialogState {
    fn default() -> Self {
        Self {
            is_open: false,
            current_name: "OBS Virtual Camera".to_string(),
            preset_index: 0,
            custom_edit: "OBS Virtual Camera".to_string(),
            disabled_warning_cams: Vec::new(),
        }
    }
}

impl CameraCloakDialogState {
    pub fn open(&mut self, current_name: &str, disabled_cams: Vec<String>) {
        self.is_open = true;
        self.current_name = current_name.to_string();
        self.custom_edit = current_name.to_string();
        self.preset_index = POPULAR_PRESETS
            .iter()
            .position(|&p| p == current_name)
            .unwrap_or(0);
        self.disabled_warning_cams = disabled_cams;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloakAction {
    None,
    Apply(String),
    RestoreDefault,
    RepairDriver,
    Cancel,
}
