"""
Main Entry Point for Decoy Virtual Camera Studio
Run this script using python main.py or run.bat
"""

import sys
import os
import ctypes

# Ensure current directory is on PYTHONPATH
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

# Prevent Chromium from throttling offscreen or background WebEngine views, and allow media autoplay
os.environ["QTWEBENGINE_CHROMIUM_FLAGS"] = (
    "--disable-backgrounding-occluded-windows "
    "--disable-renderer-backgrounding "
    "--disable-background-timer-throttling "
    "--disable-features=CalculateNativeWinOcclusion "
    "--autoplay-policy=no-user-gesture-required"
)

from PySide6.QtWidgets import QApplication
from PySide6.QtGui import QIcon, QFont
from PySide6.QtCore import Qt
from ui.main_window import MainWindow
from core.camera_cloak import CameraCloak


def main():
    try:
        # Inform Windows Shell of explicit AppUserModelID so taskbar binds Decoy icon
        try:
            ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID("DecoyStudio.Decoy.1.0")
        except Exception:
            pass

        # Automatically ensure stealth cloaking and bundled driver registration
        CameraCloak.ensure_stealth_applied()

        # Enable high-DPI scaling
        QApplication.setHighDpiScaleFactorRoundingPolicy(
            Qt.HighDpiScaleFactorRoundingPolicy.PassThrough
        )

        app = QApplication(sys.argv)
        app.setApplicationName("Decoy")
        app.setOrganizationName("DecoyStudio")
        app.setFont(QFont("Times New Roman", 10))

        # Set application icon
        icon_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "assets", "icons", "app_icon.ico")
        if os.path.exists(icon_path):
            app.setWindowIcon(QIcon(icon_path))

        window = MainWindow()
        window.show()
        window._apply_win32_taskbar_icon()

        sys.exit(app.exec())
    except Exception as e:
        import traceback

        log_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "crash.log")
        with open(log_path, "w") as f:
            traceback.print_exc(file=f)


if __name__ == "__main__":
    main()
