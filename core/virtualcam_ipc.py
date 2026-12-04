"""
PyCam Virtual Camera Shared Memory IPC
DirectShow kernel-level frame streaming pipeline.

Protocol Details:
- Named File Mapping: "OBSVirtualCamVideo" (COM driver mapping contract)
- Access: PAGE_READWRITE / FILE_MAP_ALL_ACCESS
- Pixel Format: NV12 (Y plane followed by interleaved UV plane)
- Buffering: Triple-buffered with 32-byte alignment
- Header Layout (uint32 array at mapped offset 0x0):
    0x00: write_counter (uint32) - incremented on each frame push
    0x04: read_counter  (uint32) - updated to match write_counter after copy
    0x08: state         (uint32) - 2: streaming/active, 3: stopping/stopped
    0x0c: offset_buf0   (uint32) - 0x60
    0x10: offset_buf1   (uint32) - aligned offset for buffer 1
    0x14: offset_buf2   (uint32) - aligned offset for buffer 2
    0x18: reserved      (uint32) - 0
    0x1c: width         (uint32) - frame width
    0x20: height        (uint32) - frame height
    0x24: reserved      (uint32) - 0
    0x28: interval      (uint64) - frame interval in 100-nanosecond units (10,000,000 // fps)
- Buffer Frame Start: offset + 0x20 (first 0x20 bytes reserved for frame header/timestamp)
"""

import os
import sys
import time
import ctypes
from ctypes import wintypes
import threading
import numpy as np
import cv2

kernel32 = ctypes.windll.kernel32

INVALID_HANDLE_VALUE = wintypes.HANDLE(-1)
PAGE_READWRITE = 0x04
FILE_MAP_ALL_ACCESS = 0xF001F

# Setup Win32 function signatures
kernel32.CreateFileMappingW.argtypes = [
    wintypes.HANDLE,
    ctypes.c_void_p,
    wintypes.DWORD,
    wintypes.DWORD,
    wintypes.DWORD,
    wintypes.LPCWSTR,
]
kernel32.CreateFileMappingW.restype = wintypes.HANDLE

kernel32.MapViewOfFile.argtypes = [
    wintypes.HANDLE,
    wintypes.DWORD,
    wintypes.DWORD,
    wintypes.DWORD,
    ctypes.c_size_t,
]
kernel32.MapViewOfFile.restype = ctypes.c_void_p

kernel32.FlushViewOfFile.argtypes = [ctypes.c_void_p, ctypes.c_size_t]
kernel32.FlushViewOfFile.restype = wintypes.BOOL

kernel32.UnmapViewOfFile.argtypes = [ctypes.c_void_p]
kernel32.UnmapViewOfFile.restype = wintypes.BOOL

kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
kernel32.CloseHandle.restype = wintypes.BOOL

class MEMORY_BASIC_INFORMATION(ctypes.Structure):
    _fields_ = [
        ("BaseAddress", ctypes.c_void_p),
        ("AllocationBase", ctypes.c_void_p),
        ("AllocationProtect", wintypes.DWORD),
        ("PartitionId", wintypes.WORD),
        ("RegionSize", ctypes.c_size_t),
        ("State", wintypes.DWORD),
        ("Protect", wintypes.DWORD),
        ("Type", wintypes.DWORD),
    ]

kernel32.VirtualQuery.argtypes = [ctypes.c_void_p, ctypes.POINTER(MEMORY_BASIC_INFORMATION), ctypes.c_size_t]
kernel32.VirtualQuery.restype = ctypes.c_size_t

# Fixed 32MB capacity prevents Windows named shared memory resize errors across aspect ratios
MAX_MAPPING_CAPACITY = 32 * 1024 * 1024


