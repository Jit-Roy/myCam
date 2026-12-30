pub mod geometry;
pub mod painter;

use std::collections::HashMap;

use eframe::egui::{
    self, Color32, ColorImage, Context, CursorIcon, Pos2, Sense, Stroke, TextureHandle,
    TextureOptions, Ui, pos2, vec2,
};

use crate::core::media_item::FrameBuffer;
use crate::core::scene_model::Scene;
use crate::ui::theme::Palette;

use geometry::{
    DragMode, DragStartState, compute_active_rect, compute_pinned_resize, hit_test_handles,
    hit_test_item_at, item_screen_geometry, screen_to_canvas,
};

#[derive(Clone, Debug, Default)]
pub struct CanvasOutput {
    pub selection_changed: bool,
    pub scene_modified: bool,
    pub relink_requested: Option<u64>,
    pub context_menu_item: Option<u64>,
    pub open_context_menu: bool,
}

struct CachedLayerTexture {
    handle: TextureHandle,
    stamp: u64,
}

pub struct VideoCanvas {
    pub selected_item_id: Option<u64>,
    pub context_target_item_id: Option<u64>,
    drag: Option<DragStartState>,
    textures: HashMap<u64, CachedLayerTexture>,
}

impl Default for VideoCanvas {
    fn default() -> Self {
        Self::new()
    }
}

fn frame_stamp(fb: &FrameBuffer) -> u64 {
    let mut h: u64 = ((fb.width as u64) << 32) | (fb.height as u64);
    h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (fb.rgba.as_ptr() as u64);
    let len = fb.rgba.len();
    if len >= 4 {
        let step = (len / 16).max(1);
        let mut idx = 0usize;
        while idx < len {
            h = h.rotate_left(7) ^ (fb.rgba[idx] as u64);
            idx += step;
        }
    }
    h
}

impl VideoCanvas {
    pub fn new() -> Self {
        Self {
            selected_item_id: None,
            context_target_item_id: None,
            drag: None,
            textures: HashMap::new(),
        }
    }

    pub fn prune_unused_textures(&mut self, scene: Option<&Scene>) {
        if let Some(sc) = scene {
            let valid: std::collections::HashSet<u64> = sc.items.iter().map(|i| i.id).collect();
            self.textures.retain(|id, _| valid.contains(id));
        } else {
            self.textures.clear();
        }
    }

    fn get_or_upload_texture(
        &mut self,
        ctx: &Context,
        item_id: u64,
        fb: &FrameBuffer,
    ) -> TextureHandle {
        let stamp = frame_stamp(fb);
        if let Some(cached) = self.textures.get(&item_id)
            && cached.stamp == stamp
            && cached.handle.resolution() == [fb.width as usize, fb.height as usize]
        {
            return cached.handle.clone();
        }

        let image = ColorImage::from_rgba_unmultiplied(
            [fb.width as usize, fb.height as usize],
            &fb.rgba,
        );
        if let Some(cached) = self.textures.get_mut(&item_id) {
            cached.handle.set(image, TextureOptions::LINEAR);
            cached.stamp = stamp;
            cached.handle.clone()
        } else {
            let h = ctx.load_texture(
                format!("canvas_layer_{item_id}"),
                image,
                TextureOptions::LINEAR,
            );
            self.textures.insert(
                item_id,
                CachedLayerTexture {
                    handle: h.clone(),
                    stamp,
                },
            );
            h
        }
    }

