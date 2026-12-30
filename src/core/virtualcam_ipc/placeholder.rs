use std::fs;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

use crate::core::get_base_dir;

use super::colorspace::{bgr_to_nv12, fit_image_to_canvas};

pub fn load_or_build_placeholder_nv12(width: u32, height: u32, frame_size: u32) -> Vec<u8> {
    let base_dir = get_base_dir();
    let local_appdata = std::env::var("LOCALAPPDATA")
        .or_else(|_| std::env::var("APPDATA"))
        .unwrap_or_default();
    let driver_dir = if !local_appdata.is_empty() {
        Some(PathBuf::from(local_appdata).join("myCamStudio").join("driver"))
    } else {
        None
    };

    let mut candidates = vec![base_dir.join("assets").join("driver").join("placeholder.png")];
    if let Some(ref dd) = driver_dir {
        candidates.push(dd.join("placeholder.png"));
    }

    for p_path in candidates {
        if !p_path.exists() {
            continue;
        }
        if let Ok(meta) = fs::metadata(&p_path) {
            let mtime_ns = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let stamp = format!("{}_{}", meta.len(), mtime_ns);
            let cache_nv12 = driver_dir
                .as_ref()
                .map(|dd| dd.join(format!("placeholder_{width}x{height}.nv12")));
            let cache_meta = cache_nv12
                .as_ref()
                .map(|p| PathBuf::from(format!("{}.meta", p.to_string_lossy())));

            if let (Some(nv_p), Some(meta_p)) = (&cache_nv12, &cache_meta)
                && nv_p.exists()
                && meta_p.exists()
                && let Ok(saved_stamp) = fs::read_to_string(meta_p)
                && saved_stamp.trim() == stamp
                && fs::metadata(nv_p).map(|m| m.len() as u32).unwrap_or(0) == frame_size
                && let Ok(bytes) = fs::read(nv_p)
            {
                return bytes;
            }

            if let Ok(dyn_img) = image::open(&p_path) {
                let rgb = dyn_img.to_rgb8();
                let (iw, ih) = rgb.dimensions();
                let mut bgr = Vec::with_capacity((iw * ih * 3) as usize);
                for px in rgb.pixels() {
                    bgr.push(px[2]);
                    bgr.push(px[1]);
                    bgr.push(px[0]);
                }
                let fitted = fit_image_to_canvas(&bgr, iw, ih, width, height);
                let nv12 = bgr_to_nv12(&fitted, width, height);
                if let (Some(nv_p), Some(meta_p)) = (&cache_nv12, &cache_meta) {
                    if let Some(ref dd) = driver_dir {
                        let _ = fs::create_dir_all(dd);
                    }
                    let _ = fs::write(nv_p, &nv12);
                    let _ = fs::write(meta_p, &stamp);
                }
                return nv12;
            }
        }
    }

    let y_len = (width * height) as usize;
    let uv_len = (width * (height / 2)) as usize;
    let mut fallback = vec![0u8; y_len + uv_len];
    fallback[y_len..].fill(128u8);
    fallback
}
