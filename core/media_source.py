"""
Media Source Manager
Handles decoding of photos and videos using OpenCV's bundled FFmpeg engine
for universal codec support, with parallel QtMultimedia audio output routing
to virtual audio devices (VB-Audio Virtual Cable) and physical outputs.
"""

import os
from typing import Optional, List
import cv2
import numpy as np

from PySide6.QtCore import QObject, Signal, QTimer, QUrl, Qt
from PySide6.QtGui import QImage
from PySide6.QtMultimedia import (
    QMediaPlayer,
    QAudioOutput,
    QMediaDevices,
    QAudioDevice,
)


class MediaSource(QObject):
    """Unified Media Source supporting Photos and Videos with Universal Codec & Audio Routing."""

    # Signals
    frame_ready = Signal(QImage, np.ndarray)  # (QImage for preview, BGR numpy for virtualcam)
    position_changed = Signal(int, int)  # (current_ms, total_ms)
    playback_state_changed = Signal(bool, bool)  # (is_playing, is_paused)
    media_loaded = Signal(str, str, int, int, int)  # (path, type, width, height, duration_ms)

    PHOTO_EXTENSIONS = {".png", ".jpg", ".jpeg", ".bmp", ".webp", ".gif", ".tiff"}
    VIDEO_EXTENSIONS = {".mp4", ".mkv", ".avi", ".mov", ".webm", ".flv", ".wmv", ".m4v", ".ts"}

    def __init__(self, parent=None):
        super().__init__(parent)

        self.current_path: Optional[str] = None
        self.media_type: str = "none"  # "photo", "video", "none"
        self.is_looping: bool = True
        self.is_paused: bool = False
        self.current_bgr: Optional[np.ndarray] = None
        self.current_qimage: Optional[QImage] = None

        # Video playback properties
        self.cap: Optional[cv2.VideoCapture] = None
        self.video_fps: float = 30.0
        self.video_total_frames: int = 0
        self.total_duration_ms: int = 0

        # Video timer for smooth frame delivery at native FPS
        self.video_timer = QTimer(self)
        self.video_timer.setTimerType(Qt.TimerType.PreciseTimer)
        self.video_timer.timeout.connect(self._on_video_tick)

        # Photo ticker timer (pushes photo frames at 30 FPS when photo is loaded)
        self.photo_timer = QTimer(self)
        self.photo_timer.setInterval(33)  # ~30 FPS
        self.photo_timer.timeout.connect(self._on_photo_tick)

        # Audio Output Player for media sound routing
        self.audio_output = QAudioOutput(self)
        self.audio_output.setVolume(1.0)
        self.player = QMediaPlayer(self)
        self.player.setAudioOutput(self.audio_output)
        self.player.setLoops(QMediaPlayer.Loops.Infinite)

    # ---------------- Media Loading ----------------

    def load_file(self, file_path: str) -> bool:
        """Load photo or video file."""
        if not os.path.exists(file_path):
            print(f"[MediaSource] File not found: {file_path}")
            return False

        ext = os.path.splitext(file_path)[1].lower()

        if ext in self.PHOTO_EXTENSIONS:
            return self._load_photo(file_path)
        elif ext in self.VIDEO_EXTENSIONS:
            return self._load_video(file_path)
        else:
            # Try video first with OpenCV, fallback to image
            if self._load_video(file_path):
                return True
            return self._load_photo(file_path)

    def _load_photo(self, file_path: str) -> bool:
        """Load an image file."""
        self._cleanup_video()

        bgr = cv2.imread(file_path)
        if bgr is None:
            qimg = QImage(file_path)
            if qimg.isNull():
                return False
            qimg = qimg.convertToFormat(QImage.Format.Format_BGR888)
            w, h = qimg.width(), qimg.height()
            ptr = qimg.constBits()
            bgr = np.frombuffer(ptr, dtype=np.uint8).reshape((h, qimg.bytesPerLine()))[:, :w * 3].reshape((h, w, 3)).copy()

        h, w = bgr.shape[:2]
        rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
        qimg = QImage(rgb.data, w, h, w * 3, QImage.Format.Format_RGB888).copy()

        self.current_path = file_path
        self.media_type = "photo"
        self.current_bgr = bgr
        self.current_qimage = qimg
        self.is_paused = False

        self.photo_timer.start()

        self.media_loaded.emit(file_path, "Photo", w, h, 0)
        self.playback_state_changed.emit(True, False)
        self.position_changed.emit(0, 0)
        self._on_photo_tick()
        return True

    def _load_video(self, file_path: str) -> bool:
        """Load a video file using OpenCV FFmpeg engine and QMediaPlayer audio."""
        self.photo_timer.stop()
        self._cleanup_video()

        cap = cv2.VideoCapture(file_path)
        if not cap.isOpened():
            print(f"[MediaSource] Failed to open video: {file_path}")
            return False

        w = int(cap.get(cv2.CAP_PROP_FRAME_WIDTH)) or 1280
        h = int(cap.get(cv2.CAP_PROP_FRAME_HEIGHT)) or 720
        fps = cap.get(cv2.CAP_PROP_FPS) or 30.0
        if fps <= 0 or fps > 120:
            fps = 30.0
        total_frames = int(cap.get(cv2.CAP_PROP_FRAME_COUNT)) or 0
        duration_ms = int((total_frames / fps) * 1000) if total_frames > 0 else 0

        self.cap = cap
        self.video_fps = fps
        self.video_total_frames = total_frames
        self.total_duration_ms = duration_ms
        self.current_path = file_path
        self.media_type = "video"
        self.is_paused = False

        # Read first frame immediately
        ret, bgr = self.cap.read()
        if ret and bgr is not None:
            self.current_bgr = bgr
            rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
            self.current_qimage = QImage(rgb.data, w, h, w * 3, QImage.Format.Format_RGB888).copy()
            self.frame_ready.emit(self.current_qimage, self.current_bgr)
            # Reset to beginning
            self.cap.set(cv2.CAP_PROP_POS_FRAMES, 0)

        # Setup audio playback
        try:
            self.player.setSource(QUrl.fromLocalFile(os.path.abspath(file_path)))
            self.player.setLoops(QMediaPlayer.Loops.Infinite if self.is_looping else QMediaPlayer.Loops.Once)
            self.player.play()
        except Exception as e:
            print(f"[MediaSource] Audio track initialization notice: {e}")

        # Start frame delivery timer at exact video FPS interval
        interval_ms = max(5, int(1000.0 / self.video_fps))
        self.video_timer.setInterval(interval_ms)
        self.video_timer.start()

        self.media_loaded.emit(file_path, "Video", w, h, duration_ms)
        self.playback_state_changed.emit(True, False)
        print(f"[MediaSource] Loaded video: {w}x{h} @ {fps:.1f} FPS, {duration_ms}ms")
        return True

    def _cleanup_video(self):
        """Release video capture and stop audio."""
        self.video_timer.stop()
        if self.cap:
            self.cap.release()
            self.cap = None
        self.player.stop()

    # ---------------- Playback Loop & Ticks ----------------

    def _on_video_tick(self):
        """Decode and emit next video frame."""
        if not self.cap or not self.cap.isOpened() or self.is_paused:
            return

        ret, bgr = self.cap.read()
        if not ret or bgr is None:
            if self.is_looping:
                self.cap.set(cv2.CAP_PROP_POS_FRAMES, 0)
                try:
                    self.player.setPosition(0)
                    self.player.play()
                except Exception:
                    pass
                ret, bgr = self.cap.read()
                if not ret or bgr is None:
                    return
            else:
                self.pause()
                return

        h, w = bgr.shape[:2]
        self.current_bgr = bgr

        # Emit position
        current_ms = int(self.cap.get(cv2.CAP_PROP_POS_MSEC))
        if self.total_duration_ms > 0:
            self.position_changed.emit(current_ms, self.total_duration_ms)

        # Emit frame
        rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
        qimg = QImage(rgb.data, w, h, w * 3, QImage.Format.Format_RGB888).copy()
        self.current_qimage = qimg
        self.frame_ready.emit(qimg, bgr)

    def _on_photo_tick(self):
        """Emit static photo frame on timer tick."""
        if self.current_qimage and self.current_bgr is not None:
            self.frame_ready.emit(self.current_qimage, self.current_bgr)

    # ---------------- Playback Controls ----------------

    def play(self):
        """Play media."""
        if self.media_type == "video":
            self.is_paused = False
            self.video_timer.start()
            self.player.play()
            self.playback_state_changed.emit(True, False)
        elif self.media_type == "photo":
            self.photo_timer.start()
            self.playback_state_changed.emit(True, False)

    def pause(self):
        """Pause media."""
        if self.media_type == "video":
            self.is_paused = True
            self.video_timer.stop()
            self.player.pause()
            self.playback_state_changed.emit(False, True)
        elif self.media_type == "photo":
            self.photo_timer.stop()
            self.playback_state_changed.emit(False, True)

    def stop(self):
        """Stop media."""
        if self.media_type == "video":
            self.is_paused = True
            self.video_timer.stop()
            if self.cap:
                self.cap.set(cv2.CAP_PROP_POS_FRAMES, 0)
            self.player.stop()
            self.playback_state_changed.emit(False, False)
            self.position_changed.emit(0, self.total_duration_ms)
        elif self.media_type == "photo":
            self.photo_timer.stop()
            self.playback_state_changed.emit(False, False)

    def seek(self, position_ms: int):
        """Seek to position in milliseconds."""
        if self.media_type == "video" and self.cap:
            self.cap.set(cv2.CAP_PROP_POS_MSEC, position_ms)
            ret, bgr = self.cap.read()
            if ret and bgr is not None:
                h, w = bgr.shape[:2]
                self.current_bgr = bgr
                rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
                self.current_qimage = QImage(rgb.data, w, h, w * 3, QImage.Format.Format_RGB888).copy()
                self.frame_ready.emit(self.current_qimage, bgr)
            try:
                self.player.setPosition(position_ms)
            except Exception:
                pass

    def set_loop(self, loop: bool):
        """Toggle loop playback."""
        self.is_looping = loop
        self.player.setLoops(QMediaPlayer.Loops.Infinite if loop else QMediaPlayer.Loops.Once)

    # ---------------- Audio Controls ----------------

    def set_audio_device(self, device: QAudioDevice):
        """Route media audio output to specified device."""
        self.audio_output.setDevice(device)
        print(f"[MediaSource] Audio output device set to: {device.description()}")

    def set_volume(self, volume: float):
        """Set volume [0.0 - 1.0]."""
        self.audio_output.setVolume(max(0.0, min(1.0, volume)))

    def set_muted(self, muted: bool):
        """Mute / Unmute audio."""
        self.audio_output.setMuted(muted)

    @staticmethod
    def get_audio_devices() -> List[QAudioDevice]:
        """Get list of available audio output devices."""
        return QMediaDevices.audioOutputs()

    @staticmethod
    def find_preferred_audio_device() -> Optional[QAudioDevice]:
        """Find virtual audio cable device if present, otherwise default device."""
        devices = QMediaDevices.audioOutputs()
        for d in devices:
            desc = d.description().lower()
            if "cable" in desc or "virtual" in desc:
                return d
        return QMediaDevices.defaultAudioOutput()
