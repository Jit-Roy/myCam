/// Proportionally fit a BGR24 image of arbitrary aspect ratio into target dimensions
/// with clean black letterbox/pillarbox bars.
pub fn fit_image_to_canvas(
    img_bgr: &[u8],
    src_w: u32,
    src_h: u32,
    target_w: u32,
    target_h: u32,
) -> Vec<u8> {
    if src_w == target_w && src_h == target_h && img_bgr.len() >= (src_w * src_h * 3) as usize {
        return img_bgr[..(src_w * src_h * 3) as usize].to_vec();
    }
    let scale =
        (target_w as f64 / src_w.max(1) as f64).min(target_h as f64 / src_h.max(1) as f64);
    let new_w = ((((src_w as f64 * scale).round() as u32) / 2) * 2)
        .max(2)
        .min(target_w);
    let new_h = ((((src_h as f64 * scale).round() as u32) / 2) * 2)
        .max(2)
        .min(target_h);

    let mut canvas = vec![0u8; (target_w * target_h * 3) as usize];
    if src_w == 0 || src_h == 0 || img_bgr.len() < (src_w * src_h * 3) as usize {
        return canvas;
    }

    let x_off = target_w.saturating_sub(new_w) / 2;
    let y_off = target_h.saturating_sub(new_h) / 2;

    let sx_ratio = src_w as f32 / new_w as f32;
    let sy_ratio = src_h as f32 / new_h as f32;
    let src_stride = (src_w * 3) as usize;
    let dst_stride = (target_w * 3) as usize;

    for dy in 0..new_h {
        let sy_f = (dy as f32 + 0.5) * sy_ratio - 0.5;
        let sy0 = sy_f.floor().clamp(0.0, (src_h - 1) as f32) as usize;
        let sy1 = (sy0 + 1).min((src_h - 1) as usize);
        let fy = (sy_f - sy0 as f32).clamp(0.0, 1.0);
        let inv_fy = 1.0 - fy;

        let dst_row_off = (y_off + dy) as usize * dst_stride + (x_off as usize) * 3;
        let r0 = sy0 * src_stride;
        let r1 = sy1 * src_stride;

        for dx in 0..new_w {
            let sx_f = (dx as f32 + 0.5) * sx_ratio - 0.5;
            let sx0 = sx_f.floor().clamp(0.0, (src_w - 1) as f32) as usize;
            let sx1 = (sx0 + 1).min((src_w - 1) as usize);
            let fx = (sx_f - sx0 as f32).clamp(0.0, 1.0);
            let inv_fx = 1.0 - fx;

            let p00 = r0 + sx0 * 3;
            let p10 = r0 + sx1 * 3;
            let p01 = r1 + sx0 * 3;
            let p11 = r1 + sx1 * 3;
            let dp = dst_row_off + (dx as usize) * 3;

            let w00 = inv_fx * inv_fy;
            let w10 = fx * inv_fy;
            let w01 = inv_fx * fy;
            let w11 = fx * fy;

            for c in 0..3 {
                let v = img_bgr[p00 + c] as f32 * w00
                    + img_bgr[p10 + c] as f32 * w10
                    + img_bgr[p01 + c] as f32 * w01
                    + img_bgr[p11 + c] as f32 * w11;
                canvas[dp + c] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    canvas
}

/// Converts even-dimensioned BGR24 frame into BT.601 NV12 directly into caller's preallocated buffer.
pub fn bgr_to_nv12_into_slice(bgr: &[u8], w: u32, h: u32, out: &mut [u8]) {
    let wu = ((w / 2) * 2) as usize;
    let hu = ((h / 2) * 2) as usize;
    let y_size = wu * hu;
    let required = y_size + y_size / 2;
    if wu == 0 || hu == 0 || bgr.len() < (w as usize) * (h as usize) * 3 || out.len() < required {
        return;
    }

    let stride = (w as usize) * 3;
    let (y_plane, uv_plane) = out[..required].split_at_mut(y_size);

    for row_pair in (0..hu).step_by(2) {
        let r0_bgr = row_pair * stride;
        let r1_bgr = (row_pair + 1) * stride;
        let r0_y = row_pair * wu;
        let r1_y = (row_pair + 1) * wu;
        let r_uv = (row_pair / 2) * wu;

        for col_pair in (0..wu).step_by(2) {
            let p00 = r0_bgr + col_pair * 3;
            let p01 = p00 + 3;
            let p10 = r1_bgr + col_pair * 3;
            let p11 = p10 + 3;

            let (b00, g00, r00) = (bgr[p00] as i32, bgr[p00 + 1] as i32, bgr[p00 + 2] as i32);
            let (b01, g01, r01) = (bgr[p01] as i32, bgr[p01 + 1] as i32, bgr[p01 + 2] as i32);
            let (b10, g10, r10) = (bgr[p10] as i32, bgr[p10 + 1] as i32, bgr[p10 + 2] as i32);
            let (b11, g11, r11) = (bgr[p11] as i32, bgr[p11 + 1] as i32, bgr[p11 + 2] as i32);

            y_plane[r0_y + col_pair] =
                (((66 * r00 + 129 * g00 + 25 * b00 + 128) >> 8) + 16).clamp(0, 255) as u8;
            y_plane[r0_y + col_pair + 1] =
                (((66 * r01 + 129 * g01 + 25 * b01 + 128) >> 8) + 16).clamp(0, 255) as u8;
            y_plane[r1_y + col_pair] =
                (((66 * r10 + 129 * g10 + 25 * b10 + 128) >> 8) + 16).clamp(0, 255) as u8;
            y_plane[r1_y + col_pair + 1] =
                (((66 * r11 + 129 * g11 + 25 * b11 + 128) >> 8) + 16).clamp(0, 255) as u8;

            let avg_r = (r00 + r01 + r10 + r11 + 2) >> 2;
            let avg_g = (g00 + g01 + g10 + g11 + 2) >> 2;
            let avg_b = (b00 + b01 + b10 + b11 + 2) >> 2;

            let u =
                (((-38 * avg_r - 74 * avg_g + 112 * avg_b + 128) >> 8) + 128).clamp(0, 255) as u8;
            let v =
                (((112 * avg_r - 94 * avg_g - 18 * avg_b + 128) >> 8) + 128).clamp(0, 255) as u8;
            uv_plane[r_uv + col_pair] = u;
            uv_plane[r_uv + col_pair + 1] = v;
        }
    }
}

/// Converts BGR24 uint8 slice to owned NV12 byte vector.
pub fn bgr_to_nv12(bgr: &[u8], width: u32, height: u32) -> Vec<u8> {
    let w = (width / 2) * 2;
    let h = (height / 2) * 2;
    let mut out = vec![0u8; (w * h * 3 / 2) as usize];
    bgr_to_nv12_into_slice(bgr, width, height, &mut out);
    out
}
