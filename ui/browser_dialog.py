"""
Browser Source Properties & Live Interaction Windows
Engineered for Decoy Virtual Camera Studio.
Mirrors OBS Studio's browser source architecture:
- Dedicated Chromium WebEngine embedding
- Alpha-channel transparency support
- Live 'Interact' modal for clicking, scrolling, and authenticating in real-time
- Pure black monochrome aesthetic (#000000)
"""

import os
# Ensure background and offscreen WebEngine views are never throttled by Chromium, and media autoplay works
if "QTWEBENGINE_CHROMIUM_FLAGS" not in os.environ:
    os.environ["QTWEBENGINE_CHROMIUM_FLAGS"] = (
        "--disable-backgrounding-occluded-windows "
        "--disable-renderer-backgrounding "
        "--disable-background-timer-throttling "
        "--disable-features=CalculateNativeWinOcclusion "
        "--autoplay-policy=no-user-gesture-required"
    )

from typing import Optional
from PySide6.QtCore import Qt, QUrl, Signal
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
from PySide6.QtWebEngineWidgets import QWebEngineView
from PySide6.QtWebEngineCore import QWebEngineSettings

from ui.icon_provider import get_icon

HAS_WEBVIEW2 = False
try:
    from qtwebview2 import QtWebView2Widget
    from qtwebview2 import _dotnet_bridge as dotnet
    HAS_WEBVIEW2 = True
except Exception:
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


