use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use eframe::egui::{self, ViewportCommand};

use super::MyCamApp;

#[derive(Default)]
pub struct AuditRunnerState {
    pub frames: u32,
    pub stage: u8,
    pub wait_until_frame: u32,
    pub pending_writes: Arc<AtomicUsize>,
    pub waiting_finish: bool,
}

fn save_color_image_png(img: Arc<egui::ColorImage>, dest: PathBuf, pending: Arc<AtomicUsize>) {
    let w = img.width() as u32;
    let h = img.height() as u32;
    let raw = img.as_raw().to_vec();
    std::thread::spawn(move || {
        if let Some(parent) = dest.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Some(buf) = image::RgbaImage::from_raw(w, h, raw) {
            let _ = buf.save(&dest);
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

impl MyCamApp {
    fn trigger_png(&self, ctx: &egui::Context, dir: &std::path::Path, file_name: &str) {
        let dest = dir.join(file_name);
        let pending = Arc::clone(&self.audit_runner.pending_writes);
        pending.fetch_add(1, Ordering::SeqCst);
        ctx.request_screenshot(move |img| {
            save_color_image_png(img, dest, pending);
        });
    }

    pub fn step_audit_and_screenshots(&mut self, ctx: &egui::Context) {
        if self.config.headless_audit_output.is_none() && self.config.screenshot_dir.is_none() {
            return;
        }
        self.audit_runner.frames = self.audit_runner.frames.saturating_add(1);
        let f = self.audit_runner.frames;

        if let Some(ref sdir) = self.config.screenshot_dir.clone() {
            if f < self.audit_runner.wait_until_frame {
                ctx.request_repaint();
                return;
            }
            match self.audit_runner.stage {
                // Stage 0: Settled Normal -> capture without mutating
                0 if f >= 5 => {
                    if let Some(ref json_path) = self.config.headless_audit_output
                        && let Ok(json) = serde_json::to_string_pretty(&self.audit)
                    {
                        let _ = std::fs::write(json_path, json);
                    }
                    self.trigger_png(ctx, sdir, "rust_normal.png");
                    self.audit_runner.wait_until_frame = f + 3;
                    self.audit_runner.stage = 1;
                }
                // Stage 1: Switch to LIVE & settle
                1 => {
                    self.toggle_virtual_camera();
                    self.audit_runner.wait_until_frame = f + 3;
                    self.audit_runner.stage = 2;
                }
                // Stage 2: Capture LIVE without mutating
                2 => {
                    self.trigger_png(ctx, sdir, "rust_live.png");
                    self.audit_runner.wait_until_frame = f + 3;
                    self.audit_runner.stage = 3;
                }
                // Stage 3: Toggle LIVE off, add Missing video & settle
                3 => {
                    if self.is_live {
                        self.toggle_virtual_camera();
                    }
                    if let Some(ref miss) = self.config.seed_missing.clone() {
                        self.add_media_file_path(miss);
                    }
                    self.audit_runner.wait_until_frame = f + 3;
                    self.audit_runner.stage = 4;
                }
                // Stage 4: Capture Missing state without mutating
                4 => {
                    self.trigger_png(ctx, sdir, "rust_missing.png");
                    self.audit_runner.wait_until_frame = f + 3;
                    self.audit_runner.stage = 5;
                }
                // Stage 5: Open MediaPropertiesDialog & settle
                5 => {
                    if let Some(id) = self.video_canvas.selected_item_id {
                        self.open_properties_for_item(id);
                    }
                    self.audit_runner.wait_until_frame = f + 4;
                    self.audit_runner.stage = 6;
                }
                // Stage 6: Capture MediaPropertiesDialog
                6 => {
                    self.trigger_png(ctx, sdir, "rust_media_dialog.png");
                    self.audit_runner.wait_until_frame = f + 3;
                    self.audit_runner.stage = 7;
                }
                // Stage 7: Open BrowserPropertiesDialog & settle
                7 => {
                    self.media_dialog.is_open = false;
                    self.browser_dialog.open_new();
                    self.audit_runner.wait_until_frame = f + 4;
                    self.audit_runner.stage = 8;
                }
                // Stage 8: Capture BrowserPropertiesDialog
                8 => {
                    self.trigger_png(ctx, sdir, "rust_browser_dialog.png");
                    self.audit_runner.wait_until_frame = f + 3;
                    self.audit_runner.stage = 9;
                }
                // Stage 9: Open CameraCloakDialog & settle
                9 => {
                    self.browser_dialog.is_open = false;
                    let cur_cam = self.camera_identity.clone();
                    self.cloak_dialog.open(&cur_cam, vec![]);
                    self.audit_runner.wait_until_frame = f + 4;
                    self.audit_runner.stage = 10;
                }
                // Stage 10: Capture CameraCloakDialog
                10 => {
                    self.trigger_png(ctx, sdir, "rust_cloak_dialog.png");
                    self.audit_runner.wait_until_frame = f + 3;
                    self.audit_runner.stage = 11;
                }
                // Stage 11: Wait for PNGs to flush cleanly then close
                11 if self.audit_runner.pending_writes.load(Ordering::SeqCst) == 0 => {
                    self.cloak_dialog.is_open = false;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                _ => {}
            }
            ctx.request_repaint();
            return;
        }

        if let Some(ref audit_path) = self.config.headless_audit_output {
            if f >= 3 {
                if let Ok(json) = serde_json::to_string_pretty(&self.audit) {
                    let _ = std::fs::write(audit_path, json);
                }
                self.config.headless_audit_output = None;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
        }
    }
}
