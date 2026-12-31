use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;
use std::time::Duration;

use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, DEVICE_STATE_ACTIVE, IAudioClient, IAudioRenderClient,
    IAudioSessionControl2, IAudioSessionEnumerator, IAudioSessionManager2, IMMDeviceEnumerator,
    MMDeviceEnumerator, WAVEFORMATEX, eConsole, eRender,
};
use windows::Win32::Media::MediaFoundation::{
    MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND,
    MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_SOURCE_READER_FIRST_AUDIO_STREAM, MFAudioFormat_PCM,
    MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Audio,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::core::{GUID, Interface, PCWSTR};

use super::mf_decoder::ensure_mf_started;
use super::types::{MAX_SPEED, MIN_SPEED, SharedAudioState, int64_to_propvariant, to_wide_null};

unsafe fn open_wasapi_client(device_id: Option<&str>) -> Option<(IAudioClient, u32, u16, u16)> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let dev = if let Some(id) = device_id
            && !id.is_empty()
        {
            let wid = to_wide_null(id);
            enumerator
                .GetDevice(PCWSTR(wid.as_ptr()))
                .or_else(|_| enumerator.GetDefaultAudioEndpoint(eRender, eConsole))
                .ok()?
        } else {
            enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?
        };

        let client: IAudioClient = dev.Activate(CLSCTX_ALL, None).ok()?;
        let mix_fmt_ptr = client.GetMixFormat().ok()?;
        let mix_fmt = *mix_fmt_ptr;
        let sample_rate = mix_fmt.nSamplesPerSec;
        let channels = mix_fmt.nChannels.max(1);

        let req_fmt = WAVEFORMATEX {
            wFormatTag: 1,
            nChannels: channels.min(2),
            nSamplesPerSec: sample_rate,
            nAvgBytesPerSec: sample_rate * (channels.min(2) as u32) * 2,
            nBlockAlign: channels.min(2) * 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let dur_100ns = 1_000_000i64;
        let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        if client
            .Initialize(AUDCLNT_SHAREMODE_SHARED, flags, dur_100ns, 0, &req_fmt, None)
            .is_err()
        {
            CoTaskMemFree(Some(mix_fmt_ptr as *const _));
            return None;
        }
        CoTaskMemFree(Some(mix_fmt_ptr as *const _));
        Some((client, sample_rate, req_fmt.nChannels, 16))
    }
}

