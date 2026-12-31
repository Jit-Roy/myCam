use crate::core::media_item::{FrameBuffer, MediaItem};

pub fn blit_item_onto_canvas(
    dst_rgba: &mut [u8],
    dst_bgr: &mut [u8],
    cw: u32,
    ch: u32,
    item: &MediaItem,
    fb: &FrameBuffer,
) {
    blit_frame_onto_canvas(
        dst_rgba,
        dst_bgr,
        cw,
        ch,
        item.pos_x,
        item.pos_y,
        item.width,
        item.height,
        item.rotation,
        item.flip_h,
        item.flip_v,
        fb,
    );
}

/// Blits a decoded `FrameBuffer` onto RGBA32 and BGR24 canvas buffers with rotation and flip.
#[allow(clippy::too_many_arguments)]
pub fn blit_frame_onto_canvas(
    dst_rgba: &mut [u8],
    dst_bgr: &mut [u8],
    cw: u32,
    ch: u32,
    pos_x: f64,
    pos_y: f64,
    width: f64,
    height: f64,
    rotation: f64,
    flip_h: bool,
    flip_v: bool,
    fb: &FrameBuffer,
) {
    let iw = width;
    let ih = height;
    let fw = fb.width as f64;
    let fh = fb.height as f64;

    if rotation.abs() < 0.001 {
        let x0 = pos_x.floor().max(0.0) as i32;
        let y0 = pos_y.floor().max(0.0) as i32;
        let x1 = (pos_x + iw).ceil().min(cw as f64) as i32;
        let y1 = (pos_y + ih).ceil().min(ch as f64) as i32;
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        for dy in y0..y1 {
            let v = ((dy as f64 + 0.5) - pos_y) / ih;
            if !(0.0..=1.0).contains(&v) {
                continue;
            }
            let tv = if flip_v { 1.0 - v } else { v };
            let sy = ((tv * fh) as u32).min(fb.height - 1) as usize;
            let src_row_off = sy * (fb.width as usize) * 4;
            let dst_y = dy as usize;

            for dx in x0..x1 {
                let u = ((dx as f64 + 0.5) - pos_x) / iw;
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let tu = if flip_h { 1.0 - u } else { u };
                let sx = ((tu * fw) as u32).min(fb.width - 1) as usize;
                let si = src_row_off + sx * 4;
                let a = fb.rgba[si + 3] as u32;
                if a == 0 {
                    continue;
                }
                let d_rgba_i = (dst_y * (cw as usize) + (dx as usize)) * 4;
                let d_bgr_i = (dst_y * (cw as usize) + (dx as usize)) * 3;
                if a == 255 {
                    let (r, g, b) = (fb.rgba[si], fb.rgba[si + 1], fb.rgba[si + 2]);
                    dst_rgba[d_rgba_i] = r;
                    dst_rgba[d_rgba_i + 1] = g;
                    dst_rgba[d_rgba_i + 2] = b;
                    dst_rgba[d_rgba_i + 3] = 255;

                    dst_bgr[d_bgr_i] = b;
                    dst_bgr[d_bgr_i + 1] = g;
                    dst_bgr[d_bgr_i + 2] = r;
                } else {
                    let inv = 255 - a;
                    let nr =
                        ((fb.rgba[si] as u32 * a + dst_rgba[d_rgba_i] as u32 * inv) / 255) as u8;
                    let ng = ((fb.rgba[si + 1] as u32 * a + dst_rgba[d_rgba_i + 1] as u32 * inv)
                        / 255) as u8;
                    let nb = ((fb.rgba[si + 2] as u32 * a + dst_rgba[d_rgba_i + 2] as u32 * inv)
                        / 255) as u8;
                    dst_rgba[d_rgba_i] = nr;
                    dst_rgba[d_rgba_i + 1] = ng;
                    dst_rgba[d_rgba_i + 2] = nb;
                    dst_bgr[d_bgr_i] = nb;
                    dst_bgr[d_bgr_i + 1] = ng;
                    dst_bgr[d_bgr_i + 2] = nr;
                }
            }
        }
        return;
    }

    let cx = pos_x + iw / 2.0;
    let cy = pos_y + ih / 2.0;
    let rad = rotation.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();
    let local_to_canvas = |lx: f64, ly: f64| -> (f64, f64) {
        let rx = lx - iw / 2.0;
        let ry = ly - ih / 2.0;
        (cx + rx * cos_a - ry * sin_a, cy + rx * sin_a + ry * cos_a)
    };
    let canvas_to_local = |px: f64, py: f64| -> (f64, f64) {
        let dx = px - cx;
        let dy = py - cy;
        (
            dx * cos_a + dy * sin_a + iw / 2.0,
            -dx * sin_a + dy * cos_a + ih / 2.0,
        )
    };

    let corners = [
        local_to_canvas(0.0, 0.0),
        local_to_canvas(iw, 0.0),
        local_to_canvas(iw, ih),
        local_to_canvas(0.0, ih),
    ];
    let min_x = corners
        .iter()
        .map(|c| c.0)
        .fold(f64::INFINITY, f64::min)
        .floor()
        .max(0.0) as i32;
    let max_x = corners
        .iter()
        .map(|c| c.0)
        .fold(f64::NEG_INFINITY, f64::max)
        .ceil()
        .min(cw as f64) as i32;
    let min_y = corners
        .iter()
        .map(|c| c.1)
        .fold(f64::INFINITY, f64::min)
        .floor()
        .max(0.0) as i32;
    let max_y = corners
        .iter()
        .map(|c| c.1)
        .fold(f64::NEG_INFINITY, f64::max)
        .ceil()
        .min(ch as f64) as i32;

    for dy in min_y..max_y {
        for dx in min_x..max_x {
            let (lx, ly) = canvas_to_local(dx as f64 + 0.5, dy as f64 + 0.5);
            if lx < 0.0 || lx > iw || ly < 0.0 || ly > ih {
                continue;
            }
            let u = lx / iw;
            let v = ly / ih;
            let tu = if flip_h { 1.0 - u } else { u };
            let tv = if flip_v { 1.0 - v } else { v };
            let sx = ((tu * fw) as u32).min(fb.width - 1) as usize;
            let sy = ((tv * fh) as u32).min(fb.height - 1) as usize;
            let si = (sy * (fb.width as usize) + sx) * 4;
            let a = fb.rgba[si + 3] as u32;
            if a == 0 {
                continue;
            }
            let d_rgba_i = ((dy as usize) * (cw as usize) + (dx as usize)) * 4;
            let d_bgr_i = ((dy as usize) * (cw as usize) + (dx as usize)) * 3;
            let inv = 255 - a;
            let nr = ((fb.rgba[si] as u32 * a + dst_rgba[d_rgba_i] as u32 * inv) / 255) as u8;
            let ng =
                ((fb.rgba[si + 1] as u32 * a + dst_rgba[d_rgba_i + 1] as u32 * inv) / 255) as u8;
            let nb =
                ((fb.rgba[si + 2] as u32 * a + dst_rgba[d_rgba_i + 2] as u32 * inv) / 255) as u8;
            dst_rgba[d_rgba_i] = nr;
            dst_rgba[d_rgba_i + 1] = ng;
            dst_rgba[d_rgba_i + 2] = nb;
            dst_bgr[d_bgr_i] = nb;
            dst_bgr[d_bgr_i + 1] = ng;
            dst_bgr[d_bgr_i + 2] = nr;
        }
    }
}
