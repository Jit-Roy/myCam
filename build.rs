use std::path::{Path, PathBuf};

fn copy_webview2_loader() {
    let Ok(out_dir) = std::env::var("OUT_DIR") else {
        return;
    };
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "x64",
        Ok("x86") => "x86",
        Ok("aarch64") => "arm64",
        _ => "x64",
    };
    let out_path = PathBuf::from(&out_dir);
    let Some(build_dir) = out_path
        .ancestors()
        .find(|p| p.file_name().and_then(|s| s.to_str()) == Some("build"))
    else {
        return;
    };
    let Some(target_profile_dir) = build_dir.parent() else {
        return;
    };

    let mut candidates: Vec<PathBuf> = Vec::new();
    let nested_pkg_dir = build_dir.join("webview2-com-sys");
    if nested_pkg_dir.is_dir() {
        if let Ok(sub_entries) = std::fs::read_dir(&nested_pkg_dir) {
            for sub in sub_entries.flatten() {
                let candidate = sub.path().join("out").join(arch).join("WebView2Loader.dll");
                if candidate.is_file() {
                    candidates.push(candidate);
                }
            }
        }
    }
    if let Ok(entries) = std::fs::read_dir(build_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("webview2-com-sys-") {
                let candidate = entry.path().join("out").join(arch).join("WebView2Loader.dll");
                if candidate.is_file() {
                    candidates.push(candidate);
                }
            }
        }
    }

    candidates.sort_by_key(|p| {
        std::fs::metadata(p)
            .and_then(|m| m.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
    });
    let Some(candidate) = candidates.pop() else {
        return;
    };

    for dest_dir in [target_profile_dir.to_path_buf(), target_profile_dir.join("deps")] {
        if !dest_dir.is_dir() {
            continue;
        }
        let dest = dest_dir.join("WebView2Loader.dll");
        let need_copy = !dest.exists()
            || std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0)
                != std::fs::metadata(&candidate).map(|m| m.len()).unwrap_or(1);
        if need_copy {
            let _ = std::fs::copy(&candidate, &dest);
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icons/app_icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let icon_path = Path::new("assets/icons/app_icon.ico");
        if icon_path.exists() {
            let mut res = winres::WindowsResource::new();
            res.set_icon(icon_path.to_string_lossy().as_ref());
            res.set("ProductName", "myCam");
            res.set("FileDescription", "myCam - Virtual Camera Studio");
            res.set("OriginalFilename", "myCam.exe");
            res.set("InternalName", "myCam");
            res.set("CompanyName", "myCam Studio");
            if let Err(e) = res.compile() {
                println!("cargo:warning=Could not embed Windows icon resource: {e}");
            }
        }
        copy_webview2_loader();
    }
}
