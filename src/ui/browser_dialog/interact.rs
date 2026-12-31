use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, PostMessageW, WM_APP};

use crate::core::media_item::FrameBuffer;

use super::DEFAULT_CSS;
use super::webview_host::run_webview_thread;

pub const WM_APP_CMD: u32 = WM_APP + 10;
pub const WM_APP_ACK: u32 = WM_APP + 11;
pub const IDT_ACK_TIMER: usize = 1001;
pub const IDT_METER_TIMER: usize = 1002;

static WV2_ARGS_ONCE: std::sync::Once = std::sync::Once::new();

pub fn ensure_webview2_browser_args() {
    WV2_ARGS_ONCE.call_once(|| {
        if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
            unsafe {
                std::env::set_var(
                    "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                    "--enable-gpu --disable-backgrounding-occluded-windows --disable-renderer-backgrounding --disable-background-timer-throttling --disable-extensions --disable-blink-features=DocumentPictureInPictureAPI --disable-features=CalculateNativeWinOcclusion,GlobalShortcutsPortal,HardwareMediaKeyHandling,LiveCaption,LocalNetworkAccessChecksWebSockets,MediaRouter,StorageNotificationService,WebBluetooth,EnableWindowsGamingInputDataFetcher --autoplay-policy=no-user-gesture-required",
                );
            }
        }
    });
}

pub enum BrowserCmd {
    ShowInteract(Option<isize>),
    HideInteract,
    SetLiveMode(bool),
    Navigate(String),
    InjectCss(String),
    UpdateSettings {
        url: String,
        width: i32,
        height: i32,
        custom_css: String,
    },
    SetAudioDevice(String),
    SetMuted(bool),
    SetVolume(f32),
    Destroy,
}

pub struct BrowserInteractDialog {
    pub is_open: bool,
    pub name: String,
    pub url: String,
    pub render_w: i32,
    pub render_h: i32,
    pub custom_css: String,
    pub audio_device_name: Option<String>,
    pub muted: bool,
    pub volume: f32,

    latest_frame: Arc<Mutex<Option<Arc<FrameBuffer>>>>,
    latest_frame_seq: Arc<AtomicU64>,
    last_consumed_seq: u64,
    navigated_url: Arc<Mutex<Option<String>>>,
    screencast_active_flag: Arc<AtomicBool>,
    interact_open_flag: Arc<AtomicBool>,
    audio_level_bits: Arc<AtomicU32>,
    cmd_tx: Option<mpsc::Sender<BrowserCmd>>,
    thread_hwnd: Arc<Mutex<Option<isize>>>,
    worker: Option<JoinHandle<()>>,
}

impl BrowserInteractDialog {
    pub fn new(
        name: &str,
        url: &str,
        width: i32,
        height: i32,
        audio_device_name: Option<&str>,
    ) -> Self {
        let latest_frame = Arc::new(Mutex::new(None));
        let latest_frame_seq = Arc::new(AtomicU64::new(0));
        let navigated_url = Arc::new(Mutex::new(None));
        let screencast_active_flag = Arc::new(AtomicBool::new(false));
        let interact_open_flag = Arc::new(AtomicBool::new(false));
        let audio_level_bits = Arc::new(AtomicU32::new(0));
        let thread_hwnd = Arc::new(Mutex::new(None));

        let (cmd_tx, cmd_rx) = mpsc::channel::<BrowserCmd>();

        let t_name = name.to_string();
        let t_url = url.to_string();
        let t_w = width.clamp(100, 7680);
        let t_h = height.clamp(100, 4320);
        let t_audio = audio_device_name.map(|s| s.to_string());

        let f_clone = Arc::clone(&latest_frame);
        let f_seq_clone = Arc::clone(&latest_frame_seq);
        let n_clone = Arc::clone(&navigated_url);
        let s_clone = Arc::clone(&screencast_active_flag);
        let o_clone = Arc::clone(&interact_open_flag);
        let a_clone = Arc::clone(&audio_level_bits);
        let h_clone = Arc::clone(&thread_hwnd);

        let worker = std::thread::Builder::new()
            .name(format!("myCam-webview-{}", name))
            .spawn(move || {
                run_webview_thread(
                    t_name, t_url, t_w, t_h, t_audio, cmd_rx, f_clone, f_seq_clone, n_clone,
                    s_clone, o_clone, a_clone, h_clone,
                );
            })
            .ok();

        Self {
            is_open: false,
            name: name.to_string(),
            url: url.to_string(),
            render_w: t_w,
            render_h: t_h,
            custom_css: DEFAULT_CSS.to_string(),
            audio_device_name: audio_device_name.map(|s| s.to_string()),
            muted: false,
            volume: 1.0,
            latest_frame,
            latest_frame_seq,
            last_consumed_seq: 0,
            navigated_url,
            screencast_active_flag,
            interact_open_flag,
            audio_level_bits,
            cmd_tx: Some(cmd_tx),
            thread_hwnd,
            worker,
        }
    }

