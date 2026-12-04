"""
Application Cache & State Persistence Manager
Engineered for PyCam Virtual Camera Studio.
Mirrors OBS Studio's state persistence architecture:
- Dedicated Local AppData storage: %LOCALAPPDATA%\\PyCamStudio\\app_state.json
- Atomic serialization with .tmp staging and .bak fallback
- Multi-monitor screen intersection verification (EnsureWindowOnScreen)
- Full restoration of:
    * Window placement (x, y, w, h), normal geometry, and maximized state
    * Camera Identity (FriendlyName)
    * Canvas and Output Resolution
    * Target Framerate (FPS)
    * Audio Output Device routing
    * Repeat/Loop playback control state
    * Complete Scene Collection & Active Scene
    * Media layers in exact Z-order with all transforms (pos_x, pos_y, width, height, rotation, flip_h, flip_v, visible, locked)
"""

import json
import os
import shutil
import sys
from typing import Optional, Dict, Any, Tuple

from PySide6.QtCore import QRect
from PySide6.QtWidgets import QApplication

from core.camera_cloak import CameraCloak
from core.media_item import MediaItem


def get_default_config_dir() -> str:
    """
    Returns the Local AppData directory for PyCamStudio (%LOCALAPPDATA%\\PyCamStudio).
    Automatically migrates legacy cache from Roaming or DecoyStudio if found.
    """
    local_appdata = os.environ.get("LOCALAPPDATA")
    if not local_appdata:
        local_appdata = os.environ.get("APPDATA")
    if not local_appdata:
        local_appdata = os.path.expanduser("~")
    target_dir = os.path.join(local_appdata, "PyCamStudio")
    os.makedirs(target_dir, exist_ok=True)

    # Automatic migration from legacy cache paths
    roaming = os.environ.get("APPDATA", "")
    legacy_dirs = [
        os.path.join(roaming, "PyCamStudio") if roaming else "",
        os.path.join(roaming, "DecoyStudio") if roaming else "",
        os.path.join(local_appdata, "DecoyStudio"),
    ]
    for leg in legacy_dirs:
        if leg and os.path.exists(leg):
            for fname in ("app_state.json", "app_state.json.bak"):
                src = os.path.join(leg, fname)
                dst = os.path.join(target_dir, fname)
                if os.path.exists(src) and not os.path.exists(dst):
                    try:
                        shutil.copy2(src, dst)
                    except Exception:
                        pass
    return target_dir


