# -*- mode: python ; coding: utf-8 -*-
import os
import sys

block_cipher = None

base_dir = os.path.abspath(SPECPATH)

datas = [
    (os.path.join(base_dir, "assets"), "assets"),
]

binaries = [
    (os.path.join(base_dir, "assets", "driver", "pycam-module64.dll"), os.path.join("assets", "driver")),
    (os.path.join(base_dir, "assets", "driver", "pycam-module32.dll"), os.path.join("assets", "driver")),
]

hiddenimports = [
    "PySide6.QtCore",
    "PySide6.QtGui",
    "PySide6.QtWidgets",
    "PySide6.QtWebEngineWidgets",
    "PySide6.QtWebEngineCore",
    "PySide6.QtMultimedia",
    "PySide6.QtSvg",
    "cv2",
    "numpy",
    "psutil",
    "PIL",
    "PIL.Image",
    "core",
    "core.app_cache",
    "core.camera_cloak",
    "core.media_item",
    "core.media_source",
    "core.scene_model",
    "core.virtualcam_ipc",
    "ui",
    "ui.browser_dialog",
    "ui.icon_provider",
    "ui.main_window",
    "ui.theme",
    "ui.video_canvas",
]

a = Analysis(
    ["main.py"],
    pathex=[base_dir],
    binaries=binaries,
    datas=datas,
    hiddenimports=hiddenimports,
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=["tkinter", "unittest", "test"],
    win_no_prefer_redirects=False,
    win_private_assemblies=False,
    cipher=block_cipher,
    noarchive=False,
)

pyz = PYZ(a.pure, a.zipped_data, cipher=block_cipher)

exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="PyCam",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    console=False,
    disable_windowed_traceback=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
    icon=os.path.join(base_dir, "assets", "icons", "app_icon.ico"),
)

coll = COLLECT(
    exe,
    a.binaries,
    a.zipfiles,
    a.datas,
    strip=False,
    upx=False,
    upx_exclude=[],
    name="PyCam",
)

