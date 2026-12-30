use serde::{Deserialize, Serialize};

use crate::core::media_item::{ItemType, MediaItem, MediaItemDict};

use super::compositor::blit_item_onto_canvas;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneDict {
    pub name: String,
    pub items: Vec<MediaItemDict>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneCollectionDict {
    pub active_scene: Option<String>,
    pub scenes: Vec<SceneDict>,
}

/// A myCam Scene containing multiple media layers ordered by Z-Index (index 0 = bottom).
pub struct Scene {
    pub name: String,
    pub items: Vec<MediaItem>,
    pub dirty: bool,
    composite_rgba: Vec<u8>,
    composite_bgr: Vec<u8>,
    composite_size: (u32, u32),
}

impl Scene {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            items: Vec::new(),
            dirty: true,
            composite_rgba: Vec::new(),
            composite_bgr: Vec::new(),
            composite_size: (0, 0),
        }
    }

    pub fn ensure_loaded(&mut self) {
        let mut changed = false;
        for item in &mut self.items {
            if !item.media_loaded {
                item.ensure_loaded(true);
                changed = true;
            }
        }
        if changed {
            self.dirty = true;
        }
    }

    pub fn on_deactivated(&mut self) {
        for item in &mut self.items {
            item.pause_for_scene_switch();
        }
    }

    pub fn on_activated(&mut self, global_playing: bool) {
        for item in &mut self.items {
            item.resume_for_scene_switch(global_playing);
        }
        self.dirty = true;
    }

    pub fn add_item(&mut self, item: MediaItem) -> u64 {
        let id = item.id;
        self.items.push(item);
        self.dirty = true;
        id
    }

    pub fn remove_item_by_id(&mut self, item_id: u64) -> bool {
        if let Some(idx) = self.items.iter().position(|i| i.id == item_id) {
            let mut item = self.items.remove(idx);
            item.close();
            self.dirty = true;
            return true;
        }
        false
    }

    pub fn find_item(&self, item_id: u64) -> Option<&MediaItem> {
        self.items.iter().find(|i| i.id == item_id)
    }

    pub fn find_item_mut(&mut self, item_id: u64) -> Option<&mut MediaItem> {
        self.items.iter_mut().find(|i| i.id == item_id)
    }

    pub fn move_up(&mut self, item_id: u64) -> bool {
        if let Some(idx) = self.items.iter().position(|i| i.id == item_id)
            && idx + 1 < self.items.len()
        {
            self.items.swap(idx, idx + 1);
            self.dirty = true;
            return true;
        }
        false
    }

    pub fn move_down(&mut self, item_id: u64) -> bool {
        if let Some(idx) = self.items.iter().position(|i| i.id == item_id)
            && idx > 0
        {
            self.items.swap(idx, idx - 1);
            self.dirty = true;
            return true;
        }
        false
    }

    pub fn move_to_top(&mut self, item_id: u64) {
        if let Some(idx) = self.items.iter().position(|i| i.id == item_id) {
            let item = self.items.remove(idx);
            self.items.push(item);
            self.dirty = true;
        }
    }

    pub fn move_to_bottom(&mut self, item_id: u64) {
        if let Some(idx) = self.items.iter().position(|i| i.id == item_id) {
            let item = self.items.remove(idx);
            self.items.insert(0, item);
            self.dirty = true;
        }
    }

    pub fn update_all_videos(&mut self) -> (bool, bool) {
        let mut any_updated = false;
        let mut any_status = false;
        for item in &mut self.items {
            if item.item_type == ItemType::Video && item.visible {
                if item.update_frame() {
                    any_updated = true;
                }
            } else if item.item_type == ItemType::Browser
                && item.visible
                && item.update_browser_frame()
            {
                any_updated = true;
            }
            if item.take_status_dirty() {
                any_status = true;
            }
        }
        if any_updated {
            self.dirty = true;
        }
        (any_updated, any_status)
    }

    /// Composite all visible media layers in Z-order onto cached canvas buffers (returns BGR24).
    pub fn composite(&mut self, canvas_w: u32, canvas_h: u32) -> &[u8] {
        let w = canvas_w.max(2);
        let h = canvas_h.max(2);
        let rgba_len = (w * h * 4) as usize;
        let bgr_len = (w * h * 3) as usize;
        if self.composite_size != (w, h) || self.composite_rgba.len() != rgba_len {
            self.composite_rgba.resize(rgba_len, 0);
            self.composite_bgr.resize(bgr_len, 0);
            self.composite_size = (w, h);
        }

        self.composite_bgr.fill(0);
        for px in self.composite_rgba.chunks_exact_mut(4) {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            px[3] = 255;
        }

        for item in &self.items {
            if !item.visible {
                continue;
            }
            let Some(ref fb) = item.current_frame else {
                continue;
            };
            if fb.width == 0 || fb.height == 0 || item.width <= 0.0 || item.height <= 0.0 {
                continue;
            }
            blit_item_onto_canvas(&mut self.composite_rgba, &mut self.composite_bgr, w, h, item, fb);
        }

        &self.composite_bgr
    }

    pub fn close(&mut self) {
        for item in &mut self.items {
            item.close();
        }
        self.items.clear();
    }

    pub fn to_dict(&self) -> SceneDict {
        SceneDict {
            name: self.name.clone(),
            items: self.items.iter().map(|i| i.to_dict()).collect(),
        }
    }
}
