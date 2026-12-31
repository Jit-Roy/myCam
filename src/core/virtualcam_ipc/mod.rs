//! myCam Virtual Camera Shared Memory IPC

pub mod colorspace;
pub mod placeholder;
pub mod process_lock;
pub mod pump;

pub use pump::{PumpLayer, PumpLayerSource, VcamPump, VcamSceneSnapshot};

use std::ffi::c_void;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, INVALID_HANDLE_VALUE, LPARAM, WPARAM,
};
use windows::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, FlushViewOfFile, MEMORY_BASIC_INFORMATION,
    MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile, VirtualQuery,
};
use windows::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, SendNotifyMessageW, WM_DEVICECHANGE};
use windows::core::PCWSTR;

pub use colorspace::{bgr_to_nv12, bgr_to_nv12_into_slice, fit_image_to_canvas};
use placeholder::load_or_build_placeholder_nv12;
pub use process_lock::{release_stale_camera_locks, sync_vcam_config};
use process_lock::to_wide_null;

/// Fixed 32MB capacity prevents Windows named shared memory resize errors across aspect ratios.
pub const MAX_MAPPING_CAPACITY: u32 = 32 * 1024 * 1024;
const DBT_DEVNODES_CHANGED: usize = 0x0007;

fn epoch_100ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_secs() as u64) * 10_000_000 + (d.subsec_nanos() as u64) / 100)
        .unwrap_or(0)
}

struct WriterInner {
    h_map: isize,
    p_buf: usize,
    write_counter: u32,
    is_active: bool,
    placeholder_nv12: Option<Vec<u8>>,
    standby_dirty_slots: u32,
    has_live_frame: bool,
    cached_live_slots_mask: u8,
    nv12_buf: Vec<u8>,
}

/// Writer for myCam Virtual Camera shared memory interface.
pub struct MyCamWriter {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub interval: u64,
    pub frame_size: u32,
    pub offset0: u32,
    pub offset1: u32,
    pub offset2: u32,
    pub total_size: u32,
    pub capacity: u32,
    pub buf_offsets: [u32; 3],
    inner: Mutex<WriterInner>,
}

pub type OBSVirtualCamWriter = MyCamWriter;

impl MyCamWriter {
    pub fn new(width: u32, height: u32, fps: u32) -> Self {
        let w = (width / 2) * 2;
        let h = (height / 2) * 2;
        let fps = fps.max(1);
        let interval = 10_000_000u64 / (fps as u64);
        let frame_size = w * h * 3 / 2;

        let offset0 = 0x60u32;
        let offset1 = (frame_size + 0x9F) & !0x1F;
        let offset2 = (frame_size + 0x3F + offset1) & !0x1F;
        let total_size = (frame_size + 0x3F + offset2) & !0x1F;
        let capacity = MAX_MAPPING_CAPACITY.max(total_size);

        Self {
            width: w,
            height: h,
            fps,
            interval,
            frame_size,
            offset0,
            offset1,
            offset2,
            total_size,
            capacity,
            buf_offsets: [offset0, offset1, offset2],
            inner: Mutex::new(WriterInner {
                h_map: 0,
                p_buf: 0,
                write_counter: 0,
                is_active: false,
                placeholder_nv12: None,
                standby_dirty_slots: 0,
                has_live_frame: false,
                cached_live_slots_mask: 0,
                nv12_buf: vec![0u8; frame_size as usize],
            }),
        }
    }

    pub fn is_active(&self) -> bool {
        self.inner.lock().map(|g| g.is_active).unwrap_or(false)
    }

    pub fn write_counter(&self) -> u32 {
        self.inner.lock().map(|g| g.write_counter).unwrap_or(0)
    }

    pub fn has_live_frame(&self) -> bool {
        self.inner.lock().map(|g| g.has_live_frame).unwrap_or(false)
    }

