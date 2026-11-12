"""
Media Item Model
Represents an individual media layer (Photo or Video) in a Scene with full
transform properties: Position (X, Y), Scaling/Size (W, H), Rotation (deg),
Z-Index, Visibility, and Lock states.
"""

import os
from typing import Optional
import cv2
import numpy as np

from PySide6.QtCore import Qt, QObject, Signal, QRectF, QPointF, QUrl
from PySide6.QtGui import QImage, QTransform
from PySide6.QtMultimedia import QMediaPlayer, QAudioOutput


class MediaItem(QObject):
    """A single media layer in a PyCam Scene."""

    frame_updated = Signal()

    def __init__(
        self,
        name: str,
        file_path: str,
        item_type: str,
        canvas_w: int = 1280,
        canvas_h: int = 720,
        parent=None,
        browser_w: int = 1280,
        browser_h: int = 720,
        custom_css: str = "",
        audio_device=None,
    ):
        super().__init__(parent)
        self.name = name
        self.file_path = file_path
        self.item_type = item_type  # "photo", "video", or "browser"
        self.browser_w: int = browser_w
        self.browser_h: int = browser_h
        self.custom_css: str = custom_css
        self._audio_device = audio_device

        # Transform attributes
        self.pos_x: float = 0.0
        self.pos_y: float = 0.0
        self.width: float = 640.0
        self.height: float = 360.0
        self.native_width: int = 640
        self.native_height: int = 360
        self.rotation: float = 0.0  # degrees
        self.flip_h: bool = False
        self.flip_v: bool = False
        self.visible: bool = True
        self.locked: bool = False

        # Internal media state
        self.current_bgr: Optional[np.ndarray] = None
        self.current_qimage: Optional[QImage] = None

        # Video specifics
        self.cap: Optional[cv2.VideoCapture] = None
        self.video_fps: float = 30.0
        self.total_frames: int = 0
        self.is_looping: bool = True
        self.is_playing: bool = True

        # Audio playback for video
        self.audio_output: Optional[QAudioOutput] = None
        self.player: Optional[QMediaPlayer] = None

        # Browser specifics
        self.interact_dialog = None
        self.web_view = None
        self._last_browser_grab: float = 0.0
        self._last_browser_seq: int = -1

        self._load_media(canvas_w, canvas_h)

    def _load_media(self, canvas_w: int, canvas_h: int):
        """Initialize and load the media asset."""
        if self.item_type == "photo":
            bgr = cv2.imread(self.file_path)
            if bgr is None:
                # Create placeholder
                bgr = np.zeros((480, 640, 3), dtype=np.uint8)
                cv2.putText(bgr, "Image Load Failed", (50, 240), cv2.FONT_HERSHEY_SIMPLEX, 1, (0, 0, 255), 2)

            h, w = bgr.shape[:2]
            self.native_width = w
            self.native_height = h
            self.current_bgr = bgr

            # Initial fit inside canvas
            scale = min((canvas_w * 0.7) / w, (canvas_h * 0.7) / h, 1.0)
            self.width = w * scale
            self.height = h * scale
            self.pos_x = (canvas_w - self.width) / 2.0
            self.pos_y = (canvas_h - self.height) / 2.0

            # Convert to QImage
            rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
            self.current_qimage = QImage(rgb.data, w, h, w * 3, QImage.Format.Format_RGB888).copy()

        elif self.item_type == "video":
            self.cap = cv2.VideoCapture(self.file_path)
            if self.cap.isOpened():
                w = int(self.cap.get(cv2.CAP_PROP_FRAME_WIDTH)) or 640
                h = int(self.cap.get(cv2.CAP_PROP_FRAME_HEIGHT)) or 360
                fps = self.cap.get(cv2.CAP_PROP_FPS) or 30.0
                if fps <= 0 or fps > 120:
                    fps = 30.0
                self.video_fps = fps
                self.total_frames = int(self.cap.get(cv2.CAP_PROP_FRAME_COUNT)) or 0
                self.native_width = w
                self.native_height = h

                scale = min((canvas_w * 0.7) / w, (canvas_h * 0.7) / h, 1.0)
                self.width = w * scale
                self.height = h * scale
                self.pos_x = (canvas_w - self.width) / 2.0
                self.pos_y = (canvas_h - self.height) / 2.0

                # Read first frame
                ret, bgr = self.cap.read()
                if ret and bgr is not None:
                    self.current_bgr = bgr
                    rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
                    self.current_qimage = QImage(rgb.data, w, h, w * 3, QImage.Format.Format_RGB888).copy()
                    self.cap.set(cv2.CAP_PROP_POS_FRAMES, 0)
            else:
                # Video file could not be opened or is missing - generate placeholder
                w, h = 640, 360
                self.native_width = w
                self.native_height = h
                self.width = float(w)
                self.height = float(h)
                self.pos_x = (canvas_w - self.width) / 2.0
                self.pos_y = (canvas_h - self.height) / 2.0
                bgr = np.zeros((h, w, 3), dtype=np.uint8)
                cv2.putText(bgr, "Video Missing / Offline", (50, 180), cv2.FONT_HERSHEY_SIMPLEX, 0.8, (0, 0, 255), 2)
                self.current_bgr = bgr
                rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
                self.current_qimage = QImage(rgb.data, w, h, w * 3, QImage.Format.Format_RGB888).copy()

            # Setup audio player for video audio track
            try:
                self.audio_output = QAudioOutput(self)
                if self._audio_device is not None and not isinstance(self._audio_device, str):
                    self.audio_output.setDevice(self._audio_device)
                self.player = QMediaPlayer(self)
                self.player.setAudioOutput(self.audio_output)
                self.player.setSource(QUrl.fromLocalFile(os.path.abspath(self.file_path)))
                self.player.setLoops(QMediaPlayer.Loops.Infinite)
                if self.is_playing:
                    self.player.play()
            except Exception as e:
                print(f"[MediaItem] Audio init notice for {self.name}: {e}")

        elif self.item_type == "browser":
            try:
                from ui.browser_dialog import BrowserInteractDialog, DEFAULT_CSS
            except ImportError:
                from browser_dialog import BrowserInteractDialog, DEFAULT_CSS

            if not self.custom_css:
                self.custom_css = DEFAULT_CSS
            else:
                self.custom_css = (
                    self.custom_css
                    .replace("overflow: hidden;", "")
                    .replace("overflow: hidden", "")
                    .replace("overflow:hidden;", "")
                    .replace("overflow:hidden", "")
                    .strip()
                )

            self.native_width = self.browser_w
            self.native_height = self.browser_h

            scale = min((canvas_w * 0.7) / self.native_width, (canvas_h * 0.7) / self.native_height, 1.0)
            self.width = self.native_width * scale
            self.height = self.native_height * scale
            self.pos_x = (canvas_w - self.width) / 2.0
            self.pos_y = (canvas_h - self.height) / 2.0

            from PySide6.QtWidgets import QWidget
            parent_widget = self.parent() if isinstance(self.parent(), QWidget) else None
            self.interact_dialog = BrowserInteractDialog(
                name=self.name,
                url=self.file_path,
                width=self.native_width,
                height=self.native_height,
                parent=parent_widget,
                audio_device=self._audio_device,
            )
            self.web_view = self.interact_dialog.web_view
            self.engine_type = getattr(self.interact_dialog, "engine_type", "webengine")

            if self.engine_type == "webengine" and self.web_view:
                self._is_browser_loading = False
                self.web_view.loadStarted.connect(self._on_browser_load_started)
                self.web_view.loadFinished.connect(self._on_browser_load_finished)

            self.interact_dialog.url_navigated.connect(self._on_browser_url_navigated)
            if self.custom_css:
                self.interact_dialog.inject_css(self.custom_css)

            # Initialize initial transparent frame
            self.current_qimage = QImage(self.native_width, self.native_height, QImage.Format.Format_ARGB32_Premultiplied)
            self.current_qimage.fill(Qt.transparent)

    def update_frame(self):
        """Called by ticker to advance video frame."""
        if self.item_type != "video" or not self.cap or not self.cap.isOpened() or not self.is_playing:
            return

        ret, bgr = self.cap.read()
        if not ret or bgr is None:
            if self.is_looping:
                self.cap.set(cv2.CAP_PROP_POS_FRAMES, 0)
                if self.player:
                    try:
                        self.player.setPosition(0)
                        self.player.play()
                    except Exception:
                        pass
                ret, bgr = self.cap.read()
                if not ret or bgr is None:
                    return
            else:
                self.is_playing = False
                return

        self.current_bgr = bgr
        h, w = bgr.shape[:2]
        rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
        self.current_qimage = QImage(rgb.data, w, h, w * 3, QImage.Format.Format_RGB888).copy()
        self.frame_updated.emit()

    def set_playing(self, play: bool):
        """Play or pause playback."""
        self.is_playing = play
        if self.player:
            if play:
                self.player.play()
            else:
                self.player.pause()

    def set_loop(self, loop: bool):
        """Enable or disable loop."""
        self.is_looping = loop
        if self.player:
            self.player.setLoops(QMediaPlayer.Loops.Infinite if loop else QMediaPlayer.Loops.Once)

    def get_duration_ms(self) -> int:
        """Returns video duration in milliseconds."""
        if self.item_type != "video":
            return 0
        if self.total_frames > 0 and self.video_fps > 0:
            return int((self.total_frames / self.video_fps) * 1000)
        if self.player and self.player.duration() > 0:
            return self.player.duration()
        return 0

    def get_time_ms(self) -> int:
        """Returns current playback position in milliseconds."""
        if self.item_type != "video" or not self.cap or not self.cap.isOpened():
            return 0
        cur_frame = int(self.cap.get(cv2.CAP_PROP_POS_FRAMES))
        if self.video_fps > 0:
            return int((cur_frame / self.video_fps) * 1000)
        return 0

    def seek_ms(self, time_ms: int):
        """Seeks video and audio to specific timestamp in milliseconds."""
        if self.item_type != "video" or not self.cap or not self.cap.isOpened():
            return

        dur = self.get_duration_ms()
        if dur > 0:
            time_ms = max(0, min(dur, time_ms))
        else:
            time_ms = max(0, time_ms)

        target_frame = int((time_ms / 1000.0) * self.video_fps)
        if self.total_frames > 0:
            target_frame = max(0, min(self.total_frames - 1, target_frame))

        self.cap.set(cv2.CAP_PROP_POS_FRAMES, target_frame)

        # Decode target frame immediately so preview updates in real-time even when paused
        ret, bgr = self.cap.read()
        if ret and bgr is not None:
            self.current_bgr = bgr
            h, w = bgr.shape[:2]
            rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
            self.current_qimage = QImage(rgb.data, w, h, w * 3, QImage.Format.Format_RGB888).copy()
            self.frame_updated.emit()

        # Synchronize audio player
        if self.player:
            try:
                self.player.setPosition(time_ms)
                if not self.is_playing:
                    self.player.pause()
            except Exception:
                pass

    def restart(self):
        """Restarts media from beginning (0 ms)."""
        self.seek_ms(0)
        if not self.is_playing:
            self.set_playing(True)

    def step_ms(self, delta_ms: int):
        """Steps forward or backward by delta_ms."""
        cur = self.get_time_ms()
        self.seek_ms(cur + delta_ms)

    def set_audio_device(self, device):
        """Route audio to specific device."""
        self._audio_device = device
        if self.audio_output and device is not None and not isinstance(device, str):
            self.audio_output.setDevice(device)
        if self.item_type == "browser" and self.interact_dialog:
            self.interact_dialog.set_audio_device(device)

    def set_volume(self, volume: float):
        """Set volume [0.0 - 1.0]."""
        if self.audio_output:
            self.audio_output.setVolume(max(0.0, min(1.0, volume)))

    def set_muted(self, muted: bool):
        """Mute / Unmute audio."""
        if self.audio_output:
            self.audio_output.setMuted(muted)
        if self.interact_dialog:
            self.interact_dialog.set_muted(muted)
        elif self.web_view and hasattr(self.web_view, "page") and hasattr(self.web_view.page(), "setAudioMuted"):
            self.web_view.page().setAudioMuted(muted)

    def _inject_custom_css(self):
        """Injects custom CSS (e.g. sleek dark scrollbars) into the loaded web document."""
        if self.interact_dialog:
            self.interact_dialog.inject_css(self.custom_css)
        elif self.web_view and hasattr(self.web_view, "page"):
            cleaned_css = (
                self.custom_css
                .replace("overflow: hidden;", "")
                .replace("overflow: hidden", "")
                .replace("overflow:hidden;", "")
                .replace("overflow:hidden", "")
                .strip()
            )
            if not cleaned_css:
                return

            import json
            escaped_css = json.dumps(cleaned_css)
            js = f"""
            (function() {{
                var style = document.getElementById('pycam-custom-css');
                if (!style) {{
                    style = document.createElement('style');
                    style.id = 'pycam-custom-css';
                    (document.head || document.documentElement).appendChild(style);
                }}
                style.textContent = {escaped_css};
            }})();
            """
            self.web_view.page().runJavaScript(js)

    def _on_browser_load_started(self):
        self._is_browser_loading = True

    def _on_browser_load_finished(self, ok: bool):
        self._is_browser_loading = False
        if self.custom_css:
            self._inject_custom_css()
        self._last_browser_grab = 0.0
        self.update_browser_frame()
        # Ensure frame grab updates after dynamic JavaScript/CSS settles
        from PySide6.QtCore import QTimer
        QTimer.singleShot(200, self.update_browser_frame)
        QTimer.singleShot(800, self.update_browser_frame)
        QTimer.singleShot(2000, self.update_browser_frame)

    def _on_browser_url_navigated(self, new_url: str):
        if not new_url or new_url == "about:blank":
            return
        self.file_path = new_url

    def update_browser_frame(self):
        """Grabs the offscreen Chromium rendered frame with alpha transparency."""
        if self.item_type != "browser" or not self.interact_dialog:
            return

        import time
        now = time.time()
        screencast_active = bool(
            getattr(self.interact_dialog, "engine_type", "") == "webview2"
            and getattr(self.interact_dialog, "_screencast_active", False)
            and not getattr(self.interact_dialog, "_screencast_failed", False)
        )
        # If webpage is currently loading under fallback polling, throttle to avoid starving Chromium CPU/network
        if not screencast_active and getattr(self, "_is_browser_loading", False):
            if now - self._last_browser_grab < 0.5:
                return
        elif not screencast_active and self.interact_dialog and getattr(self.interact_dialog, "is_open", False):
            # Under fallback async capture in interact mode, leave UI event loop headroom
            if now - self._last_browser_grab < 0.08:
                return
        elif not screencast_active:
            # Standard fallback capture throttle (~25 FPS)
            if now - self._last_browser_grab < 0.04:
                return
        else:
            # With push-based CDP screencast, sync in-memory frames at ~30 FPS without blocking
            if now - self._last_browser_grab < 0.028:
                return
        self._last_browser_grab = now

        try:
            qimg = self.interact_dialog.request_frame_capture()
            if qimg and not qimg.isNull():
                seq = getattr(self.interact_dialog, "_screencast_frame_seq", None)
                if qimg is not self.current_qimage or seq != self._last_browser_seq:
                    self.current_qimage = qimg
                    self._last_browser_seq = seq
                    self.frame_updated.emit()
            elif getattr(self.interact_dialog, "engine_type", "") != "webview2" and self.web_view:
                pix = self.web_view.grab()
                if not pix.isNull():
                    self.current_qimage = pix.toImage()
                    self.frame_updated.emit()
        except Exception as e:
            print(f"[MediaItem] Browser frame grab error: {e}")

    def open_interact_window(self):
        """Opens OBS-style live interaction window for clicking and typing on the webpage."""
        if self.interact_dialog:
            self.interact_dialog.show_interact()

    def update_browser_settings(self, url: str, w: int, h: int, custom_css: str):
        """Updates browser URL, dimensions, and custom CSS dynamically."""
        self.file_path = url
        self.browser_w = w
        self.browser_h = h
        self.native_width = w
        self.native_height = h
        self.custom_css = custom_css

        if self.interact_dialog:
            self.interact_dialog.addr_bar.setText(url)
            if hasattr(self.interact_dialog, "status_lbl"):
                self.interact_dialog.status_lbl.setText(f"Source Canvas: {w} x {h} px")
            if getattr(self.interact_dialog, "engine_type", "") == "webview2":
                self.interact_dialog.web_view.load_url(url)
                self.interact_dialog.inject_css(custom_css)
            else:
                if self.web_view:
                    self.web_view.resize(w, h)
                    self.web_view.setUrl(QUrl.fromUserInput(url))
                    self._inject_custom_css()
            if self._audio_device is not None:
                self.interact_dialog.set_audio_device(self._audio_device)

        self._last_browser_grab = 0.0
        self.frame_updated.emit()

    def close(self):
        """Clean up video, audio, and browser handles."""
        if self.cap:
            self.cap.release()
            self.cap = None
        if self.player:
            self.player.stop()
            self.player = None
        if self.interact_dialog:
            try:
                self.interact_dialog.destroy_dialog()
            except Exception:
                pass
            self.interact_dialog = None
            self.web_view = None

    def get_bounding_rect(self) -> QRectF:
        """Returns unrotated bounding rect in canvas space."""
        return QRectF(self.pos_x, self.pos_y, self.width, self.height)

    def get_transform(self) -> QTransform:
        """Calculate QTransform for drawing and hit-testing."""
        center_x = self.pos_x + self.width / 2.0
        center_y = self.pos_y + self.height / 2.0

        t = QTransform()
        t.translate(center_x, center_y)
        t.rotate(self.rotation)
        t.translate(-self.width / 2.0, -self.height / 2.0)
        return t

    def to_dict(self) -> dict:
        """Serializes media item and all transform properties."""
        return {
            "name": self.name,
            "file_path": self.file_path,
            "item_type": self.item_type,
            "pos_x": float(self.pos_x),
            "pos_y": float(self.pos_y),
            "width": float(self.width),
            "height": float(self.height),
            "rotation": float(getattr(self, "rotation", 0.0)),
            "flip_h": bool(getattr(self, "flip_h", False)),
            "flip_v": bool(getattr(self, "flip_v", False)),
            "visible": bool(getattr(self, "visible", True)),
            "locked": bool(getattr(self, "locked", False)),
            "is_looping": bool(getattr(self, "is_looping", True)),
            "is_playing": bool(getattr(self, "is_playing", True)),
            "time_ms": int(self.get_time_ms() if self.item_type == "video" else 0),
            "browser_w": int(getattr(self, "browser_w", 1280)),
            "browser_h": int(getattr(self, "browser_h", 720)),
            "custom_css": str(getattr(self, "custom_css", "")),
        }