class AppCacheManager:
    """Handles atomic serialization, validation, and restoration of PyCam Studio state."""

    VERSION = 1

    def __init__(self, config_dir: Optional[str] = None):
        self.config_dir = config_dir or get_default_config_dir()
        self.state_file = os.path.join(self.config_dir, "app_state.json")
        self.backup_file = os.path.join(self.config_dir, "app_state.json.bak")
        self.temp_file = os.path.join(self.config_dir, "app_state.json.tmp")

    # ---------------- Disk Serialization ----------------

    def save_state(self, window) -> bool:
        """
        Extracts current studio state and atomically writes it to disk.
        Rotates valid existing file to .bak before replacement.
        """
        try:
            state = self._extract_state_from_window(window)
            return self._write_atomic(state)
        except Exception as e:
            print(f"[AppCache] Error saving state: {e}")
            return False

    def load_state(self) -> Optional[Dict[str, Any]]:
        """
        Loads saved state from disk.
        Falls back to .bak if primary file is corrupted or unreadable.
        """
        for file_path in (self.state_file, self.backup_file):
            if os.path.exists(file_path):
                try:
                    with open(file_path, "r", encoding="utf-8") as f:
                        data = json.load(f)
                    if isinstance(data, dict) and "window" in data:
                        return data
                except Exception as e:
                    print(f"[AppCache] Warning: Failed to parse '{file_path}': {e}")
        return None

    def _write_atomic(self, data: Dict[str, Any]) -> bool:
        """Atomic write using temporary staging file and os.replace."""
        try:
            os.makedirs(self.config_dir, exist_ok=True)
            with open(self.temp_file, "w", encoding="utf-8") as f:
                json.dump(data, f, indent=2, ensure_ascii=False)
                f.flush()
                os.fsync(f.fileno())

            # If existing state file is non-empty, rotate to .bak
            if os.path.exists(self.state_file) and os.path.getsize(self.state_file) > 0:
                try:
                    shutil.copy2(self.state_file, self.backup_file)
                except Exception:
                    pass

            # Atomic replace
            os.replace(self.temp_file, self.state_file)
            return True
        except Exception as e:
            print(f"[AppCache] Atomic write failed: {e}")
            if os.path.exists(self.temp_file):
                try:
                    os.remove(self.temp_file)
                except Exception:
                    pass
            return False

    # ---------------- State Extraction ----------------

    def _extract_state_from_window(self, window) -> Dict[str, Any]:
        """Gathers every state dimension required to reproduce the studio session."""
        # 1. Window geometry & maximized condition
        is_max = window.isMaximized()
        if is_max:
            geom = window.normalGeometry()
        else:
            geom = window.geometry()

        window_data = {
            "x": int(geom.x()),
            "y": int(geom.y()),
            "width": int(geom.width()),
            "height": int(geom.height()),
            "is_maximized": bool(is_max),
        }

        # 2. Settings & Hardware Cloaking
        audio_desc = (
            window.audio_device_combo.currentText()
            if window.audio_device_combo.count() > 0
            else (getattr(window, "_saved_audio_device_desc", "") or "")
        )
        settings_data = {
            "camera_identity": CameraCloak.get_current_name(),
            "aspect_ratio": getattr(window, "current_aspect_ratio", "16:9"),
            "orientation": getattr(window, "current_aspect_ratio", "16:9"),
            "resolution": window.res_combo.currentText(),
            "fps": window.fps_combo.currentText(),
            "audio_device_desc": audio_desc,
            "repeat_loop": bool(window.loop_checkbox.isChecked()),
            "is_all_playing": bool(getattr(window, "is_all_playing", True)),
        }

        # 3. Scene Collection & Layers
        collection_data = window.scene_manager.to_dict()

        return {
            "version": self.VERSION,
            "window": window_data,
            "settings": settings_data,
            "scene_collection": collection_data,
        }

    # ---------------- State Restoration ----------------

    def restore_window_geometry(self, window, state: Dict[str, Any]):
        """
        Restores window bounds with OBS-style EnsureWindowOnScreen validation.
        Prevents windows spawning off-screen if monitors change.
        """
        win_data = state.get("window")
        if not win_data:
            return

        x = win_data.get("x", 100)
        y = win_data.get("y", 100)
        w = max(window.minimumWidth(), win_data.get("width", 960))
        h = max(window.minimumHeight(), win_data.get("height", 620))
        is_max = win_data.get("is_maximized", False)

        x, y, w, h = self.ensure_window_on_screen(x, y, w, h)
        window.setGeometry(x, y, w, h)
        window._has_initially_centered = True

        if is_max:
            window._start_maximized = True

    def restore_settings(self, window, state: Dict[str, Any]):
        """Restores video resolution, framerate, audio device, repeat/loop, and camera cloak identity."""
        settings = state.get("settings")
        if not settings:
            return

        # 1. Camera Cloak Identity
        saved_identity = settings.get("camera_identity")
        if saved_identity and saved_identity.strip():
            cur_name = CameraCloak.get_current_name()
            if cur_name != saved_identity:
                CameraCloak.set_name(saved_identity, broadcast_if_unchanged=False)
            window.cloak_btn.setText(f"  Identity: {saved_identity}")

        # 2. Canvas Aspect Ratio & Orientation Preset (block signals so resolution/fps apply once)
        if hasattr(window, "aspect_combo"):
            window.aspect_combo.blockSignals(True)
        window.res_combo.blockSignals(True)
        window.fps_combo.blockSignals(True)
        window.loop_checkbox.blockSignals(True)

        saved_aspect = settings.get("aspect_ratio") or settings.get("orientation")
        if saved_aspect:
            if saved_aspect == "landscape":
                saved_aspect = "16:9"
            elif saved_aspect == "portrait":
                saved_aspect = "9:16"
            if hasattr(window, "_set_aspect_ratio"):
                window._set_aspect_ratio(saved_aspect, apply_changes=False)
            elif hasattr(window, "_set_canvas_orientation"):
                window._set_canvas_orientation(saved_aspect)

        # 3. Resolution
        saved_res = settings.get("resolution")
        if saved_res:
            idx = window.res_combo.findText(saved_res)
            if idx < 0:
                clean_target = saved_res.split("(")[0].strip()
                for i in range(window.res_combo.count()):
                    if clean_target in window.res_combo.itemText(i):
                        idx = i
                        break
            if idx >= 0:
                window.res_combo.setCurrentIndex(idx)

        # 4. FPS
        saved_fps = settings.get("fps")
        if saved_fps:
            idx = window.fps_combo.findText(saved_fps)
            if idx >= 0:
                window.fps_combo.setCurrentIndex(idx)

        if hasattr(window, "aspect_combo"):
            window.aspect_combo.blockSignals(False)
        window.res_combo.blockSignals(False)
        window.fps_combo.blockSignals(False)

        # Trigger resolution/fps sync to canvas once (skip redundant cache write during load)
        window._on_res_fps_changed(save_cache=False)

        # 5. Audio Device (saved for deferred audio population post-show, or applied immediately if populated)
        saved_audio = settings.get("audio_device_desc")
        if saved_audio:
            window._saved_audio_device_desc = saved_audio
            if window.audio_device_combo.count() > 0:
                window._select_saved_audio_device(saved_audio)

        # 6. Playback Loop
        if "repeat_loop" in settings:
            window.loop_checkbox.setChecked(bool(settings["repeat_loop"]))
        window.loop_checkbox.blockSignals(False)

        # 7. Global Play/Pause State
        if "is_all_playing" in settings:
            window.is_all_playing = bool(settings["is_all_playing"])
            window._sync_play_buttons(window.is_all_playing)

    def restore_scenes(self, window, state: Dict[str, Any]):
        """
        Reconstructs all scenes and their layered media items with exact transforms.
        """
        col = state.get("scene_collection")
        if not col:
            return

        saved_scenes = col.get("scenes", [])
        if not saved_scenes:
            return

        # Block UI list updates while batch reconstructing
        window.scenes_list.blockSignals(True)
        window.sources_list.blockSignals(True)

        # Clear existing default scenes
        for sc in list(window.scene_manager.scenes.values()):
            sc.close()
        window.scene_manager.scenes.clear()
        window.scene_manager.active_scene_name = None

        cw, ch = window.target_res
        current_audio_dev = window.audio_device_combo.currentData()

        for sc_data in saved_scenes:
            name = sc_data.get("name", "Scene")
            scene = window.scene_manager.create_scene(name)

            for it_data in sc_data.get("items", []):
                file_path = it_data.get("file_path", "")
                if not file_path:
                    continue

                item_type = it_data.get("item_type", "photo")
                default_name = file_path if item_type == "browser" else os.path.basename(file_path)
                item_name = it_data.get("name", default_name)

                item_is_playing = bool(it_data.get("is_playing", window.is_all_playing))
                item_is_looping = bool(it_data.get("is_looping", True))
                item_speed = float(it_data.get("playback_speed", 1.0))
                saved_time_ms = int(it_data.get("time_ms", 0))

                item = MediaItem(
                    name=item_name,
                    file_path=file_path,
                    item_type=item_type,
                    canvas_w=cw,
                    canvas_h=ch,
                    parent=window,
                    browser_w=int(it_data.get("browser_w", 1280)),
                    browser_h=int(it_data.get("browser_h", 720)),
                    custom_css=str(it_data.get("custom_css", "")),
                    audio_device=current_audio_dev,
                    initial_time_ms=saved_time_ms,
                    initial_playing=item_is_playing,
                    initial_loop=item_is_looping,
                    initial_speed=item_speed,
                    lazy_load=True,
                )

                # Restore exact transform properties before lazy load hydrates frames
                item.pos_x = float(it_data.get("pos_x", item.pos_x))
                item.pos_y = float(it_data.get("pos_y", item.pos_y))
                item.width = float(it_data.get("width", item.width))
                item.height = float(it_data.get("height", item.height))
                item.rotation = float(it_data.get("rotation", 0.0))
                item.flip_h = bool(it_data.get("flip_h", False))
                item.flip_v = bool(it_data.get("flip_v", False))
                item.visible = bool(it_data.get("visible", True))
                item.locked = bool(it_data.get("locked", False))
                item._preserve_transform_on_load = True

                scene.add_item(item)

        # Point to saved active scene cleanly; active scene media is hydrated right after window shows
        saved_active = col.get("active_scene")
        if saved_active and saved_active in window.scene_manager.scenes:
            window.scene_manager.active_scene_name = saved_active
        elif window.scene_manager.scenes:
            first = next(iter(window.scene_manager.scenes.keys()))
            window.scene_manager.active_scene_name = first

        window.scenes_list.blockSignals(False)
        window.sources_list.blockSignals(False)

        active_sc = window.scene_manager.active_scene
        window.canvas_widget.set_scene(active_sc)

        window._refresh_scenes_list()
        window._refresh_sources_list()

        # Select top item on canvas if available
        if active_sc and active_sc.items:
            window.canvas_widget.select_item(active_sc.items[-1])
        else:
            window.canvas_widget.select_item(None)

    @staticmethod
    def ensure_window_on_screen(x: int, y: int, w: int, h: int) -> Tuple[int, int, int, int]:
        """
        Validates whether target rectangle intersects with any available screen area.
        Centers on primary screen if saved position is completely off-screen.
        """
        target_rect = QRect(x, y, w, h)
        screens = QApplication.screens()
        is_visible = False

        for screen in screens:
            avail = screen.availableGeometry()
            if avail.intersects(target_rect):
                intersect = avail.intersected(target_rect)
                # At least 120x60 of title bar / window must be on screen
                if intersect.width() >= 120 and intersect.height() >= 60:
                    is_visible = True
                    break

        if not is_visible and screens:
            primary = QApplication.primaryScreen() or screens[0]
            avail = primary.availableGeometry()
            w = min(w, avail.width())
            h = min(h, avail.height())
            x = avail.x() + (avail.width() - w) // 2
            y = avail.y() + (avail.height() - h) // 2

        return x, y, w, h
