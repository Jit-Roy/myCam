"""
Camera Identity & Cloaking Manager
Provides control over the virtual camera's reported DirectShow / WebRTC FriendlyName.
Allows disguising the virtual camera as a real physical webcam (e.g., "Integrated HD Camera",
"USB2.0 HD UVC WebCam", "HD Pro Webcam C920") to prevent web platforms and WebRTC
from identifying the device as a virtual camera.
Completely standalone and independent of any external installation.
"""

import os
import sys
import winreg
import subprocess
import ctypes
import shutil
import threading
from typing import List, Optional

from PySide6.QtCore import Qt, Signal, QObject
from PySide6.QtGui import QFont
from PySide6.QtWidgets import (
    QApplication,
    QWidget,
    QDialog,
    QVBoxLayout,
    QHBoxLayout,
    QLabel,
    QComboBox,
    QLineEdit,
    QPushButton,
    QMessageBox,
)

from core import get_base_dir
from core.virtualcam_ipc import release_stale_camera_locks

_BASE_DIR = get_base_dir()


def get_driver_path(is_64bit: bool = True) -> str:
    """
    Returns the absolute path to the virtual camera DirectShow DLL driver.
    Ensures a permanent copy in %LOCALAPPDATA%\\PyCamStudio\\driver\\
    so Windows DirectShow / Chromium can always load it reliably across app restarts.
    """
    dll_name = "pycam-module64.dll" if is_64bit else "pycam-module32.dll"
    base_dir = get_base_dir()
    bundled_path = os.path.join(base_dir, "assets", "driver", dll_name)

    local_appdata = os.environ.get("LOCALAPPDATA") or os.environ.get("APPDATA") or os.path.expanduser("~")
    permanent_dir = os.path.join(local_appdata, "PyCamStudio", "driver")
    permanent_path = os.path.join(permanent_dir, dll_name)

    if os.path.exists(bundled_path):
        try:
            os.makedirs(permanent_dir, exist_ok=True)
            if not os.path.exists(permanent_path) or os.path.getsize(permanent_path) != os.path.getsize(bundled_path):
                shutil.copy2(bundled_path, permanent_path)
            return permanent_path
        except Exception:
            return bundled_path

    if os.path.exists(permanent_path):
        return permanent_path
    return bundled_path


def get_placeholder_path() -> str:
    """Returns the absolute path to placeholder.png, synced to %LOCALAPPDATA%\\PyCamStudio\\driver\\."""
    base_dir = get_base_dir()
    bundled_path = os.path.join(base_dir, "assets", "driver", "placeholder.png")

    local_appdata = os.environ.get("LOCALAPPDATA") or os.environ.get("APPDATA") or os.path.expanduser("~")
    permanent_dir = os.path.join(local_appdata, "PyCamStudio", "driver")
    permanent_path = os.path.join(permanent_dir, "placeholder.png")

    if os.path.exists(bundled_path):
        try:
            os.makedirs(permanent_dir, exist_ok=True)
            if not os.path.exists(permanent_path) or os.path.getsize(permanent_path) != os.path.getsize(bundled_path):
                shutil.copy2(bundled_path, permanent_path)
            return permanent_path
        except Exception:
            return bundled_path

    if os.path.exists(permanent_path):
        return permanent_path
    return bundled_path


CLSID_VIDEO_DEVICE_CATEGORY = "{860BB310-5D01-11d0-BD3B-00A0C911CE86}"
CLSID_OBS_VIRTUAL_CAM = "{A3FCE0F5-3493-419F-958A-ABA1250EC20B}"

HKCU_INSTANCE_PATH = (
    rf"Software\Classes\CLSID\{CLSID_VIDEO_DEVICE_CATEGORY}\Instance\{CLSID_OBS_VIRTUAL_CAM}"
)
HKCU_CLSID_PATH = rf"Software\Classes\CLSID\{CLSID_OBS_VIRTUAL_CAM}"
HKCR_INSTANCE_PATH = (
    rf"CLSID\{CLSID_VIDEO_DEVICE_CATEGORY}\Instance\{CLSID_OBS_VIRTUAL_CAM}"
)
HKCR_CLSID_PATH = rf"CLSID\{CLSID_OBS_VIRTUAL_CAM}"