    fn send_cmd(&self, cmd: BrowserCmd) {
        if let Some(ref tx) = self.cmd_tx {
            let _ = tx.send(cmd);
        }
        if let Ok(guard) = self.thread_hwnd.lock()
            && let Some(raw_hwnd) = *guard
        {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(raw_hwnd as *mut c_void)),
                    WM_APP_CMD,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn inject_css(&mut self, css: &str) {
        self.custom_css = css.to_string();
        self.send_cmd(BrowserCmd::InjectCss(css.to_string()));
    }

    pub fn take_navigated_url(&mut self) -> Option<String> {
        if let Ok(mut guard) = self.navigated_url.lock() {
            return guard.take();
        }
        None
    }

    pub fn screencast_active(&self) -> bool {
        self.screencast_active_flag.load(Ordering::Relaxed)
    }

    pub fn hwnd_raw(&self) -> Option<isize> {
        self.thread_hwnd.lock().ok().and_then(|g| *g)
    }

    pub fn clone_frame_source(
        &self,
    ) -> (Arc<Mutex<Option<Arc<FrameBuffer>>>>, Arc<AtomicU64>) {
        (Arc::clone(&self.latest_frame), Arc::clone(&self.latest_frame_seq))
    }

    pub fn request_frame_capture(&mut self) -> Option<Arc<FrameBuffer>> {
        self.is_open = self.interact_open_flag.load(Ordering::Relaxed);
        let seq = self.latest_frame_seq.load(Ordering::Acquire);
        if seq > self.last_consumed_seq
            && let Ok(guard) = self.latest_frame.lock()
            && let Some(ref fb) = *guard
        {
            self.last_consumed_seq = seq;
            return Some(Arc::clone(fb));
        }
        None
    }

    pub fn set_audio_device(&mut self, device_desc: &str) {
        self.audio_device_name = Some(device_desc.to_string());
        self.send_cmd(BrowserCmd::SetAudioDevice(device_desc.to_string()));
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if muted {
            self.audio_level_bits.store(0, Ordering::Relaxed);
        }
        self.send_cmd(BrowserCmd::SetMuted(muted));
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        if self.volume <= 0.001 {
            self.audio_level_bits.store(0, Ordering::Relaxed);
        }
        self.send_cmd(BrowserCmd::SetVolume(self.volume));
    }

    pub fn audio_level(&self) -> f32 {
        f32::from_bits(self.audio_level_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0)
    }

    pub fn set_live_mode(&mut self, live: bool) {
        self.send_cmd(BrowserCmd::SetLiveMode(live));
    }

    pub fn is_interact_open(&self) -> bool {
        self.interact_open_flag.load(Ordering::Acquire)
    }

    pub fn show_interact(&mut self) {
        self.show_interact_with_owner(None);
    }

    pub fn show_interact_with_owner(&mut self, owner_hwnd: Option<isize>) {
        self.is_open = true;
        self.interact_open_flag.store(true, Ordering::Release);
        unsafe {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
        }
        self.send_cmd(BrowserCmd::ShowInteract(owner_hwnd));
    }

    pub fn hide_interact(&mut self) {
        self.is_open = false;
        self.interact_open_flag.store(false, Ordering::Relaxed);
        self.send_cmd(BrowserCmd::HideInteract);
    }

    pub fn update_settings(&mut self, url: &str, w: i32, h: i32, custom_css: &str) {
        self.url = url.to_string();
        self.render_w = w.clamp(100, 7680);
        self.render_h = h.clamp(100, 4320);
        self.custom_css = custom_css.to_string();
        self.send_cmd(BrowserCmd::UpdateSettings {
            url: self.url.clone(),
            width: self.render_w,
            height: self.render_h,
            custom_css: self.custom_css.clone(),
        });
    }

    pub fn destroy_dialog(&mut self) {
        self.is_open = false;
        self.send_cmd(BrowserCmd::Destroy);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
        self.cmd_tx = None;
    }
}

impl Drop for BrowserInteractDialog {
    fn drop(&mut self) {
        if self.worker.is_some() {
            self.destroy_dialog();
        }
    }
}
