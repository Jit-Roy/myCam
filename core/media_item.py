"""
Media Item Model
Represents an individual media layer (Photo or Video) in a Scene with full
transform properties: Position (X, Y), Scaling/Size (W, H), Rotation (deg),
Z-Index, Visibility, and Lock states.
"""

import os
import time
from typing import Optional
import cv2
import numpy as np

from PySide6.QtCore import Qt, QObject, Signal, QRectF, QPointF, QUrl
from PySide6.QtGui import QImage, QTransform
from PySide6.QtMultimedia import QMediaPlayer, QAudioOutput


class MediaItem(QObject):
    """A single media layer in a PyCam Scene."""

    frame_updated = Signal()
    status_changed = Signal()

    PHOTO_EXTENSIONS = {".png", ".jpg", ".jpeg", ".bmp", ".webp", ".gif", ".tiff"}
    VIDEO_EXTENSIONS = {".mp4", ".mkv", ".avi", ".mov", ".webm", ".flv", ".wmv", ".m4v", ".ts"}
    MIN_SPEED = 0.25
    MAX_SPEED = 4.0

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
        initial_time_ms: int = 0,
        initial_playing: bool = True,
        initial_loop: bool = True,
        initial_speed: float = 1.0,
        lazy_load: bool = False,
    ):
        super().__init__(parent)
        self.name = name
        self.file_path = file_path
        self.item_type = item_type  # "photo", "video", or "browser"
        self.browser_w: int = browser_w
        self.browser_h: int = browser_h
        self.custom_css: str = custom_css
        self._audio_device = audio_device
        self._canvas_w: int = canvas_w
        self._canvas_h: int = canvas_h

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

        # Media availability & lazy-load tracking
        self.is_missing: bool = False
        self.media_status: str = "loaded"  # "loaded", "missing", "error"
        self._media_loaded: bool = False
        self._preserve_transform_on_load: bool = False
        self._pending_time_ms: int = max(0, int(initial_time_ms))

        # Internal media state
        self.current_bgr: Optional[np.ndarray] = None
        self.current_qimage: Optional[QImage] = None

        # Video specifics
        self.cap: Optional[cv2.VideoCapture] = None
        self.video_fps: float = 30.0
        self.total_frames: int = 0
        self.is_looping: bool = bool(initial_loop)
        self.is_playing: bool = bool(initial_playing)
        self.playback_speed: float = self._clamp_speed(initial_speed)
        self._last_tick_ts: Optional[float] = None
        self._frame_accumulator: float = 0.0
        self._last_audio_pos_ms: int = -1
        self._audio_clock_active: bool = False

        # Audio playback for video
        self.audio_output: Optional[QAudioOutput] = None
        self.player: Optional[QMediaPlayer] = None

        # Browser specifics
        self.interact_dialog = None
        self.web_view = None
        self._last_browser_grab: float = 0.0
        self._last_browser_seq: int = -1

        if lazy_load:
            if self.item_type in ("photo", "video") and not os.path.exists(self.file_path):
                self.is_missing = True
                self.media_status = "missing"
        else:
            self._load_media(canvas_w, canvas_h)

    @classmethod
    def _clamp_speed(cls, speed: float) -> float:
        try:
            val = float(speed)
        except (TypeError, ValueError):
            val = 1.0
        return round(max(cls.MIN_SPEED, min(cls.MAX_SPEED, val)), 2)

    def ensure_loaded(self, autoplay: bool = True) -> bool:
        """Hydrate deferred media handles on demand (active scene or scene switch)."""
        if self._media_loaded:
            return True
        self._load_media(
            self._canvas_w,
            self._canvas_h,
            preserve_transform=self._preserve_transform_on_load,
            autoplay=autoplay,
        )
        return True

    def _build_placeholder_frame(self, text: str, w: int = 640, h: int = 360):
        bgr = np.zeros((h, w, 3), dtype=np.uint8)
        font = cv2.FONT_HERSHEY_SIMPLEX
        font_scale = 0.8 if h <= 360 else 1.0
        thickness = 2
        if hasattr(cv2, "getTextSize"):
            (tw, th), _ = cv2.getTextSize(text, font, font_scale, thickness)
            x = max(10, (w - tw) // 2)
            y = (h + th) // 2
        else:
            x = 50
            y = h // 2
        cv2.putText(bgr, text, (x, y), font, font_scale, (0, 0, 255), thickness)
        self.current_bgr = bgr
        rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
        self.current_qimage = QImage(rgb.data, w, h, w * 3, QImage.Format.Format_RGB888).copy()

    def _release_media_handles(self):
        """Release OpenCV capture and Qt audio/media player handles so files unlock promptly."""
        if self.cap:
            try:
                self.cap.release()
            except Exception:
                pass
            self.cap = None
        if self.player:
            player = self.player
            self.player = None
            try:
                player.stop()
            except Exception:
                pass
            try:
                player.setSource(QUrl())
            except Exception:
                pass
            try:
                player.setAudioOutput(None)
            except Exception:
                pass
            try:
                if hasattr(player, "setParent"):
                    player.setParent(None)
                if hasattr(player, "deleteLater"):
                    player.deleteLater()
            except Exception:
                pass
        if self.audio_output:
            ao = self.audio_output
            self.audio_output = None
            try:
                if hasattr(ao, "setParent"):
                    ao.setParent(None)
                if hasattr(ao, "deleteLater"):
                    ao.deleteLater()
            except Exception:
                pass

    def _mark_missing(self):
        """Transition a file-backed media item into missing state cleanly without leaving stale handles."""
        self._release_media_handles()
        self.total_frames = 0
        self.is_missing = True
        self.media_status = "missing"
        msg = "Video Missing / Offline" if self.item_type == "video" else "Image Load Failed"
        self._build_placeholder_frame(msg, 640, 360 if self.item_type == "video" else 480)
        self.frame_updated.emit()
        self.status_changed.emit()

    def _load_media(self, canvas_w: int, canvas_h: int, preserve_transform: bool = False, autoplay: bool = True):
        """Initialize and load the media asset."""
        self._media_loaded = True
        self._preserve_transform_on_load = False

        if self.item_type == "photo":
            exists = os.path.exists(self.file_path)
            bgr = cv2.imread(self.file_path) if exists else None
            if bgr is None:
                self.is_missing = True
                self.media_status = "missing" if not exists else "error"
                w, h = 640, 480
                self.native_width = w
                self.native_height = h
                if not preserve_transform:
                    scale = min((canvas_w * 0.7) / w, (canvas_h * 0.7) / h, 1.0)
                    self.width = w * scale
                    self.height = h * scale
                    self.pos_x = (canvas_w - self.width) / 2.0
                    self.pos_y = (canvas_h - self.height) / 2.0
                self._build_placeholder_frame("Image Load Failed", w, h)
                return

            self.is_missing = False
            self.media_status = "loaded"
            h, w = bgr.shape[:2]
            self.native_width = w
            self.native_height = h
            self.current_bgr = bgr

            if not preserve_transform:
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
            exists = os.path.exists(self.file_path)
            self.cap = cv2.VideoCapture(self.file_path) if exists else None
            if self.cap and self.cap.isOpened():
                self.is_missing = False
                self.media_status = "loaded"
                w = int(self.cap.get(cv2.CAP_PROP_FRAME_WIDTH)) or 640
                h = int(self.cap.get(cv2.CAP_PROP_FRAME_HEIGHT)) or 360
                fps = self.cap.get(cv2.CAP_PROP_FPS) or 30.0
                if fps <= 0 or fps > 120:
                    fps = 30.0
                self.video_fps = fps
                self.total_frames = int(self.cap.get(cv2.CAP_PROP_FRAME_COUNT)) or 0
                self.native_width = w
                self.native_height = h

                if not preserve_transform:
                    scale = min((canvas_w * 0.7) / w, (canvas_h * 0.7) / h, 1.0)
                    self.width = w * scale
                    self.height = h * scale
                    self.pos_x = (canvas_w - self.width) / 2.0
                    self.pos_y = (canvas_h - self.height) / 2.0

                # Seek once to initial position when restoring cached timestamp; avoid decoding frame 0 twice
                init_ms = self._pending_time_ms
                target_frame = 0
                if init_ms > 0 and self.video_fps > 0:
                    target_frame = int((init_ms / 1000.0) * self.video_fps)
                    if self.total_frames > 0:
                        target_frame = max(0, min(self.total_frames - 1, target_frame))
                    self.cap.set(cv2.CAP_PROP_POS_FRAMES, target_frame)

                ret, bgr = self.cap.read()
                if ret and bgr is not None:
                    self.current_bgr = bgr
                    rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
                    self.current_qimage = QImage(rgb.data, w, h, w * 3, QImage.Format.Format_RGB888).copy()
                    if target_frame == 0:
                        self.cap.set(cv2.CAP_PROP_POS_FRAMES, 0)

                # Setup audio player for video audio track only when video opened successfully
                try:
                    self.audio_output = QAudioOutput(self)
                    if self._audio_device is not None and not isinstance(self._audio_device, str):
                        self.audio_output.setDevice(self._audio_device)
                    self.player = QMediaPlayer(self)
                    self.player.setAudioOutput(self.audio_output)
                    self.player.setSource(QUrl.fromLocalFile(os.path.abspath(self.file_path)))
                    self.player.setLoops(QMediaPlayer.Loops.Infinite if self.is_looping else QMediaPlayer.Loops.Once)
                    if abs(self.playback_speed - 1.0) > 0.001:
                        self.player.setPlaybackRate(self.playback_speed)
                    if init_ms > 0:
                        self.player.setPosition(init_ms)
                    if self.is_playing and autoplay:
                        self.player.play()
                except Exception as e:
                    print(f"[MediaItem] Audio init notice for {self.name}: {e}")

                self._pending_time_ms = 0
                self._last_audio_pos_ms = init_ms if init_ms > 0 else -1
                self._audio_clock_active = False
                self._last_tick_ts = time.perf_counter()
                self._frame_accumulator = 0.0
            else:
                if self.cap:
                    try:
                        self.cap.release()
                    except Exception:
                        pass
                self.cap = None
                self.total_frames = 0
                self.is_missing = True
                self.media_status = "missing" if not exists else "error"
                w, h = 640, 360
                self.native_width = w
                self.native_height = h
                if not preserve_transform:
                    self.width = float(w)
                    self.height = float(h)
                    self.pos_x = (canvas_w - self.width) / 2.0
                    self.pos_y = (canvas_h - self.height) / 2.0
                self._build_placeholder_frame("Video Missing / Offline", w, h)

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

            if not preserve_transform:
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

    def update_frame(self) -> bool:
        """Called by ticker to advance video frame with wall-clock speed pacing."""
        if (
            self.item_type != "video"
            or not self._media_loaded
            or self.is_missing
            or not self.cap
            or not self.cap.isOpened()
            or not self.is_playing
        ):
            return False

        now = time.perf_counter()
        if self._last_tick_ts is None:
            self._last_tick_ts = now
            return False

        dt = min(max(now - self._last_tick_ts, 0.0), 0.25)
        self._last_tick_ts = now

        # Sync video pacing gently to QMediaPlayer's live audio clock without interrupting audio buffers
        rate_scale = 1.0
        if self.player:
            try:
                if self.player.playbackState() == QMediaPlayer.PlaybackState.PlayingState:
                    audio_ms = self.player.position()
                    if (self._last_audio_pos_ms >= 0 and audio_ms > self._last_audio_pos_ms) or (
                        audio_ms > 0 and not self._audio_clock_active
                    ):
                        self._audio_clock_active = True
                    self._last_audio_pos_ms = audio_ms

                    if self._audio_clock_active and audio_ms > 0:
                        video_ms = self.get_time_ms()
                        drift_ms = video_ms - audio_ms
                        if 220 < drift_ms < 2500:
                            rate_scale = 0.72
                        elif -2500 < drift_ms < -250:
                            rate_scale = 1.35
            except Exception:
                pass

        self._frame_accumulator += dt * self.video_fps * self.playback_speed * rate_scale
        frames_to_advance = int(self._frame_accumulator)
        if frames_to_advance <= 0:
            return False

        self._frame_accumulator -= frames_to_advance

        ret = False
        bgr = None
        if frames_to_advance == 1:
            ret, bgr = self.cap.read()
        elif frames_to_advance <= 12:
            grabbed = True
            for _ in range(frames_to_advance - 1):
                if not self.cap.grab():
                    grabbed = False
                    break
            if grabbed:
                ret, bgr = self.cap.read()
        else:
            cur_frame = int(self.cap.get(cv2.CAP_PROP_POS_FRAMES))
            target_frame = cur_frame + frames_to_advance - 1
            if self.total_frames <= 0 or target_frame < self.total_frames:
                self.cap.set(cv2.CAP_PROP_POS_FRAMES, target_frame)
                ret, bgr = self.cap.read()

        if not ret or bgr is None:
            if not os.path.exists(self.file_path):
                self._mark_missing()
                return True

            if self.is_looping:
                self.cap.set(cv2.CAP_PROP_POS_FRAMES, 0)
                self._frame_accumulator = 0.0
                self._last_audio_pos_ms = -1
                self._audio_clock_active = False
                if self.player:
                    try:
                        self.player.setPosition(0)
                        self.player.setPlaybackRate(self.playback_speed)
                        self.player.play()
                    except Exception:
                        pass
                ret, bgr = self.cap.read()
                if not ret or bgr is None:
                    if not os.path.exists(self.file_path):
                        self._mark_missing()
                        return True
                    return False
            else:
                self.set_playing(False)
                return False

        self.current_bgr = bgr
        h, w = bgr.shape[:2]
        rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
        self.current_qimage = QImage(rgb.data, w, h, w * 3, QImage.Format.Format_RGB888).copy()
        self.frame_updated.emit()
        return True

    def set_playing(self, play: bool):
        """Play or pause playback."""
        self.is_playing = bool(play)
        if self.is_playing:
            self._last_tick_ts = time.perf_counter()
            self._frame_accumulator = 0.0
        if self.player and not self.is_missing:
            if self.is_playing:
                try:
                    self.player.setPlaybackRate(self.playback_speed)
                except Exception:
                    pass
                self.player.play()
            else:
                self.player.pause()

    def pause_for_scene_switch(self):
        """Pause background audio/clock when leaving a scene without mutating user is_playing state."""
        if self.player and not self.is_missing:
            try:
                self.player.pause()
            except Exception:
                pass

    def resume_for_scene_switch(self, global_playing: bool = True):
        """Hydrate on demand and resume audio/clock when returning to an active scene."""
        if not self._media_loaded:
            self.ensure_loaded(autoplay=global_playing)
        if self.item_type == "video" and not self.is_missing:
            if self.is_playing and global_playing:
                self._last_tick_ts = time.perf_counter()
                self._frame_accumulator = 0.0
                if self.player:
                    try:
                        self.player.setPlaybackRate(self.playback_speed)
                        self.player.play()
                    except Exception:
                        pass
            elif self.player:
                try:
                    self.player.pause()
                except Exception:
                    pass

    def set_loop(self, loop: bool):
        """Enable or disable loop."""
        self.is_looping = bool(loop)
        if self.player:
            self.player.setLoops(QMediaPlayer.Loops.Infinite if self.is_looping else QMediaPlayer.Loops.Once)

    def set_playback_speed(self, speed: float):
        """Set playback speed multiplier for this specific video item."""
        self.playback_speed = self._clamp_speed(speed)
        self._last_tick_ts = time.perf_counter()
        self._frame_accumulator = 0.0
        self._audio_clock_active = False
        if self.player and not self.is_missing:
            try:
                self.player.setPlaybackRate(self.playback_speed)
                if self.cap and self.cap.isOpened():
                    cur_ms = self.get_time_ms()
                    if abs(self.player.position() - cur_ms) > 250:
                        self.player.setPosition(cur_ms)
                    if not self.is_playing:
                        self.player.pause()
            except Exception:
                pass

    def relink_file(self, new_path: str, update_name: bool = True) -> bool:
        """Update media file path in-place while preserving transforms, loop state, speed, and Z-order."""
        if self.item_type == "browser" or not new_path:
            return False

        # Save existing transform & playback preferences
        saved_x, saved_y = self.pos_x, self.pos_y
        saved_w, saved_h = self.width, self.height
        saved_rot = self.rotation
        saved_fh, saved_fv = self.flip_h, self.flip_v
        saved_loop = self.is_looping
        saved_speed = self.playback_speed
        saved_playing = self.is_playing

        self._release_media_handles()

        ext = os.path.splitext(new_path)[1].lower()
        if ext in self.VIDEO_EXTENSIONS:
            self.item_type = "video"
        elif ext in self.PHOTO_EXTENSIONS:
            self.item_type = "photo"

        self.file_path = new_path
        if update_name:
            self.name = os.path.basename(new_path) or self.name

        self._pending_time_ms = 0
        self.is_looping = saved_loop
        self.playback_speed = saved_speed
        self.is_playing = saved_playing

        preserve = saved_w > 0 and saved_h > 0
        self._load_media(self._canvas_w, self._canvas_h, preserve_transform=preserve)
        if preserve:
            self.pos_x, self.pos_y = saved_x, saved_y
            self.width, self.height = saved_w, saved_h
        self.rotation = saved_rot
        self.flip_h, self.flip_v = saved_fh, saved_fv

        self.frame_updated.emit()
        self.status_changed.emit()
        return not self.is_missing

    def reload_media(self) -> bool:
        """Reload current file from disk while preserving transforms and playback timestamp if loaded."""
        if self.item_type == "browser":
            return True
        cur_ms = self.get_time_ms() if (self.item_type == "video" and not self.is_missing) else 0
        ok = self.relink_file(self.file_path, update_name=False)
        if ok and cur_ms > 0 and self.item_type == "video":
            self.seek_ms(cur_ms)
        return ok

    def check_file_exists(self) -> bool:
        """Verify file existence on disk; marks loaded photo/video missing if deleted at runtime."""
        if self.item_type == "browser":
            return True
        exists = os.path.exists(self.file_path)
        if not exists and not self.is_missing:
            if self._media_loaded:
                self._mark_missing()
            else:
                self.is_missing = True
                self.media_status = "missing"
                self.status_changed.emit()
        return exists

    def get_duration_ms(self) -> int:
        """Returns video duration in milliseconds."""
        if self.item_type != "video" or self.is_missing:
            return 0
        if self.total_frames > 0 and self.video_fps > 0:
            return int((self.total_frames / self.video_fps) * 1000)
        if self.player and self.player.duration() > 0:
            return self.player.duration()
        return 0

    def get_time_ms(self) -> int:
        """Returns current playback position in milliseconds."""
        if self.item_type != "video" or self.is_missing:
            return 0
        if not self._media_loaded:
            return self._pending_time_ms
        if not self.cap or not self.cap.isOpened():
            return 0
        cur_frame = int(self.cap.get(cv2.CAP_PROP_POS_FRAMES))
        if self.video_fps > 0:
            return int((cur_frame / self.video_fps) * 1000)
        return 0

    def seek_ms(self, time_ms: int):
        """Seeks video and audio to specific timestamp in milliseconds."""
        if self.item_type != "video" or self.is_missing:
            return
        if not self._media_loaded:
            self._pending_time_ms = max(0, int(time_ms))
            return
        if not self.cap or not self.cap.isOpened():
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
        self._last_tick_ts = time.perf_counter()
        self._frame_accumulator = 0.0

        # Decode target frame immediately so preview updates in real-time even when paused
        ret, bgr = self.cap.read()
        if ret and bgr is not None:
            self.current_bgr = bgr
            h, w = bgr.shape[:2]
            rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
            self.current_qimage = QImage(rgb.data, w, h, w * 3, QImage.Format.Format_RGB888).copy()
            self.frame_updated.emit()

        # Synchronize audio player
        self._last_audio_pos_ms = time_ms
        self._audio_clock_active = False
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

    def update_browser_frame(self) -> bool:
        """Grabs the offscreen Chromium rendered frame with alpha transparency."""
        if self.item_type != "browser" or not self._media_loaded or not self.interact_dialog:
            return False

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
                return False
        elif not screencast_active and self.interact_dialog and getattr(self.interact_dialog, "is_open", False):
            # Under fallback async capture in interact mode, leave UI event loop headroom
            if now - self._last_browser_grab < 0.08:
                return False
        elif not screencast_active:
            # Standard fallback capture throttle (~25 FPS)
            if now - self._last_browser_grab < 0.04:
                return False
        else:
            # With push-based CDP screencast, sync in-memory frames at ~30 FPS without blocking
            if now - self._last_browser_grab < 0.028:
                return False
        self._last_browser_grab = now

        try:
            qimg = self.interact_dialog.request_frame_capture()
            if qimg and not qimg.isNull():
                seq = getattr(self.interact_dialog, "_screencast_frame_seq", None)
                if qimg is not self.current_qimage or seq != self._last_browser_seq:
                    self.current_qimage = qimg
                    self._last_browser_seq = seq
                    self.frame_updated.emit()
                    return True
            elif getattr(self.interact_dialog, "engine_type", "") != "webview2" and self.web_view:
                pix = self.web_view.grab()
                if not pix.isNull():
                    self.current_qimage = pix.toImage()
                    self.frame_updated.emit()
                    return True
        except Exception as e:
            print(f"[MediaItem] Browser frame grab error: {e}")
        return False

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
        self._release_media_handles()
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
            "playback_speed": float(getattr(self, "playback_speed", 1.0)),
            "time_ms": int(self.get_time_ms() if self.item_type == "video" else 0),
            "browser_w": int(getattr(self, "browser_w", 1280)),
            "browser_h": int(getattr(self, "browser_h", 720)),
            "custom_css": str(getattr(self, "custom_css", "")),
        }