pub fn spawn_audio_thread(
    file_path: String,
    shared: Arc<SharedAudioState>,
    init_ms: i64,
) -> JoinHandle<()> {
    std::thread::Builder::new()
        .name("myCamAudioOut".into())
        .spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            ensure_mf_started();

            let wpath = to_wide_null(&file_path);
            let Ok(reader) = MFCreateSourceReaderFromURL(PCWSTR(wpath.as_ptr()), None) else {
                return;
            };
            let Ok(aud_type) = MFCreateMediaType() else {
                return;
            };
            if aud_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).is_err()
                || aud_type.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM).is_err()
            {
                return;
            }
            if reader
                .SetCurrentMediaType(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32, None, &aud_type)
                .is_err()
            {
                return;
            }
            let Ok(cur_type) =
                reader.GetCurrentMediaType(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32)
            else {
                return;
            };

            let src_rate = cur_type
                .GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)
                .unwrap_or(44100)
                .max(8000);
            let src_ch = cur_type
                .GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)
                .unwrap_or(2)
                .clamp(1, 2) as usize;
            let src_bits = cur_type.GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE).unwrap_or(16);

            if init_ms > 0 {
                let pv = int64_to_propvariant(init_ms * 10_000);
                let _ = reader.SetCurrentPosition(&GUID::zeroed(), &pv);
            }

            let mut dev_id = shared.device_id.lock().ok().and_then(|g| g.clone());
            let mut client_opt = open_wasapi_client(dev_id.as_deref());
            let mut client_started = false;
            if let Some((ref c, _, _, _)) = client_opt
                && shared.is_playing.load(Ordering::Relaxed)
                && c.Start().is_ok()
            {
                client_started = true;
            }

            let mut pcm_queue: Vec<(f32, f32)> = Vec::new();
            let mut pcm_timestamps: Vec<i64> = Vec::new();
            let mut queue_base_ms = init_ms.max(0);
            let mut resample_frac: f64 = 0.0;
            let mut eos = false;

            while !shared.stop_flag.load(Ordering::Relaxed) {
                if shared.device_changed.swap(false, Ordering::SeqCst) {
                    if let Some((ref c, _, _, _)) = client_opt
                        && client_started
                    {
                        let _ = c.Stop();
                    }
                    client_started = false;
                    dev_id = shared.device_id.lock().ok().and_then(|g| g.clone());
                    client_opt = open_wasapi_client(dev_id.as_deref());
                    if let Some((ref c, _, _, _)) = client_opt
                        && shared.is_playing.load(Ordering::Relaxed)
                        && c.Start().is_ok()
                    {
                        client_started = true;
                    }
                }

                let seek_ms = shared.seek_req_ms.swap(-1, Ordering::SeqCst);
                if seek_ms >= 0 {
                    let pv = int64_to_propvariant(seek_ms * 10_000);
                    let _ = reader.SetCurrentPosition(&GUID::zeroed(), &pv);
                    pcm_queue.clear();
                    pcm_timestamps.clear();
                    resample_frac = 0.0;
                    queue_base_ms = seek_ms;
                    eos = false;
                    shared.audio_pos_ms.store(seek_ms, Ordering::Relaxed);
                }

                let playing = shared.is_playing.load(Ordering::Relaxed);
                let Some((ref client, out_rate, out_ch, _)) = client_opt else {
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                };

                if !playing {
                    shared.peak_l_bits.store(0.0f32.to_bits(), Ordering::Relaxed);
                    shared.peak_r_bits.store(0.0f32.to_bits(), Ordering::Relaxed);
                    if client_started {
                        let _ = client.Stop();
                        client_started = false;
                    }
                    std::thread::sleep(Duration::from_millis(12));
                    continue;
                } else if !client_started && client.Start().is_ok() {
                    client_started = true;
                }

                while pcm_queue.len() < 4096 && !eos && !shared.stop_flag.load(Ordering::Relaxed) {
                    let mut stream = 0u32;
                    let mut flags = 0u32;
                    let mut ts_100ns = 0i64;
                    let mut sample = None;
                    if reader
                        .ReadSample(
                            MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32,
                            0,
                            Some(&mut stream),
                            Some(&mut flags),
                            Some(&mut ts_100ns),
                            Some(&mut sample),
                        )
                        .is_err()
                    {
                        eos = true;
                        break;
                    }
                    if (flags & 0x2) != 0 {
                        if shared.is_looping.load(Ordering::Relaxed) {
                            let pv = int64_to_propvariant(0);
                            let _ = reader.SetCurrentPosition(&GUID::zeroed(), &pv);
                            queue_base_ms = 0;
                            continue;
                        } else {
                            eos = true;
                            break;
                        }
                    }
                    let Some(sample) = sample else {
                        continue;
                    };
                    let Ok(buf) = sample.ConvertToContiguousBuffer() else {
                        continue;
                    };
                    let mut ptr = std::ptr::null_mut();
                    let mut len = 0u32;
                    if buf.Lock(&mut ptr, None, Some(&mut len)).is_ok() && !ptr.is_null() {
                        let bytes = std::slice::from_raw_parts(ptr, len as usize);
                        let base_ms = ts_100ns / 10_000;
                        if src_bits == 16 {
                            let frame_sz = src_ch * 2;
                            for (idx, chunk) in bytes.chunks_exact(frame_sz).enumerate() {
                                let l = i16::from_le_bytes([chunk[0], chunk[1]]) as f32 / 32768.0;
                                let r = if src_ch >= 2 {
                                    i16::from_le_bytes([chunk[2], chunk[3]]) as f32 / 32768.0
                                } else {
                                    l
                                };
                                pcm_queue.push((l, r));
                                pcm_timestamps.push(base_ms + ((idx as i64) * 1000) / (src_rate as i64));
                            }
                        } else if src_bits == 32 {
                            let frame_sz = src_ch * 4;
                            for (idx, chunk) in bytes.chunks_exact(frame_sz).enumerate() {
                                let l = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                                let r = if src_ch >= 2 {
                                    f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]])
                                } else {
                                    l
                                };
                                pcm_queue.push((l, r));
                                pcm_timestamps.push(base_ms + ((idx as i64) * 1000) / (src_rate as i64));
                            }
                        }
                        let _ = buf.Unlock();
                    }
                }

                let Ok(buf_frames) = client.GetBufferSize() else {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                };
                let Ok(padding) = client.GetCurrentPadding() else {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                };
                let avail = buf_frames.saturating_sub(padding);
                if avail == 0 {
                    std::thread::sleep(Duration::from_millis(6));
                    continue;
                }

                let speed = f64::from_bits(shared.speed_bits.load(Ordering::Relaxed))
                    .clamp(MIN_SPEED, MAX_SPEED);
                let step = (src_rate as f64 * speed) / (out_rate as f64);
                let muted = shared.is_muted.load(Ordering::Relaxed);
                let vol = if muted {
                    0.0
                } else {
                    f32::from_bits(shared.volume_bits.load(Ordering::Relaxed))
                };

                let Ok(render_client): Result<IAudioRenderClient, _> = client.GetService() else {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                };

                let to_write = avail.min(2048);
                if let Ok(out_ptr) = render_client.GetBuffer(to_write) {
                    let out_i16 = std::slice::from_raw_parts_mut(
                        out_ptr as *mut i16,
                        (to_write as usize) * (out_ch as usize),
                    );
                    let mut frames_written = 0u32;
                    let mut chunk_peak_l = 0.0f32;
                    let mut chunk_peak_r = 0.0f32;

                    for f in 0..(to_write as usize) {
                        let i0 = resample_frac.floor() as usize;
                        if i0 + 1 >= pcm_queue.len() {
                            if eos {
                                let base = f * (out_ch as usize);
                                for c in 0..(out_ch as usize) {
                                    out_i16[base + c] = 0;
                                }
                                frames_written += 1;
                                continue;
                            }
                            break;
                        }
                        let frac = (resample_frac - i0 as f64) as f32;
                        let (l0, r0) = pcm_queue[i0];
                        let (l1, r1) = pcm_queue[i0 + 1];
                        let l = (l0 + (l1 - l0) * frac) * vol;
                        let r = (r0 + (r1 - r0) * frac) * vol;
                        chunk_peak_l = chunk_peak_l.max(l.abs().min(1.0));
                        chunk_peak_r = chunk_peak_r.max(r.abs().min(1.0));

                        let sl = (l.clamp(-1.0, 1.0) * 32767.0) as i16;
                        let sr = (r.clamp(-1.0, 1.0) * 32767.0) as i16;
                        let base = f * (out_ch as usize);
                        out_i16[base] = sl;
                        if out_ch >= 2 {
                            out_i16[base + 1] = sr;
                        }
                        if let Some(&ts) = pcm_timestamps.get(i0) {
                            queue_base_ms = ts;
                        }
                        resample_frac += step;
                        frames_written += 1;
                    }

                    let consumed = (resample_frac.floor() as usize).min(pcm_queue.len());
                    if consumed > 0 {
                        pcm_queue.drain(..consumed);
                        pcm_timestamps.drain(..consumed);
                        resample_frac -= consumed as f64;
                    }

                    if frames_written > 0 {
                        let _ = render_client.ReleaseBuffer(frames_written, 0);
                        shared.peak_l_bits.store(chunk_peak_l.to_bits(), Ordering::Relaxed);
                        shared.peak_r_bits.store(chunk_peak_r.to_bits(), Ordering::Relaxed);
                        shared.audio_pos_ms.store(queue_base_ms, Ordering::Relaxed);
                        shared.audio_clock_active.store(true, Ordering::Relaxed);
                    } else {
                        let _ = render_client.ReleaseBuffer(0, 0);
                        std::thread::sleep(Duration::from_millis(8));
                    }
                }
            }

            shared.peak_l_bits.store(0.0f32.to_bits(), Ordering::Relaxed);
            shared.peak_r_bits.store(0.0f32.to_bits(), Ordering::Relaxed);
            if let Some((ref c, _, _, _)) = client_opt
                && client_started
            {
                let _ = c.Stop();
            }
        })
        .expect("Failed to spawn audio thread")
}

