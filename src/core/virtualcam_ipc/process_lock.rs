use std::fs;
use std::path::PathBuf;

#[cfg(target_os = "windows")]
pub fn to_wide_null(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Terminates hung Chromium/Edge/Brave VideoCaptureService utility processes locking the DirectShow filter.
pub fn release_stale_camera_locks() {
    #[cfg(target_os = "windows")]
    unsafe {
        use std::ffi::c_void;
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        };
        use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
        use windows::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, PROCESS_VM_READ,
            TerminateProcess,
        };
        use windows::core::{PCWSTR, PWSTR};

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let my_pid = std::process::id();
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return;
        };
        if snap == INVALID_HANDLE_VALUE {
            return;
        }

        type NtQueryFn = unsafe extern "system" fn(HANDLE, u32, *mut c_void, u32, *mut u32) -> i32;
        let nt_query: Option<NtQueryFn> = {
            let ntdll_name = to_wide_null("ntdll.dll");
            GetModuleHandleW(PCWSTR(ntdll_name.as_ptr())).ok().and_then(|h| {
                GetProcAddress(h, windows::core::s!("NtQueryInformationProcess"))
                    .map(|p| std::mem::transmute::<_, NtQueryFn>(p))
            })
        };

        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };

        if Process32FirstW(snap, &mut pe).is_ok() {
            loop {
                let pid = pe.th32ProcessID;
                if pid != 0 && pid != my_pid {
                    let len = pe
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(pe.szExeFile.len());
                    let exe_name = String::from_utf16_lossy(&pe.szExeFile[..len]).to_lowercase();
                    if matches!(exe_name.as_str(), "chrome.exe" | "msedge.exe" | "brave.exe") {
                        let mut is_capture_worker = false;
                        if let Some(ntq) = nt_query
                            && let Ok(h_proc) = OpenProcess(
                                PROCESS_QUERY_LIMITED_INFORMATION
                                    | PROCESS_VM_READ
                                    | PROCESS_TERMINATE,
                                false,
                                pid,
                            )
                        {
                            let mut buf = vec![0u8; 8192];
                            let mut ret_len = 0u32;
                            let status = ntq(
                                h_proc,
                                60,
                                buf.as_mut_ptr() as *mut c_void,
                                buf.len() as u32,
                                &mut ret_len,
                            );
                            if status >= 0 && (ret_len as usize) >= std::mem::size_of::<[usize; 2]>() {
                                #[repr(C)]
                                struct UnicodeStr {
                                    length: u16,
                                    _max_length: u16,
                                    buffer: PWSTR,
                                }
                                let us = &*(buf.as_ptr() as *const UnicodeStr);
                                if !us.buffer.is_null() && us.length > 0 {
                                    let count = (us.length / 2) as usize;
                                    let slice = std::slice::from_raw_parts(us.buffer.0, count);
                                    let cmd = String::from_utf16_lossy(slice);
                                    if cmd.contains("VideoCaptureService")
                                        || cmd.contains("video_capture.mojom")
                                    {
                                        is_capture_worker = true;
                                    }
                                }
                            }
                            if is_capture_worker {
                                let _ = TerminateProcess(h_proc, 1);
                            }
                            let _ = CloseHandle(h_proc);
                        } else if nt_query.is_none() {
                            let _ = Command::new("taskkill")
                                .args([
                                    "/F",
                                    "/FI",
                                    "IMAGENAME eq chrome.exe",
                                    "/FI",
                                    "WINDOWTITLE eq video_capture*",
                                ])
                                .creation_flags(CREATE_NO_WINDOW)
                                .output();
                        }
                    }
                }
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
}

/// Sync format config file %APPDATA%\obs-virtualcam.txt used by mycam-module64.dll.
pub fn sync_vcam_config(width: u32, height: u32, fps: u32) {
    let interval = 10_000_000u64 / (fps.max(1) as u64);
    if let Ok(appdata) = std::env::var("APPDATA")
        && !appdata.is_empty()
    {
        let cfg_path = PathBuf::from(appdata).join("obs-virtualcam.txt");
        if let Err(e) = fs::write(&cfg_path, format!("{width}x{height}x{interval}\n")) {
            eprintln!("[VirtualCam] Failed to sync config file: {e}");
        }
    }
}
