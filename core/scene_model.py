"""
Scene and SceneManager Models
Manages multiple scenes, media layers, Z-order compositing, and scene switching.
Engineered for PyCam Virtual Camera Studio.
"""

from typing import List, Optional, Dict
import cv2
import numpy as np

from PySide6.QtCore import QObject, Signal, QRectF, QPointF
from PySide6.QtGui import QPainter, QColor, QImage, QTransform
try:
    from core.media_item import MediaItem
except ImportError:
    from media_item import MediaItem


class Scene(QObject):
    """A PyCam Scene containing multiple media layers ordered by Z-Index."""

    scene_changed = Signal()

    def __init__(self, name: str, parent=None):
        super().__init__(parent)
        self.name = name
        # Z-order: index 0 is back/bottom, index N-1 is front/top
        self.items: List[MediaItem] = []
        self._composite_qimg: Optional[QImage] = None
        self._composite_size = (0, 0)

    def ensure_loaded(self):
        """Ensure all media items in this scene have loaded handles and initial frames."""
        changed = False
        for item in self.items:
            if not getattr(item, "_media_loaded", True):
                item.ensure_loaded()
                changed = True
        if changed:
            self.scene_changed.emit()

    def on_deactivated(self):
        """Pause background video audio when this scene is no longer active."""
        for item in self.items:
            if hasattr(item, "pause_for_scene_switch"):
                item.pause_for_scene_switch()

    def on_activated(self, global_playing: bool = True):
        """Hydrate deferred layers and resume active audio when switched to this scene."""
        for item in self.items:
            if hasattr(item, "resume_for_scene_switch"):
                item.resume_for_scene_switch(global_playing)
        self.scene_changed.emit()

    def add_item(self, item: MediaItem):
        """Add a media layer to the top of the scene."""
        self.items.append(item)
        item.frame_updated.connect(self.scene_changed.emit)
        self.scene_changed.emit()

    def remove_item(self, item: MediaItem):
        """Remove a media layer from the scene."""
        if item in self.items:
            self.items.remove(item)
            item.close()
            self.scene_changed.emit()

    def move_up(self, item: MediaItem) -> bool:
        """Move item higher in Z-order (rendered later/on top)."""
        idx = self.items.index(item)
        if idx < len(self.items) - 1:
            self.items[idx], self.items[idx + 1] = self.items[idx + 1], self.items[idx]
            self.scene_changed.emit()
            return True
        return False

    def move_down(self, item: MediaItem) -> bool:
        """Move item lower in Z-order (rendered earlier/underneath)."""
        idx = self.items.index(item)
        if idx > 0:
            self.items[idx], self.items[idx - 1] = self.items[idx - 1], self.items[idx]
            self.scene_changed.emit()
            return True
        return False

    def move_to_top(self, item: MediaItem):
        """Move item to the absolute front."""
        if item in self.items:
            self.items.remove(item)
            self.items.append(item)
            self.scene_changed.emit()

    def move_to_bottom(self, item: MediaItem):
        """Move item to the absolute back."""
        if item in self.items:
            self.items.remove(item)
            self.items.insert(0, item)
            self.scene_changed.emit()

    def update_all_videos(self) -> bool:
        """Advance frames for all active video and browser items. Returns True if any layer updated."""
        any_updated = False
        for item in self.items:
            if item.item_type == "video" and item.visible:
                if item.update_frame():
                    any_updated = True
            elif item.item_type == "browser" and item.visible:
                if item.update_browser_frame():
                    any_updated = True
        return any_updated

    def composite(self, canvas_w: int, canvas_h: int) -> (QImage, np.ndarray):
        """
        Composite all visible media layers in Z-order onto the canvas.
        Returns (QImage for preview, BGR numpy array for virtual camera).
        """
        # Reuse scratch QImage buffer across frames to avoid per-frame allocations
        if self._composite_qimg is None or self._composite_size != (canvas_w, canvas_h):
            self._composite_qimg = QImage(canvas_w, canvas_h, QImage.Format.Format_RGB32)
            self._composite_size = (canvas_w, canvas_h)

        qimg = self._composite_qimg
        qimg.fill(QColor(0, 0, 0))  # Black background

        painter = QPainter(qimg)
        painter.setRenderHint(QPainter.Antialiasing)
        painter.setRenderHint(QPainter.SmoothPixmapTransform)

        # Render in Z-order from bottom to top
        for item in self.items:
            if not item.visible or item.current_qimage is None:
                continue

            painter.save()
            painter.setTransform(item.get_transform())
            if getattr(item, "flip_h", False) or getattr(item, "flip_v", False):
                img_t = QTransform()
                img_t.translate(item.width if getattr(item, "flip_h", False) else 0.0,
                                item.height if getattr(item, "flip_v", False) else 0.0)
                img_t.scale(-1.0 if getattr(item, "flip_h", False) else 1.0,
                            -1.0 if getattr(item, "flip_v", False) else 1.0)
                painter.setTransform(img_t * painter.transform())
            painter.drawImage(QRectF(0, 0, item.width, item.height), item.current_qimage)
            painter.restore()

        painter.end()

        # Convert RGB32 (little-endian BGRA) to contiguous BGR via OpenCV SIMD
        bpl = qimg.bytesPerLine()
        ptr = qimg.constBits()
        bgra = np.frombuffer(ptr, dtype=np.uint8).reshape((canvas_h, bpl // 4, 4))[:, :canvas_w, :]
        bgr = cv2.cvtColor(bgra, cv2.COLOR_BGRA2BGR)

        return qimg, bgr

    def close(self):
        """Close all media items in scene."""
        for item in self.items:
            item.close()
        self.items.clear()

    def to_dict(self) -> dict:
        """Serializes scene and its layered items in Z-order."""
        return {
            "name": self.name,
            "items": [item.to_dict() for item in self.items],
        }


class SceneManager(QObject):
    """Manages scene collections and active scene switching."""

    active_scene_changed = Signal(str)
    scenes_list_changed = Signal()

    def __init__(self, parent=None):
        super().__init__(parent)
        self.scenes: Dict[str, Scene] = {}
        self.active_scene_name: Optional[str] = None

    @property
    def active_scene(self) -> Optional[Scene]:
        if self.active_scene_name and self.active_scene_name in self.scenes:
            return self.scenes[self.active_scene_name]
        return None

    def get_next_scene_name(self) -> str:
        """Finds the lowest missing positive index starting from 1 (e.g. Scene 1, Scene 2, ...)."""
        import re
        used_indices = set()
        for name in self.scenes.keys():
            m = re.match(r"^Scene\s*(\d+)$", name, re.IGNORECASE)
            if m:
                used_indices.add(int(m.group(1)))

        idx = 1
        while idx in used_indices:
            idx += 1
        return f"Scene {idx}"

    def _sort_scenes(self):
        """Maintains natural ordering so Scene 2 is always placed directly below Scene 1."""
        import re
        def natural_key(name: str):
            return [int(text) if text.isdigit() else text.lower() for text in re.split(r'(\d+)', name)]

        sorted_scenes = dict(sorted(self.scenes.items(), key=lambda kv: natural_key(kv[0])))
        self.scenes.clear()
        self.scenes.update(sorted_scenes)

    def create_scene(self, name: Optional[str] = None, set_active: bool = False) -> Scene:
        """Create a new scene. If name is omitted, automatically assigns the next sequential missing name."""
        if not name or not str(name).strip():
            name = self.get_next_scene_name()
        elif name in self.scenes:
            idx = 2
            while f"{name} {idx}" in self.scenes:
                idx += 1
            name = f"{name} {idx}"

        scene = Scene(name, self)
        self.scenes[name] = scene
        self._sort_scenes()

        if set_active or not self.active_scene_name:
            self.set_active_scene(name)

        self.scenes_list_changed.emit()
        return scene

    def remove_scene(self, name: str):
        """Remove a scene."""
        if name in self.scenes:
            scene = self.scenes.pop(name)
            scene.close()

            # Switch active scene if deleted scene was active
            if self.active_scene_name == name:
                self.active_scene_name = next(iter(self.scenes.keys())) if self.scenes else None
                if self.active_scene_name:
                    self.active_scene_changed.emit(self.active_scene_name)

            self.scenes_list_changed.emit()

    def set_active_scene(self, name: str, global_playing: bool = True):
        """Switch current active scene, pausing outgoing audio and hydrating incoming layers."""
        if name in self.scenes and self.active_scene_name != name:
            prev_scene = self.active_scene
            if prev_scene:
                prev_scene.on_deactivated()
            self.active_scene_name = name
            new_scene = self.scenes[name]
            new_scene.on_activated(global_playing)
            self.active_scene_changed.emit(name)

    def clear(self):
        """Close and remove all scenes."""
        for scene in list(self.scenes.values()):
            scene.close()
        self.scenes.clear()
        self.active_scene_name = None

    def to_dict(self) -> dict:
        """Serializes scene collection and active scene."""
        return {
            "active_scene": self.active_scene_name,
            "scenes": [scene.to_dict() for scene in self.scenes.values()],
        }