/// Collects `root_pid` and all descendant PIDs (e.g. Chromium WebView2 audio subprocesses).
fn collect_descendant_pids(root_pid: u32) -> HashSet<u32> {
    let mut tree = HashSet::new();
    tree.insert(root_pid);
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return tree;
        };
        let mut pairs = Vec::new();
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                pairs.push((entry.th32ProcessID, entry.th32ParentProcessID));
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = windows::Win32::Foundation::CloseHandle(snap);

        let mut added = true;
        while added {
            added = false;
            for &(pid, ppid) in &pairs {
                if tree.contains(&ppid) && tree.insert(pid) {
                    added = true;
                }
            }
        }
    }
    tree
}

static WEBVIEW_PEAK_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static WEBVIEW_PEAK_ACTIVE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static WEBVIEW_METER_ONCE: std::sync::Once = std::sync::Once::new();

/// Ensures a single background COM MTA thread handles Toolhelp/MMDevice peak polling
/// so the WebView2 UI thread NEVER blocks inside WM_TIMER / DispatchMessageW.
pub fn cached_webview_tree_audio_peak(root_pid: u32) -> f32 {
    WEBVIEW_PEAK_ACTIVE.store(true, Ordering::Relaxed);
    WEBVIEW_METER_ONCE.call_once(move || {
        let _ = std::thread::Builder::new()
            .name("myCamWebViewMeter".into())
            .spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let mut idle_ticks = 0u32;
                loop {
                    if WEBVIEW_PEAK_ACTIVE.swap(false, Ordering::Relaxed) {
                        idle_ticks = 0;
                        let peak = query_webview_tree_audio_peak(root_pid);
                        WEBVIEW_PEAK_BITS.store(peak.to_bits(), Ordering::Relaxed);
                    } else {
                        idle_ticks = idle_ticks.saturating_add(1);
                        if idle_ticks > 6 {
                            WEBVIEW_PEAK_BITS.store(0, Ordering::Relaxed);
                        }
                    }
                    std::thread::sleep(Duration::from_millis(65));
                }
            });
    });
    f32::from_bits(WEBVIEW_PEAK_BITS.load(Ordering::Relaxed)).clamp(0.0, 1.0)
}

