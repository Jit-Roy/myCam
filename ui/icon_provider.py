"""
SVG Icon Provider
Loads and renders custom monochrome SVG vector icons.
"""

import os
from typing import Dict
from PySide6.QtCore import Qt, QSize
from PySide6.QtGui import QIcon, QPixmap, QPainter
from PySide6.QtSvg import QSvgRenderer

_BASE_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
_ICONS_DIR = os.path.join(_BASE_DIR, "assets", "icons")

_ICON_CACHE: Dict[str, QIcon] = {}


def get_icon(name: str, size: int = 16) -> QIcon:
    """Returns a QIcon loaded from an SVG file in assets/icons/."""
    cache_key = f"{name}_{size}"
    if cache_key in _ICON_CACHE:
        return _ICON_CACHE[cache_key]

    svg_path = os.path.join(_ICONS_DIR, f"{name}.svg")
    if not os.path.exists(svg_path):
        return QIcon()

    renderer = QSvgRenderer(svg_path)
    if not renderer.isValid():
        return QIcon()

    pixmap = QPixmap(size, size)
    pixmap.fill(Qt.transparent)

    painter = QPainter(pixmap)
    painter.setRenderHint(QPainter.Antialiasing)
    renderer.render(painter)
    painter.end()

    icon = QIcon(pixmap)
    _ICON_CACHE[cache_key] = icon
    return icon

