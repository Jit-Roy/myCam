use std::ffi::c_void;

use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    DIB_RGB_COLORS, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW,
    FONT_CHARSET, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION, FONT_QUALITY, FW_BOLD, SelectObject,
    SetBkColor, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::core::PCWSTR;

use super::types::{FrameBuffer, to_wide_null};

/// Renders centered crisp placeholder text onto a pure black frame using Win32 GDI
/// (exact visual parity with Python OpenCV centered placeholder frame).
pub fn render_placeholder_frame(text: &str, w: u32, h: u32) -> FrameBuffer {
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for px in rgba.chunks_exact_mut(4) {
        px[3] = 255;
    }

    #[cfg(target_os = "windows")]
    unsafe {
        if let hdc = CreateCompatibleDC(None)
            && !hdc.is_invalid()
        {
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w as i32,
                    biHeight: -(h as i32), // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            if let Ok(hbmp) = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                && !bits.is_null()
            {
                let old_bmp = SelectObject(hdc, hbmp.into());
                let font_size = if h <= 360 { -24 } else { -30 };
                let face = to_wide_null("Arial");
                let hfont = CreateFontW(
                    font_size,
                    0,
                    0,
                    0,
                    FW_BOLD.0 as i32,
                    0,
                    0,
                    0,
                    FONT_CHARSET(0),
                    FONT_OUTPUT_PRECISION(0),
                    FONT_CLIP_PRECISION(0),
                    FONT_QUALITY(4),
                    0,
                    PCWSTR(face.as_ptr()),
                );
                let old_font = if !hfont.is_invalid() {
                    Some(SelectObject(hdc, hfont.into()))
                } else {
                    None
                };

                // COLORREF is 0x00BBGGRR -> pure red is 0x000000FF
                SetBkColor(hdc, windows::Win32::Foundation::COLORREF(0x0000_0000));
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, windows::Win32::Foundation::COLORREF(0x0000_00FF));

                let mut wtext: Vec<u16> = text.encode_utf16().collect();
                let mut rc = windows::Win32::Foundation::RECT {
                    left: 0,
                    top: 0,
                    right: w as i32,
                    bottom: h as i32,
                };
                DrawTextW(hdc, &mut wtext, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                let px_bytes = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
                for (dst, src) in rgba.chunks_exact_mut(4).zip(px_bytes.chunks_exact(4)) {
                    dst[0] = src[2];
                    dst[1] = src[1];
                    dst[2] = src[0];
                    dst[3] = 255;
                }

                if let Some(of) = old_font {
                    SelectObject(hdc, of);
                    let _ = DeleteObject(hfont.into());
                }
                SelectObject(hdc, old_bmp);
                let _ = DeleteObject(hbmp.into());
            }
            let _ = DeleteDC(hdc);
        }
    }

    FrameBuffer::from_rgba(w, h, rgba)
}
