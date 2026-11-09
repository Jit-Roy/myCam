"""
Monochrome Dark Theme Stylesheet
Strictly grey, black, and white design. No colors, no emojis.
"""

import os

_BASE_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
_CHECK_SVG = os.path.join(_BASE_DIR, "assets", "icons", "check.svg").replace("\\", "/")
_CHEVRON_DOWN_SVG = os.path.join(_BASE_DIR, "assets", "icons", "chevron-dropdown.svg").replace("\\", "/")
_CHEVRON_DOWN_HOVER_SVG = os.path.join(_BASE_DIR, "assets", "icons", "chevron-dropdown-hover.svg").replace("\\", "/")

_RAW_STYLESHEET = """
QMainWindow, QWidget#centralWidget {
    background-color: #090a0d;
}

/* Custom Pure Black Frameless Title Bar */
QWidget#customTitleBar {
    background-color: #000000;
    min-height: 32px;
    max-height: 32px;
    border-bottom: 1px solid #14151a;
}

QPushButton#titleBarBtn {
    background-color: transparent;
    color: #ffffff;
    border: none;
    border-radius: 0px;
    min-width: 46px;
    max-width: 46px;
    min-height: 32px;
    max-height: 32px;
    padding: 0;
    font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets";
    font-size: 10px;
    font-weight: normal;
}

QPushButton#titleBarBtn:hover, QPushButton#titleBarBtn[hover="true"] {
    background-color: #2b2b2b;
    color: #ffffff;
}

QPushButton#titleBarBtn:pressed, QPushButton#titleBarBtn[pressed="true"] {
    background-color: #1a1a1a;
    color: #ffffff;
}

QPushButton#titleBarCloseBtn {
    background-color: transparent;
    color: #ffffff;
    border: none;
    border-radius: 0px;
    min-width: 46px;
    max-width: 46px;
    min-height: 32px;
    max-height: 32px;
    padding: 0;
    font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets";
    font-size: 10px;
    font-weight: normal;
}

QPushButton#titleBarCloseBtn:hover {
    background-color: #e81123;
    color: #ffffff;
}

QPushButton#titleBarCloseBtn:pressed {
    background-color: #c4101e;
    color: #ffffff;
}

QWidget {
    background-color: transparent;
    color: #e4e4e7;
    font-family: "Times New Roman", Times, serif;
    font-size: 12px;
}

/* Tooltips */
QToolTip {
    background-color: #121318;
    color: #ffffff;
    border: 1px solid #363946;
    padding: 4px 8px;
    font-size: 11px;
}

/* Context Menus (OBS-Style) */
QMenu {
    background-color: #121318;
    color: #e4e4e7;
    border: 1px solid #282a36;
    border-radius: 6px;
    padding: 4px;
}

QMenu::item {
    background-color: transparent;
    padding: 6px 24px 6px 12px;
    border-radius: 4px;
    font-size: 12px;
}

QMenu::item:selected {
    background-color: #232532;
    color: #ffffff;
}

QMenu::separator {
    height: 1px;
    background-color: #232530;
    margin: 4px 6px;
}

/* Cards & Panel Docks */
QFrame#panelCard {
    background-color: #121318;
    border: 1px solid #20222a;
    border-radius: 6px;
}

QFrame#mediaBar {
    background-color: #121318;
    border: 1px solid #20222a;
    border-radius: 6px;
    min-height: 38px;
}

QLabel#timeLabel {
    color: #ffffff;
    background-color: #171820;
    border: 1px solid #282a36;
    border-radius: 4px;
    font-family: "Consolas", "Courier New", monospace;
    font-size: 11.5px;
    font-weight: 600;
    letter-spacing: 0.6px;
    padding: 4px 10px;
    min-height: 18px;
    qproperty-alignment: AlignCenter;
}

QLabel#timeLabel:disabled {
    color: #525666;
    background-color: #111216;
    border: 1px solid #1c1d24;
}

/* Headers */
QLabel#sectionHeader {
    color: #d4d4d8;
    font-weight: 700;
    font-size: 11px;
    letter-spacing: 0.8px;
    text-transform: uppercase;
    padding: 0;
}

QLabel#titleLabel {
    color: #ffffff;
    font-weight: 700;
    font-size: 16px;
    letter-spacing: 0.8px;
}

QLabel#subLabel {
    color: #6b7080;
    font-size: 11px;
}

QLabel#infoMuted {
    color: #717482;
    font-size: 11px;
}

/* Status Badges - Constant Fixed Dimensions in both Offline & Live states */
QLabel#statusBadgeOffline, QLabel#badgeStopped {
    background-color: #14151b;
    color: #717482;
    border: 1px solid #282a34;
    border-radius: 4px;
    min-width: 76px;
    max-width: 76px;
    min-height: 24px;
    max-height: 24px;
    padding: 0;
    font-weight: 700;
    font-size: 11px;
    letter-spacing: 0.8px;
    qproperty-alignment: AlignCenter;
}

QLabel#statusBadgeLive, QLabel#badgeLive {
    background-color: #ffffff;
    color: #000000;
    border: 1px solid #ffffff;
    border-radius: 4px;
    min-width: 76px;
    max-width: 76px;
    min-height: 24px;
    max-height: 24px;
    padding: 0;
    font-weight: 800;
    font-size: 11px;
    letter-spacing: 0.8px;
    qproperty-alignment: AlignCenter;
}

/* Standard Buttons */
QPushButton {
    background-color: #1c1e26;
    color: #e4e4e7;
    border: 1px solid #2b2e3a;
    border-radius: 4px;
    padding: 6px 12px;
    font-weight: 600;
    font-size: 12px;
}

QPushButton:hover {
    background-color: #272a36;
    border-color: #3d4152;
    color: #ffffff;
}

QPushButton:pressed {
    background-color: #14151b;
}

QPushButton:disabled {
    background-color: #14151a;
    color: #4a4d5c;
    border-color: #1e2028;
}

/* Mini Action Buttons (Icons) */
QPushButton#miniBtn {
    background-color: #171820;
    color: #d4d4d8;
    border: 1px solid #262834;
    border-radius: 4px;
    padding: 4px 8px;
    min-height: 24px;
}

QPushButton#miniBtn:hover {
    background-color: #242633;
    border-color: #3b3e4f;
    color: #ffffff;
}

/* Quick Transform Action Buttons */
QPushButton#transformBtn {
    background-color: #181922;
    color: #d4d4d8;
    border: 1px solid #2b2e3c;
    border-radius: 4px;
    padding: 4px 8px;
    font-weight: 600;
    font-size: 11px;
    min-height: 24px;
}

QPushButton#transformBtn:hover {
    background-color: #2a2e3f;
    border-color: #6a718c;
    color: #ffffff;
}

QPushButton#transformBtn:pressed {
    background-color: #121319;
    border-color: #3f4356;
    color: #e4e4e7;
}

QPushButton#transformBtn:disabled {
    background-color: #14151a;
    color: #4a4d5c;
    border-color: #1e2028;
}

QPushButton#iconBtn {
    background-color: #171820;
    border: 1px solid #262834;
    border-radius: 4px;
    padding: 4px;
    min-width: 26px;
    max-width: 26px;
    min-height: 26px;
    max-height: 26px;
}

QPushButton#iconBtn:hover {
    background-color: #262836;
    border-color: #3e4256;
}

/* Primary Action Button (Start Virtual Camera) */
QPushButton#primaryActionBtn {
    background-color: #20232d;
    color: #ffffff;
    border: 1px solid #363a4a;
    border-radius: 6px;
    padding: 4px 16px;
    min-height: 28px;
    max-height: 28px;
    font-weight: 700;
    font-size: 12.5px;
    letter-spacing: 0.4px;
}

QPushButton#primaryActionBtn:hover {
    background-color: #2a2e3c;
    border-color: #52576c;
}

QPushButton#primaryActionBtn:pressed {
    background-color: #181920;
    border-color: #2c2f3d;
}

QPushButton#primaryActionBtnActive {
    background-color: #ffffff;
    color: #000000;
    border: 1px solid #ffffff;
    border-radius: 6px;
    padding: 4px 16px;
    min-height: 28px;
    max-height: 28px;
    font-weight: 700;
    font-size: 12.5px;
    letter-spacing: 0.4px;
}

QPushButton#primaryActionBtnActive:hover {
    background-color: #e4e4e7;
    border-color: #e4e4e7;
}

QLabel#formSectionLabel {
    color: #8c909e;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.4px;
    margin-top: 8px;
    margin-bottom: 2px;
}
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.4px;
    margin-top: 6px;
    margin-bottom: 2px;
}

/* Secondary Action Button (Play / Pause) */
QPushButton#playPauseBtn {
    background-color: #1a1c24;
    color: #ffffff;
    border: 1px solid #2e313e;
    border-radius: 4px;
    padding: 6px 14px;
    font-weight: 600;
}

QPushButton#playPauseBtn:hover {
    background-color: #252834;
    border-color: #424658;
}

/* Lists */
QListWidget {
    background-color: #15161c;
    border: 1px solid #23252f;
    border-radius: 4px;
    padding: 3px;
    outline: none;
}

QListWidget::item {
    height: 30px;
    border-radius: 3px;
    padding-left: 8px;
    padding-right: 8px;
    color: #d4d4d8;
}

QListWidget::item:hover {
    background-color: #1e202a;
    color: #ffffff;
}

QListWidget::item:selected {
    background-color: #282b38;
    color: #ffffff;
    border: 1px solid #404456;
    font-weight: 600;
}

/* Form Inputs (Combos, Spins, Edits) */
QComboBox {
    background-color: #16171e;
    color: #ffffff;
    border: 1px solid #282a38;
    border-radius: 5px;
    padding: 3px 28px 3px 10px;
    min-height: 22px;
    font-size: 11.5px;
}

QComboBox:hover {
    border-color: #3e4256;
    background-color: #1a1b24;
}

QComboBox:focus {
    border-color: #63677a;
    background-color: #1a1b24;
}

QComboBox::drop-down {
    subcontrol-origin: padding;
    subcontrol-position: top right;
    width: 26px;
    border: none;
    background: transparent;
}

QComboBox::down-arrow {
    image: url("__CHEVRON_DOWN_SVG__");
    width: 10px;
    height: 10px;
}

QComboBox::down-arrow:hover {
    image: url("__CHEVRON_DOWN_HOVER_SVG__");
}

QLineEdit, QSpinBox, QDoubleSpinBox {
    background-color: #16171e;
    color: #ffffff;
    border: 1px solid #272935;
    border-radius: 4px;
    padding: 4px 8px;
    min-height: 22px;
    font-size: 11px;
}

QLineEdit:hover, QSpinBox:hover, QDoubleSpinBox:hover {
    border-color: #383b4c;
}

QLineEdit:focus, QSpinBox:focus, QDoubleSpinBox:focus {
    border-color: #63677a;
    background-color: #1a1b24;
}

QComboBox QAbstractItemView {
    background-color: #14151b;
    border: 1px solid #2b2e3c;
    color: #ffffff;
    selection-background-color: #282b38;
    selection-color: #ffffff;
    outline: none;
    padding: 4px;
}

/* Checkboxes */
QCheckBox {
    color: #a1a1aa;
    spacing: 7px;
    font-size: 11px;
}

QCheckBox:hover {
    color: #ffffff;
}

QCheckBox::indicator {
    width: 15px;
    height: 15px;
    background-color: #16171e;
    border: 1px solid #333644;
    border-radius: 3px;
}

QCheckBox::indicator:hover {
    border-color: #555a6e;
}

QCheckBox::indicator:checked {
    background-color: #20222c;
    border: 1px solid #71768c;
    image: url("__CHECK_SVG__");
}

QCheckBox::indicator:checked:hover {
    border-color: #ffffff;
    background-color: #292b38;
}

/* Sliders */
QSlider::groove:horizontal {
    height: 5px;
    background: #23252f;
    border-radius: 2px;
}

QSlider::sub-page:horizontal {
    background: #ffffff;
    border-radius: 2px;
}

QSlider::handle:horizontal {
    background: #ffffff;
    border: 1px solid #ffffff;
    width: 14px;
    margin-top: -5px;
    margin-bottom: -5px;
    border-radius: 7px;
}

QSlider::handle:horizontal:hover {
    background: #e4e4e7;
    border-color: #ffffff;
    width: 16px;
    margin-top: -6px;
    margin-bottom: -6px;
    border-radius: 8px;
}

QSlider::groove:horizontal:disabled {
    background: #191a22;
}

QSlider::sub-page:horizontal:disabled {
    background: #191a22;
}

QSlider::handle:horizontal:disabled {
    background: #2e303d;
    border: 1px solid #2e303d;
}

/* Scrollbars */
QScrollBar:vertical {
    border: none;
    background: #0f1014;
    width: 8px;
    margin: 0;
}

QScrollBar::handle:vertical {
    background: #232530;
    min-height: 20px;
    border-radius: 4px;
}

QScrollBar::handle:vertical:hover {
    background: #363948;
}

QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {
    height: 0;
}
"""

MONOCHROME_STYLESHEET = (
    _RAW_STYLESHEET.replace("__CHECK_SVG__", _CHECK_SVG)
    .replace("__CHEVRON_DOWN_SVG__", _CHEVRON_DOWN_SVG)
    .replace("__CHEVRON_DOWN_HOVER_SVG__", _CHEVRON_DOWN_HOVER_SVG)
)

