use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use eframe::egui::{self,
    Align, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Margin, Sense, Stroke, Style, TextStyle, Vec2, Visuals,
};
use eframe::egui::style::{ScrollStyle, Selection, WidgetVisuals, Widgets};

pub struct Palette;

impl Palette {
    pub const WINDOW_BG: Color32 = Color32::from_rgb(0, 0, 0);
    pub const TITLEBAR_BG: Color32 = Color32::from_rgb(0, 0, 0);
    pub const TITLEBAR_BORDER: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);

    pub const CARD_BG: Color32 = Color32::from_rgb(0x0c, 0x0c, 0x0c);
    pub const CARD_BORDER: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1c);

    pub const SURFACE_BG: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
    pub const SURFACE_ALT_BG: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
    pub const SURFACE_HOVER: Color32 = Color32::from_rgb(0x1f, 0x1f, 0x1f);
    pub const SURFACE_PRESSED: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2a);
    pub const SURFACE_DISABLED: Color32 = Color32::from_rgb(0x0e, 0x0e, 0x0e);

    pub const WIDGET_BORDER: Color32 = Color32::from_rgb(0x24, 0x24, 0x24);
    pub const INPUT_BORDER: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
    pub const HOVER_BORDER: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
    pub const SUBTLE_BORDER: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);

    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xf0, 0xf0, 0xf0);
    pub const TEXT_WHITE: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xc8, 0xc8, 0xc8);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x8a);
    pub const TEXT_DIM: Color32 = Color32::from_rgb(0x75, 0x75, 0x75);
    pub const TEXT_DARK: Color32 = Color32::from_rgb(0x55, 0x55, 0x55);

    pub const ACCENT_WHITE: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
    pub const ACCENT_WHITE_HOVER: Color32 = Color32::from_rgb(0xe8, 0xe8, 0xe8);
    pub const ACCENT_WHITE_PRESSED: Color32 = Color32::from_rgb(0xd0, 0xd0, 0xd0);
    pub const ACCENT_BLACK: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);

    pub const STATUS_OK_BG: Color32 = Color32::from_rgb(0x16, 0x16, 0x16);
    pub const STATUS_OK_BORDER: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x3a);
    pub const STATUS_MISSING_BG: Color32 = Color32::from_rgb(0x16, 0x16, 0x16);
    pub const STATUS_MISSING_TEXT: Color32 = Color32::from_rgb(0x9a, 0x9a, 0x9a);

    pub const CLOSE_HOVER_BG: Color32 = Color32::from_rgb(0xe8, 0x11, 0x23);
    pub const CAPTION_HOVER_BG: Color32 = Color32::from_rgb(0x1f, 0x1f, 0x1f);

    pub const LIST_SEL_BG: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
    pub const LIST_HOVER_BG: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);

    pub const CANVAS_ACTIVE_BG: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
    pub const CANVAS_CROSSHAIR: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1c);
    pub const CANVAS_BORDER_INNER: Color32 = Color32::from_rgb(0x2e, 0x2e, 0x2e);
    pub const CANVAS_BORDER_OUTER: Color32 = Color32::from_rgb(0x2a, 0x2c, 0x3a);
    pub const CANVAS_CORNER_BRACKET: Color32 = Color32::from_rgb(0x8c, 0x90, 0xa2);
    pub const CANVAS_GIZMO_STEM: Color32 = Color32::from_rgb(0x71, 0x74, 0x82);
}

pub fn win_icons_family() -> FontFamily {
    FontFamily::Name(Arc::from("WinIcons"))
}

pub fn consolas_family() -> FontFamily {
    FontFamily::Monospace
}

fn try_load_windows_font(candidates: &[&str]) -> Option<Vec<u8>> {
    let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
    let fonts_dir = Path::new(&win_dir).join("Fonts");
    for name in candidates {
        let p = fonts_dir.join(name);
        if p.is_file()
            && let Ok(bytes) = std::fs::read(&p)
        {
            return Some(bytes);
        }
    }
    None
}

pub fn build_font_definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();

    // Load Times New Roman cleanly to match PySide6 QFont("Times New Roman", 10)
    if let Some(times_bytes) = try_load_windows_font(&["times.ttf", "TIMES.TTF"]) {
        fonts.font_data.insert(
            "TimesNewRoman".to_owned(),
            Arc::new(FontData::from_owned(times_bytes)),
        );
        if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
            list.insert(0, "TimesNewRoman".to_owned());
        }
    }

    // Load Consolas for monospace timecodes / logs / URL hints
    if let Some(consola_bytes) = try_load_windows_font(&["consola.ttf", "CONSOLA.TTF"]) {
        fonts.font_data.insert(
            "Consolas".to_owned(),
            Arc::new(FontData::from_owned(consola_bytes)),
        );
        if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
            list.insert(0, "Consolas".to_owned());
        }
    }

    // Load Windows Segoe Fluent Icons / Segoe MDL2 Assets for crisp caption icons (\uE921, \uE922, \uE923, \uE8BB)
    let mut win_icon_names = Vec::new();
    if let Some(fluent_bytes) = try_load_windows_font(&["SegoeIcons.ttf", "segmdl2.ttf"]) {
        fonts.font_data.insert(
            "WinIcons".to_owned(),
            Arc::new(FontData::from_owned(fluent_bytes)),
        );
        win_icon_names.push("WinIcons".to_owned());
        if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
            list.push("WinIcons".to_owned());
        }
    }
    fonts.families.insert(win_icons_family(), win_icon_names);

    fonts
}

