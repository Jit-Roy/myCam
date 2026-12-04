"""
Main Entry Point for PyCam Virtual Camera Studio
Run this script using python main.py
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
elif sys.platform == "win32":
    # In Conda environments (e.g. Anaconda base), Library\bin holds mismatched Qt6/ICU DLLs
    # ahead of site-packages\PySide6. Preload system icuuc + PySide6's own DLLs & plugins.
    _conda_bin = os.path.join(sys.prefix, "Library", "bin")
    if os.path.isdir(_conda_bin):
        try:
            import importlib.util

            _ps_spec = importlib.util.find_spec("PySide6")
            if _ps_spec and _ps_spec.origin:
                _ps_dir = os.path.dirname(_ps_spec.origin)
                if os.path.exists(os.path.join(_ps_dir, "Qt6Core.dll")):
                    _sys_icu = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32", "icuuc.dll")
                    if os.path.exists(_sys_icu):
                        ctypes.WinDLL(_sys_icu)
                    _plugins_dir = os.path.join(_ps_dir, "plugins")
                    if os.path.isdir(_plugins_dir):
                        os.environ["QT_PLUGIN_PATH"] = _plugins_dir
                    try:
                        os.add_dll_directory(_ps_dir)
                    except Exception:
                        pass
                    os.environ["PATH"] = _ps_dir + os.pathsep + os.environ.get("PATH", "")
                    for _dll in (
                        "msvcp140.dll",
                        "msvcp140_1.dll",
                        "msvcp140_2.dll",
                        "Qt6Core.dll",
                        "Qt6Gui.dll",
                        "Qt6Widgets.dll",
                        "Qt6Network.dll",
                        "Qt6Svg.dll",
                        "Qt6Multimedia.dll",
                    ):
                        _dll_fp = os.path.join(_ps_dir, _dll)
                        if os.path.exists(_dll_fp):
                            ctypes.WinDLL(_dll_fp)
        except Exception:
            pass

from PySide6.QtWidgets import QApplication
from PySide6.QtGui import QIcon, QFont
from PySide6.QtCore import Qt
from core import get_base_dir


def main():
    try:
        # Inform Windows Shell of explicit AppUserModelID so taskbar binds PyCam icon
        try:
            ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID("PyCamStudio.PyCam.1.0")
        except Exception:
            pass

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

        from ui.main_window import MainWindow

        window = MainWindow()
        window.show()

        sys.exit(app.exec())
    except Exception:
        import traceback

        err_text = traceback.format_exc()
        local_dir = os.environ.get("LOCALAPPDATA") or os.environ.get("APPDATA") or os.path.expanduser("~")
        log_dir = os.path.join(local_dir, "PyCamStudio")
        os.makedirs(log_dir, exist_ok=True)
        log_path = os.path.join(log_dir, "crash.log")
        with open(log_path, "w", encoding="utf-8") as f:
            f.write(err_text)
        if sys.stderr:
            sys.stderr.write(err_text + f"\n[PyCam] Crash log written to: {log_path}\n")
            sys.stderr.flush()
        sys.exit(1)


if __name__ == "__main__":
    main()
