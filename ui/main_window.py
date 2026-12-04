"""
Main Studio Application Window (Monochrome Dark Edition)
Provides:
- Multiple Scene management and switching
- Multiple Media layers per scene (Photos & Videos) with Z-index ordering
- Real-time layer compositing
- Interactive preview canvas with white bounding gizmo
- DirectShow virtual camera output with bundled driver independence
- Strictly monochrome palette (black, grey, white)
- Zero emojis - 100% custom SVG vector icons
"""

import os
import sys
from typing import Optional

from PySide6.QtCore import Qt, QTimer, QSize, QEvent, QPoint
from PySide6.QtGui import QFont, QIcon, QColor, QKeySequence, QShortcut, QPixmap, QCursor, QFontMetrics
from PySide6.QtWidgets import (
    QApplication,
    QMainWindow,
    QWidget,
    QVBoxLayout,
    QHBoxLayout,
    QGridLayout,
    QLabel,
    QPushButton,
    QComboBox,
    QCheckBox,
    QFileDialog,
    QFrame,
    QListWidget,
    QListWidgetItem,
    QDoubleSpinBox,
    QSpinBox,
    QInputDialog,
    QMessageBox,
    QSlider,
    QMenu,
    QScrollArea,
    QStackedWidget,
)

from core import get_base_dir
from core.virtualcam_ipc import PyCamWriter, sync_vcam_config
from core.media_item import MediaItem
from core.scene_model import Scene, SceneManager
from core.media_source import MediaSource
from core.camera_cloak import CameraCloak, CameraCloakDialog
from core.app_cache import AppCacheManager
from ui.video_canvas import VideoCanvas
from ui.theme import MONOCHROME_STYLESHEET
from ui.icon_provider import get_icon

if sys.platform == "win32":
    import ctypes
    from ctypes import wintypes
    user32 = ctypes.windll.user32
    dwmapi = ctypes.windll.dwmapi

    WM_GETMINMAXINFO = 0x0024
    WM_NCCALCSIZE = 0x0083
    WM_NCHITTEST = 0x0084
    WM_NCLBUTTONDOWN = 0x00A1
    WM_NCLBUTTONUP = 0x00A2
    WM_SETICON = 0x0080

    GWL_STYLE = -16
    WS_THICKFRAME = 0x00040000
    WS_CAPTION = 0x00C00000
    WS_MINIMIZEBOX = 0x00020000
    WS_MAXIMIZEBOX = 0x00010000
    WS_SYSMENU = 0x00080000

    HTCLIENT = 1
    HTCAPTION = 2
    HTMINBUTTON = 8
    HTMAXBUTTON = 9
    HTLEFT = 10
    HTRIGHT = 11
    HTTOP = 12
    HTTOPLEFT = 13
    HTTOPRIGHT = 14
    HTBOTTOM = 15
    HTBOTTOMLEFT = 16
    HTBOTTOMRIGHT = 17
    HTCLOSE = 20

    SW_MAXIMIZE = 3
    MONITOR_DEFAULTTONEAREST = 2

    ICON_SMALL = 0
    ICON_BIG = 1
    IMAGE_ICON = 1
    LR_LOADFROMFILE = 0x00000010

    class MARGINS(ctypes.Structure):
        _fields_ = [
            ("cxLeftWidth", ctypes.c_int),
            ("cxRightWidth", ctypes.c_int),
            ("cyTopHeight", ctypes.c_int),
            ("cyBottomHeight", ctypes.c_int),
        ]

    class MSG(ctypes.Structure):
        _fields_ = [
            ('hwnd', wintypes.HWND),
            ('message', wintypes.UINT),
            ('wParam', wintypes.WPARAM),
            ('lParam', wintypes.LPARAM),
            ('time', wintypes.DWORD),
            ('pt', wintypes.POINT),
        ]

    class RECT(ctypes.Structure):
        _fields_ = [
            ('left', wintypes.LONG),
            ('top', wintypes.LONG),
            ('right', wintypes.LONG),
            ('bottom', wintypes.LONG),
        ]

    class NCCALCSIZE_PARAMS(ctypes.Structure):
        _fields_ = [
            ('rgrc', RECT * 3),
            ('lppos', ctypes.c_void_p),
        ]

    class MONITORINFOEXW(ctypes.Structure):
        _fields_ = [
            ('cbSize', wintypes.DWORD),
            ('rcMonitor', RECT),
            ('rcWork', RECT),
            ('dwFlags', wintypes.DWORD),
            ('szDevice', wintypes.WCHAR * 32),
        ]

    class WINDOWPLACEMENT(ctypes.Structure):
        _fields_ = [
            ('length', wintypes.UINT),
            ('flags', wintypes.UINT),
            ('showCmd', wintypes.UINT),
            ('ptMinPosition', wintypes.POINT),
            ('ptMaxPosition', wintypes.POINT),
            ('rcNormalPosition', RECT),
        ]

    class MINMAXINFO(ctypes.Structure):
        _fields_ = [
            ('ptReserved', wintypes.POINT),
            ('ptMaxSize', wintypes.POINT),
            ('ptMaxPosition', wintypes.POINT),
            ('ptMinTrackSize', wintypes.POINT),
            ('ptMaxTrackSize', wintypes.POINT),
        ]


# Aspect ratio preset matrix (All resolutions strictly even integers for DirectShow NV12)
ASPECT_RATIO_PRESETS = {
    "16:9": {
        "title": "16:9 (Widescreen)",
        "resolutions": [
            ("1920 x 1080 (16:9)", (1920, 1080)),
            ("1280 x 720 (16:9)", (1280, 720)),
            ("854 x 480 (16:9)", (854, 480)),
        ],
    },
    "9:16": {
        "title": "9:16 (Vertical)",
        "resolutions": [
            ("1080 x 1920 (9:16)", (1080, 1920)),
            ("720 x 1280 (9:16)", (720, 1280)),
            ("480 x 854 (9:16)", (480, 854)),
        ],
    },
    "1:1": {
        "title": "1:1 (Square)",
        "resolutions": [
            ("1080 x 1080 (1:1)", (1080, 1080)),
            ("720 x 720 (1:1)", (720, 720)),
            ("480 x 480 (1:1)", (480, 480)),
        ],
    },
    "4:3": {
        "title": "4:3 (Standard)",
        "resolutions": [
            ("1440 x 1080 (4:3)", (1440, 1080)),
            ("1024 x 768 (4:3)", (1024, 768)),
            ("640 x 480 (4:3)", (640, 480)),
        ],
    },
    "3:4": {
        "title": "3:4 (Vertical)",
        "resolutions": [
            ("1080 x 1440 (3:4)", (1080, 1440)),
            ("768 x 1024 (3:4)", (768, 1024)),
            ("480 x 640 (3:4)", (480, 640)),
        ],
    },
}


class ClickableSlider(QSlider):
    """
    OBS Studio-style absolute seek slider (Reverse-engineered from MediaControls).
    Clicking anywhere on the track immediately jumps the playhead to that exact position
    instead of nudging by a page step. Hovering displays a live timestamp tooltip.
    """

    def __init__(self, orientation=Qt.Horizontal, parent=None):
        super().__init__(orientation, parent)
        self.setMouseTracking(True)

    def mousePressEvent(self, event):
        if event.button() == Qt.LeftButton:
            w = max(1, self.width())
            frac = max(0.0, min(1.0, event.pos().x() / float(w)))
            val = int(self.minimum() + (self.maximum() - self.minimum()) * frac)
            self.setValue(val)
            self.sliderMoved.emit(val)
        super().mousePressEvent(event)

    def mouseMoveEvent(self, event):
        if self.maximum() > self.minimum() and self.width() > 0:
            w = max(1, self.width())
            frac = max(0.0, min(1.0, event.pos().x() / float(w)))
            val = int(self.minimum() + (self.maximum() - self.minimum()) * frac)
            s = val // 1000
            hrs = s // 3600
            mins = (s % 3600) // 60
            secs = s % 60
            self.setToolTip(f"Seek: {hrs:02d}:{mins:02d}:{secs:02d}")
        super().mouseMoveEvent(event)