/// Queries Windows WASAPI session audio peak [0.0..1.0] across any active session belonging
/// to `root_pid` or its WebView2 child processes (excluding myCam's own video thread).
pub fn query_webview_tree_audio_peak(root_pid: u32) -> f32 {
    let pids = collect_descendant_pids(root_pid);
    unsafe {
        let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return 0.0;
        };
        let mut max_peak = 0.0f32;
        let Ok(coll) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else {
            return 0.0;
        };
        let dev_count = coll.GetCount().unwrap_or(0);
        for d in 0..dev_count {
            let Ok(dev) = coll.Item(d) else {
                continue;
            };
            let Ok(mgr): Result<IAudioSessionManager2, _> = dev.Activate(CLSCTX_ALL, None) else {
                continue;
            };
            let Ok(session_enum): Result<IAudioSessionEnumerator, _> = mgr.GetSessionEnumerator() else {
                continue;
            };
            let count = session_enum.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(ctrl) = session_enum.GetSession(i) else {
                    continue;
                };
                let Ok(ctrl2): Result<IAudioSessionControl2, _> = ctrl.cast() else {
                    continue;
                };
                let Ok(spid) = ctrl2.GetProcessId() else {
                    continue;
                };
                if spid != root_pid
                    && pids.contains(&spid)
                    && let Ok(meter) = ctrl.cast::<IAudioMeterInformation>()
                    && let Ok(peak) = meter.GetPeakValue()
                {
                    max_peak = max_peak.max(peak.clamp(0.0, 1.0));
                }
            }
        }
        max_peak
    }
}
