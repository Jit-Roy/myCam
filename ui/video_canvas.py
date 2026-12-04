"""
Interactive Video Canvas Widget (Monochrome Dark Edition)
Provides an interactive preview canvas with:
- Multiple scene item rendering in Z-order
- Sleek white bounding box with 8 resize handles
- Rotation handle for 360-degree rotation
- Pinned opposite-anchor math with zero drift
- Coordinate translation between display viewport and base canvas
- Strictly monochrome palette (black, grey, white)
"""

import math
from typing import Optional, Tuple
from PySide6.QtCore import Qt, QRectF, QPointF, Signal
from PySide6.QtGui import (
    QPainter,
    QColor,
    QPen,
    QBrush,
    QFont,
    QTransform,
    QCursor,
    QMouseEvent,
    QPainterPath,
    QPolygonF,
)
from PySide6.QtWidgets import QWidget, QSizePolicy

try:
    from core.media_item import MediaItem
    from core.scene_model import Scene
except ImportError:
    from media_item import MediaItem
    from scene_model import Scene


class VideoCanvas(QWidget):
    """Interactive preview and compositor canvas in strict monochrome style."""

    item_selected = Signal(object)
    transform_changed = Signal(object)
    item_relink_requested = Signal(object)

    # Interaction modes
    MODE_NONE = 0
    MODE_MOVE = 1
    MODE_RESIZE = 2
    MODE_ROTATE = 3

    # Handle indices
    HANDLE_TL = 0
    HANDLE_T = 1
    HANDLE_TR = 2
    HANDLE_R = 3
    HANDLE_BR = 4
    HANDLE_B = 5
    HANDLE_BL = 6
    HANDLE_L = 7
    HANDLE_ROT = 8

    HANDLE_SIZE = 7

    def __init__(self, canvas_w: int = 1280, canvas_h: int = 720, parent=None):
        super().__init__(parent)
        self.canvas_w = canvas_w
        self.canvas_h = canvas_h
        self.current_scene: Optional[Scene] = None
        self.selected_item: Optional[MediaItem] = None

        # Interaction state
        self.mode = self.MODE_NONE
        self.active_handle = -1
        self.drag_start_mouse = QPointF()
        self.initial_pos = QPointF()
        self.initial_size = (0.0, 0.0)
        self.initial_rot = 0.0
        self.pinned_canvas_pt = QPointF()

        # Live status
        self.is_live = False
        self.status_info = "OFFLINE"

        self.setMinimumSize(160, 90)
        self.setSizePolicy(QSizePolicy.Expanding, QSizePolicy.Expanding)
        self.setMouseTracking(True)
        self.setFocusPolicy(Qt.StrongFocus)

    def set_canvas_resolution(self, w: int, h: int):
        self.canvas_w = w
        self.canvas_h = h
        self.update()

    def set_scene(self, scene: Optional[Scene]):
        if self.current_scene:
            try:
                self.current_scene.scene_changed.disconnect(self.update)
            except Exception:
                pass

        self.current_scene = scene
        self.selected_item = None
        if self.current_scene:
            self.current_scene.scene_changed.connect(self.update)
            if self.current_scene.items:
                self.selected_item = self.current_scene.items[-1]

        self.item_selected.emit(self.selected_item)
        self.update()

    def select_item(self, item: Optional[MediaItem]):
        self.selected_item = item
        self.item_selected.emit(self.selected_item)
        self.update()

    def set_live_status(self, is_live: bool, info: str):
        self.is_live = is_live
        self.status_info = info
        self.update()

    VIEWPORT_MARGIN = 12.0

    # ---------------- Coordinate Transformations ----------------

    def _get_viewport_geometry(self) -> Tuple[float, float, float]:
        w, h = float(self.width()), float(self.height())
        avail_w = max(10.0, w - 2.0 * self.VIEWPORT_MARGIN)
        avail_h = max(10.0, h - 2.0 * self.VIEWPORT_MARGIN)
        scale = min(avail_w / self.canvas_w, avail_h / self.canvas_h)
        offset_x = (w - self.canvas_w * scale) / 2.0
        offset_y = (h - self.canvas_h * scale) / 2.0
        return scale, offset_x, offset_y

    def _to_canvas_coords(self, pt: QPointF) -> QPointF:
        scale, off_x, off_y = self._get_viewport_geometry()
        return QPointF((pt.x() - off_x) / scale, (pt.y() - off_y) / scale)

    def _to_widget_coords(self, pt: QPointF) -> QPointF:
        scale, off_x, off_y = self._get_viewport_geometry()
        return QPointF(pt.x() * scale + off_x, pt.y() * scale + off_y)

    # ---------------- Paint Event & HUD ----------------

    def paintEvent(self, event):
        painter = QPainter(self)
        painter.setRenderHint(QPainter.Antialiasing)
        painter.setRenderHint(QPainter.SmoothPixmapTransform)

        # Outer letterbox background (Deep workspace)
        painter.fillRect(self.rect(), QColor("#000000"))

        scale, off_x, off_y = self._get_viewport_geometry()

        # Canvas viewport transform
        painter.save()
        painter.translate(off_x, off_y)
        painter.scale(scale, scale)

        # Differentiated Active Canvas Area (Dark Grey Studio Tone)
        canvas_rect = QRectF(0, 0, self.canvas_w, self.canvas_h)
        painter.fillRect(canvas_rect, QColor("#121212"))

        # Subtle studio grid/center guides on canvas so empty areas are crystal clear
        grid_pen = QPen(QColor("#1c1c1c"), 1, Qt.DashLine)
        grid_pen.setCosmetic(True)
        painter.setPen(grid_pen)
        painter.drawLine(QPointF(self.canvas_w / 2.0, 0), QPointF(self.canvas_w / 2.0, self.canvas_h))
        painter.drawLine(QPointF(0, self.canvas_h / 2.0), QPointF(self.canvas_w, self.canvas_h / 2.0))

        # Render Scene Items from bottom to top (Strictly clipped to canvas boundary, exactly like OBS Studio)
        painter.save()
        painter.setClipRect(canvas_rect)
        if self.current_scene:
            for item in self.current_scene.items:
                if not item.visible or item.current_qimage is None:
                    continue

                painter.save()
                painter.setTransform(item.get_transform(), True)
                if getattr(item, "flip_h", False) or getattr(item, "flip_v", False):
                    img_t = QTransform()
                    img_t.translate(item.width if getattr(item, "flip_h", False) else 0.0,
                                    item.height if getattr(item, "flip_v", False) else 0.0)
                    img_t.scale(-1.0 if getattr(item, "flip_h", False) else 1.0,
                                -1.0 if getattr(item, "flip_v", False) else 1.0)
                    painter.setTransform(img_t * painter.transform())
                painter.drawImage(QRectF(0, 0, item.width, item.height), item.current_qimage)
                painter.restore()
        painter.restore()

        # If a scene item is selected, draw OBS-style overflow diagonal stripes only if rotated or extending past canvas
        if (
            self.selected_item
            and self.selected_item.visible
            and (
                getattr(self.selected_item, "rotation", 0.0) != 0.0
                or self.selected_item.pos_x < 0.0
                or self.selected_item.pos_y < 0.0
                or (self.selected_item.pos_x + self.selected_item.width) > self.canvas_w
                or (self.selected_item.pos_y + self.selected_item.height) > self.canvas_h
            )
        ):
            item_poly = self.selected_item.get_transform().map(
                QPolygonF(QRectF(0, 0, self.selected_item.width, self.selected_item.height))
            )
            item_path = QPainterPath()
            item_path.addPolygon(item_poly)

            canvas_path = QPainterPath()
            canvas_path.addRect(canvas_rect)

            overflow_path = item_path.subtracted(canvas_path)
            if not overflow_path.isEmpty():
                stripe_brush = QBrush(QColor(160, 160, 160, 75), Qt.BDiagPattern)
                painter.fillPath(overflow_path, stripe_brush)

        # Crisp Canvas Boundary Outline
        border_pen = QPen(QColor("#2e2e2e"), 1)
        border_pen.setCosmetic(True)
        painter.setPen(border_pen)
        painter.setBrush(Qt.NoBrush)
        painter.drawRect(canvas_rect)

        # Outer framing rim
        outer_pen = QPen(QColor("#2a2c3a"), 1)
        outer_pen.setCosmetic(True)
        painter.setPen(outer_pen)
        painter.drawRect(canvas_rect.adjusted(-1, -1, 1, 1))

        # Corner guide brackets on the 4 canvas corners
        c_len = 14.0
        c_pen = QPen(QColor("#8c90a2"), 1.5)
        c_pen.setCosmetic(True)
        painter.setPen(c_pen)
        # Top-Left corner
        painter.drawLine(QPointF(0, 0), QPointF(c_len, 0))
        painter.drawLine(QPointF(0, 0), QPointF(0, c_len))
        # Top-Right corner
        painter.drawLine(QPointF(self.canvas_w, 0), QPointF(self.canvas_w - c_len, 0))
        painter.drawLine(QPointF(self.canvas_w, 0), QPointF(self.canvas_w, c_len))
        # Bottom-Left corner
        painter.drawLine(QPointF(0, self.canvas_h), QPointF(c_len, self.canvas_h))
        painter.drawLine(QPointF(0, self.canvas_h), QPointF(0, self.canvas_h - c_len))
        # Bottom-Right corner
        painter.drawLine(QPointF(self.canvas_w, self.canvas_h), QPointF(self.canvas_w - c_len, self.canvas_h))
        painter.drawLine(QPointF(self.canvas_w, self.canvas_h), QPointF(self.canvas_w, self.canvas_h - c_len))

        painter.restore()

        # Draw Selection Bounding Box & Handles
        if self.selected_item and self.selected_item.visible:
            self._draw_selection_gizmo(painter, self.selected_item)

    def _draw_selection_gizmo(self, painter: QPainter, item: MediaItem):
        scale, off_x, off_y = self._get_viewport_geometry()

        vp_t = QTransform()
        vp_t.translate(off_x, off_y)
        vp_t.scale(scale, scale)

        item_t = item.get_transform()
        total_t = item_t * vp_t

        painter.save()
        painter.setTransform(total_t)

        # Crisp Monochrome White Bounding Box
        pen = QPen(QColor("#ffffff"), 1)
        pen.setCosmetic(True)
        painter.setPen(pen)
        painter.setBrush(Qt.NoBrush)
        item_rect = QRectF(0, 0, item.width, item.height)
        painter.drawRect(item_rect)

        # Handle boxes (solid white with subtle dark border)
        hw = self.HANDLE_SIZE
        half_hw = hw / 2.0

        handles = self._get_local_handle_points(item)
        for idx, (hx, hy) in enumerate(handles[:8]):
            painter.setPen(QPen(QColor("#000000"), 1))
            painter.setBrush(QBrush(QColor("#ffffff")))
            painter.drawRect(QRectF(hx - half_hw, hy - half_hw, hw, hw))

        # Rotation Handle (Above Top-Center)
        rot_x, rot_y = handles[8]
        painter.setPen(QPen(QColor("#717482"), 1, Qt.DashLine))
        painter.drawLine(QPointF(item.width / 2.0, 0), QPointF(rot_x, rot_y))

        painter.setPen(QPen(QColor("#ffffff"), 1))
        painter.setBrush(QBrush(QColor("#181920")))
        painter.drawEllipse(QRectF(rot_x - half_hw, rot_y - half_hw, hw, hw))

        painter.restore()

    def _get_local_handle_points(self, item: MediaItem) -> list:
        w, h = item.width, item.height
        return [
            (0, 0),          # 0: TL
            (w / 2.0, 0),    # 1: T
            (w, 0),          # 2: TR
            (w, h / 2.0),    # 3: R
            (w, h),          # 4: BR
            (w / 2.0, h),    # 5: B
            (0, h),          # 6: BL
            (0, h / 2.0),    # 7: L
            (w / 2.0, -22.0) # 8: Rotation handle
        ]

    def _get_pinned_ratio(self, handle: int) -> Tuple[float, float]:
        if handle == self.HANDLE_TL:
            return (1.0, 1.0)
        elif handle == self.HANDLE_T:
            return (0.5, 1.0)
        elif handle == self.HANDLE_TR:
            return (0.0, 1.0)
        elif handle == self.HANDLE_R:
            return (0.0, 0.5)
        elif handle == self.HANDLE_BR:
            return (0.0, 0.0)
        elif handle == self.HANDLE_B:
            return (0.5, 0.0)
        elif handle == self.HANDLE_BL:
            return (1.0, 0.0)
        elif handle == self.HANDLE_L:
            return (1.0, 0.5)
        return (0.0, 0.0)

    def _draw_hud(self, painter: QPainter):
        # Top-left LIVE / OFFLINE Badge - Constant dimensions across states
        badge_rect = QRectF(14, 14, 72, 22)
        if self.is_live:
            painter.setBrush(QColor(255, 255, 255, 240))
            painter.setPen(Qt.NoPen)
            painter.drawRoundedRect(badge_rect, 3, 3)

            painter.setPen(QColor("#000000"))
            painter.setFont(QFont("Times New Roman", 9, QFont.Bold))
            painter.drawText(badge_rect, Qt.AlignCenter, "LIVE")
        else:
            painter.setBrush(QColor(20, 21, 26, 180))
            painter.setPen(QPen(QColor("#2d303c"), 1))
            painter.drawRoundedRect(badge_rect, 3, 3)

            painter.setPen(QColor("#717482"))
            painter.setFont(QFont("Times New Roman", 9, QFont.DemiBold))
            painter.drawText(badge_rect, Qt.AlignCenter, "OFFLINE")

        # Bottom-right Info Tag
        w, h = self.width(), self.height()
        painter.setBrush(QColor(16, 17, 22, 190))
        painter.setPen(QPen(QColor("#262834"), 1))
        tag_rect = QRectF(w - 180, h - 32, 166, 20)
        painter.drawRoundedRect(tag_rect, 3, 3)

        painter.setPen(QColor("#8c909e"))
        painter.setFont(QFont("Times New Roman", 8))
        painter.drawText(tag_rect, Qt.AlignCenter, self.status_info)

    # ---------------- Mouse Events & Hit Testing ----------------

    def mousePressEvent(self, event: QMouseEvent):
        if event.button() != Qt.LeftButton:
            return

        mouse_pt = event.position()

        # Check handles on currently selected item first
        if self.selected_item and self.selected_item.visible and not self.selected_item.locked:
            handle = self._hit_test_handles(self.selected_item, mouse_pt)
            if handle >= 0:
                self.active_handle = handle
                self.drag_start_mouse = mouse_pt
                self.initial_pos = QPointF(self.selected_item.pos_x, self.selected_item.pos_y)
                self.initial_size = (self.selected_item.width, self.selected_item.height)
                self.initial_rot = self.selected_item.rotation

                if handle == self.HANDLE_ROT:
                    self.mode = self.MODE_ROTATE
                else:
                    self.mode = self.MODE_RESIZE
                    ru, rv = self._get_pinned_ratio(handle)
                    init_t = self.selected_item.get_transform()
                    self.pinned_canvas_pt = init_t.map(
                        QPointF(ru * self.selected_item.width, rv * self.selected_item.height)
                    )
                return

        # Hit test scene items from top to bottom
        canvas_pt = self._to_canvas_coords(mouse_pt)
        clicked_item = None
        if self.current_scene:
            for item in reversed(self.current_scene.items):
                if not item.visible:
                    continue
                if self._hit_test_item_body(item, canvas_pt):
                    clicked_item = item
                    break

        if clicked_item:
            self.selected_item = clicked_item
            self.item_selected.emit(self.selected_item)
            if not self.selected_item.locked:
                self.mode = self.MODE_MOVE
                self.drag_start_mouse = mouse_pt
                self.initial_pos = QPointF(self.selected_item.pos_x, self.selected_item.pos_y)
        else:
            self.selected_item = None
            self.item_selected.emit(None)
            self.mode = self.MODE_NONE

        self.update()

    def mouseMoveEvent(self, event: QMouseEvent):
        mouse_pt = event.position()
        scale, _, _ = self._get_viewport_geometry()

        if self.mode == self.MODE_MOVE and self.selected_item and not self.selected_item.locked:
            dx = (mouse_pt.x() - self.drag_start_mouse.x()) / scale
            dy = (mouse_pt.y() - self.drag_start_mouse.y()) / scale
            self.selected_item.pos_x = self.initial_pos.x() + dx
            self.selected_item.pos_y = self.initial_pos.y() + dy
            self.transform_changed.emit(self.selected_item)
            self.update()

        elif self.mode == self.MODE_RESIZE and self.selected_item and not self.selected_item.locked:
            dx = (mouse_pt.x() - self.drag_start_mouse.x()) / scale
            dy = (mouse_pt.y() - self.drag_start_mouse.y()) / scale

            # Rotate delta into item's local coordinate frame
            rad = math.radians(-self.selected_item.rotation)
            local_dx = dx * math.cos(rad) - dy * math.sin(rad)
            local_dy = dx * math.sin(rad) + dy * math.cos(rad)

            init_w, init_h = self.initial_size
            new_w, new_h = init_w, init_h
            min_size = 20.0

            if self.active_handle in [self.HANDLE_TR, self.HANDLE_R, self.HANDLE_BR]:
                new_w = max(min_size, init_w + local_dx)
            elif self.active_handle in [self.HANDLE_TL, self.HANDLE_L, self.HANDLE_BL]:
                new_w = max(min_size, init_w - local_dx)

            if self.active_handle in [self.HANDLE_BL, self.HANDLE_B, self.HANDLE_BR]:
                new_h = max(min_size, init_h + local_dy)
            elif self.active_handle in [self.HANDLE_TL, self.HANDLE_T, self.HANDLE_TR]:
                new_h = max(min_size, init_h - local_dy)

            # Pinned opposite anchor math
            ru, rv = self._get_pinned_ratio(self.active_handle)
            delta_u = (ru - 0.5) * new_w
            delta_v = (rv - 0.5) * new_h

            rot_rad = math.radians(self.selected_item.rotation)
            rot_dx = delta_u * math.cos(rot_rad) - delta_v * math.sin(rot_rad)
            rot_dy = delta_u * math.sin(rot_rad) + delta_v * math.cos(rot_rad)

            new_center_x = self.pinned_canvas_pt.x() - rot_dx
            new_center_y = self.pinned_canvas_pt.y() - rot_dy

            self.selected_item.width = new_w
            self.selected_item.height = new_h
            self.selected_item.pos_x = new_center_x - new_w / 2.0
            self.selected_item.pos_y = new_center_y - new_h / 2.0
            self.transform_changed.emit(self.selected_item)
            self.update()

        elif self.mode == self.MODE_ROTATE and self.selected_item and not self.selected_item.locked:
            canvas_pt = self._to_canvas_coords(mouse_pt)
            center_x = self.selected_item.pos_x + self.selected_item.width / 2.0
            center_y = self.selected_item.pos_y + self.selected_item.height / 2.0

            angle_rad = math.atan2(canvas_pt.y() - center_y, canvas_pt.x() - center_x)
            deg = math.degrees(angle_rad) + 90.0
            if deg < 0:
                deg += 360.0
            deg = deg % 360.0

            self.selected_item.rotation = round(deg, 1)
            self.transform_changed.emit(self.selected_item)
            self.update()

        else:
            self._update_hover_cursor(mouse_pt)

    def mouseReleaseEvent(self, event: QMouseEvent):
        self.mode = self.MODE_NONE
        self.active_handle = -1
        self.unsetCursor()

    def mouseDoubleClickEvent(self, event: QMouseEvent):
        if event.button() == Qt.LeftButton and self.current_scene:
            canvas_pt = self._to_canvas_coords(event.position())
            for item in reversed(self.current_scene.items):
                if not item.visible:
                    continue
                if self._hit_test_item_body(item, canvas_pt):
                    if getattr(item, "is_missing", False) and item.item_type in ("photo", "video"):
                        self.item_relink_requested.emit(item)
                        event.accept()
                        return
                    break
        super().mouseDoubleClickEvent(event)

    def _update_hover_cursor(self, mouse_pt: QPointF):
        if self.selected_item and self.selected_item.visible and not self.selected_item.locked:
            handle = self._hit_test_handles(self.selected_item, mouse_pt)
            if handle == self.HANDLE_ROT:
                self.setCursor(Qt.PointingHandCursor)
                return
            elif handle in [self.HANDLE_TL, self.HANDLE_BR]:
                self.setCursor(Qt.SizeFDiagCursor)
                return
            elif handle in [self.HANDLE_TR, self.HANDLE_BL]:
                self.setCursor(Qt.SizeBDiagCursor)
                return
            elif handle in [self.HANDLE_T, self.HANDLE_B]:
                self.setCursor(Qt.SizeVerCursor)
                return
            elif handle in [self.HANDLE_L, self.HANDLE_R]:
                self.setCursor(Qt.SizeHorCursor)
                return

        canvas_pt = self._to_canvas_coords(mouse_pt)
        if self.selected_item and self._hit_test_item_body(self.selected_item, canvas_pt):
            self.setCursor(Qt.SizeAllCursor)
            return

        self.unsetCursor()

    def _hit_test_handles(self, item: MediaItem, mouse_widget_pt: QPointF) -> int:
        scale, off_x, off_y = self._get_viewport_geometry()
        vp_t = QTransform()
        vp_t.translate(off_x, off_y)
        vp_t.scale(scale, scale)

        total_t = item.get_transform() * vp_t
        handles = self._get_local_handle_points(item)
        threshold = 12.0

        for idx, (hx, hy) in enumerate(handles):
            widget_pt = total_t.map(QPointF(hx, hy))
            dist = math.hypot(widget_pt.x() - mouse_widget_pt.x(), widget_pt.y() - mouse_widget_pt.y())
            if dist <= threshold:
                return idx

        return -1

    def _hit_test_item_body(self, item: MediaItem, canvas_pt: QPointF) -> bool:
        inv_t, invertible = item.get_transform().inverted()
        if not invertible:
            return False
        local_pt = inv_t.map(canvas_pt)
        return 0 <= local_pt.x() <= item.width and 0 <= local_pt.y() <= item.height

