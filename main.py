"""
Main Entry Point for PyCam Virtual Camera Studio
Run this script using python main.py or run.bat
"""

import sys
import os
import ctypes

# Ensure current directory is on PYTHONPATH
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

# Prevent Chromium / Edge WebView2 from throttling offscreen or occluded views, and allow media autoplay
os.environ["QTWEBENGINE_CHROMIUM_FLAGS"] = (
    "--disable-backgrounding-occluded-windows "
    "--disable-renderer-backgrounding "
    "--disable-background-timer-throttling "
    "--disable-features=CalculateNativeWinOcclusion "
    "--autoplay-policy=no-user-gesture-required"
)
if "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS" not in os.environ:
    os.environ["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = (
        "--disable-backgrounding-occluded-windows "
        "--disable-renderer-backgrounding "
        "--disable-background-timer-throttling "
        "--disable-features=CalculateNativeWinOcclusion "
        "--autoplay-policy=no-user-gesture-required"
    )

# In PyInstaller frozen bundle, point QtWebEngine directly to QtWebEngineProcess.exe
if getattr(sys, "frozen", False):
    _base = os.path.dirname(sys.executable)
    _internal = getattr(sys, "_MEIPASS", _base)
    for _candidate in [
        os.path.join(_internal, "PySide6", "QtWebEngineProcess.exe"),
        os.path.join(_base, "PySide6", "QtWebEngineProcess.exe"),
        os.path.join(_base, "QtWebEngineProcess.exe"),
        os.path.join(_internal, "QtWebEngineProcess.exe"),
    ]:
        if os.path.exists(_candidate):
            os.environ["QTWEBENGINEPROCESS_PATH"] = _candidate
            break

from PySide6.QtWidgets import QApplication
from PySide6.QtGui import QIcon, QFont
from PySide6.QtCore import Qt
from ui.main_window import MainWindow
from core import get_base_dir
from core.camera_cloak import CameraCloak


def main():
    try:
        # Inform Windows Shell of explicit AppUserModelID so taskbar binds PyCam icon
        try:
            ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID("PyCamStudio.PyCam.1.0")
        except Exception:
            pass

        # Automatically ensure stealth cloaking and bundled driver registration
        CameraCloak.ensure_stealth_applied()

        # Enable high-DPI scaling
        QApplication.setHighDpiScaleFactorRoundingPolicy(
            Qt.HighDpiScaleFactorRoundingPolicy.PassThrough
        )

        app = QApplication(sys.argv)
        app.setApplicationName("PyCam")
        app.setOrganizationName("PyCamStudio")
        app.setFont(QFont("Times New Roman", 10))

        # Set application icon
        base_dir = get_base_dir()
        icon_path = os.path.join(base_dir, "assets", "icons", "app_icon.ico")
        if os.path.exists(icon_path):
            app.setWindowIcon(QIcon(icon_path))

        window = MainWindow()
        window.show()
        window._apply_win32_taskbar_icon()

        sys.exit(app.exec())
    except Exception as e:
        import traceback

        local_dir = os.environ.get("LOCALAPPDATA") or os.environ.get("APPDATA") or os.path.expanduser("~")
        log_dir = os.path.join(local_dir, "PyCamStudio")
        os.makedirs(log_dir, exist_ok=True)
        log_path = os.path.join(log_dir, "crash.log")
        with open(log_path, "w") as f:
            traceback.print_exc(file=f)


if __name__ == "__main__":
    main()
