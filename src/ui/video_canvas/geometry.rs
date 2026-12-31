use eframe::egui::{Pos2, Rect, pos2, vec2};

use crate::core::scene_model::Scene;

pub const MARGIN: f32 = 12.0;
pub const TOP_MARGIN: f32 = 2.5;
pub const BOTTOM_MARGIN: f32 = 2.5;
pub const BADGE_RESERVE_W: f32 = 88.0;
pub const MIN_ITEM_SIZE: f64 = 20.0;
pub const ROT_STEM_PX: f32 = 22.0;
pub const ROT_HIT_RADIUS: f32 = 12.0;
pub const HANDLE_HIT_RADIUS: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragMode {
    None,
    Move,
    Resize(usize), // 0..8 matching TL, T, TR, R, BR, B, BL, L
    Rotate,
}

#[derive(Clone, Debug)]
pub struct DragStartState {
    pub item_id: u64,
    pub mode: DragMode,
    pub start_canvas_pos: (f64, f64),
    pub start_x: f64,
    pub start_y: f64,
    pub start_w: f64,
    pub start_h: f64,
    pub start_rot: f64,
}

/// Returns true when the canvas area is wide enough to reserve the left `OFFLINE`/`LIVE` badge
/// column without forcing the preview below full available height.
pub fn badge_fits_without_shrinking(widget_rect: Rect, canvas_w: f32, canvas_h: f32) -> bool {
    let avail_h = (widget_rect.height() - TOP_MARGIN - BOTTOM_MARGIN).max(16.0);
    let safe_avail_w = (widget_rect.width() - BADGE_RESERVE_W - MARGIN).max(16.0);
    let full_avail_w = (widget_rect.width() - MARGIN * 2.0).max(16.0);
    let scale_h = avail_h / canvas_h.max(1.0);
    let drawn_w_at_full_h = canvas_w.max(1.0) * scale_h;
    safe_avail_w >= drawn_w_at_full_h || safe_avail_w >= full_avail_w
}

pub fn compute_active_rect(widget_rect: Rect, canvas_w: f32, canvas_h: f32) -> (Rect, f32) {
    let full_avail_w = (widget_rect.width() - MARGIN * 2.0).max(16.0);
    let avail_h = (widget_rect.height() - TOP_MARGIN - BOTTOM_MARGIN).max(16.0);
    let scale_full = (full_avail_w / canvas_w.max(1.0)).min(avail_h / canvas_h.max(1.0));
    let drawn_w_full = canvas_w * scale_full;
    let ox_full = widget_rect.left() + MARGIN + (full_avail_w - drawn_w_full) * 0.5;

    let min_safe_x = widget_rect.left() + BADGE_RESERVE_W;
    let (ox, scale, drawn_w, drawn_h) = if ox_full >= min_safe_x {
        (ox_full, scale_full, drawn_w_full, canvas_h * scale_full)
    } else if badge_fits_without_shrinking(widget_rect, canvas_w, canvas_h) {
        let safe_avail_w = (widget_rect.width() - BADGE_RESERVE_W - MARGIN).max(16.0);
        let s = (safe_avail_w / canvas_w.max(1.0)).min(avail_h / canvas_h.max(1.0));
        let dw = canvas_w * s;
        let dh = canvas_h * s;
        let ox = min_safe_x + (safe_avail_w - dw) * 0.5;
        (ox, s, dw, dh)
    } else {
        // Window is too narrow for the left status badge: hide it and reclaim full width.
        (ox_full, scale_full, drawn_w_full, canvas_h * scale_full)
    };
    let oy = widget_rect.top() + TOP_MARGIN + ((avail_h - drawn_h) * 0.5).max(0.0);
    (Rect::from_min_size(pos2(ox, oy), vec2(drawn_w, drawn_h)), scale)
}

pub fn canvas_to_screen(active_rect: Rect, scale: f32, cx: f64, cy: f64) -> Pos2 {
    pos2(
        active_rect.left() + (cx as f32) * scale,
        active_rect.top() + (cy as f32) * scale,
    )
}

pub fn screen_to_canvas(active_rect: Rect, scale: f32, pos: Pos2) -> (f64, f64) {
    let s = (scale.max(1e-5)) as f64;
    (
        (pos.x - active_rect.left()) as f64 / s,
        (pos.y - active_rect.top()) as f64 / s,
    )
}

