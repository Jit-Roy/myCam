"""
Monochrome Dark Theme Stylesheet
Strictly pure black (#000000), white, and subtle dark grey design.
No colors, no bluish/purple tint, no harsh white outlines.
"""

import os
from core import get_base_dir

_BASE_DIR = get_base_dir()
_CHECK_SVG = os.path.join(_BASE_DIR, "assets", "icons", "check.svg").replace("\\", "/")
_CHEVRON_DOWN_SVG = os.path.join(_BASE_DIR, "assets", "icons", "chevron-dropdown.svg").replace("\\", "/")
_CHEVRON_DOWN_HOVER_SVG = os.path.join(_BASE_DIR, "assets", "icons", "chevron-dropdown-hover.svg").replace("\\", "/")

_RAW_STYLESHEET = """
QMainWindow, QWidget#centralWidget {
    background-color: #000000;
}

/* Custom Pure Black Frameless Title Bar */
QWidget#customTitleBar {
    background-color: #000000;
    min-height: 32px;
    max-height: 32px;
    border-bottom: 1px solid #141414;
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
    margin: 0;
    font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets";
    font-size: 10px;
    font-weight: normal;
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
    color: #ffffff;
    border: none;
    border-radius: 0px;
    min-width: 46px;
    max-width: 46px;
    min-height: 32px;
    max-height: 32px;
    padding: 0;
    margin: 0;
    font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets";
    font-size: 10px;
    font-weight: normal;
}

QPushButton#titleBarCloseBtn:hover,
QPushButton#titleBarCloseBtn[hover="true"] {
    background-color: #e81123;
    color: #ffffff;
}

QPushButton#titleBarCloseBtn:pressed,
QPushButton#titleBarCloseBtn[pressed="true"] {
    background-color: #c4101e;
    color: #ffffff;
}

QWidget {
    background-color: transparent;
    color: #e0e0e0;
    font-family: "Times New Roman", Times, serif;
    font-size: 12px;
}

/* Tooltips */
QToolTip {
    background-color: #141414;
    color: #ffffff;
    border: 1px solid #282828;
    padding: 4px 8px;
    font-size: 11px;
}

/* Context Menus */
QMenu {
    background-color: #121212;
    color: #e0e0e0;
    border: 1px solid #222222;
    border-radius: 4px;
    padding: 4px;
}

QMenu::item {
    background-color: transparent;
    padding: 6px 24px 6px 12px;
    border-radius: 3px;
    font-size: 12px;
}

QMenu::item:selected {
    background-color: #242424;
    color: #ffffff;
}

QMenu::separator {
    height: 1px;
    background-color: #202020;
    margin: 4px 6px;
}

/* Cards & Panel Docks - Solid Surface, No Harsh White Outlines */
QFrame#panelCard {
    background-color: #0c0c0c;
    border: 1px solid #181818;
    border-radius: 6px;
}

/* Media Bar - Seamless Transparent Container (No Weird Border Box) */
QFrame#mediaBar {
    background-color: transparent;
    border: none;
    min-height: 32px;
}

QLabel#timeLabel {
    color: #ffffff;
    background-color: #121212;
    border: none;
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
    color: #4a4a4a;
    background-color: #0e0e0e;
    border: none;
}

QLabel#missingPathLabel {
    color: #d4d4d4;
    background-color: #121212;
    border: 1px solid #262626;
    border-radius: 4px;
    padding: 4px 10px;
    font-size: 11px;
}

/* Headers */
QLabel#sectionHeader {
    color: #cccccc;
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
    color: #707070;
    font-size: 11px;
}

QLabel#infoMuted {
    color: #707070;
    font-size: 11px;
}

/* Status Badges - Constant Fixed Dimensions in both Offline & Live states */
QLabel#statusBadgeOffline, QLabel#badgeStopped {
    background-color: #121212;
    color: #757575;
    border: none;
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
    border: none;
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

/* Standard Buttons - Solid Background, No White Borders */
QPushButton {
    background-color: #181818;
    color: #e0e0e0;
    border: none;
    border-radius: 4px;
    padding: 6px 12px;
    font-weight: 600;
    font-size: 12px;
}

QPushButton:hover {
    background-color: #282828;
    color: #ffffff;
}

QPushButton:pressed {
    background-color: #101010;
}

QPushButton:disabled {
    background-color: #0e0e0e;
    color: #444444;
}

/* Mini Action Buttons (Icons & Small Controls) */
QPushButton#miniBtn {
    background-color: #161616;
    color: #d0d0d0;
    border: none;
    border-radius: 4px;
    padding: 4px 8px;
    min-height: 24px;
}

QPushButton#miniBtn:hover {
    background-color: #262626;
    color: #ffffff;
}

QPushButton#miniBtn:pressed {
    background-color: #101010;
}

/* Quick Transform Action Buttons */
QPushButton#transformBtn {
    background-color: #161616;
    color: #d0d0d0;
    border: none;
    border-radius: 4px;
    padding: 4px 8px;
    font-weight: 600;
    font-size: 11px;
    min-height: 26px;
    max-height: 26px;
}

QPushButton#transformBtn:hover {
    background-color: #282828;
    color: #ffffff;
}

QPushButton#transformBtn:pressed {
    background-color: #101010;
}

QPushButton#transformBtn:disabled {
    background-color: #0e0e0e;
    color: #444444;
}

QPushButton#iconBtn {
    background-color: #161616;
    border: none;
    border-radius: 4px;
    padding: 4px;
    min-width: 26px;
    max-width: 26px;
    min-height: 26px;
    max-height: 26px;
}

QPushButton#iconBtn:hover {
    background-color: #262626;
}

QPushButton#iconBtn:pressed {
    background-color: #101010;
}

/* Primary Action Button (Start Virtual Camera) */
QPushButton#primaryActionBtn {
    background-color: #1a1a1a;
    color: #ffffff;
    border: 1px solid #2a2a2a;
    border-radius: 6px;
    padding: 4px 16px;
    min-height: 28px;
    max-height: 28px;
    font-weight: 700;
    font-size: 12.5px;
    letter-spacing: 0.4px;
}

QPushButton#primaryActionBtn:hover {
    background-color: #282828;
    border-color: #383838;
}

QPushButton#primaryActionBtn:pressed {
    background-color: #121212;
    border-color: #222222;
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

/* Identity Action Button (Controls & Output) */
QPushButton#identityBtn {
    background-color: #141414;
    color: #ffffff;
    border: 1px solid #242424;
    border-radius: 5px;
    padding: 6px 14px;
    font-size: 11.5px;
    font-weight: 600;
}

QPushButton#identityBtn:hover {
    background-color: #222222;
    border-color: #383838;
    color: #ffffff;
}

QPushButton#identityBtn:pressed {
    background-color: #101010;
    border-color: #1a1a1a;
}

/* Canvas Orientation Switcher (Controls & Output) */
QPushButton#orientToggleBtn {
    background-color: #121212;
    color: #777777;
    border: 1px solid #202020;
    border-radius: 4px;
    padding: 4px 8px;
    font-size: 11px;
    font-weight: 600;
}

QPushButton#orientToggleBtn:hover {
    background-color: #1c1c1c;
    border-color: #333333;
    color: #bbbbbb;
}

QPushButton#orientToggleBtn:pressed {
    background-color: #0c0c0c;
}

QPushButton#orientToggleBtn[active="true"] {
    background-color: #222222;
    color: #ffffff;
    border: 1px solid #484848;
}

QPushButton#orientToggleBtn[active="true"]:hover {
    background-color: #2a2a2a;
    border-color: #5a5a5a;
    color: #ffffff;
}

QLabel#formSectionLabel {
    color: #888888;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.4px;
    margin-top: 8px;
    margin-bottom: 2px;
}

/* Lists - Solid Background, NO Harsh Outline Lines */
QListWidget {
    background-color: #111111;
    border: none;
    border-radius: 4px;
    padding: 3px;
    outline: none;
}

QListWidget::item {
    height: 30px;
    border-radius: 3px;
    padding-left: 8px;
    padding-right: 8px;
    color: #cccccc;
    border: none;
}

QListWidget::item:hover {
    background-color: #1c1c1c;
    color: #ffffff;
}

QListWidget::item:selected {
    background-color: #252525;
    color: #ffffff;
    border: none;
    font-weight: 600;
}

/* Form Inputs (Combos, Spins, Edits) - Solid Surfaces */
QComboBox {
    background-color: #141414;
    color: #ffffff;
    border: 1px solid #222222;
    border-radius: 4px;
    padding: 3px 28px 3px 10px;
    min-height: 22px;
    font-size: 11.5px;
}

QComboBox:hover {
    border-color: #333333;
    background-color: #1a1a1a;
}

QComboBox:focus {
    border-color: #555555;
    background-color: #1a1a1a;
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

QComboBox#speedCombo {
    padding: 3px 22px 3px 8px;
}

QComboBox#speedCombo::drop-down {
    width: 20px;
}

QLineEdit, QSpinBox, QDoubleSpinBox {
    background-color: #141414;
    color: #ffffff;
    border: 1px solid #222222;
    border-radius: 4px;
    padding: 4px 8px;
    min-height: 22px;
    font-size: 11px;
}

QLineEdit:hover, QSpinBox:hover, QDoubleSpinBox:hover {
    border-color: #333333;
}

QLineEdit:focus, QSpinBox:focus, QDoubleSpinBox:focus {
    border-color: #555555;
    background-color: #1a1a1a;
}

QComboBox QAbstractItemView {
    background-color: #121212;
    border: 1px solid #242424;
    color: #ffffff;
    selection-background-color: #222222;
    selection-color: #ffffff;
    outline: none;
    padding: 4px;
}

/* Checkboxes */
QCheckBox {
    color: #999999;
    spacing: 7px;
    font-size: 11px;
}

QCheckBox:hover {
    color: #ffffff;
}

QCheckBox::indicator {
    width: 15px;
    height: 15px;
    background-color: #141414;
    border: 1px solid #282828;
    border-radius: 3px;
}

QCheckBox::indicator:hover {
    border-color: #444444;
}

QCheckBox::indicator:checked {
    background-color: #ffffff;
    border: 1px solid #ffffff;
    image: url("__CHECK_SVG__");
}

QCheckBox::indicator:checked:hover {
    background-color: #e4e4e7;
    border-color: #e4e4e7;
}

/* Sliders */
QSlider::groove:horizontal {
    height: 4px;
    background: #202020;
    border-radius: 2px;
}

QSlider::sub-page:horizontal {
    background: #ffffff;
    border-radius: 2px;
}

QSlider::handle:horizontal {
    background: #ffffff;
    border: none;
    width: 12px;
    height: 12px;
    margin-top: -4px;
    margin-bottom: -4px;
    border-radius: 6px;
}

QSlider::handle:horizontal:hover {
    background: #e4e4e7;
    width: 14px;
    height: 14px;
    margin-top: -5px;
    margin-bottom: -5px;
    border-radius: 7px;
}

QSlider::groove:horizontal:disabled {
    background: #151515;
}

QSlider::sub-page:horizontal:disabled {
    background: #151515;
}

/* Scrollbars */
QScrollBar:vertical {
    border: none;
    background: #080808;
    width: 6px;
    margin: 0;
}

QScrollBar::handle:vertical {
    background: #222222;
    min-height: 20px;
    border-radius: 3px;
}

QScrollBar::handle:vertical:hover {
    background: #333333;
}

QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {
    height: 0;
}

QScrollArea {
    background: transparent;
    border: none;
}
"""

MONOCHROME_STYLESHEET = (
    _RAW_STYLESHEET.replace("__CHECK_SVG__", _CHECK_SVG)
    .replace("__CHEVRON_DOWN_SVG__", _CHEVRON_DOWN_SVG)
    .replace("__CHEVRON_DOWN_HOVER_SVG__", _CHEVRON_DOWN_HOVER_SVG)
)
