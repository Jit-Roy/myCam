"""
Browser Source Properties & Live Interaction Windows
Engineered for PyCam Virtual Camera Studio.
Mirrors OBS Studio's browser source architecture:
- Dedicated Chromium WebEngine embedding
- Alpha-channel transparency support
- Live 'Interact' modal for clicking, scrolling, and authenticating in real-time
- Pure black monochrome aesthetic (#000000)
"""

import base64
import concurrent.futures
import json
import os
import re
import sys
import time
import numpy as np
# Ensure background/offscreen Chromium and Edge WebView2 views are never throttled, and media autoplay works
if "QTWEBENGINE_CHROMIUM_FLAGS" not in os.environ:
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

from typing import Optional
from PySide6.QtCore import Qt, QObject, QUrl, Signal, QPoint, QEvent, QTimer
from PySide6.QtGui import QFont, QColor, QImage
from PySide6.QtWidgets import (
    QDialog,
    QWidget,
    QVBoxLayout,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QSpinBox,
    QPlainTextEdit,
    QPushButton,
    QMessageBox,
    QFrame,
    QGraphicsDropShadowEffect,
    QSizeGrip,
)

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
        ]

HAS_WEBVIEW2 = False
try:
    import qtwebview2
    import qtwebview2.utils
    import qtwebview2._dotnet_bridge as dotnet

    def _fixed_get_absolute_path(filename: str):
        # In PyInstaller frozen bundle, check both _MEIPASS and _MEIPASS/qtwebview2
        if getattr(sys, "frozen", False):
            base_path = getattr(sys, "_MEIPASS", os.path.dirname(sys.executable))
            p1 = os.path.join(base_path, "qtwebview2", filename)
            if os.path.exists(p1) or os.path.exists(p1 + ".dll"):
                return p1
            p2 = os.path.join(base_path, filename)
            if os.path.exists(p2) or os.path.exists(p2 + ".dll"):
                return p2
        pkg_dir = os.path.dirname(os.path.abspath(qtwebview2.__file__))
        p = os.path.join(pkg_dir, filename)
        if os.path.exists(p) or os.path.exists(p + ".dll"):
            return p
        return os.path.join(pkg_dir, filename)

    dotnet.get_absolute_path = _fixed_get_absolute_path
    qtwebview2.utils.get_absolute_path = _fixed_get_absolute_path

    # Ensure WebView2Loader.dll search path is registered on Windows
    if sys.platform == "win32":
        base_dir = (
            getattr(sys, "_MEIPASS", os.path.dirname(sys.executable))
            if getattr(sys, "frozen", False)
            else os.path.dirname(os.path.abspath(qtwebview2.__file__))
        )
        for loader_rel in [
            os.path.join("qtwebview2", "lib", "runtimes", "win-x64", "native"),
            os.path.join("lib", "runtimes", "win-x64", "native"),
        ]:
            loader_path = os.path.join(base_dir, loader_rel)
            if os.path.exists(loader_path):
                try:
                    os.add_dll_directory(loader_path)
                except Exception:
                    pass
                os.environ["PATH"] = loader_path + os.pathsep + os.environ.get("PATH", "")
                break

    from qtwebview2 import QtWebView2Widget
    HAS_WEBVIEW2 = True
except Exception as e:
    print(f"[BrowserInteractDialog] Note on WebView2 import: {e}")
    HAS_WEBVIEW2 = False

DEFAULT_CSS = (
    "::-webkit-scrollbar { width: 8px; height: 8px; }\n"
    "::-webkit-scrollbar-track { background: #0e0e0e; }\n"
    "::-webkit-scrollbar-thumb { background: #2a2a2a; border-radius: 4px; }\n"
    "::-webkit-scrollbar-thumb:hover { background: #3e3e3e; }"
)