def release_stale_camera_locks():
    """
    Terminates any hung Chromium/Edge/Brave VideoCaptureService utility processes locking the DirectShow filter.
    Chromium's browser process automatically respawns VideoCaptureService cleanly on the next request.
    This frees exclusive DirectShow camera locks, resolves WebRTC 'NotReadableError' instantly,
    and forces the browser process to invalidate its in-memory device cache so new FriendlyNames appear live.
    Executes in <80ms using psutil with fallback to native taskkill.
    """
    try:
        import psutil
        my_pid = os.getpid()
        browser_names = ("chrome.exe", "msedge.exe", "brave.exe")
        for p in psutil.process_iter(["pid", "name"]):
            try:
                if p.info["pid"] == my_pid:
                    continue
                name = (p.info.get("name") or "").lower()
                if name in browser_names:
                    cmd = " ".join(p.cmdline() or ())
                    if "VideoCaptureService" in cmd or "video_capture.mojom" in cmd:
                        p.kill()
            except (psutil.NoSuchProcess, psutil.AccessDenied):
                pass
    except Exception as e:
        # Fallback to direct taskkill if psutil is unavailable
        try:
            import subprocess
            startupinfo = subprocess.STARTUPINFO()
            startupinfo.dwFlags |= subprocess.STARTF_USESHOWWINDOW
            startupinfo.wShowWindow = subprocess.SW_HIDE
            subprocess.run(
                ["taskkill", "/F", "/FI", "IMAGENAME eq chrome.exe", "/FI", "WINDOWTITLE eq video_capture*"],
                capture_output=True,
                timeout=1,
                startupinfo=startupinfo,
                creationflags=subprocess.CREATE_NO_WINDOW if sys.platform == "win32" else 0,
            )
        except Exception:
            pass


def sync_vcam_config(width: int, height: int, fps: int = 30):
    """
    Sync format config file %APPDATA%\\obs-virtualcam.txt used by
    pycam-module64.dll to discover pin resolution and interval.
    Format contract reversed from FUN_180002610: "%ux%ux%llu\\n".
    """
    try:
        appdata = os.environ.get("APPDATA")
        if appdata:
            cfg_path = os.path.join(appdata, "obs-virtualcam.txt")
            interval = 10_000_000 // max(1, fps)
            with open(cfg_path, "w", encoding="ascii") as f:
                f.write(f"{width}x{height}x{interval}\n")
    except Exception as e:
        print(f"[VirtualCam] Failed to sync config file: {e}")


