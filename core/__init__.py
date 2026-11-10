"""
Core Module for PyCam Virtual Camera Studio
"""

import os
import sys


def get_base_dir() -> str:
    """
    Resolves the application root directory reliably across source execution
    and PyInstaller frozen bundles (both --onedir and --onefile).
    """
    if getattr(sys, "frozen", False):
        meipass = getattr(sys, "_MEIPASS", None)
        if meipass and os.path.exists(os.path.join(meipass, "assets")):
            return meipass
        exe_dir = os.path.dirname(sys.executable)
        if os.path.exists(os.path.join(exe_dir, "assets")):
            return exe_dir
        if meipass:
            return meipass
        return exe_dir

    # Normal python execution: core/ is 1 level below project root
    return os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