/// Computes rotated quad corners `[TL, TR, BR, BL]` in screen space and edge/rot handles `[0..=8]`.
pub fn item_screen_geometry(
    active_rect: Rect,
    scale: f32,
    pos_x: f64,
    pos_y: f64,
    w: f64,
    h: f64,
    rot_deg: f64,
) -> ([Pos2; 4], [Pos2; 9]) {
    let cx = pos_x + w * 0.5;
    let cy = pos_y + h * 0.5;
    let rad = rot_deg.to_radians();
    let (sin_r, cos_r) = (rad.sin(), rad.cos());

    let to_scr = |lx: f64, ly: f64| -> Pos2 {
        let rx = cx + lx * cos_r - ly * sin_r;
        let ry = cy + lx * sin_r + ly * cos_r;
        canvas_to_screen(active_rect, scale, rx, ry)
    };

    let hw = w * 0.5;
    let hh = h * 0.5;

    let tl = to_scr(-hw, -hh);
    let tr = to_scr(hw, -hh);
    let br = to_scr(hw, hh);
    let bl = to_scr(-hw, hh);

    let t = to_scr(0.0, -hh);
    let r = to_scr(hw, 0.0);
    let b = to_scr(0.0, hh);
    let l = to_scr(-hw, 0.0);

    // Local up vector (0, -1) rotated in screen space: (sin_r, -cos_r)
    let rot = pos2(
        t.x + (sin_r as f32) * ROT_STEM_PX,
        t.y - (cos_r as f32) * ROT_STEM_PX,
    );

    ([tl, tr, br, bl], [tl, t, tr, r, br, b, bl, l, rot])
}

pub fn hit_test_item_at(scene: &Scene, cx: f64, cy: f64) -> Option<u64> {
    for item in scene.items.iter().rev() {
        if !item.visible {
            continue;
        }
        let (lx, ly) = item.canvas_to_local(cx, cy);
        if (0.0..=item.width).contains(&lx) && (0.0..=item.height).contains(&ly) {
            return Some(item.id);
        }
    }
    None
}

pub fn hit_test_handles(handles: &[Pos2; 9], ptr: Pos2) -> DragMode {
    if handles[8].distance(ptr) <= ROT_HIT_RADIUS {
        return DragMode::Rotate;
    }
    for idx in [0usize, 2, 4, 6, 1, 3, 5, 7] {
        if handles[idx].distance(ptr) <= HANDLE_HIT_RADIUS {
            return DragMode::Resize(idx);
        }
    }
    DragMode::None
}

/// Applies corner/edge resize keeping the opposite anchor fixed in rotated local space.
pub fn compute_pinned_resize(
    dstate: &DragStartState,
    idx: usize,
    cx: f64,
    cy: f64,
    keep_aspect: bool,
) -> (f64, f64, f64, f64) {
    let icx = dstate.start_x + dstate.start_w * 0.5;
    let icy = dstate.start_y + dstate.start_h * 0.5;
    let rad = (-dstate.start_rot).to_radians();
    let (sin_a, cos_a) = (rad.sin(), rad.cos());

    let ddx = cx - icx;
    let ddy = cy - icy;
    let lx = ddx * cos_a - ddy * sin_a;
    let ly = ddx * sin_a + ddy * cos_a;

    let hw = dstate.start_w * 0.5;
    let hh = dstate.start_h * 0.5;
    let mut l_left = -hw;
    let mut l_right = hw;
    let mut l_top = -hh;
    let mut l_bottom = hh;

    if matches!(idx, 0 | 6 | 7) {
        l_left = lx.min(l_right - MIN_ITEM_SIZE);
    }
    if matches!(idx, 2 | 3 | 4) {
        l_right = lx.max(l_left + MIN_ITEM_SIZE);
    }
    if matches!(idx, 0 | 1 | 2) {
        l_top = ly.min(l_bottom - MIN_ITEM_SIZE);
    }
    if matches!(idx, 4 | 5 | 6) {
        l_bottom = ly.max(l_top + MIN_ITEM_SIZE);
    }

    if keep_aspect && matches!(idx, 0 | 2 | 4 | 6) && dstate.start_h > 1.0 {
        let aspect = dstate.start_w / dstate.start_h;
        let nw = (l_right - l_left).max(MIN_ITEM_SIZE);
        let nh = (nw / aspect).max(MIN_ITEM_SIZE);
        if matches!(idx, 0 | 2) {
            l_top = l_bottom - nh;
        } else {
            l_bottom = l_top + nh;
        }
    }

    let new_w = (l_right - l_left).max(MIN_ITEM_SIZE);
    let new_h = (l_bottom - l_top).max(MIN_ITEM_SIZE);
    let mid_lx = (l_left + l_right) * 0.5;
    let mid_ly = (l_top + l_bottom) * 0.5;

    let inv_rad = dstate.start_rot.to_radians();
    let (is_a, ic_a) = (inv_rad.sin(), inv_rad.cos());
    let new_cx = icx + mid_lx * ic_a - mid_ly * is_a;
    let new_cy = icy + mid_lx * is_a + mid_ly * ic_a;

    (new_cx - new_w * 0.5, new_cy - new_h * 0.5, new_w, new_h)
}