class BrowserPropertiesDialog(QDialog):
    """Monochrome dialog to configure or edit an OBS-style Browser Source."""

    def __init__(
        self,
        initial_url: str = "https://example.com",
        initial_w: int = 1280,
        initial_h: int = 720,
        initial_css: str = DEFAULT_CSS,
        parent=None,
    ):
        super().__init__(parent)
        self.setWindowTitle("Browser Source Properties")
        self.setFixedWidth(520)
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
            QLabel#dialogTitle {
                font-family: "Times New Roman";
                font-size: 13px;
                font-weight: bold;
                color: #ffffff;
                background: transparent;
            }
            QPushButton#dialogToolBtn {
                background-color: transparent;
                border: none;
                color: #cccccc;
                font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets";
                font-size: 10px;
                min-width: 34px;
                max-width: 34px;
                min-height: 38px;
                max-height: 38px;
                padding: 0;
                margin: 0;
            }
            QPushButton#dialogToolBtn:hover {
                background-color: #282828;
                color: #ffffff;
            }
            QPushButton#dialogCloseBtn {
                background-color: transparent;
                border: none;
                color: #cccccc;
                font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets";
                font-size: 10px;
                width: 32px;
                height: 30px;
            }
            QPushButton#dialogCloseBtn:hover {
                background-color: #e81123;
                color: #ffffff;
            }
            QLabel {
                font-family: "Times New Roman";
                font-size: 11px;
                color: #b0b0b0;
                background: transparent;
            }
            QLineEdit, QSpinBox, QPlainTextEdit {
                background-color: #0a0a0a;
                border: 1px solid #222222;
                border-radius: 4px;
                color: #ffffff;
                padding: 6px 10px;
                font-family: "Times New Roman";
                font-size: 12px;
                selection-background-color: #333333;
            }
            QLineEdit:focus, QSpinBox:focus, QPlainTextEdit:focus {
                border: 1px solid #555555;
            }
            QPushButton#primaryBtn {
                background-color: #ffffff;
                color: #000000;
                border: none;
                border-radius: 4px;
                font-family: "Times New Roman";
                font-size: 12px;
                font-weight: bold;
                padding: 6px 18px;
            }
            QPushButton#primaryBtn:hover {
                background-color: #e0e0e0;
            }
            QPushButton#cancelBtn {
                background-color: #121212;
                color: #ffffff;
                border: 1px solid #242424;
                border-radius: 4px;
                font-family: "Times New Roman";
                font-size: 12px;
                padding: 6px 14px;
            }
            QPushButton#cancelBtn:hover {
                background-color: #1e1e1e;
                border: 1px solid #383838;
            }
            """
        )

        root_layout = QVBoxLayout(self)
        root_layout.setContentsMargins(0, 0, 0, 0)
        root_layout.setSpacing(0)

        # Title bar
        title_bar = QWidget()
        title_bar.setObjectName("dialogTitleBar")
        title_bar.setFixedHeight(34)
        tb_layout = QHBoxLayout(title_bar)
        tb_layout.setContentsMargins(14, 0, 4, 0)

        title_lbl = QLabel("Browser Source (URL)")
        title_lbl.setObjectName("dialogTitle")
        tb_layout.addWidget(title_lbl)
        tb_layout.addStretch()

        close_btn = QPushButton("\uE8BB")
        close_btn.setObjectName("dialogCloseBtn")
        close_btn.setToolTip("Close")
        close_btn.clicked.connect(self.reject)
        tb_layout.addWidget(close_btn)
        root_layout.addWidget(title_bar)

        # Content
        content = QWidget()
        layout = QVBoxLayout(content)
        layout.setContentsMargins(16, 14, 16, 16)
        layout.setSpacing(10)

        # URL Input
        layout.addWidget(QLabel("Website URL / Stream Overlay Link:"))
        self.url_edit = QLineEdit(initial_url)
        self.url_edit.setPlaceholderText("https://example.com or local file URL")
        layout.addWidget(self.url_edit)

        # Dimensions Row
        dim_row = QHBoxLayout()
        dim_row.setSpacing(12)

        w_col = QVBoxLayout()
        w_col.setSpacing(4)
        w_col.addWidget(QLabel("Render Width (px):"))
        self.w_spin = QSpinBox()
        self.w_spin.setRange(100, 7680)
        self.w_spin.setValue(initial_w)
        w_col.addWidget(self.w_spin)
        dim_row.addLayout(w_col)

        h_col = QVBoxLayout()
        h_col.setSpacing(4)
        h_col.addWidget(QLabel("Render Height (px):"))
        self.h_spin = QSpinBox()
        self.h_spin.setRange(100, 4320)
        self.h_spin.setValue(initial_h)
        h_col.addWidget(self.h_spin)
        dim_row.addLayout(h_col)

        layout.addLayout(dim_row)

        # Custom CSS
        layout.addWidget(QLabel("Custom CSS (Scrollbars & Styling):"))
        self.css_edit = QPlainTextEdit(initial_css)
        self.css_edit.setFixedHeight(75)
        self.css_edit.setPlaceholderText("/* Optional custom CSS or transparent background styling */")
        layout.addWidget(self.css_edit)

        # Buttons
        btn_row = QHBoxLayout()
        btn_row.setSpacing(8)
        btn_row.addStretch()

        cancel_btn = QPushButton("Cancel")
        cancel_btn.setObjectName("cancelBtn")
        cancel_btn.clicked.connect(self.reject)
        btn_row.addWidget(cancel_btn)

        ok_btn = QPushButton("Apply URL")
        ok_btn.setObjectName("primaryBtn")
        ok_btn.clicked.connect(self._on_accept)
        btn_row.addWidget(ok_btn)

        layout.addLayout(btn_row)
        root_layout.addWidget(content)

    def mousePressEvent(self, event):
        if event.button() == Qt.LeftButton and event.position().y() <= 34:
            if self.windowHandle():
                self.windowHandle().startSystemMove()
        super().mousePressEvent(event)

    def _on_accept(self):
        url = self.url_edit.text().strip()
        if not url:
            QMessageBox.warning(self, "Invalid URL", "Please enter a valid website URL.")
            return
        if not url.startswith("http://") and not url.startswith("https://") and not url.startswith("file:///"):
            url = f"https://{url}"
            self.url_edit.setText(url)
        self.accept()

    def get_values(self):
        url = self.url_edit.text().strip()
        if url and not (url.startswith("http://") or url.startswith("https://") or url.startswith("file:///")):
            url = f"https://{url}"
        return {
            "url": url,
            "width": self.w_spin.value(),
            "height": self.h_spin.value(),
            "custom_css": self.css_edit.toPlainText().strip(),
        }


class _ScreencastDecodeBridge(QObject):
    """Thread-safe signal bridge delivering off-thread decoded screencast QImages back to Qt GUI thread."""
    frame_decoded = Signal(int, object, object, bool)  # nav_gen, session_id, QImage, has_alpha


def _normalize_audio_device_name(device) -> str:
    """Extracts and normalizes a QAudioDevice or device description string for Chromium sink matching."""
    if device is None:
        return ""
    if hasattr(device, "isNull") and device.isNull():
        return ""
    if hasattr(device, "description"):
        name = device.description()
    else:
        name = str(device)
    # Strip UI tags such as " [Virtual Cable]"
    return re.sub(r"\s*\[Virtual Cable\]\s*$", "", name or "", flags=re.IGNORECASE).strip()


_AUDIO_ROUTER_SHIM_TEMPLATE = r"""
(function() {
    var TARGET = __TARGET_JSON__;
    function norm(s) {
        return String(s || '')
            .replace(/\s*\[Virtual Cable\]\s*$/i, '')
            .trim()
            .toLowerCase()
            .replace(/\s+/g, ' ');
    }
    function stripPrefix(s) {
        return String(s || '')
            .replace(/^(default|communications)\s*-\s*/i, '')
            .replace(/^\s*-\s*/, '')
            .trim();
    }

    if (window.__pycamAudioRouter) {
        window.__pycamAudioRouter.targetName = TARGET;
        return;
    }

    var router = {
        targetName: TARGET,
        resolvedSinkId: 'default',
        matchedLabel: 'default',
        lastNoticeKey: '',
        gumPromise: null,
        gumDone: false,
        trackedMedia: new Set(),
        trackedContexts: new Set(),
        applyGen: 0,
        origMediaSetSinkId: null,
        origAcSetSinkId: null
    };
    window.__pycamAudioRouter = router;

    function logNoticeOnce(key, msg) {
        if (router.lastNoticeKey === key) return;
        router.lastNoticeKey = key;
        try { console.warn('[PyCamAudio] ' + msg); } catch (_) {}
    }

    function trackMedia(el) {
        if (!el || typeof el !== 'object' || typeof WeakRef === 'undefined') return;
        if (!el.__pycamTracked) {
            el.__pycamTracked = true;
            router.trackedMedia.add(new WeakRef(el));
        }
    }

    function trackContext(ctx) {
        if (!ctx || typeof ctx !== 'object' || typeof WeakRef === 'undefined') return;
        if (!ctx.__pycamTracked) {
            ctx.__pycamTracked = true;
            router.trackedContexts.add(new WeakRef(ctx));
        }
    }

    function collectMediaElements() {
        var list = [];
        var seen = new Set();
        try {
            var domEls = document.querySelectorAll('video, audio');
            for (var i = 0; i < domEls.length; i++) {
                seen.add(domEls[i]);
                list.push(domEls[i]);
                trackMedia(domEls[i]);
            }
        } catch (_) {}
        if (router.trackedMedia.size > 0) {
            router.trackedMedia.forEach(function(ref) {
                var el = ref.deref();
                if (!el) {
                    router.trackedMedia.delete(ref);
                } else if (!seen.has(el)) {
                    seen.add(el);
                    list.push(el);
                }
            });
        }
        return list;
    }

    function collectContexts() {
        var list = [];
        router.trackedContexts.forEach(function(ref) {
            var ctx = ref.deref();
            if (!ctx || ctx.state === 'closed') {
                router.trackedContexts.delete(ref);
            } else {
                list.push(ctx);
            }
        });
        return list;
    }

    async function resolveSink() {
        var target = String(router.targetName || '').trim();
        var targetNorm = norm(target);
        if (!targetNorm) {
            router.resolvedSinkId = 'default';
            router.matchedLabel = 'default';
            return { sinkId: 'default', matchedLabel: 'default', matchFailed: false, error: null };
        }
        if (!navigator.mediaDevices || typeof navigator.mediaDevices.enumerateDevices !== 'function') {
            router.resolvedSinkId = 'default';
            router.matchedLabel = 'default';
            return {
                sinkId: 'default',
                matchedLabel: 'default',
                matchFailed: true,
                error: 'navigator.mediaDevices.enumerateDevices is unavailable on this page'
            };
        }

        var devs = await navigator.mediaDevices.enumerateDevices();
        var outs = devs.filter(function(d) { return d && d.kind === 'audiooutput'; });

        if (outs.length === 0 || outs.every(function(d) { return !d.label; })) {
            if (!router.gumDone && typeof navigator.mediaDevices.getUserMedia === 'function') {
                if (!router.gumPromise) {
                    router.gumPromise = (async function() {
                        try {
                            var stream = await navigator.mediaDevices.getUserMedia({ audio: true });
                            if (stream && typeof stream.getTracks === 'function') {
                                stream.getTracks().forEach(function(t) { try { t.stop(); } catch (_) {} });
                            }
                        } catch (_) {
                            // Handled below via diagnostic notice if labels remain unavailable
                        } finally {
                            router.gumDone = true;
                            router.gumPromise = null;
                        }
                    })();
                }
                await router.gumPromise;
                devs = await navigator.mediaDevices.enumerateDevices();
                outs = devs.filter(function(d) { return d && d.kind === 'audiooutput'; });
            }
        }

        var realOuts = outs.filter(function(d) {
            return d.deviceId && d.deviceId !== 'default' && d.deviceId !== 'communications';
        });
        var allWithId = outs.filter(function(d) { return !!d.deviceId; });

        var match = realOuts.find(function(d) { return norm(d.label) === targetNorm; });
        if (!match) {
            match = realOuts.find(function(d) { return norm(stripPrefix(d.label)) === targetNorm; }) ||
                    allWithId.find(function(d) { return norm(stripPrefix(d.label)) === targetNorm; });
        }
        if (!match) {
            var bestScore = 0;
            var candidates = realOuts.length ? realOuts : allWithId;
            for (var i = 0; i < candidates.length; i++) {
                var lbl = norm(stripPrefix(candidates[i].label));
                if (!lbl) continue;
                if (lbl.indexOf(targetNorm) !== -1 || targetNorm.indexOf(lbl) !== -1) {
                    var score = Math.min(lbl.length, targetNorm.length);
                    if (score > bestScore) {
                        bestScore = score;
                        match = candidates[i];
                    }
                }
            }
        }

        if (match && match.deviceId) {
            router.resolvedSinkId = match.deviceId;
            router.matchedLabel = match.label || match.deviceId;
            return { sinkId: match.deviceId, matchedLabel: router.matchedLabel, matchFailed: false, error: null };
        }

        router.resolvedSinkId = 'default';
        router.matchedLabel = 'default';
        var avail = outs.map(function(o) { return o.label || ('id:' + (o.deviceId || 'empty')); }).join(' | ');
        return {
            sinkId: 'default',
            matchedLabel: 'default',
            matchFailed: true,
            error: 'No audiooutput matched "' + target + '" (available: ' + (avail || 'none') + ')'
        };
    }

    async function applyToElement(el, sinkId) {
        if (!el) return null;
        trackMedia(el);
        var setFn = router.origMediaSetSinkId || el.setSinkId;
        if (typeof setFn !== 'function') {
            return 'HTMLMediaElement.setSinkId is unavailable';
        }
        try {
            var cur = el.sinkId || '';
            if (cur !== sinkId && !(sinkId === 'default' && cur === '')) {
                await setFn.call(el, sinkId);
            }
            return null;
        } catch (e) {
            return String(e);
        }
    }

    async function applyToContext(ctx, sinkId) {
        if (!ctx || ctx.state === 'closed') return null;
        trackContext(ctx);
        var setFn = router.origAcSetSinkId || ctx.setSinkId;
        if (typeof setFn !== 'function') return null;
        try {
            var cur = (typeof ctx.sinkId === 'string') ? ctx.sinkId : (ctx.sinkId && ctx.sinkId.type ? ctx.sinkId.type : '');
            if (cur !== sinkId && !(sinkId === 'default' && cur === '')) {
                await setFn.call(ctx, sinkId);
            }
            return null;
        } catch (e) {
            return String(e);
        }
    }

    router.applyNow = async function() {
        var gen = ++router.applyGen;
        var res;
        try {
            res = await resolveSink();
        } catch (e) {
            res = { sinkId: 'default', matchedLabel: 'default', matchFailed: true, error: String(e) };
        }
        if (gen !== router.applyGen) {
            return { skipped: true };
        }

        var sinkId = res.sinkId || 'default';
        var errors = [];
        if (res.error) errors.push(res.error);

        var mediaEls = collectMediaElements();
        var ctxs = collectContexts();
        var tasks = [];
        for (var i = 0; i < mediaEls.length; i++) {
            tasks.push(applyToElement(mediaEls[i], sinkId));
        }
        for (var j = 0; j < ctxs.length; j++) {
            tasks.push(applyToContext(ctxs[j], sinkId));
        }
        var results = await Promise.all(tasks);
        for (var r = 0; r < results.length; r++) {
            if (results[r]) errors.push(results[r]);
        }

        try {
            for (var k = 0; k < window.frames.length; k++) {
                window.frames[k].postMessage({ type: '__pycam_audio_target__', targetName: router.targetName }, '*');
            }
        } catch (_) {}

        var notice = errors.length ? errors[0] : '';
        if (notice) {
            logNoticeOnce(norm(router.targetName) + '|' + notice, notice);
        } else {
            router.lastNoticeKey = '';
        }

        return {
            ok: !res.matchFailed && errors.length === 0,
            target: router.targetName,
            sinkId: sinkId,
            matchedLabel: res.matchedLabel,
            mediaCount: mediaEls.length,
            ctxCount: ctxs.length,
            notice: notice
        };
    };

    router.setTarget = function(name) {
        router.targetName = String(name || '');
        return router.applyNow();
    };

    if (typeof HTMLMediaElement !== 'undefined' && HTMLMediaElement.prototype) {
        if (typeof HTMLMediaElement.prototype.setSinkId === 'function') {
            router.origMediaSetSinkId = HTMLMediaElement.prototype.setSinkId;
        }
        var origPlay = HTMLMediaElement.prototype.play;
        if (typeof origPlay === 'function') {
            HTMLMediaElement.prototype.play = function() {
                var self = this;
                trackMedia(self);
                if (router.resolvedSinkId === 'default' && norm(router.targetName)) {
                    router.applyNow();
                } else if (router.origMediaSetSinkId) {
                    applyToElement(self, router.resolvedSinkId).then(function(err) {
                        if (err) logNoticeOnce('play|' + err, 'play setSinkId failed: ' + err);
                    });
                }
                return origPlay.apply(self, arguments);
            };
        }
    }

    if (typeof AudioContext !== 'undefined' && AudioContext.prototype) {
        if (typeof AudioContext.prototype.setSinkId === 'function') {
            router.origAcSetSinkId = AudioContext.prototype.setSinkId;
            AudioContext.prototype.setSinkId = function(requestedId) {
                trackContext(this);
                var effectiveId = norm(router.targetName) ? router.resolvedSinkId : requestedId;
                return router.origAcSetSinkId.call(this, effectiveId);
            };
        }
        var OrigAC = window.AudioContext;
        if (typeof OrigAC === 'function') {
            window.AudioContext = new Proxy(OrigAC, {
                construct: function(Target, args, newTarget) {
                    var ctx = Reflect.construct(Target, args, newTarget);
                    trackContext(ctx);
                    if (router.origAcSetSinkId && norm(router.targetName)) {
                        applyToContext(ctx, router.resolvedSinkId);
                    }
                    return ctx;
                }
            });
            if (window.webkitAudioContext === OrigAC) {
                window.webkitAudioContext = window.AudioContext;
            }
        }
    }

    function handleNode(node) {
        if (!node || node.nodeType !== 1) return;
        var tag = node.tagName;
        if (tag === 'VIDEO' || tag === 'AUDIO') {
            applyToElement(node, router.resolvedSinkId);
        }
        if (typeof node.querySelectorAll === 'function') {
            var nested = node.querySelectorAll('video, audio');
            for (var i = 0; i < nested.length; i++) {
                applyToElement(nested[i], router.resolvedSinkId);
            }
        }
    }

    try {
        var obs = new MutationObserver(function(mutations) {
            for (var i = 0; i < mutations.length; i++) {
                var added = mutations[i].addedNodes;
                if (!added) continue;
                for (var j = 0; j < added.length; j++) {
                    handleNode(added[j]);
                }
            }
        });
        obs.observe(document, { childList: true, subtree: true });
    } catch (_) {}

    try {
        window.addEventListener('message', function(ev) {
            if (ev && ev.data && ev.data.type === '__pycam_audio_target__') {
                router.setTarget(ev.data.targetName);
            }
        });
    } catch (_) {}

    try {
        if (navigator.mediaDevices && typeof navigator.mediaDevices.addEventListener === 'function') {
            navigator.mediaDevices.addEventListener('devicechange', function() {
                router.applyNow();
            });
        }
    } catch (_) {}

    if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', function() { router.applyNow(); }, { once: true });
    } else if (!window.location || window.location.href !== 'about:blank') {
        router.applyNow();
    }
})();
"""


_WEBENGINE_MODS = None


def _get_webengine_classes():
    """Lazy-load QtWebEngine modules only if WebView2 is unavailable."""
    global _WEBENGINE_MODS
    if _WEBENGINE_MODS is None:
        from PySide6.QtWebEngineWidgets import QWebEngineView
        from PySide6.QtWebEngineCore import (
            QWebEngineSettings,
            QWebEnginePage,
            QWebEngineScript,
            QWebEnginePermission,
        )

        class _PyCamWebEnginePage(QWebEnginePage):
            """QWebEnginePage subclass that grants audio capture permission for sink enumeration and surfaces audio diagnostics."""

            def __init__(self, source_name: str, parent=None):
                super().__init__(parent)
                self._source_name = source_name
                self.permissionRequested.connect(self._on_permission_requested)

            def _on_permission_requested(self, permission: QWebEnginePermission):
                try:
                    ptype = permission.permissionType()
                    if ptype in (
                        QWebEnginePermission.PermissionType.MediaAudioCapture,
                        QWebEnginePermission.PermissionType.MediaAudioVideoCapture,
                    ):
                        permission.grant()
                except Exception:
                    pass

            def javaScriptConsoleMessage(self, level, message, lineNumber, sourceId):
                if isinstance(message, str) and message.startswith("[PyCamAudio]"):
                    print(f"[BrowserInteractDialog] ({self._source_name}) {message}")
                super().javaScriptConsoleMessage(level, message, lineNumber, sourceId)

        _WEBENGINE_MODS = (
            QWebEngineView,
            QWebEngineSettings,
            QWebEngineScript,
            _PyCamWebEnginePage,
        )
    return _WEBENGINE_MODS


class BrowserInteractDialog(QDialog):
    """OBS-Style Live Interaction Window allowing direct clicks and typing on the active browser layer.
    Powered by Microsoft Edge WebView2 (Chromium with full H.264/AAC hardware codecs)
    with seamless fallback to QWebEngineView.
    Shares the exact same native Win32 window resizing, snapping, and styling architecture as MainWindow.
    """
    url_navigated = Signal(str)
    BORDER_WIDTH = 8

    def __init__(self, name: str, url: str, width: int, height: int, parent=None, audio_device=None):
        super().__init__(parent)
        self._source_name = name
        self._audio_device_name: str = _normalize_audio_device_name(audio_device)
        self._webview2_audio_script_id: Optional[str] = None
        self._webview2_audio_script_task = None
        self.setWindowTitle(f"Interact - {name}")
        if sys.platform == "win32":
            self.setWindowFlags(Qt.Window | Qt.WindowMinMaxButtonsHint)
        else:
            self.setWindowFlags(Qt.Window | Qt.FramelessWindowHint | Qt.WindowMinMaxButtonsHint)
        self.setMouseTracking(True)

        dlg_w = min(960, max(640, int(width * 0.65))) if width else 840
        dlg_h = min(620, max(420, int(height * 0.65) + 38)) if height else 520
        self.setMinimumSize(420, 280)
        self.resize(dlg_w, dlg_h)
        self._user_geom = None
        self._was_maximized = False

        self.setStyleSheet(
            """
            QDialog {
                background-color: #000000;
            }
            QFrame#dialogContainer {
                background-color: #0c0c0c;
                border: 1px solid #222222;
            }
            QWidget#dialogTitleBar {
                background-color: #000000;
                border-bottom: 1px solid #1c1c1c;
                min-height: 32px;
                max-height: 32px;
            }
            QLabel#dialogTitle {
                font-family: "Times New Roman";
                font-size: 12px;
                font-weight: bold;
                color: #ffffff;
            }
            QLineEdit#addressBar {
                background-color: #080808;
                border: 1px solid #282828;
                border-radius: 4px;
                color: #e0e0e0;
                padding: 3px 10px;
                font-family: "Times New Roman";
                font-size: 11px;
            }
            QLineEdit#addressBar:focus {
                border: 1px solid #4a4a4a;
            }
            QPushButton#toolBtn {
                background-color: #1a1a1a;
                border: 1px solid #303030;
                border-radius: 4px;
                color: #ffffff;
                padding: 3px 10px;
                font-family: "Times New Roman";
                font-size: 11px;
                font-weight: bold;
            }
            QPushButton#toolBtn:hover {
                background-color: #282828;
                border-color: #444444;
            }
            QPushButton#titleBarBtn {
                background-color: transparent;
                border: none;
                border-radius: 0px;
                min-width: 44px;
                max-width: 44px;
                min-height: 32px;
                max-height: 32px;
                padding: 0;
                margin: 0;
                font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets";
                font-size: 10px;
                color: #ffffff;
            }
            QPushButton#titleBarBtn:hover, QPushButton#titleBarBtn[hover="true"] {
                background-color: #242424;
                color: #ffffff;
            }
            QPushButton#titleBarBtn:pressed, QPushButton#titleBarBtn[pressed="true"] {
                background-color: #161616;
                color: #ffffff;
            }
            QPushButton#titleBarCloseBtn {
                background-color: transparent;
                border: none;
                border-radius: 0px;
                min-width: 44px;
                max-width: 44px;
                min-height: 32px;
                max-height: 32px;
                padding: 0;
                margin: 0;
                font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets";
                font-size: 10px;
                color: #ffffff;
            }
            QPushButton#titleBarCloseBtn:hover, QPushButton#titleBarCloseBtn[hover="true"] {
                background-color: #e81123;
                color: #ffffff;
            }
            QPushButton#titleBarCloseBtn:pressed, QPushButton#titleBarCloseBtn[pressed="true"] {
                background-color: #c4101e;
                color: #ffffff;
            }
            """
        )

        self.is_open = False
        self.engine_type = "webengine"
        self._webview2_ready = False
        self._disposed = False
        self._nav_completed = False
        self._nav_done_at = 0.0
        self._webview2_init_at = 0.0
        self._capture_in_flight = False
        self._capture_started_at = 0.0
        self._last_fallback_capture_at = 0.0
        self._fallback_captured_for_nav = False
        self._capture_task = None
        self._capture_stream = None
        self._screencast_active = False
        self._screencast_failed = False
        self._screencast_format = "png"
        self._pending_restart_format: Optional[str] = None
        self._restart_timer = QTimer(self)
        self._restart_timer.setSingleShot(True)
        self._restart_timer.timeout.connect(self._execute_screencast_restart)
        self._nav_generation = 0
        self._alpha_probe_count = 0
        self._alpha_confirmed = False
        self._screencast_receiver = None
        self._screencast_frame_seq = 0
        self._last_screencast_at = 0.0
        self._screencast_frame_since_nav = False
        self._pending_ack_sids = []
        self._next_ack_at = 0.0
        self._ack_timer = QTimer(self)
        self._ack_timer.setSingleShot(True)
        self._ack_timer.setTimerType(Qt.TimerType.PreciseTimer)
        self._ack_timer.timeout.connect(self._flush_screencast_ack)
        self._decode_executor: Optional[concurrent.futures.ThreadPoolExecutor] = None
        self._screencast_bridge = _ScreencastDecodeBridge(self)
        self._screencast_bridge.frame_decoded.connect(self._on_screencast_decoded)
        self._win32_styled = False
        self._latest_qimage: Optional[QImage] = None
        self.custom_css: str = ""

        root_layout = QVBoxLayout(self)
        root_layout.setContentsMargins(0, 0, 0, 0)
        root_layout.setSpacing(0)

        # Container Frame
        self.container = QFrame(self)
        self.container.setObjectName("dialogContainer")

        c_layout = QVBoxLayout(self.container)
        c_layout.setContentsMargins(0, 0, 0, 0)
        c_layout.setSpacing(0)

        # Title bar
        self.title_bar = QWidget(self.container)
        self.title_bar.setObjectName("dialogTitleBar")
        self.title_bar.setFixedHeight(32)
        self.title_bar.setMouseTracking(True)
        tb_layout = QHBoxLayout(self.title_bar)
        tb_layout.setContentsMargins(12, 0, 0, 0)
        tb_layout.setSpacing(8)

        self.title_lbl = QLabel(f"Interact: {name}")
        self.title_lbl.setObjectName("dialogTitle")
        tb_layout.addWidget(self.title_lbl)

        # Address bar
        self.addr_bar = QLineEdit(url)
        self.addr_bar.setObjectName("addressBar")
        self.addr_bar.setPlaceholderText("Enter URL and press Enter...")
        self.addr_bar.returnPressed.connect(self._navigate)
        tb_layout.addWidget(self.addr_bar, stretch=1)

        self.reload_btn = QPushButton("Reload")
        self.reload_btn.setObjectName("toolBtn")
        self.reload_btn.setAutoDefault(False)
        self.reload_btn.setDefault(False)
        self.reload_btn.clicked.connect(self._reload)
        tb_layout.addWidget(self.reload_btn)

        caption_font = QFont("Segoe Fluent Icons", 10)
        if not caption_font.exactMatch():
            caption_font = QFont("Segoe MDL2 Assets", 10)

        self.btn_minimize = QPushButton("\uE921")
        self.btn_minimize.setFont(caption_font)
        self.btn_minimize.setObjectName("titleBarBtn")
        self.btn_minimize.setAutoDefault(False)
        self.btn_minimize.setDefault(False)
        self.btn_minimize.setToolTip("Minimize (Hide)")
        self.btn_minimize.clicked.connect(self.hide_interact)
        tb_layout.addWidget(self.btn_minimize)

        self.btn_maximize = QPushButton("\uE922")
        self.btn_maximize.setFont(caption_font)
        self.btn_maximize.setObjectName("titleBarBtn")
        self.btn_maximize.setAutoDefault(False)
        self.btn_maximize.setDefault(False)
        self.btn_maximize.setToolTip("Maximize")
        self.btn_maximize.clicked.connect(self._toggle_maximize)
        tb_layout.addWidget(self.btn_maximize)

        self.btn_close = QPushButton("\uE8BB")
        self.btn_close.setFont(caption_font)
        self.btn_close.setObjectName("titleBarCloseBtn")
        self.btn_close.setAutoDefault(False)
        self.btn_close.setDefault(False)
        self.btn_close.setToolTip("Close")
        self.btn_close.clicked.connect(self.hide_interact)
        tb_layout.addWidget(self.btn_close)

        self.title_bar.mousePressEvent = self._title_bar_mouse_press
        self.title_bar.mouseDoubleClickEvent = self._title_bar_double_click
        c_layout.addWidget(self.title_bar)

        # Web view wrapper with 3px margins so border hit-testing is never intercepted by child HWND
        web_container = QWidget(self.container)
        web_layout = QVBoxLayout(web_container)
        web_layout.setContentsMargins(3, 0, 3, 0)
        web_layout.setSpacing(0)

        # Initialize Browser Engine (WebView2 with H.264 / AAC codecs or WebEngine fallback)
        self.web_view = None
        if HAS_WEBVIEW2:
            try:
                self.web_view = QtWebView2Widget(
                    url=url,
                    user_agent=(
                        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
                        "(KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36"
                    ),
                    transparent=True,
                    lazyload=False,
                    fullscreen_support=False,
                    parent=web_container,
                )
                self.engine_type = "webview2"
                self.web_view.bridge.initialization_done.connect(self._on_webview2_initialized)
            except Exception as e:
                print(f"[BrowserInteractDialog] WebView2 initialization failed: {e}, falling back to WebEngine.")
                self.web_view = None

        if self.web_view is None:
            # Fallback to Chromium WebEngine (lazy-loaded to avoid loading 154MB DLL unless needed)
            QWebEngineView, QWebEngineSettings, _, _PyCamWebEnginePage = _get_webengine_classes()
            self.engine_type = "webengine"
            self.web_view = QWebEngineView(web_container)
            page = _PyCamWebEnginePage(self._source_name, self.web_view)
            self.web_view.setPage(page)
            self.web_view.setAttribute(Qt.WA_TranslucentBackground, True)
            page.setBackgroundColor(Qt.transparent)

            # Configure media and web capability settings
            settings = self.web_view.settings()
            settings.setAttribute(QWebEngineSettings.WebAttribute.PlaybackRequiresUserGesture, False)
            settings.setAttribute(QWebEngineSettings.WebAttribute.AllowRunningInsecureContent, True)
            settings.setAttribute(QWebEngineSettings.WebAttribute.PluginsEnabled, True)
            settings.setAttribute(QWebEngineSettings.WebAttribute.FullScreenSupportEnabled, False)
            settings.setAttribute(QWebEngineSettings.WebAttribute.LocalStorageEnabled, True)
            settings.setAttribute(QWebEngineSettings.WebAttribute.JavascriptCanOpenWindows, True)
            settings.setAttribute(QWebEngineSettings.WebAttribute.JavascriptCanAccessClipboard, True)
            settings.setAttribute(QWebEngineSettings.WebAttribute.WebGLEnabled, True)
            settings.setAttribute(QWebEngineSettings.WebAttribute.Accelerated2dCanvasEnabled, True)

            # Set modern desktop Chrome user agent
            profile = page.profile()
            profile.setHttpUserAgent(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
                "(KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36"
            )

            self._install_webengine_audio_script()
            self.web_view.loadFinished.connect(self._on_webengine_load_finished)
            self.web_view.resize(width, height)
            self.web_view.setUrl(QUrl.fromUserInput(url) if url else QUrl("about:blank"))
            self.web_view.urlChanged.connect(self._on_url_changed)

        web_layout.addWidget(self.web_view)
        c_layout.addWidget(web_container, stretch=1)

        # Bottom status and size grip bar (OBS Studio Style)
        bottom_bar = QWidget(self.container)
        bottom_bar.setFixedHeight(20)
        bottom_bar.setStyleSheet("background-color: #0a0a0a; border-top: 1px solid #1a1a1a;")
        bb_layout = QHBoxLayout(bottom_bar)
        bb_layout.setContentsMargins(10, 0, 2, 0)
        bb_layout.setSpacing(6)

        self.status_lbl = QLabel(f"Source Canvas: {width} x {height} px")
        self.status_lbl.setStyleSheet("color: #666666; font-size: 10px; font-family: 'Times New Roman'; background: transparent;")
        bb_layout.addWidget(self.status_lbl)
        bb_layout.addStretch()

        size_grip = QSizeGrip(self)
        size_grip.setStyleSheet("width: 14px; height: 14px; margin: 0px; background: transparent;")
        bb_layout.addWidget(size_grip)

        c_layout.addWidget(bottom_bar)
        root_layout.addWidget(self.container)

        # Map offscreen and show so browser engine renders continuously
        self.setGeometry(-20000, -20000, dlg_w, dlg_h)
        self.show()

    def _on_webview2_initialized(self, success: bool, err: str):
        if self._disposed:
            return
        if not success:
            print(f"[BrowserInteractDialog] WebView2 init error: {err}")
            self._webview2_ready = False
            return
        self._webview2_ready = True
        self._webview2_init_at = time.monotonic()
        try:
            core = self.web_view._webview.CoreWebView2
            core.SourceChanged += self._on_webview2_source_changed
            core.DocumentTitleChanged += self._on_webview2_title_changed
            core.NavigationStarting += self._on_webview2_navigation_starting
            core.NavigationCompleted += self._on_webview2_navigation_completed
            core.PermissionRequested += self._on_webview2_permission_requested
            try:
                core.CallDevToolsProtocolMethodAsync(
                    "Browser.grantPermissions",
                    json.dumps({"permissions": ["audioCapture"]}),
                )
            except Exception as e:
                print(f"[BrowserInteractDialog] Browser.grantPermissions notice ({self._source_name}): {e}")
            self._install_webview2_audio_script(core)
            self._start_cdp_screencast(core)
            if self.custom_css:
                self.inject_css(self.custom_css)
            self._apply_audio_device()
        except Exception as e:
            print(f"[BrowserInteractDialog] Error attaching WebView2 event listeners: {e}")

    def _start_cdp_screencast(self, core):
        """Starts Chromium DevTools Protocol screencast with off-thread decoding and auto JPEG/PNG alpha switching."""
        try:
            if self._decode_executor is None:
                self._decode_executor = concurrent.futures.ThreadPoolExecutor(
                    max_workers=1,
                    thread_name_prefix="PyCamBrowserDec",
                )
            # Ensure WebView2 transparent canvas override persists across page navigations
            core.CallDevToolsProtocolMethodAsync(
                "Emulation.setDefaultBackgroundColorOverride",
                json.dumps({"color": {"r": 0, "g": 0, "b": 0, "a": 0}}),
            )
            receiver = core.GetDevToolsProtocolEventReceiver("Page.screencastFrame")
            receiver.DevToolsProtocolEventReceived += self._on_screencast_frame
            self._screencast_receiver = receiver
            self._screencast_format = "png"
            core.CallDevToolsProtocolMethodAsync(
                "Page.startScreencast",
                json.dumps({
                    "format": "png",
                    "everyNthFrame": 1,
                }),
            )
            self._screencast_active = True
            self._screencast_failed = False
        except Exception as e:
            print(f"[BrowserInteractDialog] CDP screencast unavailable, using fallback capture: {e}")
            self._screencast_active = False
            self._screencast_failed = True

    def _switch_screencast_format(self, target_format: str):
        """Stops active CDP screencast and schedules restart with target format ('jpeg' or 'png')."""
        if self._disposed or not self._webview2_ready or self._screencast_failed:
            return
        if self._screencast_format == target_format and not self._restart_timer.isActive():
            return
        try:
            webview = getattr(self.web_view, "_webview", None) if self.web_view else None
            if webview is None or webview.IsDisposed or webview.CoreWebView2 is None:
                return
            self._screencast_format = target_format
            self._pending_restart_format = target_format
            if not self._restart_timer.isActive():
                webview.CoreWebView2.CallDevToolsProtocolMethodAsync("Page.stopScreencast", "{}")
                self._restart_timer.start(40)
        except Exception:
            pass

    def _execute_screencast_restart(self):
        target_format = self._pending_restart_format
        self._pending_restart_format = None
        if self._disposed or not self._webview2_ready or not target_format:
            return
        try:
            wv = getattr(self.web_view, "_webview", None) if self.web_view else None
            if wv is None or wv.IsDisposed or wv.CoreWebView2 is None:
                return
            if target_format == "jpeg":
                params = {"format": "jpeg", "quality": 82, "everyNthFrame": 1}
            else:
                wv.CoreWebView2.CallDevToolsProtocolMethodAsync(
                    "Emulation.setDefaultBackgroundColorOverride",
                    json.dumps({"color": {"r": 0, "g": 0, "b": 0, "a": 0}}),
                )
                params = {"format": "png", "everyNthFrame": 1}
            wv.CoreWebView2.CallDevToolsProtocolMethodAsync("Page.startScreencast", json.dumps(params))
        except Exception:
            pass

    def _flush_screencast_ack(self):
        if not self._pending_ack_sids or self._disposed or not self._webview2_ready:
            self._pending_ack_sids.clear()
            return
        sid = self._pending_ack_sids.pop(0)
        try:
            webview = getattr(self.web_view, "_webview", None) if self.web_view else None
            if webview is not None and not webview.IsDisposed and webview.CoreWebView2 is not None:
                webview.CoreWebView2.CallDevToolsProtocolMethodAsync(
                    "Page.screencastFrameAck",
                    json.dumps({"sessionId": sid}),
                )
        except Exception:
            pass
        self._next_ack_at = time.perf_counter() + (1.0 / 30.0)
        if self._pending_ack_sids:
            self._ack_timer.start(33)

    def _screencast_decode_worker(self, nav_gen: int, json_str: str, check_alpha: bool, is_png: bool):
        if self._disposed:
            return
        sid = None
        qimg = None
        has_alpha = False
        try:
            data = json.loads(json_str)
            sid = data.get("sessionId")
            b64_data = data.get("data")
            if b64_data:
                raw = base64.b64decode(b64_data)
                decoded = QImage.fromData(raw)
                if not decoded.isNull():
                    if check_alpha and decoded.hasAlphaChannel():
                        rgba = decoded.convertToFormat(QImage.Format.Format_RGBA8888)
                        ptr = rgba.constBits()
                        arr = np.frombuffer(ptr, dtype=np.uint8).reshape(
                            (rgba.height(), rgba.bytesPerLine() // 4, 4)
                        )
                        has_alpha = bool(np.any(arr[:, : rgba.width(), 3] < 250))
                    if is_png and decoded.format() == QImage.Format.Format_ARGB32:
                        decoded = decoded.convertToFormat(QImage.Format.Format_ARGB32_Premultiplied)
                    qimg = decoded
        except Exception:
            pass
        try:
            self._screencast_bridge.frame_decoded.emit(nav_gen, sid, qimg, has_alpha)
        except RuntimeError:
            pass

    def _on_screencast_decoded(self, nav_gen: int, sid, qimg, has_alpha: bool):
        if self._disposed or not self._webview2_ready:
            return
        if qimg is not None and not qimg.isNull():
            self._latest_qimage = qimg
            self._screencast_frame_seq += 1
            self._last_screencast_at = time.monotonic()
            self._screencast_frame_since_nav = True

            # After page load settles, switch opaque webpages to fast JPEG (~10x smaller than PNG)
            if (
                nav_gen == self._nav_generation
                and self._screencast_format == "png"
                and not self._alpha_confirmed
                and self._nav_completed
                and (self._last_screencast_at - self._nav_done_at) >= 1.2
            ):
                if not has_alpha:
                    self._switch_screencast_format("jpeg")
                else:
                    self._alpha_probe_count += 1
                    if self._alpha_probe_count >= 2 and (self._last_screencast_at - self._nav_done_at) >= 2.8:
                        self._alpha_confirmed = True

        # Pace Chromium compositor acknowledgements to <=30 FPS cleanly
        if sid is not None:
            self._pending_ack_sids.append(sid)
            if not self._ack_timer.isActive():
                wait_ms = int(max(0.0, (self._next_ack_at - time.perf_counter()) * 1000.0))
                if wait_ms <= 1:
                    self._flush_screencast_ack()
                else:
                    self._ack_timer.start(wait_ms)

    def _on_screencast_frame(self, sender, args):
        if self._disposed or not self._webview2_ready or self._decode_executor is None:
            return
        try:
            json_str = args.ParameterObjectAsJson
            if not json_str:
                return
            nav_gen = self._nav_generation
            is_png = (self._screencast_format == "png")
            check_alpha = bool(
                is_png
                and not self._alpha_confirmed
                and self._nav_completed
                and (time.monotonic() - self._nav_done_at) >= 1.2
            )
            self._decode_executor.submit(
                self._screencast_decode_worker, nav_gen, json_str, check_alpha, is_png
            )
        except Exception:
            pass

    def _on_webview2_navigation_starting(self, sender, args):
        if self._disposed:
            return
        self._nav_generation += 1
        self._nav_completed = False
        self._screencast_frame_since_nav = False
        self._fallback_captured_for_nav = False
        self._alpha_probe_count = 0
        self._alpha_confirmed = False
        if self._screencast_active and not self._screencast_failed and (self._screencast_format != "png" or self._restart_timer.isActive()):
            self._switch_screencast_format("png")

    def _on_webview2_navigation_completed(self, sender, args):
        if self._disposed:
            return
        self._nav_completed = True
        self._nav_done_at = time.monotonic()
        self._screencast_frame_since_nav = False
        if self.custom_css:
            self.inject_css(self.custom_css)
        self._apply_audio_device()

    def _on_webview2_permission_requested(self, sender, args):
        if self._disposed:
            return
        try:
            from qtwebview2 import _dotnet_bridge as dotnet
            kind = args.PermissionKind
            perm_enum = dotnet.Core.CoreWebView2PermissionKind
            if kind in (perm_enum.Microphone, perm_enum.Autoplay):
                args.State = dotnet.Core.CoreWebView2PermissionState.Allow
                args.Handled = True
        except Exception:
            pass

    def _on_webengine_load_finished(self, ok: bool):
        if self._disposed:
            return
        self._apply_audio_device()

    def _on_webview2_source_changed(self, sender, args):
        if self._disposed:
            return
        try:
            uri_str = str(sender.Source)
            if uri_str and not self.addr_bar.hasFocus():
                self.addr_bar.setText(uri_str)
            self.url_navigated.emit(uri_str)
        except Exception:
            pass

    def _on_webview2_title_changed(self, sender, args):
        if self._disposed:
            return
        try:
            t = str(sender.DocumentTitle)
            if t and hasattr(self, "title_lbl"):
                self.title_lbl.setText(f"Interact: {t}")
        except Exception:
            pass

    def inject_css(self, css: str):
        """Injects custom CSS (e.g. sleek dark scrollbars) into the web document."""
        self.custom_css = css
        if self._disposed or not css or not self.web_view:
            return

        cleaned_css = (
            css.replace("overflow: hidden;", "")
            .replace("overflow: hidden", "")
            .replace("overflow:hidden;", "")
            .replace("overflow:hidden", "")
            .strip()
        )
        if not cleaned_css:
            return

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
        if self.engine_type == "webview2":
            self.web_view.evaluate_js(js)
        elif hasattr(self.web_view, "page"):
            self.web_view.page().runJavaScript(js)

    def _reset_capture_task(self):
        self._capture_in_flight = False
        self._capture_started_at = 0.0
        self._capture_task = None
        if self._capture_stream is not None:
            try:
                self._capture_stream.Dispose()
            except Exception:
                pass
            self._capture_stream = None

    def request_frame_capture(self) -> Optional[QImage]:
        """Non-blocking frame capture directly from Chromium compositor."""
        if self._disposed:
            return self._latest_qimage

        if self.engine_type != "webview2":
            try:
                if self.web_view:
                    pix = self.web_view.grab()
                    if not pix.isNull():
                        self._latest_qimage = pix.toImage()
                        return self._latest_qimage
            except Exception:
                pass
            return self._latest_qimage

        if not self._webview2_ready or not self.web_view:
            return self._latest_qimage

        webview = getattr(self.web_view, "_webview", None)
        if webview is None:
            return self._latest_qimage
        try:
            if webview.IsDisposed:
                return self._latest_qimage
            core = webview.CoreWebView2
        except Exception:
            return self._latest_qimage
        if core is None:
            return self._latest_qimage

        now = time.monotonic()

        # Check if a fallback CapturePreviewAsync task is in-flight
        if self._capture_in_flight:
            task = self._capture_task
            if task is not None and task.IsCompleted:
                try:
                    is_ok = (not getattr(task, "IsFaulted", False)) and (not getattr(task, "IsCanceled", False))
                    if is_ok and self._capture_stream is not None:
                        raw_bytes = bytes(self._capture_stream.ToArray())
                        if raw_bytes:
                            qimg = QImage.fromData(raw_bytes)
                            if not qimg.isNull():
                                self._latest_qimage = qimg
                                self._screencast_frame_seq += 1
                                self._fallback_captured_for_nav = True
                except Exception:
                    pass
                finally:
                    self._reset_capture_task()
                return self._latest_qimage

            # Timeout guard: never let WaitingForActivation / DWM transition hangs lock capture
            if (now - self._capture_started_at) >= 1.0:
                self._reset_capture_task()
            else:
                return self._latest_qimage

        # Primary path: CDP Page.startScreencast pushes frames in memory with zero blocking calls
        if self._screencast_active and not self._screencast_failed:
            if self._screencast_frame_since_nav or self._fallback_captured_for_nav:
                return self._latest_qimage
            if not self._nav_completed and (now - self._webview2_init_at) < 1.5:
                return self._latest_qimage
            if self._nav_completed and (now - self._nav_done_at) < 0.8:
                return self._latest_qimage

        # Fallback path: hardened CapturePreviewAsync after navigation/layout settles
        if not self._nav_completed and (now - self._webview2_init_at) < 1.5:
            return self._latest_qimage
        if (now - self._last_fallback_capture_at) < (0.04 if self._screencast_failed else 0.25):
            return self._latest_qimage
        self._last_fallback_capture_at = now

        try:
            from qtwebview2 import _dotnet_bridge as dotnet
            try:
                dotnet.System_.Threading.SynchronizationContext.SetSynchronizationContext(None)
            except Exception:
                pass
            self._capture_stream = dotnet.System_.IO.MemoryStream()
            format_png = dotnet.Core.CoreWebView2CapturePreviewImageFormat.Png
            self._capture_task = core.CapturePreviewAsync(
                format_png, self._capture_stream
            )
            self._capture_started_at = now
            self._capture_in_flight = True
        except Exception:
            self._reset_capture_task()

        return self._latest_qimage

    def _build_audio_shim_js(self) -> str:
        """Builds the persistent Chromium audio sink router JS shim for the configured device."""
        return _AUDIO_ROUTER_SHIM_TEMPLATE.replace("__TARGET_JSON__", json.dumps(self._audio_device_name))

    def _install_webview2_audio_script(self, core):
        """Registers or refreshes the persistent DocumentCreated audio router script in CoreWebView2."""
        if self._disposed or core is None:
            return
        try:
            if self._webview2_audio_script_task is not None and self._webview2_audio_script_task.IsCompleted:
                if not getattr(self._webview2_audio_script_task, "IsFaulted", False) and not getattr(self._webview2_audio_script_task, "IsCanceled", False):
                    self._webview2_audio_script_id = str(self._webview2_audio_script_task.Result or "")
                self._webview2_audio_script_task = None
            if self._webview2_audio_script_id:
                try:
                    core.RemoveScriptToExecuteOnDocumentCreated(self._webview2_audio_script_id)
                except Exception:
                    pass
                self._webview2_audio_script_id = None
            self._webview2_audio_script_task = core.AddScriptToExecuteOnDocumentCreatedAsync(
                self._build_audio_shim_js()
            )
        except Exception as e:
            print(f"[BrowserInteractDialog] WebView2 audio script registration notice ({self._source_name}): {e}")

    def _install_webengine_audio_script(self):
        """Registers or refreshes the persistent DocumentCreation QWebEngineScript audio router."""
        if self._disposed or self.engine_type != "webengine" or not self.web_view:
            return
        try:
            _, _, QWebEngineScript, _ = _get_webengine_classes()
            scripts = self.web_view.page().scripts()
            for existing in scripts.find("pycam-audio-router"):
                scripts.remove(existing)
            script = QWebEngineScript()
            script.setName("pycam-audio-router")
            script.setInjectionPoint(QWebEngineScript.InjectionPoint.DocumentCreation)
            script.setRunsOnSubFrames(True)
            script.setWorldId(QWebEngineScript.ScriptWorldId.MainWorld)
            script.setSourceCode(self._build_audio_shim_js())
            scripts.insert(script)
        except Exception as e:
            print(f"[BrowserInteractDialog] WebEngine audio script registration notice ({self._source_name}): {e}")

    def _on_webview2_audio_apply_result(self, res: dict):
        if self._disposed or not isinstance(res, dict):
            return
        if not res.get("success", False):
            err = res.get("error") or "unknown JS evaluation error"
            print(f"[BrowserInteractDialog] Audio routing notice ({self._source_name}): {err}")
            return
        payload = res.get("result")
        if isinstance(payload, dict) and payload.get("notice"):
            print(f"[BrowserInteractDialog] Audio routing notice ({self._source_name}): {payload['notice']}")

    def _apply_audio_device(self):
        """Applies the configured audio output sink to all current/future media elements and AudioContexts."""
        if self._disposed or not self.web_view:
            return
        target_json = json.dumps(self._audio_device_name)
        shim_js = self._build_audio_shim_js()
        if self.engine_type == "webview2":
            if not self._webview2_ready:
                return
            js = f"{shim_js}\nreturn await window.__pycamAudioRouter.setTarget({target_json});"
            self.web_view.evaluate_js(js, self._on_webview2_audio_apply_result)
        elif hasattr(self.web_view, "page"):
            js = f"{shim_js}\nwindow.__pycamAudioRouter.setTarget({target_json});"
            self.web_view.page().runJavaScript(js)

    def set_audio_device(self, device):
        """Routes browser audio output to the specified QAudioDevice or device description string."""
        self._audio_device_name = _normalize_audio_device_name(device)
        if self._disposed or not self.web_view:
            return
        if self.engine_type == "webview2":
            if self._webview2_ready:
                try:
                    webview = getattr(self.web_view, "_webview", None)
                    if webview is not None and not webview.IsDisposed and webview.CoreWebView2 is not None:
                        self._install_webview2_audio_script(webview.CoreWebView2)
                except Exception:
                    pass
                self._apply_audio_device()
        else:
            self._install_webengine_audio_script()
            self._apply_audio_device()

    def set_muted(self, muted: bool):
        """Mutes or unmutes browser audio."""
        if self.engine_type == "webview2":
            try:
                if self.web_view and self.web_view._webview and self.web_view._webview.CoreWebView2:
                    self.web_view._webview.CoreWebView2.IsMuted = muted
            except Exception:
                pass
        elif self.web_view and hasattr(self.web_view, "page") and hasattr(self.web_view.page(), "setAudioMuted"):
            self.web_view.page().setAudioMuted(muted)

    def show_interact(self):
        """Brings the live interaction window onto the screen in front of the user."""
        self.is_open = True
        if hasattr(self, "_user_geom") and self._user_geom and self._user_geom.x() > -10000:
            self.setGeometry(self._user_geom)
        else:
            from PySide6.QtWidgets import QApplication
            active_win = QApplication.activeWindow()
            if active_win and active_win != self:
                p_geom = active_win.geometry()
                x = p_geom.x() + max(30, (p_geom.width() - self.width()) // 2)
                y = p_geom.y() + max(40, (p_geom.height() - self.height()) // 2)
                self.move(x, y)
            elif self.parent():
                p_geom = self.parent().geometry()
                x = p_geom.x() + max(30, (p_geom.width() - self.width()) // 2)
                y = p_geom.y() + max(40, (p_geom.height() - self.height()) // 2)
                self.move(x, y)
            else:
                self.move(100, 100)

        if getattr(self, "_was_maximized", False):
            self.showMaximized()
        else:
            self.showNormal()

        self._apply_win32_window_styles()
        self.raise_()
        self.activateWindow()
        if self.web_view:
            self.web_view.setFocus()

    def hide_interact(self):
        """Moves window back offscreen so browser keeps rendering continuously."""
        if self.is_open:
            self._was_maximized = self.isMaximized()
            if not self.isMaximized():
                self._user_geom = self.geometry()
        self.is_open = False
        if self.isMaximized():
            self.showNormal()
        self.move(-20000, -20000)

    def showEvent(self, event):
        super().showEvent(event)
        self._apply_win32_window_styles()

    def _apply_win32_window_styles(self):
        """Applies native Win32 window styles and DWM frame extension for full Windows 11 Snap support and drop shadow."""
        if sys.platform != "win32":
            return
        try:
            hwnd = int(self.winId())
            required_bits = (WS_THICKFRAME | WS_CAPTION | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU)
            style = user32.GetWindowLongW(hwnd, GWL_STYLE)
            if self._win32_styled and (style & required_bits) == required_bits:
                return
            style |= required_bits
            user32.SetWindowLongW(hwnd, GWL_STYLE, style)

            margins = MARGINS(1, 1, 1, 1)
            dwmapi.DwmExtendFrameIntoClientArea(hwnd, ctypes.byref(margins))

            SWP_FRAMECHANGED = 0x0020
            SWP_NOMOVE = 0x0002
            SWP_NOSIZE = 0x0001
            SWP_NOZORDER = 0x0004
            user32.SetWindowPos(hwnd, 0, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER)
            self._win32_styled = True
        except Exception:
            pass

    def _set_max_btn_hover(self, is_hover: bool):
        if not hasattr(self, "btn_maximize") or self.btn_maximize is None:
            return
        if self.btn_maximize.property("hover") != is_hover:
            self.btn_maximize.setProperty("hover", is_hover)
            self.btn_maximize.style().unpolish(self.btn_maximize)
            self.btn_maximize.style().polish(self.btn_maximize)
            self.btn_maximize.update()

    def _set_max_btn_pressed(self, is_pressed: bool):
        if not hasattr(self, "btn_maximize") or self.btn_maximize is None:
            return
        if self.btn_maximize.property("pressed") != is_pressed:
            self.btn_maximize.setProperty("pressed", is_pressed)
            self.btn_maximize.style().unpolish(self.btn_maximize)
            self.btn_maximize.style().polish(self.btn_maximize)
            self.btn_maximize.update()

    def _set_close_btn_hover(self, is_hover: bool):
        if not hasattr(self, "btn_close") or self.btn_close is None:
            return
        if self.btn_close.property("hover") != is_hover:
            self.btn_close.setProperty("hover", is_hover)
            self.btn_close.style().unpolish(self.btn_close)
            self.btn_close.style().polish(self.btn_close)
            self.btn_close.update()

    def _set_close_btn_pressed(self, is_pressed: bool):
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

    def changeEvent(self, event):
        if event.type() == QEvent.WindowStateChange:
            if hasattr(self, "btn_maximize"):
                if self.isMaximized():
                    self.btn_maximize.setText("\uE923")
                    self.btn_maximize.setToolTip("Restore")
                else:
                    self.btn_maximize.setText("\uE922")
                    self.btn_maximize.setToolTip("Maximize")
        super().changeEvent(event)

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
            dpr = self.devicePixelRatio()
            lx = pt.x / dpr
            ly = pt.y / dpr
            w = self.width()
            h = self.height()
            b = self.BORDER_WIDTH

            # 1. Custom Title Bar Area & Caption Buttons
            if hasattr(self, "title_bar") and ly < self.title_bar.height():
                tb_pos = self.title_bar.mapFrom(self, QPoint(int(lx), int(ly)))

                # Interactive title bar widgets (address bar, reload button) take priority
                if hasattr(self, "addr_bar") and self.addr_bar.geometry().contains(tb_pos):
                    self._set_max_btn_hover(False)
                    self._set_close_btn_hover(False)
                    return True, HTCLIENT

                if hasattr(self, "reload_btn") and self.reload_btn.geometry().contains(tb_pos):
                    self._set_max_btn_hover(False)
                    self._set_close_btn_hover(False)
                    return True, HTCLIENT

                # Close Button Zone
                btn_close_w = self.btn_close.width() if hasattr(self, "btn_close") else 44
                if hasattr(self, "btn_close") and (self.btn_close.geometry().contains(tb_pos) or lx >= w - btn_close_w):
                    self._set_max_btn_hover(False)
                    self._set_close_btn_hover(True)
                    return True, HTCLIENT

                # Maximize Button Zone (HTMAXBUTTON enables Win11 Snap Layouts flyout)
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
                    if lx >= w - b:
                        return True, HTTOPRIGHT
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
                    self.hide_interact()
                return True, 0

        elif msg.message in (0x02A0, 0x02A2):  # WM_MOUSELEAVE, WM_NCMOUSELEAVE
            self._set_max_btn_hover(False)
            self._set_max_btn_pressed(False)
            self._set_close_btn_hover(False)
            self._set_close_btn_pressed(False)
            return True, 0

        return super().nativeEvent(eventType, message)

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

    def _on_url_changed(self, u: QUrl):
        url_str = u.toString()
        if not self.addr_bar.hasFocus():
            self.addr_bar.setText(url_str)
        host = u.host()
        if host and hasattr(self, "title_lbl"):
            self.title_lbl.setText(f"Interact: {host}")
        self.url_navigated.emit(url_str)

    def keyPressEvent(self, event):
        if event.key() in (Qt.Key_Return, Qt.Key_Enter):
            if self.addr_bar.hasFocus():
                self._navigate()
                event.accept()
                return
        elif event.key() == Qt.Key_Escape:
            if self.engine_type == "webview2" and self._webview2_ready:
                try:
                    if self.web_view._webview.CoreWebView2.ContainsFullScreenElement:
                        self.web_view.evaluate_js("if (document.fullscreenElement) document.exitFullscreen();")
                        event.accept()
                        return
                except Exception:
                    pass
            self.hide_interact()
            event.accept()
            return
        super().keyPressEvent(event)

    def closeEvent(self, event):
        event.ignore()
        self.hide_interact()

    def _toggle_maximize(self):
        """Toggles between maximized and restored window states."""
        if self.isMaximized():
            self.showNormal()
            if hasattr(self, "btn_maximize"):
                self.btn_maximize.setText("\uE922")
                self.btn_maximize.setToolTip("Maximize")
        else:
            self.showMaximized()
            if hasattr(self, "btn_maximize"):
                self.btn_maximize.setText("\uE923")
                self.btn_maximize.setToolTip("Restore")

    def _navigate(self):
        raw_text = self.addr_bar.text().strip()
        if not raw_text:
            return
        if not (raw_text.startswith("http://") or raw_text.startswith("https://") or raw_text.startswith("file:///") or raw_text.startswith("about:")):
            url_str = f"https://{raw_text}"
        else:
            url_str = raw_text

        self.addr_bar.setText(url_str)
        if self.engine_type == "webview2":
            self.web_view.load_url(url_str)
        else:
            qurl = QUrl.fromUserInput(url_str)
            if qurl.isValid():
                self.web_view.load(qurl)
        self.web_view.setFocus()
        self.url_navigated.emit(url_str)

    def _reload(self):
        self.web_view.reload()

    def destroy_dialog(self):
        """Completely disposes browser resources on scene item removal."""
        self._disposed = True
        self._webview2_ready = False
        self._screencast_active = False
        self._pending_ack_sids.clear()
        self._pending_restart_format = None
        if hasattr(self, "_restart_timer") and self._restart_timer.isActive():
            self._restart_timer.stop()
        if hasattr(self, "_ack_timer") and self._ack_timer.isActive():
            self._ack_timer.stop()
        if getattr(self, "_decode_executor", None) is not None:
            try:
                self._decode_executor.shutdown(wait=False, cancel_futures=True)
            except Exception:
                pass
            self._decode_executor = None
        self._reset_capture_task()
        if self.engine_type == "webview2" and self.web_view:
            try:
                webview = getattr(self.web_view, "_webview", None)
                if webview is not None and not webview.IsDisposed and webview.CoreWebView2 is not None:
                    try:
                        webview.CoreWebView2.CallDevToolsProtocolMethodAsync("Page.stopScreencast", "{}")
                    except Exception:
                        pass
                    try:
                        webview.CoreWebView2.PermissionRequested -= self._on_webview2_permission_requested
                    except Exception:
                        pass
                    if self._screencast_receiver is not None:
                        try:
                            self._screencast_receiver.DevToolsProtocolEventReceived -= self._on_screencast_frame
                        except Exception:
                            pass
            except Exception:
                pass
            self._screencast_receiver = None
        self.hide()
        if self.web_view:
            try:
                self.web_view.close()
                if self.engine_type != "webview2":
                    self.web_view.deleteLater()
            except Exception:
                pass
        self.deleteLater()

