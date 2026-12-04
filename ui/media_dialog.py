"""
Media Source Properties Dialog (Monochrome Dark Edition)
Allows viewing or updating the file path and loop state of a Photo/Video layer
while preserving its canvas placement, transforms, playback speed, and Z-order.
"""

import os
from PySide6.QtCore import Qt
from PySide6.QtGui import QFont
from PySide6.QtWidgets import (
    QDialog,
    QWidget,
    QVBoxLayout,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QPushButton,
    QCheckBox,
    QFileDialog,
)


def find_existing_start_dir(file_path: str) -> str:
    """Walk up parent directories until an existing folder is found for QFileDialog."""
    if not file_path:
        return ""
    cur = os.path.dirname(os.path.abspath(file_path))
    while cur:
        if os.path.isdir(cur):
            return cur
        parent = os.path.dirname(cur)
        if parent == cur:
            break
        cur = parent
    return ""


class MediaPropertiesDialog(QDialog):
    """Monochrome dialog to inspect or update a Photo/Video layer's file path."""

    VIDEO_EXTS = {".mp4", ".mkv", ".avi", ".mov", ".webm", ".flv", ".wmv", ".m4v", ".ts"}

    def __init__(
        self,
        source_name: str,
        file_path: str,
        item_type: str,
        is_looping: bool = True,
        parent=None,
    ):
        super().__init__(parent)
        self.setWindowTitle(f"Properties - {source_name}")
        self.setFixedWidth(520)
        self.setWindowFlags(Qt.Dialog | Qt.FramelessWindowHint)
        self._item_type = item_type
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
                width: 34px;
                height: 32px;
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
            QLabel#statusOk {
                background-color: #181818;
                color: #ffffff;
                border: 1px solid #303030;
                border-radius: 4px;
                padding: 2px 8px;
                font-weight: 700;
                font-size: 10.5px;
            }
            QLabel#statusMissing {
                background-color: #121212;
                color: #9e9e9e;
                border: 1px solid #3a3a3a;
                border-radius: 4px;
                padding: 2px 8px;
                font-weight: 700;
                font-size: 10.5px;
            }
            QLineEdit {
                background-color: #0a0a0a;
                border: 1px solid #222222;
                border-radius: 4px;
                color: #ffffff;
                padding: 6px 10px;
                font-family: "Times New Roman";
                font-size: 12px;
                selection-background-color: #333333;
            }
            QLineEdit:focus {
                border: 1px solid #555555;
            }
            QCheckBox {
                color: #cccccc;
                spacing: 7px;
                font-family: "Times New Roman";
                font-size: 11.5px;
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
            QPushButton#cancelBtn, QPushButton#browseBtn {
                background-color: #121212;
                color: #ffffff;
                border: 1px solid #242424;
                border-radius: 4px;
                font-family: "Times New Roman";
                font-size: 12px;
                padding: 6px 14px;
            }
            QPushButton#cancelBtn:hover, QPushButton#browseBtn:hover {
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

        title_lbl = QLabel(f"Media Properties: {source_name}")
        title_lbl.setObjectName("dialogTitle")
        tb_layout.addWidget(title_lbl)
        tb_layout.addStretch()

        close_btn = QPushButton("\uE8BB")
        close_btn.setObjectName("dialogCloseBtn")
        caption_font = QFont("Segoe Fluent Icons", 9)
        if not caption_font.exactMatch():
            caption_font = QFont("Segoe MDL2 Assets", 9)
        close_btn.setFont(caption_font)
        close_btn.setToolTip("Close")
        close_btn.clicked.connect(self.reject)
        tb_layout.addWidget(close_btn)
        root_layout.addWidget(title_bar)

        # Content
        content = QWidget()
        layout = QVBoxLayout(content)
        layout.setContentsMargins(16, 14, 16, 16)
        layout.setSpacing(10)

        status_row = QHBoxLayout()
        status_row.addWidget(QLabel("Local File Status:"))
        self.status_badge = QLabel()
        status_row.addWidget(self.status_badge)
        status_row.addStretch()
        layout.addLayout(status_row)

        layout.addWidget(QLabel("Media File Path (Edit or Browse to Relink):"))
        path_row = QHBoxLayout()
        path_row.setSpacing(8)
        self.path_edit = QLineEdit(file_path)
        self.path_edit.setPlaceholderText("Enter or browse for a local photo or video file...")
        self.path_edit.textChanged.connect(self._refresh_status_badge)
        path_row.addWidget(self.path_edit, stretch=1)

        browse_btn = QPushButton("Browse...")
        browse_btn.setObjectName("browseBtn")
        browse_btn.setCursor(Qt.PointingHandCursor)
        browse_btn.clicked.connect(self._on_browse)
        path_row.addWidget(browse_btn)
        layout.addLayout(path_row)

        self.loop_checkbox = QCheckBox("Repeat / Loop playback")
        self.loop_checkbox.setChecked(bool(is_looping))
        self.loop_checkbox.setVisible(item_type == "video")
        layout.addWidget(self.loop_checkbox)

        # Action buttons
        btn_row = QHBoxLayout()
        btn_row.setSpacing(8)
        btn_row.addStretch()

        cancel_btn = QPushButton("Cancel")
        cancel_btn.setObjectName("cancelBtn")
        cancel_btn.setCursor(Qt.PointingHandCursor)
        cancel_btn.clicked.connect(self.reject)
        btn_row.addWidget(cancel_btn)

        ok_btn = QPushButton("Apply")
        ok_btn.setObjectName("primaryBtn")
        ok_btn.setCursor(Qt.PointingHandCursor)
        ok_btn.clicked.connect(self.accept)
        btn_row.addWidget(ok_btn)

        layout.addSpacing(4)
        layout.addLayout(btn_row)
        root_layout.addWidget(content)

        self._refresh_status_badge(file_path)

    def mousePressEvent(self, event):
        if event.button() == Qt.LeftButton and event.pos().y() <= 34:
            if self.windowHandle():
                self.windowHandle().startSystemMove()
        super().mousePressEvent(event)

    def _refresh_status_badge(self, text: str):
        path = text.strip()
        exists = bool(path and os.path.isfile(path))
        if exists:
            self.status_badge.setText("Loaded / Found")
            self.status_badge.setObjectName("statusOk")
        else:
            self.status_badge.setText("Missing File")
            self.status_badge.setObjectName("statusMissing")
        self.status_badge.style().unpolish(self.status_badge)
        self.status_badge.style().polish(self.status_badge)

        ext = os.path.splitext(path)[1].lower()
        is_vid = (ext in self.VIDEO_EXTS) or (not ext and self._item_type == "video")
        self.loop_checkbox.setVisible(is_vid)

    def _on_browse(self):
        if self._item_type == "video":
            filters = (
                "Videos (*.mp4 *.mkv *.avi *.mov *.webm *.m4v *.flv *.wmv *.ts);;"
                "Photos (*.png *.jpg *.jpeg *.bmp *.webp *.gif *.tiff);;"
                "All Files (*.*)"
            )
        else:
            filters = (
                "Photos (*.png *.jpg *.jpeg *.bmp *.webp *.gif *.tiff);;"
                "Videos (*.mp4 *.mkv *.avi *.mov *.webm *.m4v *.flv *.wmv *.ts);;"
                "All Files (*.*)"
            )
        start_dir = find_existing_start_dir(self.path_edit.text().strip())
        chosen, _ = QFileDialog.getOpenFileName(self, "Select Media File", start_dir, filters)
        if chosen:
            self.path_edit.setText(chosen)

    def get_values(self) -> dict:
        return {
            "file_path": self.path_edit.text().strip(),
            "is_looping": bool(self.loop_checkbox.isChecked()),
        }
