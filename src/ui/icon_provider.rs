use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{ColorImage, Context, IconData, TextureHandle, TextureId, TextureOptions, Vec2};
use resvg::{tiny_skia, usvg};

use crate::core::get_base_dir;

pub struct IconProvider {
    cache: HashMap<(String, u32), TextureHandle>,
    failed: HashMap<(String, u32), ()>,
}

impl Default for IconProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl IconProvider {
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
            failed: HashMap::new(),
        }
    }

    pub fn icon_dir() -> PathBuf {
        get_base_dir().join("assets").join("icons")
    }

    pub fn get(&mut self, ctx: &Context, name: &str, size: u32) -> Option<TextureId> {
        let key = (name.to_string(), size);
        if let Some(handle) = self.cache.get(&key) {
            return Some(handle.id());
        }
        if self.failed.contains_key(&key) {
            return None;
        }

        let svg_path = Self::icon_dir().join(format!("{name}.svg"));
        if let Ok(bytes) = std::fs::read(&svg_path)
            && let Some(img) = render_svg_to_color_image(&bytes, size, size)
        {
            let tex = ctx.load_texture(
                format!("icon::{name}::{size}"),
                img,
                TextureOptions::LINEAR,
            );
            let id = tex.id();
            self.cache.insert(key, tex);
            return Some(id);
        }

        self.failed.insert(key, ());
        None
    }

    pub fn sized(&mut self, ctx: &Context, name: &str, size: u32) -> Option<(TextureId, Vec2)> {
        self.get(ctx, name, size)
            .map(|id| (id, Vec2::splat(size as f32)))
    }
}

pub fn render_svg_to_color_image(svg_bytes: &[u8], w: u32, h: u32) -> Option<ColorImage> {
    if w == 0 || h == 0 {
        return None;
    }
    let opt = usvg::Options::default();
    let tree = usvg::Tree::from_data(svg_bytes, &opt, &usvg::Resolvers::default()).ok()?;
    let svg_size = tree.size();
    let sx = w as f32 / svg_size.width().max(1.0);
    let sy = h as f32 / svg_size.height().max(1.0);
    let scale = sx.min(sy);
    let tx = (w as f32 - svg_size.width() * scale) * 0.5;
    let ty = (h as f32 - svg_size.height() * scale) * 0.5;

    let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(tx, ty);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    Some(ColorImage::from_rgba_premultiplied(
        [w as usize, h as usize],
        pixmap.data(),
    ))
}

pub fn load_app_window_icon() -> Option<IconData> {
    let dir = IconProvider::icon_dir();
    for candidate in ["app_icon.png", "app_icon.ico"] {
        let p = dir.join(candidate);
        if p.is_file()
            && let Ok(bytes) = std::fs::read(&p)
            && let Ok(img) = image::load_from_memory(&bytes)
        {
            let rgba = img.into_rgba8();
            return Some(IconData {
                width: rgba.width(),
                height: rgba.height(),
                rgba: rgba.into_raw(),
            });
        }
    }
    let svg_path = dir.join("app_icon.svg");
    if let Ok(bytes) = std::fs::read(svg_path)
        && let Some(ci) = render_svg_to_color_image(&bytes, 64, 64)
    {
        return Some(IconData {
            width: 64,
            height: 64,
            rgba: ci.as_raw().to_vec(),
        });
    }
    None
}