pub fn apply_obsidian_theme(ctx: &Context) {
    ctx.set_fonts(build_font_definitions());

    let mut style = Style::default();

    let mut text_styles = BTreeMap::new();
    text_styles.insert(TextStyle::Small, FontId::new(11.0, FontFamily::Proportional));
    text_styles.insert(TextStyle::Body, FontId::new(13.0, FontFamily::Proportional));
    text_styles.insert(
        TextStyle::Button,
        FontId::new(13.0, FontFamily::Proportional),
    );
    text_styles.insert(
        TextStyle::Heading,
        FontId::new(14.0, FontFamily::Proportional),
    );
    text_styles.insert(
        TextStyle::Monospace,
        FontId::new(12.5, FontFamily::Monospace),
    );
    style.text_styles = text_styles;

    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = Some(Palette::TEXT_PRIMARY);
    visuals.panel_fill = Palette::WINDOW_BG;
    visuals.window_fill = Palette::CARD_BG;
    visuals.window_stroke = Stroke::new(1.0, Palette::CARD_BORDER);
    visuals.window_corner_radius = CornerRadius::same(6);
    visuals.extreme_bg_color = Palette::SURFACE_ALT_BG;
    visuals.faint_bg_color = Palette::SURFACE_BG;
    visuals.popup_shadow = egui::epaint::Shadow::NONE;
    visuals.window_shadow = egui::epaint::Shadow::NONE;

    visuals.selection = Selection {
        bg_fill: Palette::LIST_SEL_BG,
        stroke: Stroke::new(1.0, Palette::ACCENT_WHITE),
    };

    visuals.widgets = Widgets {
        noninteractive: WidgetVisuals {
            bg_fill: Palette::CARD_BG,
            weak_bg_fill: Palette::CARD_BG,
            bg_stroke: Stroke::new(1.0, Palette::CARD_BORDER),
            corner_radius: CornerRadius::same(4),
            fg_stroke: Stroke::new(1.0, Palette::TEXT_PRIMARY),
            expansion: 0.0,
        },
        inactive: WidgetVisuals {
            bg_fill: Palette::SURFACE_BG,
            weak_bg_fill: Palette::SURFACE_BG,
            bg_stroke: Stroke::new(1.0, Palette::WIDGET_BORDER),
            corner_radius: CornerRadius::same(4),
            fg_stroke: Stroke::new(1.0, Palette::TEXT_PRIMARY),
            expansion: 0.0,
        },
        hovered: WidgetVisuals {
            bg_fill: Palette::SURFACE_HOVER,
            weak_bg_fill: Palette::SURFACE_HOVER,
            bg_stroke: Stroke::new(1.0, Palette::HOVER_BORDER),
            corner_radius: CornerRadius::same(4),
            fg_stroke: Stroke::new(1.0, Palette::TEXT_WHITE),
            expansion: 0.0,
        },
        active: WidgetVisuals {
            bg_fill: Palette::SURFACE_PRESSED,
            weak_bg_fill: Palette::SURFACE_PRESSED,
            bg_stroke: Stroke::new(1.0, Palette::ACCENT_WHITE),
            corner_radius: CornerRadius::same(4),
            fg_stroke: Stroke::new(1.0, Palette::TEXT_WHITE),
            expansion: 0.0,
        },
        open: WidgetVisuals {
            bg_fill: Palette::SURFACE_HOVER,
            weak_bg_fill: Palette::SURFACE_HOVER,
            bg_stroke: Stroke::new(1.0, Palette::HOVER_BORDER),
            corner_radius: CornerRadius::same(4),
            fg_stroke: Stroke::new(1.0, Palette::TEXT_WHITE),
            expansion: 0.0,
        },
    };

    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(6.0, 6.0);
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    style.spacing.interact_size = Vec2::new(26.0, 26.0);
    style.spacing.scroll = ScrollStyle {
        floating: false,
        bar_width: 7.0,
        handle_min_length: 20.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 1.0,
        ..ScrollStyle::solid()
    };

    ctx.set_theme(egui::Theme::Dark);
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_global_style(style);
}

pub fn panel_card_frame(padding: Margin) -> Frame {
    Frame::new()
        .fill(Palette::CARD_BG)
        .stroke(Stroke::new(1.0, Palette::CARD_BORDER))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(padding)
}

pub fn dark_button(label: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(label).color(Palette::TEXT_PRIMARY).size(13.0))
        .fill(Palette::SURFACE_BG)
        .stroke(Stroke::new(1.0, Palette::WIDGET_BORDER))
        .corner_radius(CornerRadius::same(4))
}