class BrowserInteractDialog(QDialog):
    """OBS-Style Live Interaction Window allowing direct clicks and typing on the active browser layer.
    Powered by Microsoft Edge WebView2 (Chromium with full H.264/AAC hardware codecs)
    with seamless fallback to QWebEngineView.
    """
    url_navigated = Signal(str)

    def __init__(self, name: str, url: str, width: int, height: int, parent=None):
        super().__init__(parent)
        self.setWindowTitle(f"Interact - {name}")
        self.setAttribute(Qt.WA_TranslucentBackground, True)
        self.setWindowFlags(Qt.Tool | Qt.FramelessWindowHint)

        dlg_w = min(960, max(640, int(width * 0.65))) if width else 840
        dlg_h = min(620, max(420, int(height * 0.65) + 38)) if height else 520
        self.setMinimumSize(420, 280)
        self.resize(dlg_w, dlg_h)

        self.setStyleSheet(
            """
            QFrame#dialogContainer {
                background-color: #141414;
                border: 1px solid #3a3a3a;
                border-radius: 8px;
            }
            QWidget#dialogTitleBar {
                background-color: #1c1c1c;
                border-bottom: 1px solid #2a2a2a;
                border-top-left-radius: 7px;
                border-top-right-radius: 7px;
            }
            QLabel#dialogTitle {
                font-family: "Times New Roman";
                font-size: 12px;
                font-weight: bold;
                color: #ffffff;
            }
            QLineEdit#addressBar {
                background-color: #0c0c0c;
                border: 1px solid #2e2e2e;
                border-radius: 4px;
                color: #e0e0e0;
                padding: 4px 10px;
                font-family: "Times New Roman";
                font-size: 11px;
            }
            QLineEdit#addressBar:focus {
                border: 1px solid #555555;
            }
            QPushButton#toolBtn {
                background-color: #242424;
                border: 1px solid #363636;
                border-radius: 4px;
                color: #ffffff;
                padding: 4px 12px;
                font-family: "Times New Roman";
                font-size: 11px;
                font-weight: bold;
            }
            QPushButton#toolBtn:hover {
                background-color: #303030;
                border-color: #4a4a4a;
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
                border-top-right-radius: 7px;
                color: #cccccc;
                font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets";
                font-size: 10px;
                min-width: 38px;
                max-width: 38px;
                min-height: 38px;
                max-height: 38px;
                padding: 0;
                margin: 0;
            }
            QPushButton#dialogCloseBtn:hover {
                background-color: #e81123;
                color: #ffffff;
            }
            """
        )

        self.is_open = False
        self.engine_type = "webengine"
        self._webview2_ready = False
        self._capture_in_flight = False
        self._capture_task = None
        self._capture_stream = None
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
        title_bar = QWidget()
        title_bar.setObjectName("dialogTitleBar")
        title_bar.setFixedHeight(38)
        tb_layout = QHBoxLayout(title_bar)
        tb_layout.setContentsMargins(14, 0, 0, 0)
        tb_layout.setSpacing(10)

        self.title_lbl = QLabel(f"Interact: {name}")
        self.title_lbl.setObjectName("dialogTitle")
        tb_layout.addWidget(self.title_lbl)

        # Address bar
        self.addr_bar = QLineEdit(url)
        self.addr_bar.setObjectName("addressBar")
        self.addr_bar.setPlaceholderText("Enter URL and press Enter...")
        self.addr_bar.returnPressed.connect(self._navigate)
        tb_layout.addWidget(self.addr_bar, stretch=1)

        reload_btn = QPushButton("Reload")
        reload_btn.setObjectName("toolBtn")
        reload_btn.setAutoDefault(False)
        reload_btn.setDefault(False)
        reload_btn.clicked.connect(self._reload)
        tb_layout.addWidget(reload_btn)

        self.max_btn = QPushButton("\uE922")
        self.max_btn.setObjectName("dialogToolBtn")
        self.max_btn.setAutoDefault(False)
        self.max_btn.setDefault(False)
        self.max_btn.setToolTip("Maximize / Restore")
        self.max_btn.clicked.connect(self._toggle_maximize)
        tb_layout.addWidget(self.max_btn)

        close_btn = QPushButton("\uE8BB")
        close_btn.setObjectName("dialogCloseBtn")
        close_btn.setAutoDefault(False)
        close_btn.setDefault(False)
        close_btn.setToolTip("Close interaction window")
        close_btn.clicked.connect(self.hide_interact)
        tb_layout.addWidget(close_btn)

        c_layout.addWidget(title_bar)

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
                    parent=self.container,
                )
                self.engine_type = "webview2"
                self.web_view.bridge.initialization_done.connect(self._on_webview2_initialized)
            except Exception as e:
                print(f"[BrowserInteractDialog] WebView2 initialization failed: {e}, falling back to WebEngine.")
                self.web_view = None

        if self.web_view is None:
            # Fallback to Chromium WebEngine
            self.engine_type = "webengine"
            self.web_view = QWebEngineView(self.container)
            self.web_view.setAttribute(Qt.WA_TranslucentBackground, True)
            self.web_view.page().setBackgroundColor(Qt.transparent)

            # Configure media and web capability settings
            settings = self.web_view.settings()
            settings.setAttribute(QWebEngineSettings.WebAttribute.PlaybackRequiresUserGesture, False)
            settings.setAttribute(QWebEngineSettings.WebAttribute.AllowRunningInsecureContent, True)
            settings.setAttribute(QWebEngineSettings.WebAttribute.PluginsEnabled, True)
            settings.setAttribute(QWebEngineSettings.WebAttribute.FullScreenSupportEnabled, True)
            settings.setAttribute(QWebEngineSettings.WebAttribute.LocalStorageEnabled, True)
            settings.setAttribute(QWebEngineSettings.WebAttribute.JavascriptCanOpenWindows, True)
            settings.setAttribute(QWebEngineSettings.WebAttribute.JavascriptCanAccessClipboard, True)
            settings.setAttribute(QWebEngineSettings.WebAttribute.WebGLEnabled, True)
            settings.setAttribute(QWebEngineSettings.WebAttribute.Accelerated2dCanvasEnabled, True)

            # Set modern desktop Chrome user agent
            profile = self.web_view.page().profile()
            profile.setHttpUserAgent(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
                "(KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36"
            )

            self.web_view.resize(width, height)
            self.web_view.setUrl(QUrl.fromUserInput(url) if url else QUrl("about:blank"))
            self.web_view.urlChanged.connect(self._on_url_changed)

        c_layout.addWidget(self.web_view, stretch=1)

        # Bottom status and size grip bar (OBS Studio Style)
        bottom_bar = QWidget()
        bottom_bar.setFixedHeight(20)
        bottom_bar.setStyleSheet("background-color: #121212; border-top: 1px solid #1f1f1f; border-bottom-left-radius: 7px; border-bottom-right-radius: 7px;")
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
        if not success:
            print(f"[BrowserInteractDialog] WebView2 init error: {err}")
            return
        self._webview2_ready = True
        try:
            core = self.web_view._webview.CoreWebView2
            core.SourceChanged += self._on_webview2_source_changed
            core.DocumentTitleChanged += self._on_webview2_title_changed
            if self.custom_css:
                self.inject_css(self.custom_css)
        except Exception as e:
            print(f"[BrowserInteractDialog] Error attaching WebView2 event listeners: {e}")

    def _on_webview2_source_changed(self, sender, args):
        try:
            uri_str = str(sender.Source)
            if uri_str and not self.addr_bar.hasFocus():
                self.addr_bar.setText(uri_str)
            self.url_navigated.emit(uri_str)
        except Exception:
            pass

    def _on_webview2_title_changed(self, sender, args):
        try:
            t = str(sender.DocumentTitle)
            if t and hasattr(self, "title_lbl"):
                self.title_lbl.setText(f"Interact: {t}")
        except Exception:
            pass

    def inject_css(self, css: str):
        """Injects custom CSS (e.g. sleek dark scrollbars) into the web document."""
        self.custom_css = css
        if not css or not self.web_view:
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

        import json
        escaped_css = json.dumps(cleaned_css)
        js = f"""
        (function() {{
            var style = document.getElementById('decoy-custom-css');
            if (!style) {{
                style = document.createElement('style');
                style.id = 'decoy-custom-css';
                (document.head || document.documentElement).appendChild(style);
            }}
            style.textContent = {escaped_css};
        }})();
        """
        if self.engine_type == "webview2":
            self.web_view.evaluate_js(js)
        elif hasattr(self.web_view, "page"):
            self.web_view.page().runJavaScript(js)

    def request_frame_capture(self) -> Optional[QImage]:
        """Non-blocking frame capture directly from Chromium compositor."""
        if self.engine_type != "webview2":
            try:
                pix = self.web_view.grab()
                if not pix.isNull():
                    return pix.toImage()
            except Exception:
                pass
            return None

        if not self._webview2_ready or not self.web_view or not self.web_view._webview:
            return self._latest_qimage

        # Check if an asynchronous capture is already in-flight
        if self._capture_in_flight:
            if self._capture_task and self._capture_task.IsCompleted:
                try:
                    raw_bytes = bytes(self._capture_stream.ToArray())
                    qimg = QImage.fromData(raw_bytes)
                    if not qimg.isNull():
                        self._latest_qimage = qimg
                except Exception:
                    pass
                finally:
                    self._capture_in_flight = False
                    self._capture_stream = None
                    self._capture_task = None
            return self._latest_qimage

        # Launch new asynchronous capture
        try:
            from qtwebview2 import _dotnet_bridge as dotnet
            self._capture_stream = dotnet.System_.IO.MemoryStream()
            format_png = dotnet.Core.CoreWebView2CapturePreviewImageFormat.Png
            self._capture_task = self.web_view._webview.CoreWebView2.CapturePreviewAsync(
                format_png, self._capture_stream
            )
            self._capture_in_flight = True
        except Exception:
            self._capture_in_flight = False

        return self._latest_qimage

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
        parent = self.parent()
        if parent:
            p_geom = parent.geometry()
            x = p_geom.x() + max(30, (p_geom.width() - self.width()) // 2)
            y = p_geom.y() + max(40, (p_geom.height() - self.height()) // 2)
            self.move(x, y)
        else:
            self.move(100, 100)
        self.raise_()
        self.activateWindow()
        self.web_view.setFocus()

    def hide_interact(self):
        """Moves window back offscreen so browser keeps rendering continuously."""
        self.is_open = False
        self.move(-20000, -20000)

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
            self.hide_interact()
            event.accept()
            return
        super().keyPressEvent(event)

    def closeEvent(self, event):
        event.ignore()
        self.hide_interact()

    def mousePressEvent(self, event):
        if event.button() == Qt.LeftButton and event.position().y() <= 38:
            if self.windowHandle():
                self.windowHandle().startSystemMove()
        super().mousePressEvent(event)

    def mouseDoubleClickEvent(self, event):
        if event.button() == Qt.LeftButton and event.position().y() <= 38:
            self._toggle_maximize()
            event.accept()
            return
        super().mouseDoubleClickEvent(event)

    def _toggle_maximize(self):
        """Toggles between maximized and restored window states."""
        if self.isMaximized():
            self.showNormal()
            if hasattr(self, "max_btn"):
                self.max_btn.setText("\uE922")
        else:
            self.showMaximized()
            if hasattr(self, "max_btn"):
                self.max_btn.setText("\uE923")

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
        self.hide()
        if self.engine_type == "webview2" and self.web_view:
            try:
                self.web_view.close()
            except Exception:
                pass
        self.deleteLater()