def fit_image_to_canvas(img: np.ndarray, target_w: int, target_h: int) -> np.ndarray:
    """
    Proportionally fit an image of arbitrary aspect ratio (e.g. 1:1 square, 9:16 portrait)
    into the target virtual camera dimensions (e.g. 1280x720) with clean black letterbox/pillarbox bars.
    Guarantees no squashing, stretching, or geometric distortion.
    """
    h, w = img.shape[:2]
    if w == target_w and h == target_h:
        return img

    scale = min(target_w / max(1, w), target_h / max(1, h))
    new_w = max(2, (int(round(w * scale)) // 2) * 2)
    new_h = max(2, (int(round(h * scale)) // 2) * 2)

    resized = cv2.resize(img, (new_w, new_h), interpolation=cv2.INTER_LINEAR)

    canvas = np.zeros((target_h, target_w, 3), dtype=np.uint8)
    x_off = max(0, (target_w - new_w) // 2)
    y_off = max(0, (target_h - new_h) // 2)
    canvas[y_off : y_off + new_h, x_off : x_off + new_w] = resized
    return canvas


def bgr_to_nv12(bgr: np.ndarray) -> bytes:
    """Convert BGR uint8 image to NV12 byte stream."""
    h, w = bgr.shape[:2]
    # Ensure dimensions are even
    if h % 2 != 0 or w % 2 != 0:
        h = (h // 2) * 2
        w = (w // 2) * 2
        bgr = cv2.resize(bgr, (w, h), interpolation=cv2.INTER_AREA)

    i420 = cv2.cvtColor(bgr, cv2.COLOR_BGR2YUV_I420)
    y = i420[:h]
    u = i420[h : h + h // 4].reshape(-1)
    v = i420[h + h // 4 :].reshape(-1)

    uv = np.empty(h * w // 2, dtype=np.uint8)
    uv[0::2] = u
    uv[1::2] = v
    uv = uv.reshape((h // 2, w))

    return np.vstack((y, uv)).tobytes()


class PyCamWriter:
    """Writer for PyCam Virtual Camera shared memory interface."""

    def __init__(self, width: int = 1280, height: int = 720, fps: int = 30):
        self.width = (width // 2) * 2
        self.height = (height // 2) * 2
        self.fps = fps
        self.interval = 10_000_000 // max(1, fps)  # 100ns units

        self.frame_size = self.width * self.height * 3 // 2
        # Alignments reversed from win-dshow.dll FUN_18000e260:
        self.offset0 = 0x60
        self.offset1 = (self.frame_size + 0x9F) & ~0x1F
        self.offset2 = (self.frame_size + 0x3F + self.offset1) & ~0x1F
        self.total_size = (self.frame_size + 0x3F + self.offset2) & ~0x1F
        self.capacity = max(MAX_MAPPING_CAPACITY, self.total_size)

        self.buf_offsets = [self.offset0, self.offset1, self.offset2]

        self.h_map = None
        self.p_buf = None
        self.write_counter = 0
        self.is_active = False
        self.placeholder_nv12 = None
        self._standby_dirty_slots = 0
        self._nv12_buf = np.empty((self.height + self.height // 2, self.width), dtype=np.uint8)
        self._lock = threading.Lock()

    def _bgr_to_nv12_into_buf(self, bgr: np.ndarray) -> ctypes.c_void_p:
        """Convert BGR frame into pre-allocated NV12 buffer and return its memory pointer."""
        h, w = bgr.shape[:2]
        if h != self.height or w != self.width:
            bgr = fit_image_to_canvas(bgr, self.width, self.height)
            h, w = self.height, self.width

        i420 = cv2.cvtColor(bgr, cv2.COLOR_BGR2YUV_I420)
        self._nv12_buf[:h] = i420[:h]
        uv = self._nv12_buf[h:].reshape(-1)
        uv[0::2] = i420[h : h + h // 4].reshape(-1)
        uv[1::2] = i420[h + h // 4 :].reshape(-1)
        return self._nv12_buf.ctypes.data

    def _prepare_placeholder(self):
        """Loads assets/driver/placeholder.png (with disk NV12 cache) matching self.width x self.height."""
        try:
            from core import get_base_dir
            base_dir = get_base_dir()
            local_appdata = os.environ.get("LOCALAPPDATA") or os.environ.get("APPDATA") or ""
            driver_dir = os.path.join(local_appdata, "PyCamStudio", "driver") if local_appdata else ""
            candidate_paths = [
                os.path.join(base_dir, "assets", "driver", "placeholder.png"),
                os.path.join(driver_dir, "placeholder.png") if driver_dir else "",
            ]
            for p_path in candidate_paths:
                if p_path and os.path.exists(p_path):
                    st = os.stat(p_path)
                    stamp = f"{st.st_size}_{st.st_mtime_ns}"
                    cache_nv12 = (
                        os.path.join(driver_dir, f"placeholder_{self.width}x{self.height}.nv12")
                        if driver_dir
                        else ""
                    )
                    cache_meta = f"{cache_nv12}.meta" if cache_nv12 else ""

                    # Fast path: reuse pre-encoded NV12 bytes from disk cache (~1ms vs PNG decode + YUV resize)
                    if cache_nv12 and os.path.exists(cache_nv12) and os.path.exists(cache_meta):
                        try:
                            with open(cache_meta, "r", encoding="ascii") as mf:
                                saved_stamp = mf.read().strip()
                            if saved_stamp == stamp and os.path.getsize(cache_nv12) == self.frame_size:
                                with open(cache_nv12, "rb") as nf:
                                    self.placeholder_nv12 = nf.read()
                                return
                        except Exception:
                            pass

                    img = cv2.imread(p_path)
                    if img is not None:
                        fitted = fit_image_to_canvas(img, self.width, self.height)
                        self.placeholder_nv12 = bgr_to_nv12(fitted)
                        if cache_nv12:
                            try:
                                os.makedirs(driver_dir, exist_ok=True)
                                with open(cache_nv12, "wb") as nf:
                                    nf.write(self.placeholder_nv12)
                                with open(cache_meta, "w", encoding="ascii") as mf:
                                    mf.write(stamp)
                            except Exception:
                                pass
                        return
        except Exception as e:
            print(f"[VirtualCam] Note loading placeholder image: {e}")

        # Fallback to pure black NV12 (Y=0, UV=128)
        y_black = np.zeros((self.height, self.width), dtype=np.uint8)
        uv_black = np.full((self.height // 2, self.width), 128, dtype=np.uint8)
        self.placeholder_nv12 = np.vstack((y_black, uv_black)).tobytes()

    def start(self) -> bool:
        """Create named shared memory mapping and initialize header with synchronization."""
        with self._lock:
            if self.is_active:
                return True

            # Synchronize DirectShow filter config file before starting
            sync_vcam_config(self.width, self.height, self.fps)

            # Create or open file mapping with generous capacity to accommodate all resolutions
            h_map = kernel32.CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                None,
                PAGE_READWRITE,
                0,
                self.capacity,
                "OBSVirtualCamVideo",
            )
            ERROR_ALREADY_EXISTS = 183
            if ctypes.GetLastError() == ERROR_ALREADY_EXISTS and h_map:
                # Terminate any hung browser video capture worker processes locking stale handles
                release_stale_camera_locks()
                # Existing mapping was held open by a reader or stale process.
                # Verify whether the existing mapping is large enough for the current resolution.
                p_temp = kernel32.MapViewOfFile(h_map, FILE_MAP_ALL_ACCESS, 0, 0, 0)
                if p_temp:
                    mbi = MEMORY_BASIC_INFORMATION()
                    kernel32.VirtualQuery(ctypes.c_void_p(p_temp), ctypes.byref(mbi), ctypes.sizeof(mbi))
                    if mbi.RegionSize < self.total_size:
                        # Existing mapping is too small! Signal stop (state=3) and request release.
                        try:
                            hdr = (ctypes.c_uint32 * 3).from_address(p_temp)
                            hdr[2] = 3
                            kernel32.FlushViewOfFile(p_temp, 0)
                        except Exception:
                            pass
                        kernel32.UnmapViewOfFile(p_temp)
                        kernel32.CloseHandle(h_map)
                        # Broadcast device change to prompt reader to release handle
                        try:
                            ctypes.windll.user32.SendNotifyMessageW(0xFFFF, 0x0219, 0x0007, 0)
                        except Exception:
                            pass
                        time.sleep(0.15)
                        h_map = kernel32.CreateFileMappingW(
                            INVALID_HANDLE_VALUE,
                            None,
                            PAGE_READWRITE,
                            0,
                            self.capacity,
                            "OBSVirtualCamVideo",
                        )
                    else:
                        kernel32.UnmapViewOfFile(p_temp)

            self.h_map = h_map
            if not self.h_map:
                print(f"[VirtualCam] Failed to create file mapping. Error: {ctypes.GetLastError()}")
                return False

            self.p_buf = kernel32.MapViewOfFile(
                self.h_map, FILE_MAP_ALL_ACCESS, 0, 0, 0
            )
            if not self.p_buf:
                kernel32.CloseHandle(self.h_map)
                self.h_map = None
                print(f"[VirtualCam] Failed to map view. Error: {ctypes.GetLastError()}")
                return False

            # Verify actual mapped region size satisfies required buffer
            mbi = MEMORY_BASIC_INFORMATION()
            kernel32.VirtualQuery(ctypes.c_void_p(self.p_buf), ctypes.byref(mbi), ctypes.sizeof(mbi))
            if mbi.RegionSize < self.total_size:
                print(f"[VirtualCam] Mapped buffer ({mbi.RegionSize} bytes) is smaller than required ({self.total_size} bytes).")
                kernel32.UnmapViewOfFile(self.p_buf)
                kernel32.CloseHandle(self.h_map)
                self.p_buf = None
                self.h_map = None
                return False

            # Prepare pre-encoded placeholder NV12 frame BEFORE modifying shared memory
            self._prepare_placeholder()

            # Initialize all 3 triple buffers with placeholder NV12 and valid timestamps
            now_ts = int(time.time() * 10_000_000)
            for off in self.buf_offsets:
                ts_ptr = ctypes.cast(self.p_buf + off, ctypes.POINTER(ctypes.c_uint64))
                ts_ptr[0] = now_ts
                dest = self.p_buf + off + 0x20
                ctypes.memmove(dest, self.placeholder_nv12, len(self.placeholder_nv12))
            self._standby_dirty_slots = 0

            # Atomically construct and write valid header so reader threads NEVER see zero width/height
            header_data = (ctypes.c_uint32 * 12)(
                1,                                       # 0x00: write_counter
                1,                                       # 0x04: read_counter
                2,                                       # 0x08: state (SHARED_QUEUE_STATE_READY)
                self.offset0,                            # 0x0c: offset0
                self.offset1,                            # 0x10: offset1
                self.offset2,                            # 0x14: offset2
                0,                                       # 0x18: type = SHARED_QUEUE_TYPE_VIDEO
                self.width,                              # 0x1c: width
                self.height,                             # 0x20: height
                0,                                       # 0x24: reserved
                self.interval & 0xFFFFFFFF,              # 0x28: interval low
                (self.interval >> 32) & 0xFFFFFFFF,      # 0x2c: interval high
            )
            self.write_counter = 1
            ctypes.memmove(self.p_buf, header_data, ctypes.sizeof(header_data))
            kernel32.FlushViewOfFile(self.p_buf, 0x30)

            self.is_active = True
            print(
                f"[VirtualCam] Started mapping '{self.width}x{self.height} @ {self.fps}fps' (Ready in standby mode) "
                f"(size: {self.total_size} bytes, handle: {self.h_map})"
            )
            return True

    def write_standby_frame(self):
        """Pushes a standby placeholder frame into shared memory to keep DirectShow pipeline continuously alive."""
        with self._lock:
            if not self.is_active or not self.p_buf or self.placeholder_nv12 is None:
                return

            self.write_counter += 1
            buf_idx = self.write_counter % 3

            # Write timestamp (in 100ns units) at buffer header
            ts_ptr = ctypes.cast(self.p_buf + self.buf_offsets[buf_idx], ctypes.POINTER(ctypes.c_uint64))
            ts_ptr[0] = int(time.time() * 10_000_000)

            # Copy placeholder bytes only until all 3 triple-buffers are restored after live mode
            if self._standby_dirty_slots > 0:
                dest_ptr = self.p_buf + self.buf_offsets[buf_idx] + 0x20
                ctypes.memmove(dest_ptr, self.placeholder_nv12, len(self.placeholder_nv12))
                self._standby_dirty_slots -= 1

            header = (ctypes.c_uint32 * 12).from_address(self.p_buf)
            header[0] = self.write_counter
            header[1] = self.write_counter
            if header[2] != 2:
                header[2] = 2  # state: 2 = active (SHARED_QUEUE_STATE_READY)

    def write_frame(self, bgr_image: np.ndarray):
        """Send a BGR frame into the shared memory."""
        with self._lock:
            if not self.is_active or not self.p_buf:
                return

            src_ptr = self._bgr_to_nv12_into_buf(bgr_image)
            self._standby_dirty_slots = 3
            self.write_counter += 1
            buf_idx = self.write_counter % 3

            # Write timestamp (in 100ns units) at buffer header (first 8 bytes of 32-byte frame header)
            ts_ptr = ctypes.cast(self.p_buf + self.buf_offsets[buf_idx], ctypes.POINTER(ctypes.c_uint64))
            ts_ptr[0] = int(time.time() * 10_000_000)

            dest_ptr = self.p_buf + self.buf_offsets[buf_idx] + 0x20
            ctypes.memmove(dest_ptr, src_ptr, self.frame_size)

            header = (ctypes.c_uint32 * 12).from_address(self.p_buf)
            header[0] = self.write_counter
            header[1] = self.write_counter
            if header[2] != 2:
                header[2] = 2  # state: 2 = active (SHARED_QUEUE_STATE_READY)

    def stop(self):
        """Signal stop (state = 3), flush, wait for consumers to unmap, and close handle."""
        with self._lock:
            if not self.is_active:
                return

            self.is_active = False

            if self.p_buf:
                try:
                    header = (ctypes.c_uint32 * 3).from_address(self.p_buf)
                    header[2] = 3  # state = 3 (stopped)
                    kernel32.FlushViewOfFile(self.p_buf, 0x10)
                except Exception:
                    pass
                # Give attached DirectShow consumer thread (33ms interval) time to detect state 3 and unmap
                time.sleep(0.10)
                kernel32.UnmapViewOfFile(self.p_buf)
                self.p_buf = None

            if self.h_map:
                kernel32.CloseHandle(self.h_map)
                self.h_map = None

            print("[VirtualCam] Stopped and unmapped shared memory cleanly.")


# Backward compatibility alias
OBSVirtualCamWriter = PyCamWriter