    fn handle_pointer_interaction(
        &mut self,
        ui: &Ui,
        ctx: &Context,
        widget_rect: egui::Rect,
        active_rect: egui::Rect,
        scale: f32,
        response: &egui::Response,
        sc: &mut Scene,
        out: &mut CanvasOutput,
    ) {
        if let Some(sel_id) = self.selected_item_id
            && sc.find_item(sel_id).is_none()
        {
            self.selected_item_id = None;
        }

        let selected_handles = self.selected_item_id.and_then(|sid| {
            sc.find_item(sid).filter(|i| i.visible).map(|item| {
                let (_, h) = item_screen_geometry(
                    active_rect,
                    scale,
                    item.pos_x,
                    item.pos_y,
                    item.width,
                    item.height,
                    item.rotation,
                );
                h
            })
        });

        if let Some(hover_pos) = response.hover_pos() {
            if let Some(ref handles) = selected_handles {
                match hit_test_handles(handles, hover_pos) {
                    DragMode::Rotate => ctx.set_cursor_icon(CursorIcon::PointingHand),
                    DragMode::Resize(idx) => ctx.set_cursor_icon(match idx {
                        0 | 4 => CursorIcon::ResizeNwSe,
                        2 | 6 => CursorIcon::ResizeNeSw,
                        1 | 5 => CursorIcon::ResizeVertical,
                        _ => CursorIcon::ResizeHorizontal,
                    }),
                    DragMode::Move | DragMode::None => {
                        let (cx, cy) = screen_to_canvas(active_rect, scale, hover_pos);
                        if hit_test_item_at(sc, cx, cy).is_some() {
                            ctx.set_cursor_icon(if self.drag.is_some() {
                                CursorIcon::Grabbing
                            } else {
                                CursorIcon::Grab
                            });
                        }
                    }
                }
            } else {
                let (cx, cy) = screen_to_canvas(active_rect, scale, hover_pos);
                if hit_test_item_at(sc, cx, cy).is_some() {
                    ctx.set_cursor_icon(CursorIcon::Grab);
                }
            }
        }

        if ui.input(|i| i.pointer.primary_pressed())
            && let Some(press_pos) = ui.input(|i| i.pointer.interact_pos())
            && widget_rect.contains(press_pos)
        {
            let (cx, cy) = screen_to_canvas(active_rect, scale, press_pos);
            let mut started_mode = DragMode::None;
            let mut target_id = None;

            if let Some(ref handles) = selected_handles {
                let hmode = hit_test_handles(handles, press_pos);
                if hmode != DragMode::None {
                    started_mode = hmode;
                    target_id = self.selected_item_id;
                }
            }

            if started_mode == DragMode::None {
                if let Some(hit_id) = hit_test_item_at(sc, cx, cy) {
                    if self.selected_item_id != Some(hit_id) {
                        self.selected_item_id = Some(hit_id);
                        out.selection_changed = true;
                    }
                    target_id = Some(hit_id);
                    started_mode = DragMode::Move;
                } else if self.selected_item_id.is_some() {
                    self.selected_item_id = None;
                    out.selection_changed = true;
                }
            }

            if let Some(tid) = target_id
                && let Some(item) = sc.find_item(tid)
                && !item.locked
                && started_mode != DragMode::None
            {
                self.drag = Some(DragStartState {
                    item_id: tid,
                    mode: started_mode,
                    start_canvas_pos: (cx, cy),
                    start_x: item.pos_x,
                    start_y: item.pos_y,
                    start_w: item.width,
                    start_h: item.height,
                    start_rot: item.rotation,
                });
            }
        }

        if ui.input(|i| i.pointer.primary_down())
            && let Some(ref dstate) = self.drag
            && let Some(cur_pos) = ui.input(|i| i.pointer.interact_pos())
            && let Some(item) = sc.find_item_mut(dstate.item_id)
        {
            let (cx, cy) = screen_to_canvas(active_rect, scale, cur_pos);
            match dstate.mode {
                DragMode::Move => {
                    let nx = dstate.start_x + (cx - dstate.start_canvas_pos.0);
                    let ny = dstate.start_y + (cy - dstate.start_canvas_pos.1);
                    if (item.pos_x - nx).abs() > 0.05 || (item.pos_y - ny).abs() > 0.05 {
                        item.pos_x = nx;
                        item.pos_y = ny;
                        sc.dirty = true;
                        out.scene_modified = true;
                    }
                }
                DragMode::Rotate => {
                    let icx = dstate.start_x + dstate.start_w * 0.5;
                    let icy = dstate.start_y + dstate.start_h * 0.5;
                    let deg = (cy - icy).atan2(cx - icx).to_degrees() + 90.0;
                    let norm = ((deg % 360.0) + 360.0) % 360.0;
                    if (item.rotation - norm).abs() > 0.05 {
                        item.rotation = norm;
                        sc.dirty = true;
                        out.scene_modified = true;
                    }
                }
                DragMode::Resize(idx) => {
                    let shift = ui.input(|i| i.modifiers.shift);
                    let (nx, ny, nw, nh) = compute_pinned_resize(dstate, idx, cx, cy, shift);
                    item.pos_x = nx;
                    item.pos_y = ny;
                    item.width = nw;
                    item.height = nh;
                    sc.dirty = true;
                    out.scene_modified = true;
                }
                DragMode::None => {}
            }
        }

        if !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None;
        }

