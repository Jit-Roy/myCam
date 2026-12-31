use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use eframe::egui::{self,
    Align, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Margin, Sense, Stroke, Style, TextStyle, Vec2, Visuals,
};
use eframe::egui::style::{ScrollStyle, Selection, WidgetVisuals, Widgets};

pub struct Palette;

pub const CONTROL_HEIGHT: f32 = 30.0;

impl Palette {
    pub const WINDOW_BG: Color32 = Color32::from_rgb(0, 0, 0);
    pub const TITLEBAR_BG: Color32 = Color32::from_rgb(0, 0, 0);
    pub const TITLEBAR_BORDER: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);

    pub const CARD_BG: Color32 = Color32::from_rgb(0x0c, 0x0c, 0x0c);
    pub const CARD_BORDER: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);

    pub const SURFACE_BG: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
    pub const SURFACE_ALT_BG: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
    pub const SURFACE_PRIMARY_BTN: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x1a);
    pub const SURFACE_MINI_BTN: Color32 = Color32::from_rgb(0x16, 0x16, 0x16);
    pub const SURFACE_HOVER: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
    pub const SURFACE_PRESSED: Color32 = Color32::from_rgb(0x10, 0x10, 0x10);
    pub const SURFACE_DISABLED: Color32 = Color32::from_rgb(0x0e, 0x0e, 0x0e);

    pub const WIDGET_BORDER: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
    pub const PRIMARY_BTN_BORDER: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2a);
    pub const IDENTITY_BTN_BORDER: Color32 = Color32::from_rgb(0x24, 0x24, 0x24);
    pub const INPUT_BORDER: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
    pub const MISSING_BORDER: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
    pub const HOVER_BORDER: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
    pub const SUBTLE_BORDER: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);

    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xe0, 0xe0, 0xe0);
    pub const TEXT_WHITE: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
    pub const TEXT_MINI: Color32 = Color32::from_rgb(0xd0, 0xd0, 0xd0);
    pub const TEXT_HEADER: Color32 = Color32::from_rgb(0xcc, 0xcc, 0xcc);
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xc8, 0xc8, 0xc8);
    pub const TEXT_MISSING_PATH: Color32 = Color32::from_rgb(0xd4, 0xd4, 0xd4);
    pub const TEXT_CHECKBOX: Color32 = Color32::from_rgb(0x99, 0x99, 0x99);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x88, 0x88, 0x88);
    pub const TEXT_DIM: Color32 = Color32::from_rgb(0x75, 0x75, 0x75);
    pub const TEXT_DARK: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
    pub const TEXT_TIME_DIM: Color32 = Color32::from_rgb(0x4a, 0x4a, 0x4a);

    pub const ACCENT_WHITE: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
    pub const ACCENT_WHITE_HOVER: Color32 = Color32::from_rgb(0xe4, 0xe4, 0xe7);
    pub const ACCENT_WHITE_PRESSED: Color32 = Color32::from_rgb(0xd0, 0xd0, 0xd0);
    pub const ACCENT_BLACK: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);

    pub const STATUS_OK_BG: Color32 = Color32::from_rgb(0x16, 0x16, 0x16);
    pub const STATUS_OK_BORDER: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x3a);
    pub const STATUS_MISSING_BG: Color32 = Color32::from_rgb(0x16, 0x16, 0x16);
    pub const STATUS_MISSING_TEXT: Color32 = Color32::from_rgb(0x9a, 0x9a, 0x9a);

    pub const CLOSE_HOVER_BG: Color32 = Color32::from_rgb(0xe8, 0x11, 0x23);
    pub const CAPTION_HOVER_BG: Color32 = Color32::from_rgb(0x24, 0x24, 0x24);

    pub const LIST_SEL_BG: Color32 = Color32::from_rgb(0x25, 0x25, 0x25);
    pub const LIST_HOVER_BG: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1c);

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
            fg_stroke: Stroke::new(1.0, Palette::TEXT_WHITE),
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
    style.spacing.menu_margin = Margin::same(6);
    style.spacing.menu_spacing = 2.0;
    style.spacing.interact_size = Vec2::new(26.0, 26.0);
    style.spacing.scroll = ScrollStyle {
        floating: false,
        bar_width: 6.0,
        handle_min_length: 20.0,
        bar_inner_margin: 4.0,
        bar_outer_margin: 1.0,
        foreground_color: true,
        dormant_handle_opacity: 0.85,
        active_handle_opacity: 0.95,
        interact_handle_opacity: 1.0,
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
                .color(Palette::TEXT_HEADER),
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonStyle {
    Primary,
    Identity,
    MiniBorderless,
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
    styled_icon_text_button(
        ui,
        desired_size,
        icon,
        text,
        ButtonStyle::MiniBorderless,
        active_white,
        enabled,
        align_left,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn styled_icon_text_button(
    ui: &mut egui::Ui,
    desired_size: Vec2,
    icon: Option<(egui::TextureId, Vec2)>,
    text: &str,
    style: ButtonStyle,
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

        let (bg, border, radius, strong) = if active_white {
            let r = if style == ButtonStyle::Primary { 6 } else { 4 };
            if !enabled {
                (Palette::SURFACE_DISABLED, Stroke::NONE, r, true)
            } else if pressed {
                (
                    Palette::ACCENT_WHITE_PRESSED,
                    Stroke::new(1.0, Palette::ACCENT_WHITE),
                    r,
                    true,
                )
            } else if hovered {
                (
                    Palette::ACCENT_WHITE_HOVER,
                    Stroke::new(1.0, Palette::ACCENT_WHITE_HOVER),
                    r,
                    true,
                )
            } else {
                (
                    Palette::ACCENT_WHITE,
                    Stroke::new(1.0, Palette::ACCENT_WHITE),
                    r,
                    true,
                )
            }
        } else {
            match style {
                ButtonStyle::Primary => {
                    if !enabled {
                        (Palette::SURFACE_DISABLED, Stroke::NONE, 6, true)
                    } else if pressed {
                        (
                            Palette::SURFACE_ALT_BG,
                            Stroke::new(1.0, Palette::WIDGET_BORDER),
                            6,
                            true,
                        )
                    } else if hovered {
                        (
                            Color32::from_rgb(0x28, 0x28, 0x28),
                            Stroke::new(1.0, Palette::HOVER_BORDER),
                            6,
                            true,
                        )
                    } else {
                        (
                            Palette::SURFACE_PRIMARY_BTN,
                            Stroke::new(1.0, Palette::PRIMARY_BTN_BORDER),
                            6,
                            true,
                        )
                    }
                }
                ButtonStyle::Identity => {
                    if !enabled {
                        (Palette::SURFACE_DISABLED, Stroke::NONE, 5, true)
                    } else if pressed {
                        (
                            Palette::SURFACE_PRESSED,
                            Stroke::new(1.0, Color32::from_rgb(0x1a, 0x1a, 0x1a)),
                            5,
                            true,
                        )
                    } else if hovered {
                        (
                            Color32::from_rgb(0x22, 0x22, 0x22),
                            Stroke::new(1.0, Palette::HOVER_BORDER),
                            5,
                            true,
                        )
                    } else {
                        (
                            Palette::SURFACE_BG,
                            Stroke::new(1.0, Palette::IDENTITY_BTN_BORDER),
                            5,
                            true,
                        )
                    }
                }
                ButtonStyle::MiniBorderless => {
                    if !enabled {
                        (Palette::SURFACE_DISABLED, Stroke::NONE, 4, false)
                    } else if pressed {
                        (Palette::SURFACE_PRESSED, Stroke::NONE, 4, false)
                    } else if hovered {
                        (
                            Color32::from_rgb(0x28, 0x28, 0x28),
                            Stroke::NONE,
                            4,
                            false,
                        )
                    } else {
                        (Palette::SURFACE_MINI_BTN, Stroke::NONE, 4, false)
                    }
                }
            }
        };

        let text_col = if active_white {
            if enabled {
                Palette::ACCENT_BLACK
            } else {
                Palette::TEXT_DARK
            }
        } else if !enabled {
            Palette::TEXT_DARK
        } else if hovered || matches!(style, ButtonStyle::Primary | ButtonStyle::Identity) {
            Palette::TEXT_WHITE
        } else {
            Palette::TEXT_MINI
        };

        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(radius),
            bg,
            border,
            egui::StrokeKind::Inside,
        );

        let font = FontId::new(12.5, FontFamily::Proportional);
        let galley = if text.is_empty() {
            None
        } else {
            Some(painter.layout_no_wrap(text.to_string(), font.clone(), text_col))
        };

        let icon_w = icon.map(|(_, s)| s.x).unwrap_or(0.0);
        let gap = if icon.is_some() && !text.is_empty() {
            if desired_size.x < 90.0 { 3.5 } else { 6.0 }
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
                Palette::TEXT_DARK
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
            painter.galley(egui::pos2(cur_x, y), g.clone(), text_col);
            if strong && matches!(style, ButtonStyle::Primary) && enabled && !active_white {
                // Crisp subtle bold feel for primary action matching QSS font-weight: 700
                painter.galley(egui::pos2(cur_x + 0.35, y), g, text_col);
            }
        }
    }

    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

pub fn obsidian_checkbox(
    ui: &mut egui::Ui,
    check_icon: Option<(egui::TextureId, Vec2)>,
    checked: &mut bool,
    label: &str,
) -> egui::Response {
    let font = FontId::new(12.0, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, Palette::TEXT_CHECKBOX);
    let box_sz = 15.0f32;
    let gap = 7.0f32;
    let total_w = box_sz + gap + galley.size().x + 2.0;
    let total_h = 22.0f32;

    let (rect, response) = ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::click());
    if response.clicked() {
        *checked = !*checked;
    }

    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let box_rect = egui::Rect::from_min_size(
            egui::pos2(rect.min.x, rect.center().y - box_sz * 0.5),
            Vec2::splat(box_sz),
        );
        let (fill, stroke) = if *checked {
            let col = if hovered {
                Palette::ACCENT_WHITE_HOVER
            } else {
                Palette::ACCENT_WHITE
            };
            (col, Stroke::new(1.0, col))
        } else {
            let b = if hovered {
                Color32::from_rgb(0x44, 0x44, 0x44)
            } else {
                Color32::from_rgb(0x28, 0x28, 0x28)
            };
            (Palette::SURFACE_BG, Stroke::new(1.0, b))
        };

        let painter = ui.painter();
        painter.rect(
            box_rect,
            CornerRadius::same(3),
            fill,
            stroke,
            egui::StrokeKind::Inside,
        );

        if *checked {
            if let Some((tex, sz)) = check_icon {
                let ir = egui::Rect::from_center_size(box_rect.center(), sz);
                painter.image(
                    tex,
                    ir,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Palette::ACCENT_BLACK,
                );
            } else {
                let c = box_rect.center();
                let s = Stroke::new(2.0, Palette::ACCENT_BLACK);
                painter.line_segment(
                    [egui::pos2(c.x - 3.5, c.y + 0.5), egui::pos2(c.x - 1.0, c.y + 3.0)],
                    s,
                );
                painter.line_segment(
                    [egui::pos2(c.x - 1.0, c.y + 3.0), egui::pos2(c.x + 4.0, c.y - 3.0)],
                    s,
                );
            }
        }

        let label_col = if hovered {
            Palette::TEXT_WHITE
        } else {
            Palette::TEXT_CHECKBOX
        };
        painter.galley(
            egui::pos2(box_rect.max.x + gap, rect.center().y - galley.size().y * 0.5),
            galley,
            label_col,
        );
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn styled_combo(
    ui: &mut egui::Ui,
    id_salt: &str,
    desired_size: Vec2,
    selected_text: &str,
    chevron: Option<(egui::TextureId, Vec2)>,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    styled_combo_with_popup_width(
        ui,
        id_salt,
        desired_size,
        desired_size.x,
        selected_text,
        chevron,
        add_contents,
    )
}

pub fn styled_combo_with_popup_width(
    ui: &mut egui::Ui,
    id_salt: &str,
    desired_size: Vec2,
    popup_width: f32,
    selected_text: &str,
    chevron: Option<(egui::TextureId, Vec2)>,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let bg = if hovered {
            Palette::SURFACE_PRIMARY_BTN
        } else {
            Palette::SURFACE_BG
        };
        let border = if hovered {
            Color32::from_rgb(0x33, 0x33, 0x33)
        } else {
            Palette::INPUT_BORDER
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(4),
            bg,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );

        let text_max_w = (rect.width() - 32.0).max(20.0);
        let font = FontId::new(12.5, FontFamily::Proportional);
        let galley = painter.layout_no_wrap(selected_text.to_string(), font.clone(), Palette::TEXT_WHITE);
        let text_clip = egui::Rect::from_min_max(
            rect.min,
            egui::pos2(rect.min.x + 10.0 + text_max_w, rect.max.y),
        );
        painter.with_clip_rect(text_clip).galley(
            egui::pos2(rect.min.x + 10.0, rect.center().y - galley.size().y * 0.5),
            galley,
            Palette::TEXT_WHITE,
        );

        if let Some((tex, sz)) = chevron {
            let icon_rect = egui::Rect::from_center_size(
                egui::pos2(rect.max.x - 13.0, rect.center().y),
                sz,
            );
            painter.image(
                tex,
                icon_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                if hovered {
                    Palette::TEXT_WHITE
                } else {
                    Color32::from_rgb(0xd4, 0xd4, 0xd8)
                },
            );
        }
    }

    let popup_id = ui.make_persistent_id(id_salt);
    egui::Popup::from_toggle_button_response(&response)
        .id(popup_id)
        .width(popup_width)
        .frame(
            Frame::new()
                .fill(Palette::SURFACE_ALT_BG)
                .stroke(Stroke::new(1.0, Color32::from_rgb(0x24, 0x24, 0x24)))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::same(4)),
        )
        .show(add_contents);

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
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

/// Renders a modal titlebar flush to the top and right edges of the dialog frame.
/// Returns the close button response so callers can close/cancel on click.
pub fn dialog_titlebar(ui: &mut egui::Ui, title: &str, width: f32) -> egui::Response {
    let bar_h = 34.0f32;
    let close_w = 42.0f32;
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(width, bar_h), Sense::hover());

    let painter = ui.painter();
    painter.rect_filled(
        bar_rect,
        CornerRadius {
            nw: 6,
            ne: 6,
            sw: 0,
            se: 0,
        },
        Palette::TITLEBAR_BG,
    );
    painter.text(
        egui::pos2(bar_rect.min.x + 14.0, bar_rect.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        FontId::new(13.0, FontFamily::Proportional),
        Palette::TEXT_WHITE,
    );

    let close_rect = egui::Rect::from_min_size(
        egui::pos2(bar_rect.max.x - close_w, bar_rect.min.y),
        Vec2::new(close_w, bar_h),
    );
    let close_resp = ui.interact(
        close_rect,
        ui.make_persistent_id(format!("dialog_close_{title}")),
        Sense::click(),
    );
    if ui.is_rect_visible(close_rect) {
        if close_resp.hovered() {
            ui.painter().rect_filled(
                close_rect,
                CornerRadius {
                    nw: 0,
                    ne: 5,
                    sw: 0,
                    se: 0,
                },
                Palette::CLOSE_HOVER_BG,
            );
        }
        ui.painter().text(
            close_rect.center(),
            egui::Align2::CENTER_CENTER,
            "\u{E8BB}",
            FontId::new(10.0, win_icons_family()),
            Palette::TEXT_WHITE,
        );
    }

    let (div_rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter()
        .rect_filled(div_rect, CornerRadius::ZERO, Palette::TITLEBAR_BORDER);

    close_resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn with_align_left_layout<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.with_layout(egui::Layout::left_to_right(Align::Center), add_contents)
        .inner
}

/// Applies uniform Obsidian Monochrome width and row spacing inside a popup context menu.
pub fn configure_context_menu(ui: &mut egui::Ui) {
    ui.set_min_width(236.0);
    ui.set_max_width(236.0);
    ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
}

/// Renders an obsidian context menu item with consistent left/right padding, optional 14px SVG icon,
/// full-width rounded hover highlight, and optional right-aligned dimmed keyboard shortcut hint.
pub fn context_menu_item(
    ui: &mut egui::Ui,
    icon: Option<(egui::TextureId, Vec2)>,
    label: &str,
    shortcut: Option<&str>,
) -> egui::Response {
    let w = ui.available_width().max(220.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let pressed = response.is_pointer_button_down_on();
        let painter = ui.painter();

        if pressed {
            painter.rect_filled(rect, CornerRadius::same(4), Palette::SURFACE_PRIMARY_BTN);
        } else if hovered {
            painter.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(0x22, 0x22, 0x22));
        }

        if let Some((tex, sz)) = icon {
            let icon_tint = if hovered {
                Palette::TEXT_WHITE
            } else {
                Palette::TEXT_SECONDARY
            };
            let icon_rect = egui::Rect::from_min_size(
                egui::pos2(rect.min.x + 12.0, rect.center().y - sz.y * 0.5),
                sz,
            );
            painter.image(
                tex,
                icon_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                icon_tint,
            );
        }

        let text_col = if hovered {
            Palette::TEXT_WHITE
        } else {
            Palette::TEXT_PRIMARY
        };
        painter.text(
            egui::pos2(rect.min.x + 34.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::new(12.5, FontFamily::Proportional),
            text_col,
        );

        if let Some(sc) = shortcut {
            let sc_col = if hovered {
                Palette::TEXT_SECONDARY
            } else {
                Palette::TEXT_DIM
            };
            painter.text(
                egui::pos2(rect.max.x - 12.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                sc,
                FontId::new(11.5, FontFamily::Proportional),
                sc_col,
            );
        }
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Renders a subtle 1px horizontal divider inside an obsidian context menu.
pub fn context_menu_separator(ui: &mut egui::Ui) {
    let w = ui.available_width().max(220.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 9.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let y = rect.center().y;
        ui.painter().line_segment(
            [
                egui::pos2(rect.min.x + 8.0, y),
                egui::pos2(rect.max.x - 8.0, y),
            ],
            Stroke::new(1.0, Color32::from_rgb(0x20, 0x20, 0x20)),
        );
    }
}