pub fn primary_white_button(label: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(label).color(Palette::ACCENT_BLACK).size(13.0).strong())
        .fill(Palette::ACCENT_WHITE)
        .stroke(Stroke::new(1.0, Palette::ACCENT_WHITE))
        .corner_radius(CornerRadius::same(4))
}

pub fn section_header_row(
    ui: &mut egui::Ui,
    icon_tex: Option<(egui::TextureId, Vec2)>,
    title: &str,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if let Some((tex, size)) = icon_tex {
            ui.image((tex, size));
        }
        ui.label(
            egui::RichText::new(title)
                .size(11.5)
                .strong()
                .color(Palette::TEXT_SECONDARY),
        );
    });
}

/// Ellipsizes string on the right cleanly to fit a target character count or width hint.
pub fn elide_right(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars || max_chars <= 3 {
        return text.to_string();
    }
    let mut s: String = text.chars().take(max_chars - 3).collect();
    s.push_str("...");
    s
}

/// Ellipsizes string in the middle ("C:/Users/.../video.mp4") for missing path banner.
pub fn elide_middle(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars || max_chars <= 5 {
        return text.to_string();
    }
    let keep_left = (max_chars - 3) / 2;
    let keep_right = max_chars - 3 - keep_left;
    let left: String = text.chars().take(keep_left).collect();
    let right: String = text.chars().skip(count - keep_right).collect();
    format!("{left}...{right}")
}

/// Draws a standard icon + text clickable dark button with exact size and centered or left content.
pub fn icon_text_button(
    ui: &mut egui::Ui,
    desired_size: Vec2,
    icon: Option<(egui::TextureId, Vec2)>,
    text: &str,
    active_white: bool,
    enabled: bool,
    align_left: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        desired_size,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );

    if ui.is_rect_visible(rect) {
        let hovered = enabled && response.hovered();
        let pressed = enabled && response.is_pointer_button_down_on();

        let (bg, border, text_col) = if active_white {
            if !enabled {
                (Palette::SURFACE_DISABLED, Palette::WIDGET_BORDER, Palette::TEXT_DARK)
            } else if pressed {
                (Palette::ACCENT_WHITE_PRESSED, Palette::ACCENT_WHITE, Palette::ACCENT_BLACK)
            } else if hovered {
                (Palette::ACCENT_WHITE_HOVER, Palette::ACCENT_WHITE, Palette::ACCENT_BLACK)
            } else {
                (Palette::ACCENT_WHITE, Palette::ACCENT_WHITE, Palette::ACCENT_BLACK)
            }
        } else if !enabled {
            (Palette::SURFACE_DISABLED, Palette::CARD_BORDER, Palette::TEXT_DARK)
        } else if pressed {
            (Palette::SURFACE_PRESSED, Palette::HOVER_BORDER, Palette::TEXT_WHITE)
        } else if hovered {
            (Palette::SURFACE_HOVER, Palette::HOVER_BORDER, Palette::TEXT_WHITE)
        } else {
            (Palette::SURFACE_BG, Palette::WIDGET_BORDER, Palette::TEXT_PRIMARY)
        };

        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(4),
            bg,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );

        let font = FontId::new(12.5, FontFamily::Proportional);
        let galley = if text.is_empty() {
            None
        } else {
            Some(painter.layout_no_wrap(text.to_string(), font, text_col))
        };

        let icon_w = icon.map(|(_, s)| s.x).unwrap_or(0.0);
        let gap = if icon.is_some() && !text.is_empty() {
            if desired_size.x < 90.0 { 3.5 } else { 5.0 }
        } else {
            0.0
        };
        let text_w = galley.as_ref().map(|g| g.size().x).unwrap_or(0.0);
        let total_w = icon_w + gap + text_w;

        let start_x = if align_left {
            rect.left() + 10.0
        } else {
            rect.center().x - total_w * 0.5
        };

        let mut cur_x = start_x;
        if let Some((tex, size)) = icon {
            let icon_rect = egui::Rect::from_min_size(
                egui::pos2(cur_x, rect.center().y - size.y * 0.5),
                size,
            );
            let tint = if active_white {
                Palette::ACCENT_BLACK
            } else if enabled {
                Color32::WHITE
            } else {
                Color32::from_gray(90)
            };
            painter.image(
                tex,
                icon_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                tint,
            );
            cur_x += size.x + gap;
        }

        if let Some(g) = galley {
            let y = rect.center().y - g.size().y * 0.5;
            painter.galley(egui::pos2(cur_x, y), g, text_col);
        }
    }

    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

pub fn dialog_close_button(ui: &mut egui::Ui, desired_size: Vec2) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(desired_size, Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, Palette::CLOSE_HOVER_BG);
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "\u{E8BB}",
            FontId::new(10.0, win_icons_family()),
            Palette::TEXT_WHITE,
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn with_align_left_layout<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.with_layout(egui::Layout::left_to_right(Align::Center), add_contents)
        .inner
}
