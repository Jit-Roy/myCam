# -*- mode: python ; coding: utf-8 -*-
import ctypes
import importlib.util
import os
import sys

block_cipher = None

base_dir = os.path.abspath(SPECPATH)

# In Conda environments (e.g. Anaconda base), <prefix>\Library\bin holds mismatched Qt6/ICU DLLs
# that break PySide6 imports inside PyInstaller's isolated analysis subprocesses.
_conda_bin = os.path.join(sys.prefix, "Library", "bin")
_ps_dir = None
if sys.platform == "win32":
    _ps_spec = importlib.util.find_spec("PySide6")
    if _ps_spec and _ps_spec.origin:
        _ps_dir = os.path.dirname(_ps_spec.origin)

if sys.platform == "win32" and os.path.isdir(_conda_bin) and _ps_dir and os.path.exists(os.path.join(_ps_dir, "Qt6Core.dll")):
    def _preload_pyside6_in_proc(ps_dir):
        import ctypes as _ct
        import os as _os

        _pid = str(_os.getpid())
        if _os.environ.get("_PYCAM_QT_PRELOADED_PID") == _pid:
            return
        _sys_icu = _os.path.join(_os.environ.get("SystemRoot", r"C:\Windows"), "System32", "icuuc.dll")
        if _os.path.exists(_sys_icu):
            _ct.WinDLL(_sys_icu)
        _plugins = _os.path.join(ps_dir, "plugins")
        if _os.path.isdir(_plugins):
            _os.environ["QT_PLUGIN_PATH"] = _plugins
        try:
            _os.add_dll_directory(ps_dir)
        except Exception:
            pass
        _os.environ["PATH"] = ps_dir + _os.pathsep + _os.environ.get("PATH", "")
        for _dll in ("MSVCP140.dll", "MSVCP140_1.dll", "MSVCP140_2.dll", "Qt6Core.dll", "Qt6Network.dll", "Qt6Gui.dll", "Qt6Widgets.dll"):
            _fp = _os.path.join(ps_dir, _dll)
            if _os.path.exists(_fp):
                _ct.WinDLL(_fp)
        _os.environ["_PYCAM_QT_PRELOADED_PID"] = _pid

    _preload_pyside6_in_proc(_ps_dir)

    try:
        import pathlib as _pl
        from PySide6 import QtCore as _QtCore
        from PyInstaller.utils.hooks.qt import pyside6_library_info as _ps_qli

        _ps_path = _pl.Path(_ps_dir).resolve()
        _ps_str = str(_ps_path)
        _ps_qli.is_debug_build = False
        _ps_qli.version = [int(x) for x in _QtCore.__version__.split(".")[:3]]
        _ps_qli.location = {
            "PrefixPath": _ps_str,
            "BinariesPath": _ps_str,
            "LibrariesPath": _ps_str,
            "LibraryExecutablesPath": _ps_str,
            "PluginsPath": str(_ps_path / "plugins"),
            "QmlImportsPath": str(_ps_path / "qml"),
            "Qml2ImportsPath": str(_ps_path / "qml"),
            "DataPath": _ps_str,
            "TranslationsPath": str(_ps_path / "translations"),
        }
        _ps_qli.package_location = _ps_path
        _ps_qli.qt_inside_package = True
        _ps_qli.qt_lib_dir = _ps_path
        print(f"[PyCam.spec] Pinned PySide6 {_QtCore.__version__} paths to {_ps_str}")
    except Exception as _e:
        print(f"[PyCam.spec] Note pinning PySide6 QtLibraryInfo: {_e}")

    try:
        from PyInstaller.isolated import _parent as _pyi_iso_parent

        _orig_enter = _pyi_iso_parent.Python.__enter__

        def _patched_iso_enter(self):
            ret = _orig_enter(self)
            if not self._already_isolated and not getattr(self, "_pycam_preloaded", False):
                self._pycam_preloaded = True
                try:
                    self.call(_preload_pyside6_in_proc, _ps_dir)
                except Exception as _iso_e:
                    print(f"[PyCam.spec] Isolated preloader failed: {_iso_e}")
            return ret

        _pyi_iso_parent.Python.__enter__ = _patched_iso_enter
    except Exception as _e:
        print(f"[PyCam.spec] Note patching isolated subprocess preloader: {_e}")

datas = [
    (os.path.join(base_dir, "assets"), "assets"),
]

binaries = [
    (os.path.join(base_dir, "assets", "driver", "pycam-module64.dll"), os.path.join("assets", "driver")),
    (os.path.join(base_dir, "assets", "driver", "pycam-module32.dll"), os.path.join("assets", "driver")),
]

# Bundle Microsoft WebView2 .NET libraries and native loaders
try:
    import qtwebview2
    qtwebview2_dir = os.path.dirname(os.path.abspath(qtwebview2.__file__))
    qtwebview2_lib = os.path.join(qtwebview2_dir, "lib")
    if os.path.exists(qtwebview2_lib):
        datas.append((qtwebview2_lib, "lib"))
        datas.append((qtwebview2_lib, "qtwebview2/lib"))
except Exception as e:
    print(f"[PyCam.spec] Note on qtwebview2 bundling: {e}")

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
    "clr",
    "clr_loader",
    "pythonnet",
    "qtwebview2",
    "qtwebview2.widget",
    "qtwebview2._dotnet_bridge",
    "qtwebview2.utils",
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
    "ui.media_dialog",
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

# Exclude mismatched Conda ICU/Qt6 DLLs/data from <prefix>\Library and upgrade root MSVC runtime DLLs to PySide6's copy
if sys.platform == "win32" and os.path.isdir(_conda_bin):
    _conda_lib_norm = os.path.normcase(os.path.abspath(os.path.join(sys.prefix, "Library")))
    _conda_bin_norm = os.path.normcase(os.path.abspath(_conda_bin))
    _ps_msvc_map = {}
    if _ps_dir:
        for _m in ("msvcp140.dll", "msvcp140_1.dll", "msvcp140_2.dll"):
            _cand = os.path.join(_ps_dir, _m)
            if os.path.exists(_cand):
                _ps_msvc_map[_m] = _cand

    _filtered_binaries = []
    for _dest, _src, _kind in a.binaries:
        _base_l = os.path.basename(_dest).lower()
        _src_norm = os.path.normcase(os.path.abspath(_src)) if _src else ""
        if _src_norm.startswith(_conda_bin_norm) and (_base_l.startswith("icu") or _base_l.startswith("qt6")):
            continue
        if _src_norm.startswith(_conda_lib_norm) and f"{os.sep}qt6{os.sep}" in _src_norm:
            continue
        if _base_l in _ps_msvc_map and os.path.dirname(_dest) in ("", "."):
            _src = _ps_msvc_map[_base_l]
        _filtered_binaries.append((_dest, _src, _kind))
    a.binaries[:] = _filtered_binaries

    _filtered_datas = []
    for _dest, _src, _kind in a.datas:
        _src_norm = os.path.normcase(os.path.abspath(_src)) if _src else ""
        if _src_norm.startswith(_conda_lib_norm) and f"{os.sep}qt6{os.sep}" in _src_norm:
            continue
        _filtered_datas.append((_dest, _src, _kind))
    a.datas[:] = _filtered_datas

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
