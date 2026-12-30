//! Scene and SceneManager Models (1:1 port of core/scene_model.py)

pub mod compositor;
pub mod scene;

pub use scene::{Scene, SceneCollectionDict, SceneDict};

use std::collections::BTreeMap;

/// Natural sort key matching Python `re.split(r'(\d+)', name)`
fn natural_sort_key(name: &str) -> Vec<(u8, u64, String)> {
    let mut parts = Vec::new();
    let mut buf = String::new();
    let mut is_digit_mode: Option<bool> = None;

    for ch in name.chars() {
        let d = ch.is_ascii_digit();
        if let Some(m) = is_digit_mode
            && m != d
        {
            if m {
                let n = buf.parse::<u64>().unwrap_or(0);
                parts.push((0, n, String::new()));
            } else {
                parts.push((1, 0, buf.to_lowercase()));
            }
            buf.clear();
        }
        is_digit_mode = Some(d);
        buf.push(ch);
    }
    if !buf.is_empty() {
        if is_digit_mode == Some(true) {
            let n = buf.parse::<u64>().unwrap_or(0);
            parts.push((0, n, String::new()));
        } else {
            parts.push((1, 0, buf.to_lowercase()));
        }
    }
    parts
}

/// Manages scene collections and active scene switching (1:1 port of SceneManager).
pub struct SceneManager {
    pub scenes: BTreeMap<String, Scene>,
    pub ordered_names: Vec<String>,
    pub active_scene_name: Option<String>,
}

impl Default for SceneManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneManager {
    pub fn new() -> Self {
        Self {
            scenes: BTreeMap::new(),
            ordered_names: Vec::new(),
            active_scene_name: None,
        }
    }

    pub fn active_scene(&self) -> Option<&Scene> {
        self.active_scene_name
            .as_ref()
            .and_then(|name| self.scenes.get(name))
    }

    pub fn active_scene_mut(&mut self) -> Option<&mut Scene> {
        self.active_scene_name
            .clone()
            .and_then(move |name| self.scenes.get_mut(&name))
    }

    pub fn get_next_scene_name(&self) -> String {
        let mut idx = 1u32;
        loop {
            let candidate = format!("Scene {idx}");
            if !self
                .scenes
                .keys()
                .any(|k| k.eq_ignore_ascii_case(&candidate))
            {
                return candidate;
            }
            idx += 1;
        }
    }

    pub fn sort_scenes(&mut self) {
        let mut keys: Vec<String> = self.scenes.keys().cloned().collect();
        keys.sort_by_key(|k| natural_sort_key(k));
        self.ordered_names = keys;
    }

    pub fn create_scene(&mut self, name: Option<&str>, set_active: bool) -> String {
        let mut resolved = match name {
            Some(n) if !n.trim().is_empty() => n.trim().to_string(),
            _ => self.get_next_scene_name(),
        };
        if self.scenes.contains_key(&resolved) {
            let mut idx = 2u32;
            while self.scenes.contains_key(&format!("{resolved} {idx}")) {
                idx += 1;
            }
            resolved = format!("{resolved} {idx}");
        }

        self.scenes.insert(resolved.clone(), Scene::new(&resolved));
        self.sort_scenes();

        if set_active || self.active_scene_name.is_none() {
            self.set_active_scene(&resolved, true);
        }
        resolved
    }

    pub fn remove_scene(&mut self, name: &str) {
        if let Some(mut scene) = self.scenes.remove(name) {
            scene.close();
            self.sort_scenes();
            if self.active_scene_name.as_deref() == Some(name) {
                self.active_scene_name = self.ordered_names.first().cloned();
            }
        }
    }

    pub fn set_active_scene(&mut self, name: &str, global_playing: bool) -> bool {
        if !self.scenes.contains_key(name) || self.active_scene_name.as_deref() == Some(name) {
            return false;
        }
        if let Some(prev_name) = self.active_scene_name.clone()
            && let Some(prev_scene) = self.scenes.get_mut(&prev_name)
        {
            prev_scene.on_deactivated();
        }
        self.active_scene_name = Some(name.to_string());
        if let Some(new_scene) = self.scenes.get_mut(name) {
            new_scene.on_activated(global_playing);
        }
        true
    }

    pub fn clear(&mut self) {
        for scene in self.scenes.values_mut() {
            scene.close();
        }
        self.scenes.clear();
        self.ordered_names.clear();
        self.active_scene_name = None;
    }

    pub fn to_dict(&self) -> SceneCollectionDict {
        SceneCollectionDict {
            active_scene: self.active_scene_name.clone(),
            scenes: self
                .ordered_names
                .iter()
                .filter_map(|k| self.scenes.get(k))
                .map(|s| s.to_dict())
                .collect(),
        }
    }
}
