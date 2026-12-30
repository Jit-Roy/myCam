use eframe::egui::{
    self, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, epaint::Vertex, pos2,
};

use crate::ui::theme::Palette;

const HANDLE_SIZE: f32 = 7.0;

pub fn build_textured_quad(
    corners: [Pos2; 4],
    tex_id: egui::TextureId,
    flip_h: bool,
    flip_v: bool,
    tint: Color32,
) -> Shape {
    let (u0, u1) = if flip_h { (1.0, 0.0) } else { (0.0, 1.0) };
    let (v0, v1) = if flip_v { (1.0, 0.0) } else { (0.0, 1.0) };

    let mut mesh = Mesh::with_texture(tex_id);
    mesh.vertices = vec![
        Vertex {
            pos: corners[0],
            uv: pos2(u0, v0),
            color: tint,
        },
        Vertex {
            pos: corners[1],
            uv: pos2(u1, v0),
            color: tint,
        },
        Vertex {
            pos: corners[2],
            uv: pos2(u1, v1),
            color: tint,
        },
        Vertex {
            pos: corners[3],
            uv: pos2(u0, v1),
            color: tint,
        },
    ];
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    Shape::mesh(mesh)
}

pub fn draw_dashed_line(
    painter: &Painter,
    a: Pos2,
    b: Pos2,
    stroke: Stroke,
    dash_len: f32,
    gap_len: f32,
) {
    let delta = b - a;
    let len = delta.length();
    if len < 1.0 {
        return;
    }
    let dir = delta / len;
    let mut d = 0.0f32;
    while d < len {
        let end = (d + dash_len).min(len);
        painter.line_segment([a + dir * d, a + dir * end], stroke);
        d += dash_len + gap_len;
    }
}

pub fn outer_strips(widget_rect: Rect, active_rect: Rect) -> [Rect; 4] {
    [
        Rect::from_min_max(
            pos2(widget_rect.min.x, widget_rect.min.y),
            pos2(widget_rect.max.x, active_rect.min.y),
        ),
        Rect::from_min_max(
            pos2(widget_rect.min.x, active_rect.max.y),
            pos2(widget_rect.max.x, widget_rect.max.y),
        ),
        Rect::from_min_max(
            pos2(widget_rect.min.x, active_rect.min.y),
            pos2(active_rect.min.x, active_rect.max.y),
        ),
        Rect::from_min_max(
            pos2(active_rect.max.x, active_rect.min.y),
            pos2(widget_rect.max.x, active_rect.max.y),
        ),
    ]
}

/// Draws semi-transparent diagonal stripe hatches over overflow regions of a layer outside active_rect.
pub fn paint_overflow_layer_stripes(
    painter: &Painter,
    widget_rect: Rect,
    active_rect: Rect,
    corners: [Pos2; 4],
) {
    let min_x = corners.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
    let max_x = corners.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
    let min_y = corners.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let max_y = corners.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
    let qrect = Rect::from_min_max(pos2(min_x, min_y), pos2(max_x, max_y));

    if qrect.min.x >= active_rect.min.x
        && qrect.max.x <= active_rect.max.x
        && qrect.min.y >= active_rect.min.y
        && qrect.max.y <= active_rect.max.y
    {
        return;
    }

    let stripe_color = Color32::from_rgba_unmultiplied(160, 160, 160, 75);
    let stroke = Stroke::new(1.0, stripe_color);
    let step = 10.0f32;

    for strip in outer_strips(widget_rect, active_rect) {
        let clip = strip.intersect(qrect).intersect(widget_rect);
        if !clip.is_positive() {
            continue;
        }
        let sub = painter.with_clip_rect(clip);
        let span = clip.width() + clip.height();
        let mut offset = -clip.height();
        while offset < span {
            let p1 = pos2(clip.min.x + offset, clip.max.y);
            let p2 = pos2(clip.min.x + offset + clip.height(), clip.min.y);
            sub.line_segment([p1, p2], stroke);
            offset += step;
        }
    }
}

pub fn paint_canvas_borders(painter: &Painter, active_rect: Rect) {
    painter.rect_stroke(
        active_rect,
        0.0,
        Stroke::new(1.0, Palette::CANVAS_BORDER_INNER),
        egui::StrokeKind::Inside,
    );
    painter.rect_stroke(
        active_rect.expand(1.0),
        0.0,
        Stroke::new(1.0, Palette::CANVAS_BORDER_OUTER),
        egui::StrokeKind::Outside,
    );

    let bracket = 14.0f32;
    let b_stroke = Stroke::new(1.5, Palette::CANVAS_CORNER_BRACKET);
    let r = active_rect.expand(1.5);
    painter.line_segment([r.min, pos2(r.min.x + bracket, r.min.y)], b_stroke);
    painter.line_segment([r.min, pos2(r.min.x, r.min.y + bracket)], b_stroke);

    let tr = pos2(r.max.x, r.min.y);
    painter.line_segment([tr, pos2(tr.x - bracket, tr.y)], b_stroke);
    painter.line_segment([tr, pos2(tr.x, tr.y + bracket)], b_stroke);

    painter.line_segment([r.max, pos2(r.max.x - bracket, r.max.y)], b_stroke);
    painter.line_segment([r.max, pos2(r.max.x, r.max.y - bracket)], b_stroke);

    let bl = pos2(r.min.x, r.max.y);
    painter.line_segment([bl, pos2(bl.x + bracket, bl.y)], b_stroke);
    painter.line_segment([bl, pos2(bl.x, bl.y - bracket)], b_stroke);
}

pub fn paint_selection_gizmo(
    painter: &Painter,
    widget_rect: Rect,
    corners: [Pos2; 4],
    handles: [Pos2; 9],
) {
    let gizmo = painter.with_clip_rect(widget_rect);
    let box_stroke = Stroke::new(1.5, Palette::ACCENT_WHITE);
    for i in 0..4 {
        gizmo.line_segment([corners[i], corners[(i + 1) % 4]], box_stroke);
    }
    draw_dashed_line(
        &gizmo,
        handles[1],
        handles[8],
        Stroke::new(1.2, Palette::CANVAS_GIZMO_STEM),
        3.0,
        3.0,
    );
    for pt in &handles[0..8] {
        let hrect = Rect::from_center_size(*pt, Vec2::splat(HANDLE_SIZE));
        gizmo.rect(
            hrect,
            0.0,
            Palette::ACCENT_WHITE,
            Stroke::new(1.0, Palette::ACCENT_BLACK),
            egui::StrokeKind::Outside,
        );
    }
    gizmo.circle(
        handles[8],
        4.5,
        Palette::ACCENT_WHITE,
        Stroke::new(1.0, Palette::ACCENT_BLACK),
    );
}
