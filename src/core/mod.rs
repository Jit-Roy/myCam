//! Core Module for myCam Virtual Camera Studio

pub mod app_cache;
pub mod camera_cloak;
pub mod media_item;
pub mod media_source;
pub mod scene_model;
pub mod virtualcam_ipc;

use std::path::PathBuf;

/// Resolves the application root directory reliably across source execution,
/// cargo targets (`target/...`), and standalone release bundles.
pub fn get_base_dir() -> PathBuf {
    if let Ok(exe_path) = std::env::current_exe() {
        let mut cur = exe_path.parent().map(|p| p.to_path_buf());
        for _ in 0..4 {
            if let Some(dir) = cur {
                if dir.join("assets").is_dir() {
                    return dir;
                }
                cur = dir.parent().map(|p| p.to_path_buf());
            } else {
                break;
            }
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        if cwd.join("assets").is_dir() {
            return cwd;
        }
        if let Some(parent) = cwd.parent()
            && parent.join("assets").is_dir()
        {
            return parent.to_path_buf();
        }
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if manifest_dir.join("assets").is_dir() {
        return manifest_dir;
    }
    if let Some(parent) = manifest_dir.parent()
        && parent.join("assets").is_dir()
    {
        return parent.to_path_buf();
    }

    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or(manifest_dir)
}