        if response.double_clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let (cx, cy) = screen_to_canvas(active_rect, scale, pos);
            if let Some(hit_id) = hit_test_item_at(sc, cx, cy) {
                if self.selected_item_id != Some(hit_id) {
                    self.selected_item_id = Some(hit_id);
                    out.selection_changed = true;
                }
                if let Some(item) = sc.find_item(hit_id)
                    && item.is_missing
                {
                    out.relink_requested = Some(hit_id);
                }
            }
        }

        if response.secondary_clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let (cx, cy) = screen_to_canvas(active_rect, scale, pos);
            if let Some(hit_id) = hit_test_item_at(sc, cx, cy) {
                if self.selected_item_id != Some(hit_id) {
                    self.selected_item_id = Some(hit_id);
                    out.selection_changed = true;
                }
                self.context_target_item_id = Some(hit_id);
            } else {
                self.context_target_item_id = self.selected_item_id;
            }
            out.context_menu_item = self.context_target_item_id;
            out.open_context_menu = true;
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        scene: Option<&mut Scene>,
        canvas_w: u32,
        canvas_h: u32,
        context_menu_contents: impl FnOnce(&mut Ui, Option<u64>),
    ) -> CanvasOutput {
        let mut out = CanvasOutput::default();
        let desired = vec2(
            ui.available_width().max(160.0),
            ui.available_height().max(90.0),
        );
        let (widget_rect, response) =
            ui.allocate_exact_size(desired, Sense::click_and_drag());

        let (active_rect, scale) =
            compute_active_rect(widget_rect, canvas_w as f32, canvas_h as f32);

        let painter = ui.painter_at(widget_rect);
        painter.rect_filled(widget_rect, 0.0, Palette::WINDOW_BG);

        {
            let active_painter = painter.with_clip_rect(active_rect);
            active_painter.rect_filled(active_rect, 0.0, Palette::CANVAS_ACTIVE_BG);
            let ch_stroke = Stroke::new(1.0, Palette::CANVAS_CROSSHAIR);
            painter::draw_dashed_line(
                &active_painter,
                pos2(active_rect.center().x, active_rect.min.y),
                pos2(active_rect.center().x, active_rect.max.y),
                ch_stroke,
                4.0,
                4.0,
            );
            painter::draw_dashed_line(
                &active_painter,
                pos2(active_rect.min.x, active_rect.center().y),
                pos2(active_rect.max.x, active_rect.center().y),
                ch_stroke,
                4.0,
                4.0,
            );
        }

        let ctx = ui.ctx().clone();
        if let Some(sc) = scene {
            self.handle_pointer_interaction(
                ui,
                &ctx,
                widget_rect,
                active_rect,
                scale,
                &response,
                sc,
                &mut out,
            );

            let mut layer_draw_list: Vec<([Pos2; 4], egui::TextureId, bool, bool)> =
                Vec::with_capacity(sc.items.len());
            for item in &sc.items {
                if !item.visible {
                    continue;
                }
                if let Some(ref fb) = item.current_frame {
                    let tex = self.get_or_upload_texture(&ctx, item.id, fb);
                    let (corners, _) = item_screen_geometry(
                        active_rect,
                        scale,
                        item.pos_x,
                        item.pos_y,
                        item.width,
                        item.height,
                        item.rotation,
                    );
                    layer_draw_list.push((corners, tex.id(), item.flip_h, item.flip_v));
                }
            }

            let dim = Color32::from_rgba_unmultiplied(255, 255, 255, 90);
            for &(corners, tex_id, flip_h, flip_v) in &layer_draw_list {
                for strip in painter::outer_strips(widget_rect, active_rect) {
                    if strip.is_positive() {
                        painter.with_clip_rect(strip).add(painter::build_textured_quad(
                            corners, tex_id, flip_h, flip_v, dim,
                        ));
                    }
                }
                painter::paint_overflow_layer_stripes(&painter, widget_rect, active_rect, corners);
            }

            let active_painter = painter.with_clip_rect(active_rect);
            for &(corners, tex_id, flip_h, flip_v) in &layer_draw_list {
                active_painter.add(painter::build_textured_quad(
                    corners,
                    tex_id,
                    flip_h,
                    flip_v,
                    Color32::WHITE,
                ));
            }

            painter::paint_canvas_borders(&painter, active_rect);

            if let Some(sel_id) = self.selected_item_id
                && let Some(item) = sc.find_item(sel_id)
                && item.visible
            {
                let (corners, handles) = item_screen_geometry(
                    active_rect,
                    scale,
                    item.pos_x,
                    item.pos_y,
                    item.width,
                    item.height,
                    item.rotation,
                );
                painter::paint_selection_gizmo(&painter, widget_rect, corners, handles);
            }
        } else {
            painter::paint_canvas_borders(&painter, active_rect);
        }

        let target_id = self.context_target_item_id;
        response.context_menu(|ui| {
            context_menu_contents(ui, target_id);
        });

        out
    }
}