POPULAR_PRESETS = [
    "HD Pro Webcam C920",
    "Integrated HD Camera",
    "HD User Facing Camera",
    "Logitech Webcam C930e",
    "FHD Camera",
    "USB Video Device",
    "PyCam Virtual Camera",
]


class CameraCloak:
    """Manages DirectShow FriendlyName cloaking in HKCU & HKLM across 32-bit and 64-bit architectures."""

    _cached_hardware_cameras: Optional[List[str]] = None

    @staticmethod
    def notify_system_device_change():
        """
        Broadcasts WM_DEVICECHANGE (DBT_DEVNODES_CHANGED) to all top-level windows.
        This forces browsers (Chrome, Edge), meeting apps (Zoom, Teams, Discord),
        and Windows DirectShow monitors to immediately reload their camera device lists live
        without needing a browser restart.
        """
        try:
            HWND_BROADCAST = 0xFFFF
            WM_DEVICECHANGE = 0x0219
            DBT_DEVNODES_CHANGED = 0x0007
            ctypes.windll.user32.SendNotifyMessageW(
                HWND_BROADCAST, WM_DEVICECHANGE, DBT_DEVNODES_CHANGED, 0
            )
        except Exception as e:
            print(f"[CameraCloak] Device notification note: {e}")

    @staticmethod
    def get_current_name() -> str:
        """Returns the currently active FriendlyName seen by Windows, DirectShow, and WebRTC."""
        try:
            with winreg.OpenKey(winreg.HKEY_CLASSES_ROOT, HKCR_INSTANCE_PATH) as k:
                val, _ = winreg.QueryValueEx(k, "FriendlyName")
                return val
        except Exception:
            return "PyCam Virtual Camera"

    @staticmethod
    def set_name(name: str, broadcast_if_unchanged: bool = True) -> bool:
        r"""
        Sets a custom FriendlyName in HKCU\Software\Classes (both 64-bit and 32-bit Wow6432Node).
        Registers standalone DirectShow InprocServer32 pointing directly to our local bundled driver
        and placeholder.png so no external OBS installation is required and the placeholder is always PyCam's.
        Broadcasts WM_DEVICECHANGE so browsers (Chrome, Edge) and meeting apps update live.
        """
        if not name or not name.strip():
            return False

        clean_name = name.strip()
        driver_64 = get_driver_path(True)
        driver_32 = get_driver_path(False)

        # Check if already registered with this exact name and driver path to avoid redundant registry I/O & OS broadcast
        is_already_registered = False
        try:
            with winreg.OpenKey(
                winreg.HKEY_CURRENT_USER, rf"Software\Classes\CLSID\{CLSID_OBS_VIRTUAL_CAM}\InprocServer32"
            ) as k_driver:
                val, _ = winreg.QueryValueEx(k_driver, None)
                if val and os.path.normpath(val) == os.path.normpath(driver_64):
                    if clean_name == CameraCloak.get_current_name():
                        is_already_registered = True
        except Exception:
            pass

        if is_already_registered:
            # Name and driver already match — no registry write needed.
            if broadcast_if_unchanged:
                CameraCloak.notify_system_device_change()
            return True

        try:
            # DirectShow filter registration data (NV12 input/output pin descriptor)
            filter_data = bytes.fromhex(
                "02000000000020000100000000000000307069330800000000000000010000000000000000000000"
                "307479330000000038000000480000007669647300001000800000AA00389B714E56313200001000800000AA00389B71"
            )

            # 1. Register standalone DirectShow COM InprocServer32 in HKCU (64-bit and 32-bit)
            # pointing directly to our local bundled driver and placeholder.png
            p64_clsid = rf"Software\Classes\CLSID\{CLSID_OBS_VIRTUAL_CAM}\InprocServer32"
            with winreg.CreateKey(winreg.HKEY_CURRENT_USER, p64_clsid) as k:
                winreg.SetValueEx(k, None, 0, winreg.REG_SZ, driver_64)
                winreg.SetValueEx(k, "ThreadingModel", 0, winreg.REG_SZ, "Both")

            p32_clsid = rf"Software\Classes\Wow6432Node\CLSID\{CLSID_OBS_VIRTUAL_CAM}\InprocServer32"
            with winreg.CreateKey(winreg.HKEY_CURRENT_USER, p32_clsid) as k:
                winreg.SetValueEx(k, None, 0, winreg.REG_SZ, driver_32)
                winreg.SetValueEx(k, "ThreadingModel", 0, winreg.REG_SZ, "Both")

            # 2. Set FriendlyName, CLSID, and FilterData in DirectShow Instance category in HKCU (64-bit and 32-bit)
            # Standard DirectShow software filters omit DevicePath so Chromium cleanly binds via COM IBaseFilter
            prefixes = [
                r"Software\Classes\CLSID",
                r"Software\Classes\Wow6432Node\CLSID",
            ]

            for prefix in prefixes:
                p_inst = rf"{prefix}\{CLSID_VIDEO_DEVICE_CATEGORY}\Instance\{CLSID_OBS_VIRTUAL_CAM}"
                with winreg.CreateKey(winreg.HKEY_CURRENT_USER, p_inst) as k1:
                    winreg.SetValueEx(k1, "FriendlyName", 0, winreg.REG_SZ, clean_name)
                    winreg.SetValueEx(k1, "CLSID", 0, winreg.REG_SZ, CLSID_OBS_VIRTUAL_CAM)
                    winreg.SetValueEx(k1, "FilterData", 0, winreg.REG_BINARY, filter_data)
                    try:
                        winreg.DeleteValue(k1, "DevicePath")
                    except OSError:
                        pass

            # 3. Attempt to update HKLM (64-bit and 32-bit) if running with admin rights
            for view in (winreg.KEY_WOW64_64KEY, winreg.KEY_WOW64_32KEY):
                try:
                    driver_path = driver_64 if view == winreg.KEY_WOW64_64KEY else driver_32
                    p_hklm_clsid = rf"SOFTWARE\Classes\CLSID\{CLSID_OBS_VIRTUAL_CAM}\InprocServer32"
                    with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE, p_hklm_clsid, 0, winreg.KEY_SET_VALUE | view) as k_hklm:
                        winreg.SetValueEx(k_hklm, None, 0, winreg.REG_SZ, driver_path)
                        winreg.SetValueEx(k_hklm, "ThreadingModel", 0, winreg.REG_SZ, "Both")

                    path_inst = rf"SOFTWARE\Classes\CLSID\{CLSID_VIDEO_DEVICE_CATEGORY}\Instance\{CLSID_OBS_VIRTUAL_CAM}"
                    with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE, path_inst, 0, winreg.KEY_SET_VALUE | view) as k_hklm_inst:
                        winreg.SetValueEx(k_hklm_inst, "FriendlyName", 0, winreg.REG_SZ, clean_name)
                        winreg.SetValueEx(k_hklm_inst, "CLSID", 0, winreg.REG_SZ, CLSID_OBS_VIRTUAL_CAM)
                        winreg.SetValueEx(k_hklm_inst, "FilterData", 0, winreg.REG_BINARY, filter_data)
                        try:
                            winreg.DeleteValue(k_hklm_inst, "DevicePath")
                        except OSError:
                            pass
                except Exception:
                    pass

            # 4. Broadcast Windows device change event
            CameraCloak.notify_system_device_change()

            # 5. Flush any orphaned browser capture utility locks so Chrome immediately sees new name
            release_stale_camera_locks()

            print(f"[CameraCloak] Virtual camera registered and cloaked as: '{clean_name}'")
            return True
        except Exception as e:
            print(f"[CameraCloak] Error setting camera name: {e}")
            return False

    @staticmethod
    def restore_default() -> bool:
        """Restores default 'PyCam Virtual Camera' identity in HKCU."""
        return CameraCloak.set_name("PyCam Virtual Camera")

    @classmethod
    def detect_hardware_cameras(cls, force_refresh: bool = False) -> List[str]:
        """Scans Windows PnP for physical webcams present on this PC.
        Caches the result and runs with CREATE_NO_WINDOW so no terminal window flashes."""
        if cls._cached_hardware_cameras is not None and not force_refresh:
            return cls._cached_hardware_cameras

        devices = []
        try:
            cmd = "Get-PnpDevice -Class Camera | Where-Object { $_.Status -eq 'OK' } | Select-Object -ExpandProperty FriendlyName"
            startupinfo = None
            creationflags = 0
            if sys.platform == "win32":
                creationflags = subprocess.CREATE_NO_WINDOW
                startupinfo = subprocess.STARTUPINFO()
                startupinfo.dwFlags |= subprocess.STARTF_USESHOWWINDOW
                startupinfo.wShowWindow = subprocess.SW_HIDE

            res = subprocess.run(
                ["powershell", "-NoProfile", "-NonInteractive", "-Command", cmd],
                capture_output=True,
                text=True,
                timeout=5,
                creationflags=creationflags,
                startupinfo=startupinfo,
            )
            if res.returncode == 0:
                for line in res.stdout.strip().splitlines():
                    name = line.strip()
                    if name and "pycam" not in name.lower() and "obs" not in name.lower() and name not in devices:
                        devices.append(name)
        except Exception as e:
            print(f"[CameraCloak] Hardware scan note: {e}")

        cls._cached_hardware_cameras = devices
        return devices

    @staticmethod
    def sanitize_placeholder_image():
        """
        Ensures assets/driver/placeholder.png has even dimensions (and ideally 1920x1080 16:9).
        Uses a lightweight file stat stamp so verified launches skip decoding the PNG via PIL.
        """
        try:
            placeholder_path = get_placeholder_path()
            if os.path.exists(placeholder_path):
                st = os.stat(placeholder_path)
                stamp = f"{st.st_size}_{st.st_mtime_ns}"
                stamp_path = os.path.join(os.path.dirname(placeholder_path), ".placeholder_verified")
                if os.path.exists(stamp_path):
                    try:
                        with open(stamp_path, "r", encoding="ascii") as sf:
                            if sf.read().strip() == stamp:
                                return
                    except Exception:
                        pass

                from PIL import Image
                with Image.open(placeholder_path) as img:
                    w, h = img.size
                    if w % 2 != 0 or h % 2 != 0 or (w, h) != (1920, 1080):
                        resized = img.resize((1920, 1080), Image.Resampling.LANCZOS)
                        resized.save(placeholder_path)
                        print(f"[CameraCloak] Sanitized placeholder image from ({w}x{h}) to 1920x1080.")
                        st = os.stat(placeholder_path)
                        stamp = f"{st.st_size}_{st.st_mtime_ns}"

                try:
                    with open(stamp_path, "w", encoding="ascii") as sf:
                        sf.write(stamp)
                except Exception:
                    pass
        except Exception as e:
            print(f"[CameraCloak] Note on placeholder sanitization: {e}")

    @staticmethod
    def ensure_stealth_applied():
        """
        Automatically executed at startup.
        Ensures the virtual camera is completely cloaked as a genuine hardware camera
        and points to our local bundled driver and placeholder without requiring any manual setup.
        Preserves the previously saved camera name so user customizations survive restarts.
        Only resets to 'PyCam Virtual Camera' if the driver was never registered (bare OBS default).
        """
        CameraCloak.sanitize_placeholder_image()
        current = CameraCloak.get_current_name()
        # Only reset if the camera has never been configured (still shows the raw OBS default string)
        # Preserve any name the user previously set — do NOT override it on restart
        if not current or current.lower() == "obs virtual camera":
            target_name = "PyCam Virtual Camera"
        else:
            target_name = current
        CameraCloak.set_name(target_name, broadcast_if_unchanged=False)