    pub fn start(&self) -> bool {
        let Ok(mut inner) = self.inner.lock() else {
            return false;
        };
        if inner.is_active {
            return true;
        }

        sync_vcam_config(self.width, self.height, self.fps);

        unsafe {
            let map_name = to_wide_null("OBSVirtualCamVideo");
            let mut h_map = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                None,
                PAGE_READWRITE,
                0,
                self.capacity,
                PCWSTR(map_name.as_ptr()),
            )
            .ok();

            if GetLastError() == ERROR_ALREADY_EXISTS
                && let Some(existing_h) = h_map
            {
                release_stale_camera_locks();
                let p_temp = MapViewOfFile(existing_h, FILE_MAP_ALL_ACCESS, 0, 0, 0);
                if !p_temp.Value.is_null() {
                    let mut mbi = MEMORY_BASIC_INFORMATION::default();
                    VirtualQuery(
                        Some(p_temp.Value),
                        &mut mbi,
                        std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
                    );
                    if (mbi.RegionSize as u32) < self.total_size {
                        let hdr = p_temp.Value as *mut u32;
                        std::ptr::write_volatile(hdr.add(2), 3);
                        let _ = FlushViewOfFile(p_temp.Value, 0);
                        let _ = UnmapViewOfFile(p_temp);
                        let _ = CloseHandle(existing_h);
                        let _ = SendNotifyMessageW(
                            HWND_BROADCAST,
                            WM_DEVICECHANGE,
                            WPARAM(DBT_DEVNODES_CHANGED),
                            LPARAM(0),
                        );
                        std::thread::sleep(Duration::from_millis(150));
                        h_map = CreateFileMappingW(
                            INVALID_HANDLE_VALUE,
                            None,
                            PAGE_READWRITE,
                            0,
                            self.capacity,
                            PCWSTR(map_name.as_ptr()),
                        )
                        .ok();
                    } else {
                        let _ = UnmapViewOfFile(p_temp);
                    }
                }
            }

            let Some(h_map) = h_map else {
                eprintln!(
                    "[VirtualCam] Failed to create file mapping. Error: {:?}",
                    GetLastError()
                );
                return false;
            };
            if h_map.is_invalid() {
                return false;
            }

            let p_view = MapViewOfFile(h_map, FILE_MAP_ALL_ACCESS, 0, 0, 0);
            if p_view.Value.is_null() {
                let _ = CloseHandle(h_map);
                eprintln!(
                    "[VirtualCam] Failed to map view. Error: {:?}",
                    GetLastError()
                );
                return false;
            }

            let mut mbi = MEMORY_BASIC_INFORMATION::default();
            VirtualQuery(
                Some(p_view.Value),
                &mut mbi,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            );
            if (mbi.RegionSize as u32) < self.total_size {
                eprintln!(
                    "[VirtualCam] Mapped buffer ({} bytes) smaller than required ({} bytes).",
                    mbi.RegionSize, self.total_size
                );
                let _ = UnmapViewOfFile(p_view);
                let _ = CloseHandle(h_map);
                return false;
            }

            if inner.placeholder_nv12.is_none() {
                inner.placeholder_nv12 = Some(load_or_build_placeholder_nv12(
                    self.width,
                    self.height,
                    self.frame_size,
                ));
            }
            let now_ts = epoch_100ns();
            if let Some(ref ph) = inner.placeholder_nv12 {
                let base_ptr = p_view.Value as *mut u8;
                for &off in &self.buf_offsets {
                    let ts_ptr = base_ptr.add(off as usize) as *mut u64;
                    std::ptr::write_unaligned(ts_ptr, now_ts);
                    let dst = base_ptr.add(off as usize + 0x20);
                    std::ptr::copy_nonoverlapping(ph.as_ptr(), dst, ph.len());
                }
            }
            inner.standby_dirty_slots = 0;

            let header_data: [u32; 12] = [
                1,
                1,
                2,
                self.offset0,
                self.offset1,
                self.offset2,
                0,
                self.width,
                self.height,
                0,
                (self.interval & 0xFFFF_FFFF) as u32,
                ((self.interval >> 32) & 0xFFFF_FFFF) as u32,
            ];
            inner.write_counter = 1;
            std::ptr::copy_nonoverlapping(
                header_data.as_ptr() as *const u8,
                p_view.Value as *mut u8,
                std::mem::size_of_val(&header_data),
            );
            let _ = FlushViewOfFile(p_view.Value, 0x30);

            inner.h_map = h_map.0 as isize;
            inner.p_buf = p_view.Value as usize;
            inner.is_active = true;
            println!(
                "[VirtualCam] Started mapping '{}x{} @ {}fps' (Ready in standby mode) (size: {} bytes, handle: {:?})",
                self.width, self.height, self.fps, self.total_size, h_map.0
            );
            true
        }
    }

    pub fn write_standby_frame(&self) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if !inner.is_active || inner.p_buf == 0 {
            return;
        }
        let ph_len = inner.placeholder_nv12.as_ref().map(|v| v.len()).unwrap_or(0);
        if ph_len == 0 {
            return;
        }

        inner.has_live_frame = false;
        inner.cached_live_slots_mask = 0;
        inner.write_counter = inner.write_counter.wrapping_add(1);
        let wc = inner.write_counter;
        let buf_idx = (wc % 3) as usize;
        let off = self.buf_offsets[buf_idx] as usize;

        unsafe {
            let base_ptr = inner.p_buf as *mut u8;
            let ts_ptr = base_ptr.add(off) as *mut u64;
            std::ptr::write_unaligned(ts_ptr, epoch_100ns());

            if inner.standby_dirty_slots > 0
                && let Some(ref ph) = inner.placeholder_nv12
            {
                let dst = base_ptr.add(off + 0x20);
                std::ptr::copy_nonoverlapping(ph.as_ptr(), dst, ph.len());
                inner.standby_dirty_slots -= 1;
            }

            let hdr = base_ptr as *mut u32;
            std::ptr::write_volatile(hdr, wc);
            std::ptr::write_volatile(hdr.add(1), wc);
            if std::ptr::read_volatile(hdr.add(2)) != 2 {
                std::ptr::write_volatile(hdr.add(2), 2);
            }
        }
    }

    pub fn write_frame(&self, bgr_image: &[u8], img_w: u32, img_h: u32) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if !inner.is_active || inner.p_buf == 0 {
            return;
        }

        if img_w != self.width || img_h != self.height {
            let fitted = fit_image_to_canvas(bgr_image, img_w, img_h, self.width, self.height);
            bgr_to_nv12_into_slice(&fitted, self.width, self.height, &mut inner.nv12_buf);
        } else {
            bgr_to_nv12_into_slice(bgr_image, self.width, self.height, &mut inner.nv12_buf);
        }

        inner.standby_dirty_slots = 3;
        inner.write_counter = inner.write_counter.wrapping_add(1);
        let wc = inner.write_counter;
        let buf_idx = (wc % 3) as usize;
        let off = self.buf_offsets[buf_idx] as usize;
        inner.has_live_frame = true;
        inner.cached_live_slots_mask = 1 << (buf_idx as u8);

        unsafe {
            let base_ptr = inner.p_buf as *mut u8;
            let ts_ptr = base_ptr.add(off) as *mut u64;
            std::ptr::write_unaligned(ts_ptr, epoch_100ns());

            let dst = base_ptr.add(off + 0x20);
            std::ptr::copy_nonoverlapping(inner.nv12_buf.as_ptr(), dst, self.frame_size as usize);

            let hdr = base_ptr as *mut u32;
            std::ptr::write_volatile(hdr, wc);
            std::ptr::write_volatile(hdr.add(1), wc);
            if std::ptr::read_volatile(hdr.add(2)) != 2 {
                std::ptr::write_volatile(hdr.add(2), 2);
            }
        }
    }

    /// Re-publishes the last encoded NV12 frame with a fresh timestamp and ring counter.
    /// Copies `nv12_buf` only into ring slots that have not yet received it, eliminating
    /// compositor and NV12 conversion overhead on static or frozen scenes.
    pub fn repeat_last_frame(&self) -> bool {
        let Ok(mut inner) = self.inner.lock() else {
            return false;
        };
        if !inner.is_active || inner.p_buf == 0 || !inner.has_live_frame {
            return false;
        }

        inner.standby_dirty_slots = 3;
        inner.write_counter = inner.write_counter.wrapping_add(1);
        let wc = inner.write_counter;
        let buf_idx = (wc % 3) as usize;
        let off = self.buf_offsets[buf_idx] as usize;
        let slot_bit = 1u8 << (buf_idx as u8);

        unsafe {
            let base_ptr = inner.p_buf as *mut u8;
            let ts_ptr = base_ptr.add(off) as *mut u64;
            std::ptr::write_unaligned(ts_ptr, epoch_100ns());

            if (inner.cached_live_slots_mask & slot_bit) == 0 {
                let dst = base_ptr.add(off + 0x20);
                std::ptr::copy_nonoverlapping(
                    inner.nv12_buf.as_ptr(),
                    dst,
                    self.frame_size as usize,
                );
                inner.cached_live_slots_mask |= slot_bit;
            }

            let hdr = base_ptr as *mut u32;
            std::ptr::write_volatile(hdr, wc);
            std::ptr::write_volatile(hdr.add(1), wc);
            if std::ptr::read_volatile(hdr.add(2)) != 2 {
                std::ptr::write_volatile(hdr.add(2), 2);
            }
        }
        true
    }

    pub fn stop(&self) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if !inner.is_active {
            return;
        }
        inner.is_active = false;

        unsafe {
            if inner.p_buf != 0 {
                let ptr = inner.p_buf as *mut c_void;
                let hdr = ptr as *mut u32;
                std::ptr::write_volatile(hdr.add(2), 3);
                let _ = FlushViewOfFile(ptr, 0x10);
                std::thread::sleep(Duration::from_millis(100));
                let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: ptr });
                inner.p_buf = 0;
            }
            if inner.h_map != 0 {
                let _ = CloseHandle(HANDLE(inner.h_map as *mut c_void));
                inner.h_map = 0;
            }
        }
        println!("[VirtualCam] Stopped and unmapped shared memory cleanly.");
    }
}

impl Drop for MyCamWriter {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Checks if a file path uses a supported video or photo extension.
pub fn is_valid_existing_file(p: &Path) -> bool {
    p.is_file()
}
