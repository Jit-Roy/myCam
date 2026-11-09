"""
Browser Source Properties & Live Interaction Windows
Engineered for Decoy Virtual Camera Studio.
Mirrors OBS Studio's browser source architecture:
- Dedicated Chromium WebEngine embedding
- Alpha-channel transparency support
- Live 'Interact' modal for clicking, scrolling, and authenticating in real-time
- Pure black monochrome aesthetic (#000000)
"""

from typing import Optional
from PySide6.QtCore import Qt, QUrl, Signal
from PySide6.QtGui import QFont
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
)
from PySide6.QtWebEngineWidgets import QWebEngineView

from ui.icon_provider import get_icon

DEFAULT_CSS = "body { background-color: rgba(0, 0, 0, 0); margin: 0px auto; overflow: hidden; }"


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
        layout.addWidget(QLabel("Custom CSS (Alpha Transparency):"))
        self.css_edit = QPlainTextEdit(initial_css)
        self.css_edit.setFixedHeight(75)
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
    """OBS-Style Live Interaction Window allowing direct clicks and typing on the active browser layer."""

    def __init__(self, name: str, url: str, width: int, height: int, parent=None):
        super().__init__(parent)
        self.setWindowTitle(f"Interact - {name}")
        self.setMinimumSize(max(400, min(1280, width)), max(300, min(800, height)))
        self.resize(max(400, min(1280, width)), max(300, min(800, height)))
        self.setWindowFlags(Qt.Tool | Qt.FramelessWindowHint)
        self.setStyleSheet(
            """
            QDialog {
                background-color: #000000;
                border: 1px solid #1c1c1c;
                color: #ffffff;
            }
            QWidget#dialogTitleBar {
                background-color: #000000;
                border-bottom: 1px solid #181818;
            }
            QLabel#dialogTitle {
                font-family: "Times New Roman";
                font-size: 12px;
                font-weight: bold;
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
            QPushButton#toolBtn {
                background-color: #111111;
                border: 1px solid #222222;
                border-radius: 3px;
                color: #ffffff;
                padding: 3px 8px;
                font-family: "Times New Roman";
                font-size: 11px;
            }
            QPushButton#toolBtn:hover {
                background-color: #1e1e1e;
            }
            QLineEdit#addressBar {
                background-color: #0c0c0c;
                border: 1px solid #1f1f1f;
                border-radius: 3px;
                color: #aaaaaa;
                padding: 3px 8px;
                font-size: 11px;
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
        tb_layout.setContentsMargins(12, 0, 4, 0)
        tb_layout.setSpacing(8)

        title_lbl = QLabel(f"Interact: {name}")
        title_lbl.setObjectName("dialogTitle")
        tb_layout.addWidget(title_lbl)

        # Address bar
        self.addr_bar = QLineEdit(url)
        self.addr_bar.setObjectName("addressBar")
        self.addr_bar.returnPressed.connect(self._navigate)
        tb_layout.addWidget(self.addr_bar, stretch=1)

        reload_btn = QPushButton("Reload")
        reload_btn.setObjectName("toolBtn")
        reload_btn.clicked.connect(self._reload)
        tb_layout.addWidget(reload_btn)

        close_btn = QPushButton("\uE8BB")
        close_btn.setObjectName("dialogCloseBtn")
        close_btn.setToolTip("Close interaction window")
        close_btn.clicked.connect(self.hide_interact)
        tb_layout.addWidget(close_btn)

        root_layout.addWidget(title_bar)

        # Embedded Chromium WebEngine View
        self.web_view = QWebEngineView(self)
        self.web_view.setAttribute(Qt.WA_TranslucentBackground, True)
        self.web_view.page().setBackgroundColor(Qt.transparent)
        self.web_view.resize(width, height)
        self.web_view.setUrl(QUrl(url))
        self.web_view.urlChanged.connect(lambda u: self.addr_bar.setText(u.toString()))

        root_layout.addWidget(self.web_view, stretch=1)

        # Map offscreen and show so Chromium renders continuously
        self.setGeometry(-20000, -20000, max(400, min(1280, width)), max(300, min(800, height)))
        self.show()

    def show_interact(self):
        """Brings the live interaction window onto the screen in front of the user."""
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

    def hide_interact(self):
        """Moves window back offscreen so Chromium keeps rendering continuously."""
        self.move(-20000, -20000)

    def closeEvent(self, event):
        event.ignore()
        self.hide_interact()

    def mousePressEvent(self, event):
        if event.button() == Qt.LeftButton and event.position().y() <= 34:
            if self.windowHandle():
                self.windowHandle().startSystemMove()
        super().mousePressEvent(event)

    def _navigate(self):
        url = self.addr_bar.text().strip()
        if url:
            if not url.startswith("http://") and not url.startswith("https://") and not url.startswith("file:///"):
                url = f"https://{url}"
            self.web_view.setUrl(QUrl(url))

    def _reload(self):
        self.web_view.reload()
