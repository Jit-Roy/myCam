use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Vec2,
};

use crate::core::media_item::ItemType;
use crate::ui::icon_provider::IconProvider;
use crate::ui::theme::{self, Palette};

/// Walks parent directories of `file_path` to find the nearest existing directory
/// for native file picker initialization, matching `ui/media_dialog.py::find_existing_start_dir`.
pub fn find_existing_start_dir(file_path: &str) -> Option<PathBuf> {
    let trimmed = file_path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut cur = Path::new(trimmed);
    if cur.is_file() {
        return cur.parent().map(Path::to_path_buf);
    }
    while let Some(parent) = cur.parent() {
        if parent.as_os_str().is_empty() {
            break;
        }
        if parent.is_dir() {
            return Some(parent.to_path_buf());
        }
        cur = parent;
    }
    None
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediaPropertiesAction {
    None,
    Cancel,
    Apply {
        item_id: u64,
        new_path: String,
        is_loop: bool,
    },
}

#[derive(Clone, Debug)]
pub struct MediaPropertiesDialog {
    pub is_open: bool,
    pub item_id: u64,
    pub source_name: String,
    pub item_type: ItemType,
    pub path_edit: String,
    pub is_loop: bool,
}

impl Default for MediaPropertiesDialog {
    fn default() -> Self {
        Self {
            is_open: false,
            item_id: 0,
            source_name: String::new(),
            item_type: ItemType::Video,
            path_edit: String::new(),
            is_loop: true,
        }
    }
}

impl MediaPropertiesDialog {
    pub fn open_for_item(
        &mut self,
        item_id: u64,
        name: &str,
        item_type: ItemType,
        file_path: &str,
        is_loop: bool,
    ) {
        self.is_open = true;
        self.item_id = item_id;
        self.source_name = name.to_string();
        self.item_type = item_type;
        self.path_edit = file_path.to_string();
        self.is_loop = is_loop;
    }

    pub fn current_file_exists(&self) -> bool {
        let trimmed = self.path_edit.trim();
        !trimmed.is_empty() && Path::new(trimmed).is_file()
    }

    pub fn browse_file(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .set_title("Select Media File")
            .add_filter(
                "Media Files",
                &[
                    "mp4", "mkv", "avi", "mov", "webm", "flv", "wmv", "m4v", "ts", "png", "jpg",
                    "jpeg", "bmp", "webp", "gif", "tiff",
                ],
            )
            .add_filter(
                "Videos",
                &["mp4", "mkv", "avi", "mov", "webm", "flv", "wmv", "m4v", "ts"],
            )
            .add_filter(
                "Images",
                &["png", "jpg", "jpeg", "bmp", "webp", "gif", "tiff"],
            )
            .add_filter("All Files", &["*"]);

        if let Some(dir) = find_existing_start_dir(&self.path_edit) {
            dialog = dialog.set_directory(dir);
        }

        if let Some(chosen) = dialog.pick_file() {
            self.path_edit = chosen.to_string_lossy().to_string();
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, icons: &mut IconProvider) -> MediaPropertiesAction {
        if !self.is_open {
            return MediaPropertiesAction::None;
        }

        let mut action = MediaPropertiesAction::None;
        let mut still_open = self.is_open;
        let modal_frame = Frame::new()
            .fill(Palette::CARD_BG)
            .stroke(Stroke::new(1.0, Palette::WIDGET_BORDER))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::ZERO);

        egui::Modal::new(egui::Id::unique("media_properties_dialog"))
            .backdrop_color(Color32::from_rgba_unmultiplied(0, 0, 0, 150))
            .frame(modal_frame)
            .show(ctx, |ui| {
                ui.set_width(520.0);
                ui.set_max_width(520.0);

                Frame::new()
                    .fill(Palette::TITLEBAR_BG)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::symmetric(12, 0))
                    .show(ui, |ui| {
                        ui.set_height(34.0);
                        ui.horizontal_centered(|ui| {
                            ui.label(
                                RichText::new(format!("Media Properties: {}", self.source_name))
                                    .size(13.0)
                                    .strong()
                                    .color(Palette::TEXT_WHITE),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let _ = icons;
                                if theme::dialog_close_button(ui, Vec2::new(34.0, 32.0)).clicked() {
                                    still_open = false;
                                    action = MediaPropertiesAction::Cancel;
                                }
                            });
                        });
                    });

                // Divider line under titlebar
                let (div_rect, _) =
                    ui.allocate_exact_size(Vec2::new(520.0, 1.0), egui::Sense::hover());
                ui.painter().rect_filled(div_rect, 0.0, Palette::TITLEBAR_BORDER);

                Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);

                        // Status header row
                        let exists = self.current_file_exists();
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Local File Status:")
                                    .size(12.5)
                                    .color(Palette::TEXT_SECONDARY),
                            );
                            ui.add_space(6.0);
                            let (badge_text, badge_bg, badge_border, badge_fg) = if exists {
                                (
                                    "Loaded / Found",
                                    Palette::STATUS_OK_BG,
                                    Palette::STATUS_OK_BORDER,
                                    Palette::TEXT_WHITE,
                                )
                            } else {
                                (
                                    "Missing File",
                                    Palette::STATUS_MISSING_BG,
                                    Palette::WIDGET_BORDER,
                                    Palette::STATUS_MISSING_TEXT,
                                )
                            };
                            Frame::new()
                                .fill(badge_bg)
                                .stroke(Stroke::new(1.0, badge_border))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(Margin::symmetric(8, 3))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(badge_text)
                                            .size(11.5)
                                            .strong()
                                            .color(badge_fg),
                                    );
                                });
                        });

                        // File path section
                        ui.label(
                            RichText::new("Media File Path (Edit or Browse to Relink):")
                                .size(12.5)
                                .color(Palette::TEXT_SECONDARY),
                        );

                        ui.horizontal(|ui| {
                            let browse_w = 88.0;
                            let edit_w = (ui.available_width() - browse_w - 8.0).max(160.0);
                            let te = egui::TextEdit::singleline(&mut self.path_edit)
                                .desired_width(edit_w)
                                .min_size(Vec2::new(edit_w, 28.0));
                            let resp = ui.add(te);
                            if resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                still_open = false;
                                action = MediaPropertiesAction::Apply {
                                    item_id: self.item_id,
                                    new_path: self.path_edit.trim().to_string(),
                                    is_loop: self.is_loop,
                                };
                            }
                            if ui
                                .add_sized(Vec2::new(browse_w, 28.0), theme::dark_button("Browse..."))
                                .clicked()
                            {
                                self.browse_file();
                            }
                        });

                        // Repeat / Loop checkbox (videos only, matches Python MediaPropertiesDialog)
                        if self.item_type == ItemType::Video {
                            let check_icon = icons.sized(ctx, "check", 12);
                            theme::obsidian_checkbox(
                                ui,
                                check_icon,
                                &mut self.is_loop,
                                "Repeat / Loop playback",
                            );
                        }

                        ui.add_space(4.0);

                        // Footer buttons
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add_sized(Vec2::new(88.0, 30.0), theme::primary_white_button("Apply"))
                                .clicked()
                            {
                                still_open = false;
                                action = MediaPropertiesAction::Apply {
                                    item_id: self.item_id,
                                    new_path: self.path_edit.trim().to_string(),
                                    is_loop: self.is_loop,
                                };
                            }
                            if ui
                                .add_sized(Vec2::new(88.0, 30.0), theme::dark_button("Cancel"))
                                .clicked()
                            {
                                still_open = false;
                                action = MediaPropertiesAction::Cancel;
                            }
                        });
                    });
            });

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            still_open = false;
            action = MediaPropertiesAction::Cancel;
        }
        self.is_open = still_open;
        action
    }
}