class _HwCamWorker(QObject):
    finished = Signal(list)


class CameraCloakDialog(QDialog):
    """Monochrome dialog with custom black title bar to inspect and disguise the virtual camera identity."""

    name_applied = Signal(str)

    def __init__(self, parent=None):
        super().__init__(parent)
        self.setWindowTitle("Camera Identity (Anti-Detection)")
        self.setFixedWidth(500)
        self.setWindowFlags(Qt.Dialog | Qt.FramelessWindowHint)
        self.setStyleSheet(
            """
            QDialog {
                background-color: #000000;
                border: 1px solid #1c1c1c;
                border-radius: 6px;
                color: #ffffff;
            }
            QWidget#dialogTitleBar {
                background-color: #000000;
                border-bottom: 1px solid #181818;
                border-top-left-radius: 5px;
                border-top-right-radius: 5px;
            }
            QPushButton#titleBarCloseBtn {
                background-color: transparent;
                color: #ffffff;
                border: none;
                border-top-right-radius: 5px;
                padding: 0px;
                margin: 0px;
                min-width: 38px;
                max-width: 38px;
                min-height: 32px;
                max-height: 32px;
                font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets";
                font-size: 9px;
                font-weight: normal;
            }
            QPushButton#titleBarCloseBtn:hover {
                background-color: #e81123;
                color: #ffffff;
            }
            QPushButton#titleBarCloseBtn:pressed {
                background-color: #c4101e;
                color: #ffffff;
            }
            QLabel {
                color: #cccccc;
                font-size: 11px;
            }
            QLabel#descLabel {
                color: #888888;
                font-size: 11px;
                line-height: 1.4;
            }
            QLabel#tipLabel {
                color: #888888;
                font-size: 10.5px;
                background-color: #0d0d0d;
                border: 1px solid #1a1a1a;
                border-radius: 4px;
                padding: 8px 10px;
                line-height: 1.4;
            }
            QLabel#statusBadge {
                background-color: #141414;
                color: #ffffff;
                border: 1px solid #222222;
                border-radius: 4px;
                padding: 4px 8px;
                font-weight: 700;
                font-size: 11px;
            }
            QComboBox, QLineEdit {
                background-color: #141414;
                color: #ffffff;
                border: 1px solid #222222;
                border-radius: 4px;
                padding: 6px 10px;
                font-size: 11px;
            }
            QComboBox:focus, QLineEdit:focus {
                border-color: #444444;
            }
            QPushButton {
                background-color: #181818;
                color: #ffffff;
                border: none;
                border-radius: 4px;
                padding: 6px 12px;
                font-weight: 600;
                font-size: 11px;
            }
            QPushButton:hover {
                background-color: #282828;
            }
            QPushButton#primaryBtn {
                background-color: #ffffff;
                color: #000000;
                border: none;
                font-weight: 700;
            }
            QPushButton#primaryBtn:hover {
                background-color: #e4e4e7;
            }
            QPushButton#restartBtn {
                background-color: #181818;
                color: #ffffff;
                border: 1px solid #282828;
                font-weight: 600;
            }
            QPushButton#restartBtn:hover {
                background-color: #242424;
                border-color: #383838;
            }
        """
        )

        root_layout = QVBoxLayout(self)
        root_layout.setContentsMargins(0, 0, 0, 0)
        root_layout.setSpacing(0)

        # 1. Custom Pure Black Title Bar (Close Button Only)
        self.title_bar = QWidget()
        self.title_bar.setObjectName("dialogTitleBar")
        self.title_bar.setFixedHeight(32)
        tb_layout = QHBoxLayout(self.title_bar)
        tb_layout.setContentsMargins(14, 0, 0, 0)
        tb_layout.setSpacing(0)

        tb_title = QLabel("Virtual Camera Identity")
        tb_title.setStyleSheet("font-size: 11px; font-weight: 700; color: #ffffff;")
        tb_layout.addWidget(tb_title)
        tb_layout.addStretch()

        self.btn_close = QPushButton("\uE8BB")
        self.btn_close.setObjectName("titleBarCloseBtn")
        self.btn_close.setFixedSize(38, 32)
        font_icons = QFont("Segoe Fluent Icons", 9)
        if not font_icons.exactMatch():
            font_icons = QFont("Segoe MDL2 Assets", 9)
        self.btn_close.setFont(font_icons)
        self.btn_close.setToolTip("Close")
        self.btn_close.clicked.connect(self.reject)
        tb_layout.addWidget(self.btn_close)

        root_layout.addWidget(self.title_bar)

        # 2. Main Content Area
        content_widget = QWidget()
        layout = QVBoxLayout(content_widget)
        layout.setContentsMargins(18, 14, 18, 18)
        layout.setSpacing(12)

        desc = QLabel(
            "Websites and video platforms inspect the device label returned by WebRTC. "
            "Disguising your virtual camera as a standard physical webcam prevents websites "
            "and detection algorithms from flagging virtual studio software."
        )
        desc.setObjectName("descLabel")
        desc.setWordWrap(True)
        layout.addWidget(desc)

        # Current Status
        status_row = QHBoxLayout()
        status_row.addWidget(QLabel("Currently Active Name:"))
        self.status_badge = QLabel(CameraCloak.get_current_name())
        self.status_badge.setObjectName("statusBadge")
        status_row.addWidget(self.status_badge)
        status_row.addStretch()
        layout.addLayout(status_row)

        layout.addSpacing(2)

        # Preset Selector
        layout.addWidget(QLabel("Select a Realistic Preset:"))
        self.preset_combo = QComboBox()

        if CameraCloak._cached_hardware_cameras is not None:
            for hw in CameraCloak._cached_hardware_cameras:
                self.preset_combo.addItem(f"{hw} (Connected Hardware)", hw)
        else:
            self._hw_worker = _HwCamWorker(self)
            self._hw_worker.finished.connect(self._on_hw_cams_loaded)
            threading.Thread(
                target=lambda: self._hw_worker.finished.emit(CameraCloak.detect_hardware_cameras()),
                daemon=True,
            ).start()

        for p in POPULAR_PRESETS:
            self.preset_combo.addItem(p, p)

        self.preset_combo.addItem("Custom Camera Name...", "")
        self.preset_combo.currentIndexChanged.connect(self._on_preset_changed)
        layout.addWidget(self.preset_combo)

        # Custom Name Input
        layout.addWidget(QLabel("Camera Display Name (FriendlyName):"))
        self.name_edit = QLineEdit()
        self.name_edit.setText(CameraCloak.get_current_name())
        layout.addWidget(self.name_edit)

        # System Guidance Note
        info_note = QLabel(
            "Instant Live Update: 'Apply Name' registers the identity directly into Windows and "
            "immediately broadcasts system notifications (WM_DEVICECHANGE). Browsers (Chrome, Edge) update live.\n\n"
            "Note: PyCam Studio does NOT need to be restarted. If your browser website was already open, "
            "simply refresh the webpage (F5) or re-select the camera in the website settings to bind to the new identity."
        )
        info_note.setObjectName("tipLabel")
        info_note.setWordWrap(True)
        layout.addWidget(info_note)

        layout.addSpacing(4)

        # Action Buttons (No Cancel button as requested)
        btn_row = QHBoxLayout()
        btn_row.setSpacing(8)

        self.restore_btn = QPushButton("Restore PyCam")
        self.restore_btn.setToolTip("Restore default 'PyCam Virtual Camera' identity")
        self.restore_btn.clicked.connect(self._on_restore_default)
        btn_row.addWidget(self.restore_btn)

        btn_row.addStretch()

        self.apply_btn = QPushButton("Apply Name")
        self.apply_btn.setObjectName("primaryBtn")
        self.apply_btn.setToolTip("Applies name and broadcasts live refresh without closing the app")
        self.apply_btn.clicked.connect(self._on_apply_name)
        btn_row.addWidget(self.apply_btn)

        layout.addLayout(btn_row)
        root_layout.addWidget(content_widget)

    def mousePressEvent(self, event):
        if event.button() == Qt.LeftButton and event.pos().y() <= 32:
            if self.windowHandle():
                self.windowHandle().startSystemMove()
        super().mousePressEvent(event)

    def _on_hw_cams_loaded(self, hw_cams: List[str]):
        if not hw_cams:
            return
        self.preset_combo.blockSignals(True)
        for idx, hw in enumerate(hw_cams):
            self.preset_combo.insertItem(idx, f"{hw} (Connected Hardware)", hw)
        self.preset_combo.blockSignals(False)

    def _on_preset_changed(self, idx: int):
        data = self.preset_combo.currentData()
        if data:
            self.name_edit.setText(data)

    def _on_apply_name(self):
        new_name = self.name_edit.text().strip()
        if not new_name:
            QMessageBox.warning(self, "Invalid Name", "Please enter a valid camera name.")
            return

        # Check for clash with disabled/error physical hardware camera
        disabled_cams = []
        try:
            startupinfo = None
            creationflags = 0
            if sys.platform == "win32":
                creationflags = subprocess.CREATE_NO_WINDOW
                startupinfo = subprocess.STARTUPINFO()
                startupinfo.dwFlags |= subprocess.STARTF_USESHOWWINDOW
                startupinfo.wShowWindow = subprocess.SW_HIDE

            res = subprocess.run(
                ["powershell", "-NoProfile", "-NonInteractive", "-Command", "Get-PnpDevice -Class Camera | Where-Object { $_.Status -ne 'OK' } | Select-Object -ExpandProperty FriendlyName"],
                capture_output=True,
                text=True,
                timeout=4,
                creationflags=creationflags,
                startupinfo=startupinfo,
            )
            if res.returncode == 0:
                disabled_cams = [l.strip().lower() for l in res.stdout.strip().splitlines() if l.strip()]
        except Exception:
            pass

        if new_name.lower() in disabled_cams:
            ret = QMessageBox.warning(
                self,
                "Hardware Camera Conflict Warning",
                f"'{new_name}' matches a physical webcam on your computer that is currently disabled or in an error state in Windows Device Manager.\n\n"
                "Giving the virtual camera this exact name can cause browsers to attempt opening the disabled hardware device and fail with 'Could not start video source'.\n\n"
                "We recommend using realistic standalone presets like 'HD Pro Webcam C920' or 'Integrated HD Camera' instead.\n\n"
                "Do you still want to proceed?",
                QMessageBox.Yes | QMessageBox.No,
                QMessageBox.No,
            )
            if ret != QMessageBox.Yes:
                return

        if CameraCloak.set_name(new_name):
            self.status_badge.setText(new_name)
            self.name_applied.emit(new_name)
            self.accept()
        else:
            QMessageBox.critical(self, "Error", "Failed to update camera registration in registry.")

    def _on_restore_default(self):
        if CameraCloak.restore_default():
            def_name = "PyCam Virtual Camera"
            self.status_badge.setText(def_name)
            self.name_edit.setText(def_name)
            self.name_applied.emit(def_name)
            self.accept()
        else:
            QMessageBox.critical(self, "Error", "Failed to restore default registration.")