class MainWindow(QMainWindow):
    """Main Studio Window with PyCam dark monochrome architecture."""

    def __init__(self):
        super().__init__()
        self.setWindowTitle("PyCam - Virtual Camera Studio")
        self.setMinimumSize(960, 620)
        self.resize(self.minimumWidth(), self.minimumHeight())
        self._has_initially_centered = False
        self._center_on_screen()

        # Window flags with standard styles for native Windows 11 Snap & DWM support
        if sys.platform == "win32":
            self.setWindowFlags(Qt.Window | Qt.WindowMinMaxButtonsHint)
        else:
            self.setWindowFlags(Qt.Window | Qt.FramelessWindowHint | Qt.WindowMinMaxButtonsHint)
        self.setMouseTracking(True)

        # Set Window Icon (defer native Win32 HWND HICON assignment to showEvent)
        base_dir = get_base_dir()
        icon_path = os.path.join(base_dir, "assets", "icons", "app_icon.ico")
        if os.path.exists(icon_path):
            self.setWindowIcon(QIcon(icon_path))

        # Core State
        self.canvas_orientation = "landscape"  # Backwards compatibility ("landscape", "portrait", "square")
        self.current_aspect_ratio = "16:9"
        self.target_res = (1280, 720)
        self.target_fps = 30
        self.is_vcam_running = False
        self.is_all_playing = True
        self.is_slider_dragging = False
        self.vcam_writer: Optional[PyCamWriter] = None
        self._is_closing = False
        self._startup_complete = False
        self._taskbar_icon_applied = False
        self._saved_audio_device_desc: Optional[str] = None
        self._missing_target_item: Optional[MediaItem] = None

        # Scene Manager
        self.scene_manager = SceneManager(self)

        # App Cache & State Persistence Manager (OBS Studio architecture)
        self.cache_manager = AppCacheManager()
        self._cache_save_timer = QTimer(self)
        self._cache_save_timer.setSingleShot(True)
        self._cache_save_timer.setInterval(1000)
        self._cache_save_timer.timeout.connect(self._save_cached_state)

        # Master Compositor Timer
        self.master_timer = QTimer(self)
        self.master_timer.setTimerType(Qt.TimerType.PreciseTimer)
        self.master_timer.setInterval(33)
        self.master_timer.timeout.connect(self._on_master_tick)

        self._init_ui()
        self._init_signals()

        # Restore lightweight session state (window geometry, settings, lazy scene shells) before first paint
        self._load_cached_state()

        # Defer heavy hardware/decoder/DirectShow initialization until immediately after window paints
        QTimer.singleShot(0, self._deferred_startup)

    def _deferred_startup(self):
        """Runs immediately after initial window paint for faster perceived startup."""
        if self._is_closing:
            return

        # 1. Ensure camera cloak registration & driver path (fast stamp skips unchanged PNG/broadcast)
        CameraCloak.ensure_stealth_applied()
        current_cam = CameraCloak.get_current_name()
        if hasattr(self, "cloak_btn"):
            self.cloak_btn.setText(f"  Identity: {current_cam}")

        # 2. Enumerate audio output devices and apply saved preference
        self._populate_audio_devices()
        if self._saved_audio_device_desc:
            self._select_saved_audio_device(self._saved_audio_device_desc)
        current_dev = self.audio_device_combo.currentData()
        if current_dev is not None:
            for scene in self.scene_manager.scenes.values():
                for item in scene.items:
                    item._audio_device = current_dev

        # 3. Initialize pre-warmed virtual camera in standby mode before starting playback
        self._init_standby_vcam()

        # 4. Hydrate active scene layers (inactive scenes stay deferred until switched to)
        active_sc = self.scene_manager.active_scene
        if active_sc:
            active_sc.on_activated(self.is_all_playing)
            if active_sc.items and not self.canvas_widget.selected_item:
                self.canvas_widget.select_item(active_sc.items[-1])

        self._refresh_sources_list()
        self._update_media_bar()
        self.canvas_widget.update()

        # 5. Start master compositor ticker aligned to target FPS
        self._sync_master_timer_interval()
        self.master_timer.start()
        self._startup_complete = True

    def _init_standby_vcam(self):
        """Initializes and pre-warms the virtual camera in standby mode.
        Continuously serves PyCam's custom placeholder so browsers (Chrome/Edge/WebRTC)
        detect the camera immediately without requiring a user toggle or refresh."""
        try:
            stream_w, stream_h = self._get_vcam_stream_resolution()
            if self.vcam_writer:
                self.vcam_writer.stop()
            self.vcam_writer = PyCamWriter(width=stream_w, height=stream_h, fps=self.target_fps)
            self.vcam_writer.start()
        except Exception as e:
            print(f"[MainWindow] Standby VCam init note: {e}")

    def _load_cached_state(self):
        """Loads and applies cached session state across all studio dimensions."""
        state = self.cache_manager.load_state()
        if state:
            self.cache_manager.restore_window_geometry(self, state)
            self.cache_manager.restore_settings(self, state)
            self.cache_manager.restore_scenes(self, state)

        # If no scenes were restored (first run or clean state), create default Scene 1
        if not self.scene_manager.scenes:
            self.scene_manager.create_scene("Scene 1")
            self.scene_manager.set_active_scene("Scene 1")

        # Bind status updates for runtime file deletion detection
        for scene in self.scene_manager.scenes.values():
            for item in scene.items:
                item.status_changed.connect(self._on_media_item_status_changed)

        # Sync media controls and toolbar with restored state
        self._update_media_bar()
        self._sync_play_buttons(self.is_all_playing)

        # Synchronize virtual camera DirectShow resolution config with restored settings
        stream_w, stream_h = self._get_vcam_stream_resolution()
        sync_vcam_config(stream_w, stream_h, self.target_fps)

    def _save_cached_state(self):
        """Persists current studio session state to disk."""
        self.cache_manager.save_state(self)

    def _schedule_cache_save(self):
        """Debounced state persistence trigger (1-second debounce)."""
        if getattr(self, "_startup_complete", False) and hasattr(self, "_cache_save_timer"):
            self._cache_save_timer.start()

    def _create_card_header(self, title: str, icon_name: str) -> QWidget:
        header_widget = QWidget()
        layout = QHBoxLayout(header_widget)
        layout.setContentsMargins(0, 0, 0, 2)
        layout.setSpacing(6)

        icon_lbl = QLabel()
        icon_lbl.setPixmap(get_icon(icon_name, 14).pixmap(14, 14))
        icon_lbl.setFixedSize(14, 14)
        layout.addWidget(icon_lbl)

        text_lbl = QLabel(title)
        text_lbl.setObjectName("sectionHeader")
        layout.addWidget(text_lbl)
        layout.addStretch()
        return header_widget

    def _init_ui(self):
        self.setFont(QFont("Times New Roman", 10))
        self.setStyleSheet(MONOCHROME_STYLESHEET)

        central_widget = QWidget()
        central_widget.setObjectName("centralWidget")
        central_widget.setMouseTracking(True)
        self.setCentralWidget(central_widget)

        root_layout = QVBoxLayout(central_widget)
        root_layout.setContentsMargins(0, 0, 0, 0)
        root_layout.setSpacing(0)

        # ================= Custom Pure Black Title Bar =================
        # Pure black (#000000), no icon, no text, only 3 buttons on the right (minimize, maximize, close)
        self.title_bar = QWidget()
        self.title_bar.setObjectName("customTitleBar")
        self.title_bar.setFixedHeight(32)
        self.title_bar.setMouseTracking(True)
        title_bar_layout = QHBoxLayout(self.title_bar)
        title_bar_layout.setContentsMargins(0, 0, 0, 0)
        title_bar_layout.setSpacing(0)

        # Completely empty pure black draggable area (no logo, no icon, no text)
        title_bar_layout.addStretch()

        caption_font = QFont("Segoe Fluent Icons", 10)
        if not caption_font.exactMatch():
            caption_font = QFont("Segoe MDL2 Assets", 10)

        # Minimize Button (Standard Windows Native Glyph \uE921)
        self.btn_minimize = QPushButton("\uE921")
        self.btn_minimize.setFont(caption_font)
        self.btn_minimize.setObjectName("titleBarBtn")
        self.btn_minimize.setToolTip("Minimize")
        self.btn_minimize.clicked.connect(self.showMinimized)

        # Maximize / Restore Button (Standard Windows Native Glyph \uE922 / \uE923)
        self.btn_maximize = QPushButton("\uE922")
        self.btn_maximize.setFont(caption_font)
        self.btn_maximize.setObjectName("titleBarBtn")
        self.btn_maximize.setToolTip("Maximize")
        self.btn_maximize.clicked.connect(self._toggle_maximize)

        # Close Button (Standard Windows Native Glyph \uE8BB)
        self.btn_close = QPushButton("\uE8BB")
        self.btn_close.setFont(caption_font)
        self.btn_close.setObjectName("titleBarCloseBtn")
        self.btn_close.setToolTip("Close")
        self.btn_close.clicked.connect(self.close)

        title_bar_layout.addWidget(self.btn_minimize)
        title_bar_layout.addWidget(self.btn_maximize)
        title_bar_layout.addWidget(self.btn_close)

        root_layout.addWidget(self.title_bar)

        self.title_bar.mousePressEvent = self._title_bar_mouse_press
        self.title_bar.mouseDoubleClickEvent = self._title_bar_double_click

        # ================= Main Body Container =================
        body_widget = QWidget()
        body_widget.setMouseTracking(True)
        main_layout = QVBoxLayout(body_widget)
        main_layout.setContentsMargins(14, 10, 14, 12)
        main_layout.setSpacing(10)
        root_layout.addWidget(body_widget, stretch=1)

        # ================= Top Header Bar =================
        header_layout = QHBoxLayout()
        header_layout.setSpacing(12)

        # Live / Offline Status Badge - Constant fixed dimensions across states
        self.status_badge = QLabel("OFFLINE")
        self.status_badge.setObjectName("statusBadgeOffline")
        self.status_badge.setAlignment(Qt.AlignCenter)
        self.status_badge.setFixedSize(78, 26)
        header_layout.addWidget(self.status_badge)

        header_layout.addStretch()

        main_layout.addLayout(header_layout)

        # ================= Upper Area (Canvas + Controls Side-by-Side) =================
        upper_layout = QHBoxLayout()
        upper_layout.setSpacing(10)

        # Preview Canvas (Left)
        self.canvas_widget = VideoCanvas(self.target_res[0], self.target_res[1])
        self.canvas_widget.setContextMenuPolicy(Qt.CustomContextMenu)
        upper_layout.addWidget(self.canvas_widget, stretch=1)

        # Controls & Output (Right)
        controls_frame = QFrame()
        controls_frame.setObjectName("panelCard")
        controls_frame.setFixedWidth(340)
        controls_frame.setMinimumHeight(280)
        controls_layout = QVBoxLayout(controls_frame)
        controls_layout.setContentsMargins(16, 14, 16, 14)
        controls_layout.setSpacing(8)

        # 1. Header with generous separation
        controls_layout.addWidget(self._create_card_header("CONTROLS & OUTPUT", "sliders"))
        controls_layout.addSpacing(4)

        # 2. Virtual Camera Toggle
        self.vcam_toggle_btn = QPushButton("  Start Virtual Camera")
        self.vcam_toggle_btn.setIcon(get_icon("camera", 16))
        self.vcam_toggle_btn.setObjectName("primaryActionBtn")
        self.vcam_toggle_btn.setCursor(Qt.PointingHandCursor)
        self.vcam_toggle_btn.setFixedHeight(38)
        controls_layout.addWidget(self.vcam_toggle_btn)

        # 3. Stealth Camera Identity Button (Directly included in Controls & Output)
        current_cam = CameraCloak.get_current_name()
        self.cloak_btn = QPushButton(f"  Identity: {current_cam}")
        self.cloak_btn.setIcon(get_icon("shield", 14))
        self.cloak_btn.setObjectName("identityBtn")
        self.cloak_btn.setCursor(Qt.PointingHandCursor)
        self.cloak_btn.setFixedHeight(32)
        self.cloak_btn.setToolTip("Change virtual camera name and hardware profile to prevent detection")
        controls_layout.addWidget(self.cloak_btn)
        controls_layout.addSpacing(4)

        # 4. Audio Output Device Section
        audio_label = QLabel("Audio Output Device:")
        audio_label.setObjectName("formSectionLabel")
        controls_layout.addWidget(audio_label)

        self.audio_device_combo = QComboBox()
        self.audio_device_combo.setFixedHeight(30)
        controls_layout.addWidget(self.audio_device_combo)
        controls_layout.addSpacing(4)

        # 5. Aspect Ratio Preset Switcher (16:9, 9:16, 1:1 Square, 4:3, 3:4)
        aspect_label = QLabel("Aspect Ratio:")
        aspect_label.setObjectName("formSectionLabel")
        controls_layout.addWidget(aspect_label)

        self.aspect_combo = QComboBox()
        self.aspect_combo.setFixedHeight(30)
        for key, info in ASPECT_RATIO_PRESETS.items():
            self.aspect_combo.addItem(info["title"], userData=key)
        self.aspect_combo.setCurrentIndex(0)
        self.aspect_combo.setToolTip("Select streaming and canvas aspect ratio preset")
        self.aspect_combo.currentIndexChanged.connect(self._on_aspect_combo_changed)
        controls_layout.addWidget(self.aspect_combo)
        controls_layout.addSpacing(4)

        # 6. Format & Framerate Section
        cfg_row = QHBoxLayout()
        cfg_row.setSpacing(10)
        cfg_row.setContentsMargins(0, 0, 0, 0)

        self.res_combo = QComboBox()
        self.res_combo.setFixedHeight(30)
        for label, _ in ASPECT_RATIO_PRESETS["16:9"]["resolutions"]:
            self.res_combo.addItem(label)
        self.res_combo.setCurrentIndex(1)

        self.fps_combo = QComboBox()
        self.fps_combo.setFixedHeight(30)
        self.fps_combo.addItems(["30 FPS", "60 FPS"])
        self.fps_combo.setCurrentIndex(0)

        cfg_row.addWidget(self.res_combo, stretch=3)
        cfg_row.addWidget(self.fps_combo, stretch=2)
        controls_layout.addLayout(cfg_row)

        controls_layout.addStretch()

        upper_layout.addWidget(controls_frame)
        main_layout.addLayout(upper_layout, stretch=1)

        # ================= Media Playback & Seeking Controls (OBS-Style) =================
        media_bar = QWidget()
        media_bar.setObjectName("mediaBar")
        media_bar_outer = QVBoxLayout(media_bar)
        media_bar_outer.setContentsMargins(0, 4, 0, 4)
        media_bar_outer.setSpacing(0)

        self.media_bar_stack = QStackedWidget()
        self.media_bar_stack.setFixedHeight(30)

        # Page 0: Video Playback, Speed & Seeking Transport
        transport_page = QWidget()
        media_bar_layout = QHBoxLayout(transport_page)
        media_bar_layout.setContentsMargins(0, 0, 0, 0)
        media_bar_layout.setSpacing(10)

        self.media_play_btn = QPushButton()
        self.media_play_btn.setIcon(get_icon("pause", 13))
        self.media_play_btn.setObjectName("iconBtn")
        self.media_play_btn.setToolTip("Play / Pause Video (Space)")

        self.media_restart_btn = QPushButton()
        self.media_restart_btn.setIcon(get_icon("restart", 13))
        self.media_restart_btn.setObjectName("iconBtn")
        self.media_restart_btn.setToolTip("Restart Video from Beginning")

        self.media_back10_btn = QPushButton("-10s")
        self.media_back10_btn.setObjectName("miniBtn")
        self.media_back10_btn.setToolTip("Step Back 10 Seconds")

        self.seek_slider = ClickableSlider(Qt.Horizontal)
        self.seek_slider.setRange(0, 1000)
        self.seek_slider.setValue(0)
        self.seek_slider.setToolTip("Click or drag to seek to any position")

        self.media_fwd10_btn = QPushButton("+10s")
        self.media_fwd10_btn.setObjectName("miniBtn")
        self.media_fwd10_btn.setToolTip("Step Forward 10 Seconds")

        self.speed_combo = QComboBox()
        self.speed_combo.setObjectName("speedCombo")
        self.speed_combo.setSizeAdjustPolicy(QComboBox.SizeAdjustPolicy.AdjustToContents)
        self.speed_combo.setMinimumWidth(68)
        self.speed_combo.setFixedHeight(26)
        self.speed_combo.setEnabled(False)
        self.speed_combo.setToolTip("Playback Speed for Selected Video")
        for sp in (0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0):
            label = f"{sp:g}x"
            self.speed_combo.addItem(label, sp)
        self.speed_combo.setCurrentIndex(3)  # 1x

        self.time_label = QLabel("00:00:00 / 00:00:00")
        self.time_label.setObjectName("timeLabel")
        self.time_label.setEnabled(False)

        self.loop_checkbox = QCheckBox("Repeat / Loop")
        self.loop_checkbox.setChecked(True)
        self.loop_checkbox.setEnabled(False)
        self.loop_checkbox.setToolTip("Loop selected video playback continuously")

        media_bar_layout.addWidget(self.media_play_btn)
        media_bar_layout.addWidget(self.media_restart_btn)
        media_bar_layout.addWidget(self.media_back10_btn)
        media_bar_layout.addWidget(self.seek_slider, stretch=1)
        media_bar_layout.addWidget(self.media_fwd10_btn)
        media_bar_layout.addWidget(self.speed_combo)
        media_bar_layout.addWidget(self.time_label)
        media_bar_layout.addWidget(self.loop_checkbox)

        # Page 1: Contextual Missing-Media Path Recovery Strip
        missing_page = QWidget()
        missing_layout = QHBoxLayout(missing_page)
        missing_layout.setContentsMargins(0, 0, 0, 0)
        missing_layout.setSpacing(8)

        missing_icon_lbl = QLabel()
        missing_icon_lbl.setPixmap(get_icon("alert", 14).pixmap(14, 14))
        missing_icon_lbl.setFixedSize(16, 16)
        missing_layout.addWidget(missing_icon_lbl)

        self.missing_path_label = QLabel("Missing File")
        self.missing_path_label.setObjectName("missingPathLabel")
        missing_layout.addWidget(self.missing_path_label, stretch=1)

        self.missing_relink_btn = QPushButton("Update File Path...")
        self.missing_relink_btn.setObjectName("miniBtn")
        self.missing_relink_btn.setCursor(Qt.PointingHandCursor)
        self.missing_relink_btn.setToolTip("Locate and relink replacement media while keeping layer transforms")
        missing_layout.addWidget(self.missing_relink_btn)

        self.missing_remove_btn = QPushButton("Remove")
        self.missing_remove_btn.setObjectName("miniBtn")
        self.missing_remove_btn.setCursor(Qt.PointingHandCursor)
        self.missing_remove_btn.setToolTip("Remove missing layer from current scene")
        missing_layout.addWidget(self.missing_remove_btn)

        self.media_bar_stack.addWidget(transport_page)
        self.media_bar_stack.addWidget(missing_page)
        media_bar_outer.addWidget(self.media_bar_stack)

        main_layout.addWidget(media_bar)

        # ================= Bottom Studio Dock Panels =================
        bottom_dock = QHBoxLayout()
        bottom_dock.setSpacing(8)

        # ---------------- Panel 1: Scenes ----------------
        scenes_frame = QFrame()
        scenes_frame.setObjectName("panelCard")
        scenes_layout = QVBoxLayout(scenes_frame)
        scenes_layout.setContentsMargins(10, 10, 10, 10)
        scenes_layout.setSpacing(6)

        scenes_layout.addWidget(self._create_card_header("SCENES", "film"))

        self.scenes_list = QListWidget()
        self.scenes_list.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        self.scenes_list.setTextElideMode(Qt.TextElideMode.ElideRight)
        scenes_layout.addWidget(self.scenes_list)

        scenes_btn_row = QHBoxLayout()
        scenes_btn_row.setSpacing(4)
        self.add_scene_btn = QPushButton("Add")
        self.add_scene_btn.setIcon(get_icon("plus", 12))
        self.add_scene_btn.setObjectName("miniBtn")

        self.remove_scene_btn = QPushButton("Remove")
        self.remove_scene_btn.setIcon(get_icon("trash", 12))
        self.remove_scene_btn.setObjectName("miniBtn")

        scenes_btn_row.addWidget(self.add_scene_btn)
        scenes_btn_row.addWidget(self.remove_scene_btn)
        scenes_layout.addLayout(scenes_btn_row)

        bottom_dock.addWidget(scenes_frame, stretch=2)

        # ---------------- Panel 2: Sources (Layers) ----------------
        sources_frame = QFrame()
        sources_frame.setObjectName("panelCard")
        sources_layout = QVBoxLayout(sources_frame)
        sources_layout.setContentsMargins(10, 10, 10, 10)
        sources_layout.setSpacing(6)

        sources_layout.addWidget(self._create_card_header("SOURCES (LAYERS)", "image"))

        self.sources_list = QListWidget()
        self.sources_list.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        self.sources_list.setTextElideMode(Qt.TextElideMode.ElideRight)
        self.sources_list.setContextMenuPolicy(Qt.CustomContextMenu)
        sources_layout.addWidget(self.sources_list)

        # Source Action Toolbar
        sources_btn_row = QHBoxLayout()
        sources_btn_row.setSpacing(4)

        self.add_source_btn = QPushButton("Add Media")
        self.add_source_btn.setIcon(get_icon("plus", 13))
        self.add_source_btn.setObjectName("miniBtn")
        sources_btn_row.addWidget(self.add_source_btn, stretch=1)

        self.add_url_btn = QPushButton("Add URL")
        self.add_url_btn.setIcon(get_icon("globe", 13))
        self.add_url_btn.setObjectName("miniBtn")
        self.add_url_btn.setToolTip("Add Browser Source (Website URL)")
        sources_btn_row.addWidget(self.add_url_btn, stretch=1)

        self.remove_source_btn = QPushButton()
        self.remove_source_btn.setIcon(get_icon("trash", 14))
        self.remove_source_btn.setObjectName("iconBtn")
        self.remove_source_btn.setToolTip("Remove Selected Layer")
        sources_btn_row.addWidget(self.remove_source_btn)

        self.move_up_btn = QPushButton()
        self.move_up_btn.setIcon(get_icon("chevron-up", 14))
        self.move_up_btn.setObjectName("iconBtn")
        self.move_up_btn.setToolTip("Move Layer Up (Bring Forward)")
        sources_btn_row.addWidget(self.move_up_btn)

        self.move_down_btn = QPushButton()
        self.move_down_btn.setIcon(get_icon("chevron-down", 14))
        self.move_down_btn.setObjectName("iconBtn")
        self.move_down_btn.setToolTip("Move Layer Down (Send Backward)")
        sources_btn_row.addWidget(self.move_down_btn)

        self.vis_toggle_btn = QPushButton()
        self.vis_toggle_btn.setIcon(get_icon("eye", 14))
        self.vis_toggle_btn.setObjectName("iconBtn")
        self.vis_toggle_btn.setToolTip("Toggle Layer Visibility")
        sources_btn_row.addWidget(self.vis_toggle_btn)

        sources_layout.addLayout(sources_btn_row)

        bottom_dock.addWidget(sources_frame, stretch=3)

        # ---------------- Panel 3: Transform (Numerical Controls) ----------------
        transform_frame = QFrame()
        transform_frame.setObjectName("panelCard")
        transform_layout = QVBoxLayout(transform_frame)
        transform_layout.setContentsMargins(10, 8, 10, 8)
        transform_layout.setSpacing(4)

        transform_layout.addWidget(self._create_card_header("TRANSFORM", "maximize"))

        transform_scroll = QScrollArea()
        transform_scroll.setWidgetResizable(True)
        transform_scroll.setFrameShape(QFrame.NoFrame)
        transform_scroll.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        transform_scroll.setVerticalScrollBarPolicy(Qt.ScrollBarAsNeeded)

        transform_content = QWidget()
        transform_content.setObjectName("transformContent")
        tf_layout = QVBoxLayout(transform_content)
        tf_layout.setContentsMargins(0, 4, 0, 4)
        tf_layout.setSpacing(0)

        left_grid = QGridLayout()
        left_grid.setHorizontalSpacing(8)
        left_grid.setVerticalSpacing(4)

        # Pos X
        left_grid.addWidget(QLabel("Pos X:"), 0, 0)
        self.pos_x_spin = QDoubleSpinBox()
        self.pos_x_spin.setRange(-4000.0, 4000.0)
        self.pos_x_spin.setSingleStep(10.0)
        left_grid.addWidget(self.pos_x_spin, 0, 1)

        # Pos Y
        left_grid.addWidget(QLabel("Pos Y:"), 1, 0)
        self.pos_y_spin = QDoubleSpinBox()
        self.pos_y_spin.setRange(-4000.0, 4000.0)
        self.pos_y_spin.setSingleStep(10.0)
        left_grid.addWidget(self.pos_y_spin, 1, 1)

        # Width
        left_grid.addWidget(QLabel("Width:"), 2, 0)
        self.width_spin = QDoubleSpinBox()
        self.width_spin.setRange(10.0, 7680.0)
        self.width_spin.setSingleStep(20.0)
        left_grid.addWidget(self.width_spin, 2, 1)

        # Height
        left_grid.addWidget(QLabel("Height:"), 3, 0)
        self.height_spin = QDoubleSpinBox()
        self.height_spin.setRange(10.0, 4320.0)
        self.height_spin.setSingleStep(20.0)
        left_grid.addWidget(self.height_spin, 3, 1)

        # Rotation
        left_grid.addWidget(QLabel("Rotation:"), 4, 0)
        self.rot_spin = QDoubleSpinBox()
        self.rot_spin.setRange(0.0, 360.0)
        self.rot_spin.setSingleStep(5.0)
        self.rot_spin.setSuffix("°")
        left_grid.addWidget(self.rot_spin, 4, 1)

        for spin in [self.pos_x_spin, self.pos_y_spin, self.width_spin, self.height_spin, self.rot_spin]:
            spin.setFixedHeight(26)

        tf_layout.addLayout(left_grid)
        tf_layout.addStretch()

        transform_scroll.setWidget(transform_content)
        transform_layout.addWidget(transform_scroll, stretch=1)

        bottom_dock.addWidget(transform_frame, stretch=3)

        # ---------------- Panel 4: Placing (Quick Placement & Layout Actions) ----------------
        placing_frame = QFrame()
        placing_frame.setObjectName("panelCard")
        placing_layout = QVBoxLayout(placing_frame)
        placing_layout.setContentsMargins(10, 8, 10, 8)
        placing_layout.setSpacing(4)

        placing_layout.addWidget(self._create_card_header("PLACING", "stretch"))

        placing_scroll = QScrollArea()
        placing_scroll.setWidgetResizable(True)
        placing_scroll.setFrameShape(QFrame.NoFrame)
        placing_scroll.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        placing_scroll.setVerticalScrollBarPolicy(Qt.ScrollBarAsNeeded)

        placing_content = QWidget()
        placing_content.setObjectName("placingContent")
        pl_layout = QVBoxLayout(placing_content)
        pl_layout.setContentsMargins(0, 4, 0, 4)
        pl_layout.setSpacing(3)

        self.fit_screen_btn = QPushButton("Fit to screen")
        self.fit_screen_btn.setIcon(get_icon("fit", 13))
        self.fit_screen_btn.setObjectName("transformBtn")
        self.fit_screen_btn.setCursor(Qt.PointingHandCursor)
        self.fit_screen_btn.setToolTip("Fit to screen (Ctrl+F): Scale proportionally to fit canvas bounds")

        self.stretch_screen_btn = QPushButton("Stretch to screen")
        self.stretch_screen_btn.setIcon(get_icon("stretch", 13))
        self.stretch_screen_btn.setObjectName("transformBtn")
        self.stretch_screen_btn.setCursor(Qt.PointingHandCursor)
        self.stretch_screen_btn.setToolTip("Stretch to screen (Ctrl+S): Stretch to completely fill canvas")

        self.center_btn = QPushButton("Center to screen")
        self.center_btn.setIcon(get_icon("center", 13))
        self.center_btn.setObjectName("transformBtn")
        self.center_btn.setCursor(Qt.PointingHandCursor)
        self.center_btn.setToolTip("Center to screen (Ctrl+D): Reposition to center without resizing")

        self.center_h_btn = QPushButton("Center Horizontally")
        self.center_h_btn.setIcon(get_icon("center-h", 13))
        self.center_h_btn.setObjectName("transformBtn")
        self.center_h_btn.setCursor(Qt.PointingHandCursor)
        self.center_h_btn.setToolTip("Center Horizontally: Center layer horizontally on canvas")

        self.center_v_btn = QPushButton("Center Vertically")
        self.center_v_btn.setIcon(get_icon("center-v", 13))
        self.center_v_btn.setObjectName("transformBtn")
        self.center_v_btn.setCursor(Qt.PointingHandCursor)
        self.center_v_btn.setToolTip("Center Vertically: Center layer vertically on canvas")

        self.flip_h_btn = QPushButton("Flip Horizontal")
        self.flip_h_btn.setIcon(get_icon("flip-h", 13))
        self.flip_h_btn.setObjectName("transformBtn")
        self.flip_h_btn.setCursor(Qt.PointingHandCursor)
        self.flip_h_btn.setToolTip("Flip Horizontal: Mirror layer horizontally across center")

        self.flip_v_btn = QPushButton("Flip Vertical")
        self.flip_v_btn.setIcon(get_icon("flip-v", 13))
        self.flip_v_btn.setObjectName("transformBtn")
        self.flip_v_btn.setCursor(Qt.PointingHandCursor)
        self.flip_v_btn.setToolTip("Flip Vertical: Mirror layer vertically across center")

        for btn in [
            self.fit_screen_btn,
            self.stretch_screen_btn,
            self.center_btn,
            self.center_h_btn,
            self.center_v_btn,
            self.flip_h_btn,
            self.flip_v_btn,
        ]:
            btn.setFixedHeight(26)

        pl_layout.addWidget(self.fit_screen_btn)
        pl_layout.addWidget(self.stretch_screen_btn)
        pl_layout.addWidget(self.center_btn)
        pl_layout.addWidget(self.center_h_btn)
        pl_layout.addWidget(self.center_v_btn)
        pl_layout.addWidget(self.flip_h_btn)
        pl_layout.addWidget(self.flip_v_btn)
        pl_layout.addStretch()

        placing_scroll.setWidget(placing_content)
        placing_layout.addWidget(placing_scroll, stretch=1)

        bottom_dock.addWidget(placing_frame, stretch=3)

        main_layout.addLayout(bottom_dock)
        self._update_transform_controls(None)

    # ---------------- Signals & Event Binding ----------------

    def _init_signals(self):
        # Scene Manager
        self.scene_manager.scenes_list_changed.connect(self._refresh_scenes_list)
        self.scene_manager.active_scene_changed.connect(self._on_active_scene_changed)

        # Scene UI Controls
        self.scenes_list.currentRowChanged.connect(self._on_scene_selection_changed)
        self.add_scene_btn.clicked.connect(self._add_new_scene)
        self.remove_scene_btn.clicked.connect(self._remove_current_scene)

        # Sources UI Controls
        self.sources_list.currentRowChanged.connect(self._on_source_selection_changed)
        self.sources_list.itemDoubleClicked.connect(self._on_source_item_double_clicked)
        self.sources_list.customContextMenuRequested.connect(self._show_sources_context_menu)
        self.add_source_btn.clicked.connect(self._add_media_dialog)
        self.add_url_btn.clicked.connect(self._add_browser_dialog)
        self.remove_source_btn.clicked.connect(self._remove_current_source)
        self.move_up_btn.clicked.connect(self._move_source_up)
        self.move_down_btn.clicked.connect(self._move_source_down)
        self.vis_toggle_btn.clicked.connect(self._toggle_source_visibility)

        # Canvas Interactions
        self.canvas_widget.item_selected.connect(self._on_canvas_item_selected)
        self.canvas_widget.transform_changed.connect(self._on_canvas_transform_changed)
        self.canvas_widget.item_relink_requested.connect(self._relink_media_item)

        # Transform Inputs
        self.pos_x_spin.valueChanged.connect(self._on_transform_input_changed)
        self.pos_y_spin.valueChanged.connect(self._on_transform_input_changed)
        self.width_spin.valueChanged.connect(self._on_transform_input_changed)
        self.height_spin.valueChanged.connect(self._on_transform_input_changed)
        self.rot_spin.valueChanged.connect(self._on_transform_input_changed)
        self.fit_screen_btn.clicked.connect(self._fit_selected_to_screen)
        self.stretch_screen_btn.clicked.connect(self._stretch_selected_to_screen)
        self.flip_h_btn.clicked.connect(self._flip_selected_horizontal)
        self.flip_v_btn.clicked.connect(self._flip_selected_vertical)
        self.center_btn.clicked.connect(self._center_selected_on_screen)
        self.center_h_btn.clicked.connect(self._center_selected_horizontally)
        self.center_v_btn.clicked.connect(self._center_selected_vertically)

        # Canvas Context Menu
        self.canvas_widget.customContextMenuRequested.connect(self._show_canvas_context_menu)

        # Keyboard shortcuts
        QShortcut(QKeySequence("Ctrl+F"), self, self._fit_selected_to_screen)
        QShortcut(QKeySequence("Ctrl+S"), self, self._stretch_selected_to_screen)
        QShortcut(QKeySequence("Ctrl+D"), self, self._center_selected_on_screen)

        # Virtual Camera & Controls
        self.vcam_toggle_btn.clicked.connect(self._toggle_vcam)
        self.loop_checkbox.toggled.connect(self._on_loop_toggled)
        self.speed_combo.currentIndexChanged.connect(self._on_speed_changed)
        self.missing_relink_btn.clicked.connect(self._relink_missing_target)
        self.missing_remove_btn.clicked.connect(self._remove_missing_target)

        # Media Playback & Seeking Toolbar
        self.media_play_btn.clicked.connect(self._toggle_play_pause)
        self.media_restart_btn.clicked.connect(self._restart_active_video)
        self.media_back10_btn.clicked.connect(lambda: self._step_video_ms(-10000))
        self.media_fwd10_btn.clicked.connect(lambda: self._step_video_ms(10000))

        self.seek_slider.sliderPressed.connect(self._on_slider_pressed)
        self.seek_slider.sliderMoved.connect(self._on_slider_moved)
        self.seek_slider.sliderReleased.connect(self._on_slider_released)

        # Play/Pause Shortcut (Space)
        QShortcut(QKeySequence(Qt.Key_Space), self, self._toggle_play_pause)

        self.res_combo.currentIndexChanged.connect(self._on_res_fps_changed)
        self.fps_combo.currentIndexChanged.connect(self._on_res_fps_changed)
        self.audio_device_combo.currentIndexChanged.connect(self._on_audio_device_changed)

        # Stealth Cloaking Dialog
        self.cloak_btn.clicked.connect(self._open_cloak_dialog)

    # ---------------- Stealth Cloaking Dialog ----------------

    def _open_cloak_dialog(self):
        dlg = CameraCloakDialog(self)
        dlg.name_applied.connect(self._on_cloak_name_changed)
        dlg.exec()

    def _on_cloak_name_changed(self, new_name: str):
        self.cloak_btn.setText(f"  Identity: {new_name}")
        # Camera name registration and VideoCaptureService invalidation are already handled
        # by CameraCloak.set_name() - no need to stop/start the virtual camera stream here.
        # Stopping the stream while Chrome is re-opening the camera causes a NotReadableError
        # race where Chrome sees the camera disappear mid-reconnect.
        self._schedule_cache_save()

    # ---------------- Master Compositor Loop ----------------

    def _sync_master_timer_interval(self):
        interval = max(15, int(round(1000.0 / max(1, self.target_fps))))
        if self.master_timer.interval() != interval:
            self.master_timer.setInterval(interval)

    def _on_master_tick(self):
        scene = self.scene_manager.active_scene
        if not scene:
            return

        # Advance video/browser frames in active scene
        any_updated = False
        if self.is_all_playing:
            any_updated = scene.update_all_videos()
        else:
            # Even when video playback is paused, live browser sources must keep streaming
            for item in scene.items:
                if item.item_type == "browser" and item.visible:
                    if item.update_browser_frame():
                        any_updated = True

        # Composite full-res scene only when Live broadcasting; in standby/offline mode,
        # preview canvas draws directly on dirty frames and VirtualCam uses cached NV12 placeholder
        if self.vcam_writer:
            if self.is_vcam_running:
                _, bgr = scene.composite(self.target_res[0], self.target_res[1])
                self.vcam_writer.write_frame(bgr)
            else:
                self.vcam_writer.write_standby_frame()

        # Skip redundant UI repaints and label updates when nothing on canvas changed
        if any_updated:
            self.canvas_widget.update()
            self._update_media_bar()

    # ---------------- Media Seeking & Playback Controls ----------------

    def _format_time(self, ms: int) -> str:
        total_sec = max(0, ms // 1000)
        hrs = total_sec // 3600
        mins = (total_sec % 3600) // 60
        secs = total_sec % 60
        return f"{hrs:02d}:{mins:02d}:{secs:02d}"

    def _get_active_video_item(self, include_missing: bool = False) -> Optional[MediaItem]:
        item = self.canvas_widget.selected_item
        if item and item.item_type == "video" and (include_missing or not getattr(item, "is_missing", False)):
            return item
        scene = self.scene_manager.active_scene
        if scene:
            for it in reversed(scene.items):
                if it.item_type == "video" and (include_missing or not getattr(it, "is_missing", False)):
                    return it
        return None

    def _update_media_bar(self):
        selected = self.canvas_widget.selected_item
        missing_target = None
        if selected and selected.item_type in ("photo", "video") and getattr(selected, "is_missing", False):
            missing_target = selected
        elif selected is None:
            candidate = self._get_active_video_item(include_missing=True)
            if candidate and getattr(candidate, "is_missing", False):
                missing_target = candidate
            else:
                scene = self.scene_manager.active_scene
                if scene and scene.items:
                    top_item = scene.items[-1]
                    if top_item.item_type in ("photo", "video") and getattr(top_item, "is_missing", False):
                        missing_target = top_item

        if missing_target is not None:
            self._missing_target_item = missing_target
            if self.media_bar_stack.currentIndex() != 1:
                self.media_bar_stack.setCurrentIndex(1)
            raw_path = missing_target.file_path or missing_target.name
            avail_w = max(240, self.media_bar_stack.width() - 280)
            fm = QFontMetrics(self.missing_path_label.font())
            elided = fm.elidedText(raw_path, Qt.ElideMiddle, avail_w)
            self.missing_path_label.setText(f"Missing: {elided}")
            self.missing_path_label.setToolTip(
                f"Missing file: {raw_path}\nClick 'Update File Path...' or double-click the source to relink."
            )
            return

        self._missing_target_item = None
        if self.media_bar_stack.currentIndex() != 0:
            self.media_bar_stack.setCurrentIndex(0)

        video_item = self._get_active_video_item(include_missing=False)
        if video_item:
            if not self.media_play_btn.isEnabled():
                self.media_play_btn.setEnabled(True)
                self.media_restart_btn.setEnabled(True)
                self.media_back10_btn.setEnabled(True)
                self.media_fwd10_btn.setEnabled(True)
                self.seek_slider.setEnabled(True)
                self.speed_combo.setEnabled(True)
                self.time_label.setEnabled(True)
                self.loop_checkbox.setEnabled(True)

            # Sync per-video speed selector cleanly
            target_speed = float(getattr(video_item, "playback_speed", 1.0))
            self.speed_combo.blockSignals(True)
            matched_idx = self.speed_combo.findData(target_speed)
            if matched_idx < 0:
                best_idx = 3
                best_diff = 999.0
                for i in range(self.speed_combo.count()):
                    d = abs(float(self.speed_combo.itemData(i)) - target_speed)
                    if d < best_diff:
                        best_diff = d
                        best_idx = i
                matched_idx = best_idx
            if self.speed_combo.currentIndex() != matched_idx:
                self.speed_combo.setCurrentIndex(matched_idx)
            self.speed_combo.blockSignals(False)

            # Sync per-video loop toggle cleanly
            if self.loop_checkbox.isChecked() != bool(video_item.is_looping):
                self.loop_checkbox.blockSignals(True)
                self.loop_checkbox.setChecked(bool(video_item.is_looping))
                self.loop_checkbox.blockSignals(False)

            dur_ms = video_item.get_duration_ms()
            cur_ms = video_item.get_time_ms()

            if dur_ms > 0 and self.seek_slider.maximum() != dur_ms:
                self.seek_slider.setRange(0, dur_ms)

            if not self.is_slider_dragging:
                if self.seek_slider.value() != cur_ms:
                    self.seek_slider.setValue(cur_ms)
                time_txt = f"{self._format_time(cur_ms)} / {self._format_time(dur_ms)}"
                if self.time_label.text() != time_txt:
                    self.time_label.setText(time_txt)
        else:
            if self.media_play_btn.isEnabled():
                self.media_play_btn.setEnabled(False)
                self.media_restart_btn.setEnabled(False)
                self.media_back10_btn.setEnabled(False)
                self.media_fwd10_btn.setEnabled(False)
                self.seek_slider.setEnabled(False)
                self.seek_slider.setValue(0)
                self.speed_combo.setEnabled(False)
                self.speed_combo.blockSignals(True)
                self.speed_combo.setCurrentIndex(3)
                self.speed_combo.blockSignals(False)
                self.time_label.setEnabled(False)
                self.time_label.setText("00:00:00 / 00:00:00")
                self.loop_checkbox.setEnabled(False)

    def _on_slider_pressed(self):
        self.is_slider_dragging = True

    def _on_slider_moved(self, val: int):
        self.is_slider_dragging = True
        video_item = self._get_active_video_item()
        if video_item:
            video_item.seek_ms(val)
            dur = video_item.get_duration_ms()
            self.time_label.setText(f"{self._format_time(val)} / {self._format_time(dur)}")

    def _on_slider_released(self):
        self.is_slider_dragging = False
        val = self.seek_slider.value()
        video_item = self._get_active_video_item()
        if video_item:
            video_item.seek_ms(val)
            dur = video_item.get_duration_ms()
            self.time_label.setText(f"{self._format_time(val)} / {self._format_time(dur)}")
        self._schedule_cache_save()

    def _step_video_ms(self, delta_ms: int):
        video_item = self._get_active_video_item()
        if video_item:
            cur = video_item.get_time_ms()
            dur = video_item.get_duration_ms()
            new_pos = max(0, min(dur if dur > 0 else cur + delta_ms, cur + delta_ms))
            video_item.seek_ms(new_pos)
            self.seek_slider.setValue(new_pos)
            self.time_label.setText(f"{self._format_time(new_pos)} / {self._format_time(dur)}")
        self._schedule_cache_save()

    def _restart_active_video(self):
        video_item = self._get_active_video_item()
        if video_item:
            video_item.restart()
            dur = video_item.get_duration_ms()
            self.seek_slider.setValue(0)
            self.time_label.setText(f"00:00:00 / {self._format_time(dur)}")
            self.is_all_playing = True
            self._sync_play_buttons(True)
        self._schedule_cache_save()

    def _sync_play_buttons(self, is_playing: bool):
        if is_playing:
            self.media_play_btn.setIcon(get_icon("pause", 13))
            self.media_play_btn.setToolTip("Pause Video (Space)")
        else:
            self.media_play_btn.setIcon(get_icon("play", 13))
            self.media_play_btn.setToolTip("Play Video (Space)")

    # ---------------- Single Play/Pause Toggle ----------------

    def _toggle_play_pause(self):
        self.is_all_playing = not self.is_all_playing

        scene = self.scene_manager.active_scene
        if scene:
            for item in scene.items:
                if item.item_type == "video":
                    item.set_playing(self.is_all_playing)

        self._sync_play_buttons(self.is_all_playing)
        self._schedule_cache_save()

    def _on_loop_toggled(self, loop: bool):
        video_item = self._get_active_video_item(include_missing=False)
        if video_item:
            video_item.set_loop(loop)
        else:
            scene = self.scene_manager.active_scene
            if scene:
                for item in scene.items:
                    if item.item_type == "video":
                        item.set_loop(loop)
        self._schedule_cache_save()

    def _on_speed_changed(self, index: int):
        if index < 0:
            return
        speed = self.speed_combo.itemData(index)
        if speed is None:
            return
        video_item = self._get_active_video_item(include_missing=False)
        if video_item:
            video_item.set_playback_speed(float(speed))
            self._schedule_cache_save()

    def _on_media_item_status_changed(self):
        self._refresh_sources_list()
        self._update_media_bar()
        self.canvas_widget.update()

    # ---------------- Scenes Management ----------------

    def _refresh_scenes_list(self):
        self.scenes_list.blockSignals(True)
        self.scenes_list.clear()
        for name in self.scene_manager.scenes.keys():
            item = QListWidgetItem(name)
            item.setIcon(get_icon("film", 14))
            item.setData(Qt.UserRole, name)
            item.setFlags(item.flags() & ~Qt.ItemIsEditable)
            self.scenes_list.addItem(item)
            if name == self.scene_manager.active_scene_name:
                self.scenes_list.setCurrentItem(item)
        self.scenes_list.blockSignals(False)

    def _on_scene_selection_changed(self, row: int):
        if row >= 0:
            item = self.scenes_list.item(row)
            if item:
                scene_name = item.data(Qt.UserRole)
                self.scene_manager.set_active_scene(scene_name, global_playing=self.is_all_playing)

    def _on_active_scene_changed(self, name: str):
        scene = self.scene_manager.active_scene
        self.canvas_widget.set_scene(scene)
        self._refresh_sources_list()
        # Synchronize scenes_list highlighting with active scene
        self.scenes_list.blockSignals(True)
        for i in range(self.scenes_list.count()):
            item = self.scenes_list.item(i)
            if item and item.data(Qt.UserRole) == name:
                self.scenes_list.setCurrentItem(item)
                break
        self.scenes_list.blockSignals(False)
        self._update_media_bar()
        self._schedule_cache_save()

    def _add_new_scene(self):
        """Immediately adds the next sequential scene (e.g. Scene 2 directly below Scene 1) without dialogue."""
        new_scene = self.scene_manager.create_scene(set_active=True)
        self.scene_manager.set_active_scene(new_scene.name)
        # Ensure new scene is visually selected in the list
        for i in range(self.scenes_list.count()):
            item = self.scenes_list.item(i)
            if item and item.data(Qt.UserRole) == new_scene.name:
                self.scenes_list.setCurrentItem(item)
                break
        self._schedule_cache_save()

    def _remove_current_scene(self):
        if len(self.scene_manager.scenes) <= 1:
            return
        name = self.scene_manager.active_scene_name
        if name:
            self.scene_manager.remove_scene(name)
            self._schedule_cache_save()

    # ---------------- Sources & Z-Index Management ----------------

    def _refresh_sources_list(self):
        self.sources_list.blockSignals(True)
        self.sources_list.clear()

        scene = self.scene_manager.active_scene
        if scene:
            for item in reversed(scene.items):
                is_missing = bool(getattr(item, "is_missing", False))
                if item.item_type == "browser":
                    icon_name = "globe"
                    prefix = "[Browser] "
                elif is_missing:
                    icon_name = "alert"
                    prefix = ""
                elif item.item_type == "photo":
                    icon_name = "image"
                    prefix = ""
                else:
                    icon_name = "film"
                    prefix = ""
                missing_tag = " (Missing)" if is_missing else ""
                vis_tag = "" if item.visible else " (Hidden)"
                list_item = QListWidgetItem(f"{prefix}{item.name}{missing_tag}{vis_tag}")
                list_item.setIcon(get_icon(icon_name, 14))
                list_item.setData(Qt.UserRole, item)
                if is_missing:
                    list_item.setForeground(QColor("#9a9a9a"))
                    list_item.setToolTip(
                        f"Missing file: {item.file_path}\nDouble-click or right-click to update path"
                    )
                else:
                    list_item.setToolTip(item.file_path)
                self.sources_list.addItem(list_item)
                if item == self.canvas_widget.selected_item:
                    self.sources_list.setCurrentItem(list_item)

        self.sources_list.blockSignals(False)

    def _on_source_item_double_clicked(self, list_item: QListWidgetItem):
        if not list_item:
            return
        item = list_item.data(Qt.UserRole)
        if not item:
            return
        if item.item_type == "browser":
            item.open_interact_window()
        elif getattr(item, "is_missing", False):
            self._relink_media_item(item)
        else:
            self._edit_media_properties(item)

    def _show_sources_context_menu(self, pos: QPoint):
        list_item = self.sources_list.itemAt(pos)
        if not list_item:
            return
        item = list_item.data(Qt.UserRole)
        if not item:
            return

        self.canvas_widget.select_item(item)
        menu = QMenu(self)

        if item.item_type == "browser":
            act_interact = menu.addAction(get_icon("interact", 14), "Interact")
            act_interact.triggered.connect(item.open_interact_window)
            act_props = menu.addAction("Properties...")
            act_props.triggered.connect(lambda: self._edit_browser_properties(item))
            menu.addSeparator()
        else:
            relink_label = "Update File Path..." if getattr(item, "is_missing", False) else "Replace File..."
            act_relink = menu.addAction(get_icon("alert" if getattr(item, "is_missing", False) else item.item_type == "photo" and "image" or "film", 14), relink_label)
            act_relink.triggered.connect(lambda: self._relink_media_item(item))
            act_reload = menu.addAction(get_icon("restart", 14), "Reload")
            act_reload.triggered.connect(lambda: self._reload_media_item(item))
            act_props = menu.addAction("Properties...")
            act_props.triggered.connect(lambda: self._edit_media_properties(item))
            menu.addSeparator()

        act_vis = menu.addAction(get_icon("eye", 14), "Hide" if item.visible else "Show")
        act_vis.triggered.connect(self._toggle_source_visibility)

        act_up = menu.addAction(get_icon("chevron-up", 14), "Move Up")
        act_up.triggered.connect(self._move_source_up)

        act_down = menu.addAction(get_icon("chevron-down", 14), "Move Down")
        act_down.triggered.connect(self._move_source_down)

        menu.addSeparator()
        act_del = menu.addAction(get_icon("trash", 14), "Remove")
        act_del.triggered.connect(self._remove_current_source)

        menu.exec(self.sources_list.mapToGlobal(pos))

    def _on_source_selection_changed(self, row: int):
        if row >= 0:
            list_item = self.sources_list.item(row)
            if list_item:
                item = list_item.data(Qt.UserRole)
                self.canvas_widget.select_item(item)

    def _relink_missing_target(self):
        target = self._missing_target_item or self.canvas_widget.selected_item
        if target and target.item_type in ("photo", "video"):
            self._relink_media_item(target)

    def _remove_missing_target(self):
        target = self._missing_target_item or self.canvas_widget.selected_item
        scene = self.scene_manager.active_scene
        if scene and target and target in scene.items:
            scene.remove_item(target)
            if self.canvas_widget.selected_item == target:
                self.canvas_widget.select_item(None)
            self._refresh_sources_list()
            self._update_media_bar()
            self._schedule_cache_save()

    def _relink_media_item(self, item: MediaItem):
        if not item or item.item_type == "browser":
            return
        from ui.media_dialog import find_existing_start_dir

        if item.item_type == "video":
            filters = (
                "Videos (*.mp4 *.mkv *.avi *.mov *.webm *.m4v *.flv *.wmv *.ts);;"
                "Photos (*.png *.jpg *.jpeg *.bmp *.webp *.gif *.tiff);;"
                "All Files (*.*)"
            )
        else:
            filters = (
                "Photos (*.png *.jpg *.jpeg *.bmp *.webp *.gif *.tiff);;"
                "Videos (*.mp4 *.mkv *.avi *.mov *.webm *.m4v *.flv *.wmv *.ts);;"
                "All Files (*.*)"
            )

        start_dir = find_existing_start_dir(item.file_path)
        new_path, _ = QFileDialog.getOpenFileName(
            self,
            f"Update File Path - {item.name}",
            start_dir,
            filters,
        )
        if not new_path:
            return

        current_dev = self.audio_device_combo.currentData()
        if current_dev is not None:
            item._audio_device = current_dev
        item.relink_file(new_path, update_name=True)
        self._refresh_sources_list()
        self._update_media_bar()
        self._update_transform_controls(item)
        self.canvas_widget.update()
        self._schedule_cache_save()

    def _reload_media_item(self, item: MediaItem):
        if not item or item.item_type == "browser":
            return
        item.reload_media()
        self._refresh_sources_list()
        self._update_media_bar()
        self.canvas_widget.update()

    def _edit_media_properties(self, item: MediaItem):
        if not item or item.item_type == "browser":
            return
        from ui.media_dialog import MediaPropertiesDialog

        dlg = MediaPropertiesDialog(
            source_name=item.name,
            file_path=item.file_path,
            item_type=item.item_type,
            is_looping=item.is_looping,
            parent=self,
        )
        if dlg.exec() == MediaPropertiesDialog.Accepted:
            vals = dlg.get_values()
            new_path = vals["file_path"]
            new_loop = vals["is_looping"]
            if new_path and os.path.normpath(new_path) != os.path.normpath(item.file_path):
                current_dev = self.audio_device_combo.currentData()
                if current_dev is not None:
                    item._audio_device = current_dev
                item.relink_file(new_path, update_name=True)
            item.set_loop(new_loop)
            self._refresh_sources_list()
            self._update_media_bar()
            self.canvas_widget.update()
            self._schedule_cache_save()

    def _add_media_dialog(self):
        filters = (
            "All Media (*.png *.jpg *.jpeg *.bmp *.webp *.mp4 *.mkv *.avi *.mov *.webm);;"
            "Photos (*.png *.jpg *.jpeg *.bmp *.webp);;"
            "Videos (*.mp4 *.mkv *.avi *.mov *.webm);;"
            "All Files (*.*)"
        )
        file_path, _ = QFileDialog.getOpenFileName(self, "Add Media to Scene", "", filters)
        if not file_path:
            return

        scene = self.scene_manager.active_scene
        if scene:
            ext = os.path.splitext(file_path)[1].lower()
            item_type = "video" if ext in MediaItem.VIDEO_EXTENSIONS else "photo"
            name = os.path.basename(file_path)

            current_dev = self.audio_device_combo.currentData()
            new_item = MediaItem(
                name=name,
                file_path=file_path,
                item_type=item_type,
                canvas_w=self.target_res[0],
                canvas_h=self.target_res[1],
                parent=self,
                audio_device=current_dev,
            )
            if current_dev is not None:
                new_item.set_audio_device(current_dev)
            new_item.status_changed.connect(self._on_media_item_status_changed)

            scene.add_item(new_item)
            self.canvas_widget.select_item(new_item)
            self._refresh_sources_list()
            self._update_media_bar()
            self._schedule_cache_save()

    def _add_browser_dialog(self):
        from ui.browser_dialog import BrowserPropertiesDialog
        dlg = BrowserPropertiesDialog(parent=self)
        if dlg.exec() == BrowserPropertiesDialog.Accepted:
            vals = dlg.get_values()
            url = vals["url"]
            w = vals["width"]
            h = vals["height"]
            css = vals["custom_css"]

            scene = self.scene_manager.active_scene
            if scene:
                from PySide6.QtCore import QUrl
                qurl = QUrl(url)
                host = qurl.host()
                name = host if host else "Browser Source"

                current_dev = self.audio_device_combo.currentData()
                new_item = MediaItem(
                    name=name,
                    file_path=url,
                    item_type="browser",
                    canvas_w=self.target_res[0],
                    canvas_h=self.target_res[1],
                    parent=self,
                    browser_w=w,
                    browser_h=h,
                    custom_css=css,
                    audio_device=current_dev,
                )
                if current_dev is not None:
                    new_item.set_audio_device(current_dev)
                scene.add_item(new_item)
                self.canvas_widget.select_item(new_item)
                self._refresh_sources_list()
                self._schedule_cache_save()

    def _edit_browser_properties(self, item: MediaItem):
        from ui.browser_dialog import BrowserPropertiesDialog
        dlg = BrowserPropertiesDialog(
            initial_url=item.file_path,
            initial_w=getattr(item, "browser_w", 1280),
            initial_h=getattr(item, "browser_h", 720),
            initial_css=getattr(item, "custom_css", ""),
            parent=self,
        )
        if dlg.exec() == BrowserPropertiesDialog.Accepted:
            vals = dlg.get_values()
            url = vals["url"]
            w = vals["width"]
            h = vals["height"]
            css = vals["custom_css"]

            from PySide6.QtCore import QUrl
            qurl = QUrl(url)
            host = qurl.host()
            if host:
                item.name = host

            item.update_browser_settings(url, w, h, css)
            self._refresh_sources_list()
            self._schedule_cache_save()

    def _remove_current_source(self):
        scene = self.scene_manager.active_scene
        item = self.canvas_widget.selected_item
        if scene and item:
            scene.remove_item(item)
            self.canvas_widget.select_item(None)
            self._refresh_sources_list()
            self._schedule_cache_save()

    def _move_source_up(self):
        scene = self.scene_manager.active_scene
        item = self.canvas_widget.selected_item
        if scene and item:
            scene.move_up(item)
            self._refresh_sources_list()
            self._schedule_cache_save()

    def _move_source_down(self):
        scene = self.scene_manager.active_scene
        item = self.canvas_widget.selected_item
        if scene and item:
            scene.move_down(item)
            self._refresh_sources_list()
            self._schedule_cache_save()

    def _toggle_source_visibility(self):
        item = self.canvas_widget.selected_item
        if item:
            item.visible = not item.visible
            self._refresh_sources_list()
            self.canvas_widget.update()
            self._schedule_cache_save()

    # ---------------- Transform Properties Sync ----------------

    def _on_canvas_item_selected(self, item: Optional[MediaItem]):
        self._update_transform_controls(item)
        self._refresh_sources_list()
        self._update_media_bar()

    def _on_canvas_transform_changed(self, item: MediaItem):
        self._update_transform_controls(item)
        self._schedule_cache_save()

    def _get_target_transform_item(self) -> Optional[MediaItem]:
        if self.canvas_widget.selected_item:
            return self.canvas_widget.selected_item
        scene = self.scene_manager.active_scene
        if scene and scene.items:
            target = scene.items[-1]
            self.canvas_widget.select_item(target)
            return target
        return None

    def _update_transform_controls(self, item: Optional[MediaItem]):
        self._block_transform_signals(True)
        if item:
            self.pos_x_spin.setEnabled(True)
            self.pos_y_spin.setEnabled(True)
            self.width_spin.setEnabled(True)
            self.height_spin.setEnabled(True)
            self.rot_spin.setEnabled(True)

            self.pos_x_spin.setValue(round(item.pos_x, 1))
            self.pos_y_spin.setValue(round(item.pos_y, 1))
            self.width_spin.setValue(round(item.width, 1))
            self.height_spin.setValue(round(item.height, 1))
            self.rot_spin.setValue(round(item.rotation, 1))
        else:
            self.pos_x_spin.setEnabled(False)
            self.pos_y_spin.setEnabled(False)
            self.width_spin.setEnabled(False)
            self.height_spin.setEnabled(False)
            self.rot_spin.setEnabled(False)

        # Quick transform buttons stay interactive and hover-responsive at all times
        self.fit_screen_btn.setEnabled(True)
        self.stretch_screen_btn.setEnabled(True)
        self.flip_h_btn.setEnabled(True)
        self.flip_v_btn.setEnabled(True)
        self.center_btn.setEnabled(True)
        self.center_h_btn.setEnabled(True)
        self.center_v_btn.setEnabled(True)
        self._block_transform_signals(False)

    def _block_transform_signals(self, block: bool):
        self.pos_x_spin.blockSignals(block)
        self.pos_y_spin.blockSignals(block)
        self.width_spin.blockSignals(block)
        self.height_spin.blockSignals(block)
        self.rot_spin.blockSignals(block)

    def _on_transform_input_changed(self):
        item = self.canvas_widget.selected_item
        if item and not item.locked:
            item.pos_x = self.pos_x_spin.value()
            item.pos_y = self.pos_y_spin.value()
            item.width = self.width_spin.value()
            item.height = self.height_spin.value()
            item.rotation = self.rot_spin.value()
            self.canvas_widget.update()
            self._schedule_cache_save()

    def _fit_selected_to_screen(self):
        item = self._get_target_transform_item()
        if item and not item.locked:
            cw, ch = self.target_res
            nw = max(1.0, float(item.native_width if item.native_width > 0 else item.width))
            nh = max(1.0, float(item.native_height if item.native_height > 0 else item.height))
            scale = min(cw / nw, ch / nh)
            item.width = nw * scale
            item.height = nh * scale
            item.pos_x = (cw - item.width) / 2.0
            item.pos_y = (ch - item.height) / 2.0
            item.rotation = 0.0
            self._update_transform_controls(item)
            self.canvas_widget.update()
            self._schedule_cache_save()

    def _stretch_selected_to_screen(self):
        item = self._get_target_transform_item()
        if item and not item.locked:
            cw, ch = self.target_res
            item.pos_x = 0.0
            item.pos_y = 0.0
            item.width = float(cw)
            item.height = float(ch)
            item.rotation = 0.0
            self._update_transform_controls(item)
            self.canvas_widget.update()
            self._schedule_cache_save()

    def _center_selected_on_screen(self):
        item = self._get_target_transform_item()
        if item and not item.locked:
            cw, ch = self.target_res
            item.pos_x = (cw - item.width) / 2.0
            item.pos_y = (ch - item.height) / 2.0
            self._update_transform_controls(item)
            self.canvas_widget.update()
            self._schedule_cache_save()

    def _center_selected_horizontally(self):
        item = self._get_target_transform_item()
        if item and not item.locked:
            cw, _ = self.target_res
            item.pos_x = (cw - item.width) / 2.0
            self._update_transform_controls(item)
            self.canvas_widget.update()
            self._schedule_cache_save()

    def _center_selected_vertically(self):
        item = self._get_target_transform_item()
        if item and not item.locked:
            _, ch = self.target_res
            item.pos_y = (ch - item.height) / 2.0
            self._update_transform_controls(item)
            self.canvas_widget.update()
            self._schedule_cache_save()

    def _flip_selected_horizontal(self):
        item = self._get_target_transform_item()
        if item and not item.locked:
            item.flip_h = not getattr(item, "flip_h", False)
            self._update_transform_controls(item)
            self.canvas_widget.update()
            self._schedule_cache_save()

    def _flip_selected_vertical(self):
        item = self._get_target_transform_item()
        if item and not item.locked:
            item.flip_v = not getattr(item, "flip_v", False)
            self._update_transform_controls(item)
            self.canvas_widget.update()
            self._schedule_cache_save()

    def _show_canvas_context_menu(self, pos: QPoint):
        item = self._get_target_transform_item()
        if not item:
            return

        menu = QMenu(self)
        if item.item_type == "browser":
            act_interact = menu.addAction(get_icon("interact", 14), "Interact")
            act_interact.triggered.connect(item.open_interact_window)
            act_props = menu.addAction("Properties...")
            act_props.triggered.connect(lambda: self._edit_browser_properties(item))
            menu.addSeparator()
        else:
            relink_label = "Update File Path..." if getattr(item, "is_missing", False) else "Replace File..."
            act_relink = menu.addAction(relink_label)
            act_relink.triggered.connect(lambda: self._relink_media_item(item))
            act_props = menu.addAction("Properties...")
            act_props.triggered.connect(lambda: self._edit_media_properties(item))
            menu.addSeparator()

        act_flip_h = menu.addAction("Flip Horizontal")
        act_flip_v = menu.addAction("Flip Vertical")
        menu.addSeparator()
        act_fit = menu.addAction("Fit to screen\tCtrl+F")
        act_stretch = menu.addAction("Stretch to screen\tCtrl+S")
        act_center = menu.addAction("Center to screen\tCtrl+D")
        act_center_v = menu.addAction("Center Vertically")
        act_center_h = menu.addAction("Center Horizontally")

        act_flip_h.triggered.connect(self._flip_selected_horizontal)
        act_flip_v.triggered.connect(self._flip_selected_vertical)
        act_fit.triggered.connect(self._fit_selected_to_screen)
        act_stretch.triggered.connect(self._stretch_selected_to_screen)
        act_center.triggered.connect(self._center_selected_on_screen)
        act_center_v.triggered.connect(self._center_selected_vertically)
        act_center_h.triggered.connect(self._center_selected_horizontally)

        menu.exec(self.canvas_widget.mapToGlobal(pos))

    # ---------------- Canvas Aspect Ratio & Virtual Camera Output ----------------

    def _on_aspect_combo_changed(self, index: int):
        if index < 0:
            return
        key = self.aspect_combo.itemData(index)
        if not key or key not in ASPECT_RATIO_PRESETS:
            return
        self._set_aspect_ratio(key)

    def _set_aspect_ratio(self, key: str, apply_changes: bool = True):
        """Applies the selected aspect ratio preset (16:9, 9:16, 1:1, 4:3, 3:4)."""
        if key not in ASPECT_RATIO_PRESETS:
            return
        self.current_aspect_ratio = key
        if key in ("9:16", "3:4"):
            self.canvas_orientation = "portrait"
        elif key == "1:1":
            self.canvas_orientation = "square"
        else:
            self.canvas_orientation = "landscape"

        if hasattr(self, "aspect_combo"):
            self.aspect_combo.blockSignals(True)
            for i in range(self.aspect_combo.count()):
                if self.aspect_combo.itemData(i) == key:
                    self.aspect_combo.setCurrentIndex(i)
                    break
            self.aspect_combo.blockSignals(False)

        cur_idx = self.res_combo.currentIndex() if hasattr(self, "res_combo") else 1
        if cur_idx < 0:
            cur_idx = 1

        if hasattr(self, "res_combo"):
            self.res_combo.blockSignals(True)
            self.res_combo.clear()
            for label, _ in ASPECT_RATIO_PRESETS[key]["resolutions"]:
                self.res_combo.addItem(label)
            self.res_combo.setCurrentIndex(min(cur_idx, self.res_combo.count() - 1))
            self.res_combo.blockSignals(False)

        if apply_changes:
            self._on_res_fps_changed()

    def _set_canvas_orientation(self, orientation: str):
        """Backwards compatibility helper."""
        if orientation == "portrait":
            self._set_aspect_ratio("9:16")
        elif orientation == "square":
            self._set_aspect_ratio("1:1")
        else:
            self._set_aspect_ratio("16:9")

    def _get_vcam_stream_resolution(self) -> (int, int):
        """
        Determines the output broadcast stream dimensions.
        Standard 16:9 streams (1280x720 or 1920x1080) ensure 100% compatibility with
        WebRTC browsers (Chrome/Edge/OmeTV/Zoom/Meet) without triggering 'No input devices detected'
        or non-proportional stretching. Non-16:9 canvas feeds (1:1 square, 9:16 vertical)
        are cleanly letterboxed/pillarboxed inside the stream with exact aspect ratio preservation.
        """
        aspect_key = getattr(self, "current_aspect_ratio", "16:9")
        if aspect_key == "16:9":
            return self.target_res

        cw, ch = self.target_res
        if max(cw, ch) >= 1080:
            return (1920, 1080)
        return (1280, 720)

    def _on_res_fps_changed(self, *args, save_cache: bool = True):
        res_idx = self.res_combo.currentIndex()
        if res_idx < 0:
            res_idx = 0

        aspect_key = getattr(self, "current_aspect_ratio", "16:9")
        preset = ASPECT_RATIO_PRESETS.get(aspect_key, ASPECT_RATIO_PRESETS["16:9"])
        resolutions = preset["resolutions"]
        if res_idx >= len(resolutions):
            res_idx = min(res_idx, len(resolutions) - 1)

        self.target_res = resolutions[res_idx][1]

        fps_idx = self.fps_combo.currentIndex()
        self.target_fps = 30 if fps_idx == 0 else 60
        self._sync_master_timer_interval()

        self.canvas_widget.set_canvas_resolution(self.target_res[0], self.target_res[1])

        # Synchronize DirectShow config file with broadcast-compatible dimensions
        stream_w, stream_h = self._get_vcam_stream_resolution()
        sync_vcam_config(stream_w, stream_h, self.target_fps)

        if self.vcam_writer and (
            self.vcam_writer.width != stream_w
            or self.vcam_writer.height != stream_h
            or self.vcam_writer.fps != self.target_fps
        ):
            was_running = self.is_vcam_running
            self.vcam_writer.stop()
            self.vcam_writer = PyCamWriter(width=stream_w, height=stream_h, fps=self.target_fps)
            self.vcam_writer.start()
            self.is_vcam_running = was_running
        if save_cache:
            self._schedule_cache_save()

    def _toggle_vcam(self):
        if self.is_vcam_running:
            self._stop_vcam()
        else:
            self._start_vcam()

    def _start_vcam(self):
        stream_w, stream_h = self._get_vcam_stream_resolution()
        fps = self.target_fps

        if self.vcam_writer is None or not self.vcam_writer.is_active:
            self._init_standby_vcam()

        if self.vcam_writer and self.vcam_writer.is_active:
            self.is_vcam_running = True
            self.vcam_toggle_btn.setText("  Stop Virtual Camera")
            self.vcam_toggle_btn.setIcon(get_icon("camera-dark", 16))
            self.vcam_toggle_btn.setObjectName("primaryActionBtnActive")
            self.vcam_toggle_btn.style().unpolish(self.vcam_toggle_btn)
            self.vcam_toggle_btn.style().polish(self.vcam_toggle_btn)

            self.status_badge.setText("LIVE")
            self.status_badge.setObjectName("statusBadgeLive")
            self.status_badge.style().unpolish(self.status_badge)
            self.status_badge.style().polish(self.status_badge)

            cw, ch = self.target_res
            if (cw, ch) != (stream_w, stream_h):
                self.canvas_widget.set_live_status(True, f"{cw}x{ch} [Fit {stream_w}x{stream_h}] @ {fps}fps")
            else:
                self.canvas_widget.set_live_status(True, f"{cw}x{ch} @ {fps}fps")
            self.res_combo.setEnabled(False)
            self.fps_combo.setEnabled(False)
            if hasattr(self, "aspect_combo"):
                self.aspect_combo.setEnabled(False)
        else:
            QMessageBox.warning(
                self,
                "Virtual Camera",
                "Could not start virtual camera. Another application (such as a browser or video call) may be locking an older camera stream.\n\n"
                "Please close or refresh the camera preview in your browser/app, then click Start Virtual Camera again.",
            )

    def _stop_vcam(self, shutdown: bool = False):
        if shutdown:
            if self.vcam_writer:
                self.vcam_writer.stop()
                self.vcam_writer = None

        self.is_vcam_running = False
        self.vcam_toggle_btn.setText("  Start Virtual Camera")
        self.vcam_toggle_btn.setIcon(get_icon("camera", 16))
        self.vcam_toggle_btn.setObjectName("primaryActionBtn")
        self.vcam_toggle_btn.style().unpolish(self.vcam_toggle_btn)
        self.vcam_toggle_btn.style().polish(self.vcam_toggle_btn)

        self.status_badge.setText("OFFLINE")
        self.status_badge.setObjectName("statusBadgeOffline")
        self.status_badge.style().unpolish(self.status_badge)
        self.status_badge.style().polish(self.status_badge)

        self.canvas_widget.set_live_status(False, "OFFLINE")
        self.res_combo.setEnabled(True)
        self.fps_combo.setEnabled(True)
        if hasattr(self, "aspect_combo"):
            self.aspect_combo.setEnabled(True)

    # ---------------- Audio Setup ----------------

    def _populate_audio_devices(self):
        self.audio_device_combo.blockSignals(True)
        self.audio_device_combo.clear()
        devices = MediaSource.get_audio_devices()

        preferred_idx = 0
        for idx, dev in enumerate(devices):
            desc = dev.description()
            tag = ""
            if "cable" in desc.lower() or "virtual" in desc.lower():
                tag = " [Virtual Cable]"
                preferred_idx = idx

            self.audio_device_combo.addItem(f"{desc}{tag}", dev)

        if devices:
            self.audio_device_combo.setCurrentIndex(preferred_idx)
        self.audio_device_combo.blockSignals(False)

    def _select_saved_audio_device(self, saved_audio: str):
        if not saved_audio or self.audio_device_combo.count() == 0:
            return
        idx = self.audio_device_combo.findText(saved_audio)
        if idx < 0:
            clean_saved = saved_audio.replace(" [Virtual Cable]", "").strip().lower()
            for i in range(self.audio_device_combo.count()):
                item_txt = self.audio_device_combo.itemText(i).replace(" [Virtual Cable]", "").strip().lower()
                if item_txt == clean_saved or (clean_saved and (clean_saved in item_txt or item_txt in clean_saved)):
                    idx = i
                    break
        if idx >= 0:
            self.audio_device_combo.blockSignals(True)
            self.audio_device_combo.setCurrentIndex(idx)
            self.audio_device_combo.blockSignals(False)

    def _on_audio_device_changed(self, index: int):
        dev = self.audio_device_combo.itemData(index)
        if dev is not None:
            for scene in self.scene_manager.scenes.values():
                for item in scene.items:
                    item.set_audio_device(dev)
        self._schedule_cache_save()

    def closeEvent(self, event):
        self._is_closing = True
        if hasattr(self, "_cache_save_timer") and self._cache_save_timer.isActive():
            self._cache_save_timer.stop()
        self._save_cached_state()
        self._stop_vcam(shutdown=True)
        self.master_timer.stop()
        for scene in self.scene_manager.scenes.values():
            scene.close()
        super().closeEvent(event)

    def _toggle_maximize(self):
        if self.isMaximized():
            self.showNormal()
            self.btn_maximize.setText("\uE922")
            self.btn_maximize.setToolTip("Maximize")
        else:
            self.showMaximized()
            self.btn_maximize.setText("\uE923")
            self.btn_maximize.setToolTip("Restore")

    def _title_bar_mouse_press(self, event):
        if event.button() == Qt.LeftButton:
            if not self.isMaximized() and event.position().y() <= self.BORDER_WIDTH:
                if self.windowHandle():
                    self.windowHandle().startSystemResize(Qt.TopEdge)
                    event.accept()
                    return
            if self.windowHandle():
                self.windowHandle().startSystemMove()

    def _title_bar_double_click(self, event):
        if event.button() == Qt.LeftButton:
            self._toggle_maximize()

    def changeEvent(self, event):
        if event.type() == QEvent.WindowStateChange:
            if hasattr(self, "btn_maximize"):
                if self.isMaximized():
                    self.btn_maximize.setText("\uE923")
                    self.btn_maximize.setToolTip("Restore")
                else:
                    self.btn_maximize.setText("\uE922")
                    self.btn_maximize.setToolTip("Maximize")
            self._schedule_cache_save()
        super().changeEvent(event)

    def resizeEvent(self, event):
        super().resizeEvent(event)
        if hasattr(self, "media_bar_stack") and self.media_bar_stack.currentIndex() == 1:
            self._update_media_bar()
        self._schedule_cache_save()

    def moveEvent(self, event):
        super().moveEvent(event)
        self._schedule_cache_save()

    BORDER_WIDTH = 8

    def _apply_win32_window_styles(self):
        """Applies native Win32 window styles and DWM frame extension for full Windows 11 Snap support and drop shadow."""
        if sys.platform != "win32":
            return
        try:
            hwnd = int(self.winId())
            style = user32.GetWindowLongW(hwnd, GWL_STYLE)
            style |= (WS_THICKFRAME | WS_CAPTION | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU)
            user32.SetWindowLongW(hwnd, GWL_STYLE, style)

            margins = MARGINS(1, 1, 1, 1)
            dwmapi.DwmExtendFrameIntoClientArea(hwnd, ctypes.byref(margins))

            SWP_FRAMECHANGED = 0x0020
            SWP_NOMOVE = 0x0002
            SWP_NOSIZE = 0x0001
            SWP_NOZORDER = 0x0004
            user32.SetWindowPos(hwnd, 0, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER)
        except Exception:
            pass

    def _apply_win32_taskbar_icon(self):
        """Forces native high-resolution Win32 icons on window HWND for Windows Taskbar."""
        if sys.platform != "win32":
            return
        try:
            base_dir = get_base_dir()
            ico_path = os.path.join(base_dir, "assets", "icons", "app_icon.ico")
            if not os.path.exists(ico_path):
                return

            hwnd = int(self.winId())

            user32.LoadImageW.restype = wintypes.HANDLE
            user32.LoadImageW.argtypes = [wintypes.HINSTANCE, wintypes.LPCWSTR, wintypes.UINT, ctypes.c_int, ctypes.c_int, wintypes.UINT]
            user32.SendMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
            user32.SendMessageW.restype = wintypes.LPARAM

            # Load full-resolution icon without LR_DEFAULTSIZE so Windows Taskbar renders it large, bold and sharp
            hicon_big = user32.LoadImageW(None, ico_path, IMAGE_ICON, 0, 0, LR_LOADFROMFILE)
            hicon_small = user32.LoadImageW(None, ico_path, IMAGE_ICON, 16, 16, LR_LOADFROMFILE)

            GCLP_HICON = -14
            GCLP_HICONSM = -34

            SetClassLongPtr = getattr(user32, "SetClassLongPtrW", getattr(user32, "SetClassLongW", None))
            if SetClassLongPtr:
                SetClassLongPtr.argtypes = [wintypes.HWND, ctypes.c_int, ctypes.c_void_p]
                SetClassLongPtr.restype = ctypes.c_void_p
                if hicon_big:
                    SetClassLongPtr(hwnd, GCLP_HICON, hicon_big)
                if hicon_small:
                    SetClassLongPtr(hwnd, GCLP_HICONSM, hicon_small)

            if hicon_big:
                user32.SendMessageW(hwnd, WM_SETICON, ICON_BIG, hicon_big)
            if hicon_small:
                user32.SendMessageW(hwnd, WM_SETICON, ICON_SMALL, hicon_small)
        except Exception:
            pass

    def _center_on_screen(self):
        """Centers the window on the active display monitor work area."""
        screen = self.screen() or QApplication.primaryScreen()
        if screen:
            avail = screen.availableGeometry()
            geo = self.frameGeometry()
            w = geo.width() if geo.width() > 0 else self.width()
            h = geo.height() if geo.height() > 0 else self.height()
            x = avail.x() + max(0, (avail.width() - w) // 2)
            y = avail.y() + max(0, (avail.height() - h) // 2)
            self.move(x, y)

    def _set_max_btn_hover(self, is_hover: bool):
        """Sets visual hover styling on maximize button during non-client HTMAXBUTTON hit testing."""
        if not hasattr(self, "btn_maximize") or self.btn_maximize is None:
            return
        if self.btn_maximize.property("hover") != is_hover:
            self.btn_maximize.setProperty("hover", is_hover)
            self.btn_maximize.style().unpolish(self.btn_maximize)
            self.btn_maximize.style().polish(self.btn_maximize)
            self.btn_maximize.update()

    def _set_max_btn_pressed(self, is_pressed: bool):
        """Sets visual pressed styling on maximize button during non-client HTMAXBUTTON click."""
        if not hasattr(self, "btn_maximize") or self.btn_maximize is None:
            return
        if self.btn_maximize.property("pressed") != is_pressed:
            self.btn_maximize.setProperty("pressed", is_pressed)
            self.btn_maximize.style().unpolish(self.btn_maximize)
            self.btn_maximize.style().polish(self.btn_maximize)
            self.btn_maximize.update()

    def _set_close_btn_hover(self, is_hover: bool):
        """Sets visual hover styling on close button so it turns red immediately at extreme right and top edges."""
        if not hasattr(self, "btn_close") or self.btn_close is None:
            return
        if self.btn_close.property("hover") != is_hover:
            self.btn_close.setProperty("hover", is_hover)
            self.btn_close.style().unpolish(self.btn_close)
            self.btn_close.style().polish(self.btn_close)
            self.btn_close.update()

    def _set_close_btn_pressed(self, is_pressed: bool):
        """Sets visual pressed styling on close button."""
        if not hasattr(self, "btn_close") or self.btn_close is None:
            return
        if self.btn_close.property("pressed") != is_pressed:
            self.btn_close.setProperty("pressed", is_pressed)
            self.btn_close.style().unpolish(self.btn_close)
            self.btn_close.style().polish(self.btn_close)
            self.btn_close.update()

    def leaveEvent(self, event):
        super().leaveEvent(event)
        self._set_max_btn_hover(False)
        self._set_max_btn_pressed(False)
        self._set_close_btn_hover(False)
        self._set_close_btn_pressed(False)

    def showEvent(self, event):
        super().showEvent(event)
        self._apply_win32_window_styles()
        if not getattr(self, "_taskbar_icon_applied", False):
            self._apply_win32_taskbar_icon()
            self._taskbar_icon_applied = True
        if getattr(self, "_start_maximized", False):
            self.showMaximized()
            self.btn_maximize.setText("\uE923")
            self.btn_maximize.setToolTip("Restore")
        elif not self._has_initially_centered:
            self._has_initially_centered = True
            self._center_on_screen()

    def nativeEvent(self, eventType, message):
        """Handles native Win32 messages to support Windows 11 Snap Bar (drag to top), Snap Layouts flyout, and outward border resizing."""
        if sys.platform != "win32":
            return super().nativeEvent(eventType, message)

        msg = MSG.from_address(int(message))
        hwnd = msg.hwnd

        if msg.message == WM_GETMINMAXINFO:
            mmi = MINMAXINFO.from_address(msg.lParam)
            dpr = self.devicePixelRatio()
            mmi.ptMinTrackSize.x = int(self.minimumWidth() * dpr)
            mmi.ptMinTrackSize.y = int(self.minimumHeight() * dpr)
            return True, 0

        elif msg.message == WM_NCCALCSIZE:
            # Strip native caption and frame so custom black titlebar fills the window
            if msg.wParam:
                placement = WINDOWPLACEMENT()
                placement.length = ctypes.sizeof(WINDOWPLACEMENT)
                user32.GetWindowPlacement(hwnd, ctypes.byref(placement))

                if placement.showCmd == SW_MAXIMIZE:
                    # In maximized state, prevent extending past screen / over taskbar
                    hmonitor = user32.MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)
                    mInfo = MONITORINFOEXW()
                    mInfo.cbSize = ctypes.sizeof(MONITORINFOEXW)
                    if user32.GetMonitorInfoW(hmonitor, ctypes.byref(mInfo)):
                        params = NCCALCSIZE_PARAMS.from_address(msg.lParam)
                        params.rgrc[0] = mInfo.rcWork
                return True, 0

        elif msg.message == WM_NCHITTEST:
            # Physical screen coordinates from Windows lParam
            x = ctypes.c_short(msg.lParam & 0xFFFF).value
            y = ctypes.c_short((msg.lParam >> 16) & 0xFFFF).value

            # Convert physical screen coordinates to physical client coordinates via Win32 ScreenToClient
            pt = wintypes.POINT(x, y)
            user32.ScreenToClient(hwnd, ctypes.byref(pt))

            # Normalize physical pixels to logical Qt coordinates using devicePixelRatio
            # This is critical on High-DPI screens (e.g. 125%/150%) so coordinates match Qt layout exactly
            dpr = self.devicePixelRatio()
            lx = pt.x / dpr
            ly = pt.y / dpr
            w = self.width()
            h = self.height()
            b = self.BORDER_WIDTH

            # 1. Custom Title Bar Area & Caption Buttons
            # Check caption buttons FIRST so top and rightmost pixels trigger Close/Maximize/Minimize without gap
            if hasattr(self, "title_bar") and ly < self.title_bar.height():
                tb_pos = self.title_bar.mapFrom(self, QPoint(int(lx), int(ly)))

                # Close Button Zone: Covers all the way to the top and rightmost screen pixels
                btn_close_w = self.btn_close.width() if hasattr(self, "btn_close") else 46
                if hasattr(self, "btn_close") and (self.btn_close.geometry().contains(tb_pos) or lx >= w - btn_close_w):
                    self._set_max_btn_hover(False)
                    self._set_close_btn_hover(True)
                    return True, HTCLIENT

                # Maximize Button Zone: Returns HTMAXBUTTON to trigger Win11 Snap Layouts flyout
                if hasattr(self, "btn_maximize") and self.btn_maximize.geometry().contains(tb_pos):
                    self._set_close_btn_hover(False)
                    self._set_max_btn_hover(True)
                    return True, HTMAXBUTTON

                # Minimize Button Zone
                if hasattr(self, "btn_minimize") and self.btn_minimize.geometry().contains(tb_pos):
                    self._set_close_btn_hover(False)
                    self._set_max_btn_hover(False)
                    return True, HTCLIENT

                self._set_close_btn_hover(False)
                self._set_max_btn_hover(False)

                # Top resize border for non-button title bar area
                if not self.isMaximized() and ly <= b:
                    if lx <= b:
                        return True, HTTOPLEFT
                    return True, HTTOP

                # Anywhere else on title bar is draggable window caption
                return True, HTCAPTION

            # 2. Native border resizing for non-titlebar edges
            self._set_close_btn_hover(False)
            self._set_max_btn_hover(False)
            if not self.isMaximized():
                if ly >= h - b:
                    if lx <= b:
                        return True, HTBOTTOMLEFT
                    if lx >= w - b:
                        return True, HTBOTTOMRIGHT
                    return True, HTBOTTOM
                if lx <= b:
                    return True, HTLEFT
                if lx >= w - b:
                    return True, HTRIGHT

            return True, HTCLIENT

        elif msg.message in (0x0201, WM_NCLBUTTONDOWN):  # WM_LBUTTONDOWN, WM_NCLBUTTONDOWN
            if msg.message == WM_NCLBUTTONDOWN and msg.wParam == HTMAXBUTTON:
                self._set_max_btn_pressed(True)
                return True, 0
            if hasattr(self, "btn_close") and (self.btn_close.property("hover") or (msg.message == WM_NCLBUTTONDOWN and msg.wParam == HTCLOSE)):
                self._set_close_btn_pressed(True)
                return True, 0

        elif msg.message in (0x0202, WM_NCLBUTTONUP):  # WM_LBUTTONUP, WM_NCLBUTTONUP
            if msg.message == WM_NCLBUTTONUP and msg.wParam == HTMAXBUTTON:
                self._set_max_btn_pressed(False)
                self._toggle_maximize()
                return True, 0
            if hasattr(self, "btn_close") and (self.btn_close.property("pressed") or (msg.message == WM_NCLBUTTONUP and msg.wParam == HTCLOSE)):
                self._set_close_btn_pressed(False)
                if self.btn_close.property("hover"):
                    self.close()
                return True, 0

        elif msg.message in (0x02A0, 0x02A2):  # WM_MOUSELEAVE, WM_NCMOUSELEAVE
            self._set_max_btn_hover(False)
            self._set_max_btn_pressed(False)
            self._set_close_btn_hover(False)
            self._set_close_btn_pressed(False)
            return True, 0

        return super().nativeEvent(eventType, message)

    # Fallback mouse move/press events for non-Win32 platforms
    def mouseMoveEvent(self, event):
        if sys.platform != "win32":
            if self.isMaximized():
                self.unsetCursor()
                super().mouseMoveEvent(event)
                return

            pos = event.position().toPoint()
            w = self.width()
            h = self.height()
            b = self.BORDER_WIDTH

            on_left = pos.x() <= b
            on_right = pos.x() >= w - b
            on_top = pos.y() <= b
            on_bottom = pos.y() >= h - b

            if (on_top and on_left) or (on_bottom and on_right):
                self.setCursor(Qt.SizeFDiagCursor)
            elif (on_top and on_right) or (on_bottom and on_left):
                self.setCursor(Qt.SizeBDiagCursor)
            elif on_left or on_right:
                self.setCursor(Qt.SizeHorCursor)
            elif on_top or on_bottom:
                self.setCursor(Qt.SizeVerCursor)
            else:
                self.unsetCursor()

        super().mouseMoveEvent(event)

    def mousePressEvent(self, event):
        if sys.platform != "win32":
            if event.button() == Qt.LeftButton and not self.isMaximized():
                pos = event.position().toPoint()
                w = self.width()
                h = self.height()
                b = self.BORDER_WIDTH

                edges = Qt.Edge(0)
                if pos.x() <= b:
                    edges |= Qt.LeftEdge
                elif pos.x() >= w - b:
                    edges |= Qt.RightEdge
                if pos.y() <= b:
                    edges |= Qt.TopEdge
                elif pos.y() >= h - b:
                    edges |= Qt.BottomEdge

                if edges and self.windowHandle():
                    self.windowHandle().startSystemResize(edges)
                    event.accept()
                    return

        super().mousePressEvent(event)
