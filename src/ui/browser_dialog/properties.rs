use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Vec2,
};

use crate::ui::icon_provider::IconProvider;
use crate::ui::theme::{self, Palette};

use super::DEFAULT_CSS;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserPropertiesAction {
    None,
    Cancel,
    Apply {
        edit_item_id: Option<u64>,
        url: String,
        width: i32,
        height: i32,
        custom_css: String,
    },
}

#[derive(Clone, Debug)]
pub struct BrowserPropertiesDialog {
    pub is_open: bool,
    pub edit_item_id: Option<u64>,
    pub url_edit: String,
    pub width: i32,
    pub height: i32,
    pub css_edit: String,
}

impl Default for BrowserPropertiesDialog {
    fn default() -> Self {
        Self {
            is_open: false,
            edit_item_id: None,
            url_edit: "https://example.com".to_string(),
            width: 1280,
            height: 720,
            css_edit: DEFAULT_CSS.to_string(),
        }
    }
}

impl BrowserPropertiesDialog {
    pub fn open_new(&mut self) {
        self.is_open = true;
        self.edit_item_id = None;
        self.url_edit = "https://example.com".to_string();
        self.width = 1280;
        self.height = 720;
        self.css_edit = DEFAULT_CSS.to_string();
    }

    pub fn open_edit(&mut self, item_id: u64, url: &str, w: i32, h: i32, custom_css: &str) {
        self.is_open = true;
        self.edit_item_id = Some(item_id);
        self.url_edit = if url.is_empty() {
            "https://example.com".to_string()
        } else {
            url.to_string()
        };
        self.width = w.clamp(100, 7680);
        self.height = h.clamp(100, 4320);
        self.css_edit = custom_css.to_string();
    }

    pub fn normalize_url(&self) -> String {
        let mut url = self.url_edit.trim().to_string();
        if url.is_empty() {
            url = "https://example.com".to_string();
        } else if !url.starts_with("http://")
            && !url.starts_with("https://")
            && !url.starts_with("file://")
            && !url.starts_with("about:")
        {
            url = format!("https://{url}");
        }
        url
    }

    pub fn show(&mut self, ctx: &egui::Context, icons: &mut IconProvider) -> BrowserPropertiesAction {
        if !self.is_open {
            return BrowserPropertiesAction::None;
        }

        let mut action = BrowserPropertiesAction::None;
        let mut still_open = self.is_open;
        let modal_frame = Frame::new()
            .fill(Palette::CARD_BG)
            .stroke(Stroke::new(1.0, Palette::WIDGET_BORDER))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::ZERO);

        egui::Modal::new(egui::Id::unique("browser_properties_dialog"))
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
                                RichText::new("Browser Source (URL)")
                                    .size(13.0)
                                    .strong()
                                    .color(Palette::TEXT_WHITE),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let _ = icons;
                                if theme::dialog_close_button(ui, Vec2::new(32.0, 30.0)).clicked() {
                                    still_open = false;
                                    action = BrowserPropertiesAction::Cancel;
                                }
                            });
                        });
                    });

                let (div_rect, _) =
                    ui.allocate_exact_size(Vec2::new(520.0, 1.0), egui::Sense::hover());
                ui.painter().rect_filled(div_rect, 0.0, Palette::TITLEBAR_BORDER);

                Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);
                        let avail_w = ui.available_width();

                        ui.label(
                            RichText::new("Website URL / Stream Overlay Link:")
                                .size(12.5)
                                .color(Palette::TEXT_SECONDARY),
                        );
                        let url_resp = ui.add(
                            egui::TextEdit::singleline(&mut self.url_edit)
                                .desired_width(avail_w)
                                .min_size(Vec2::new(avail_w, 28.0)),
                        );
                        if url_resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            let url = self.normalize_url();
                            still_open = false;
                            action = BrowserPropertiesAction::Apply {
                                edit_item_id: self.edit_item_id,
                                url,
                                width: self.width.clamp(100, 7680),
                                height: self.height.clamp(100, 4320),
                                custom_css: self.css_edit.clone(),
                            };
                        }

                        // Two-column Render Width / Height layout matching BrowserPropertiesDialog
                        ui.columns(2, |cols| {
                            cols[0].label(
                                RichText::new("Render Width (px):")
                                    .size(12.5)
                                    .color(Palette::TEXT_SECONDARY),
                            );
                            let cw = cols[0].available_width();
                            cols[0].add(
                                egui::DragValue::new(&mut self.width)
                                    .range(100..=7680)
                                    .min_size(Vec2::new(cw, 26.0)),
                            );

                            cols[1].label(
                                RichText::new("Render Height (px):")
                                    .size(12.5)
                                    .color(Palette::TEXT_SECONDARY),
                            );
                            let ch = cols[1].available_width();
                            cols[1].add(
                                egui::DragValue::new(&mut self.height)
                                    .range(100..=4320)
                                    .min_size(Vec2::new(ch, 26.0)),
                            );
                        });

                        ui.label(
                            RichText::new("Custom CSS (Scrollbars & Styling):")
                                .size(12.5)
                                .color(Palette::TEXT_SECONDARY),
                        );
                        egui::ScrollArea::vertical()
                            .max_height(75.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut self.css_edit)
                                        .font(egui::TextStyle::Monospace)
                                        .desired_width(avail_w)
                                        .desired_rows(3),
                                );
                            });

                        ui.add_space(4.0);

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add_sized(
                                    Vec2::new(96.0, 30.0),
                                    theme::primary_white_button("Apply URL"),
                                )
                                .clicked()
                            {
                                let url = self.normalize_url();
                                still_open = false;
                                action = BrowserPropertiesAction::Apply {
                                    edit_item_id: self.edit_item_id,
                                    url,
                                    width: self.width.clamp(100, 7680),
                                    height: self.height.clamp(100, 4320),
                                    custom_css: self.css_edit.clone(),
                                };
                            }
                            if ui
                                .add_sized(Vec2::new(88.0, 30.0), theme::dark_button("Cancel"))
                                .clicked()
                            {
                                still_open = false;
                                action = BrowserPropertiesAction::Cancel;
                            }
                        });
                    });
            });

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            still_open = false;
            action = BrowserPropertiesAction::Cancel;
        }
        self.is_open = still_open;
        action
    }
}
