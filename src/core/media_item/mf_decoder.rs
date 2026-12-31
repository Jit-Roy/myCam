use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Media::MediaFoundation::{
    IMFMediaType, IMFSourceReader, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE,
    MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_PD_DURATION, MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING,
    MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READER_MEDIASOURCE, MF_VERSION,
    MFCreateAttributes, MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Video,
    MFSTARTUP_FULL, MFStartup, MFVideoFormat_RGB32,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::{GUID, PCWSTR};

use super::types::{
    FrameBuffer, MAX_SPEED, MIN_SPEED, SharedAudioState, VideoWorkerShared, int64_to_propvariant,
    propvariant_to_i64, to_wide_null,
};

pub fn ensure_mf_started() {
    static MF_ONCE: std::sync::Once = std::sync::Once::new();
    MF_ONCE.call_once(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
    });
}

pub unsafe fn open_video_reader(
    path: &str,
    init_ms: i64,
) -> Option<(IMFSourceReader, u32, u32, f64, i64, i32)> {
    ensure_mf_started();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 1).ok()?;
        let attrs = attrs?;
        attrs
            .SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
            .ok()?;

        let wpath = to_wide_null(path);
        let reader = MFCreateSourceReaderFromURL(PCWSTR(wpath.as_ptr()), &attrs).ok()?;

        let out_type: IMFMediaType = MFCreateMediaType().ok()?;
        out_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).ok()?;
        out_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).ok()?;
        reader
            .SetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, None, &out_type)
            .ok()?;

        let cur_type = reader
            .GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)
            .ok()?;
        let packed_size = cur_type.GetUINT64(&MF_MT_FRAME_SIZE).ok()?;
        let w = ((packed_size >> 32) & 0xFFFF_FFFF) as u32;
        let h = (packed_size & 0xFFFF_FFFF) as u32;
        if w == 0 || h == 0 {
            return None;
        }

        let mut fps = 30.0f64;
        if let Ok(packed_fps) = cur_type.GetUINT64(&MF_MT_FRAME_RATE) {
            let num = ((packed_fps >> 32) & 0xFFFF_FFFF) as f64;
            let den = (packed_fps & 0xFFFF_FFFF) as f64;
            if den > 0.0 && num > 0.0 {
                let f = num / den;
                if f > 0.0 && f <= 120.0 {
                    fps = f;
                }
            }
        }

        let default_stride = cur_type
            .GetUINT32(&MF_MT_DEFAULT_STRIDE)
            .map(|v| v as i32)
            .unwrap_or((w * 4) as i32);

        let dur_100ns = reader
            .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
            .map(|pv| propvariant_to_i64(&pv))
            .unwrap_or(0);
        let duration_ms = dur_100ns / 10_000;

        if init_ms > 0 {
            let pv = int64_to_propvariant(init_ms * 10_000);
            let _ = reader.SetCurrentPosition(&GUID::zeroed(), &pv);
        }

        Some((reader, w, h, fps, duration_ms, default_stride))
    }
}

pub unsafe fn read_next_video_frame(
    reader: &IMFSourceReader,
    w: u32,
    h: u32,
    default_stride: i32,
) -> Result<Option<(FrameBuffer, i64)>, ()> {
    unsafe {
        loop {
            let mut actual_stream = 0u32;
            let mut flags = 0u32;
            let mut timestamp_100ns = 0i64;
            let mut sample = None;

            if reader
                .ReadSample(
                    MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                    0,
                    Some(&mut actual_stream),
                    Some(&mut flags),
                    Some(&mut timestamp_100ns),
                    Some(&mut sample),
                )
                .is_err()
            {
                return Err(());
            }

            if (flags & 0x2) != 0 {
                return Ok(None);
            }

            let Some(sample) = sample else {
                continue;
            };
            let Ok(media_buf) = sample.ConvertToContiguousBuffer() else {
                continue;
            };

            let mut ptr: *mut u8 = std::ptr::null_mut();
            let mut cur_len = 0u32;
            if media_buf.Lock(&mut ptr, None, Some(&mut cur_len)).is_err() || ptr.is_null() {
                continue;
            }

            let row_bytes = (w * 4) as usize;
            let abs_stride = default_stride.unsigned_abs().max(w * 4) as usize;
            let bottom_up = default_stride < 0;
            let needed = abs_stride * (h as usize);

            let mut rgba = vec![255u8; (w * h * 4) as usize];
            let mut bgr = vec![0u8; (w * h * 3) as usize];

            if (cur_len as usize) >= row_bytes * (h as usize) {
                let effective_stride = if (cur_len as usize) >= needed {
                    abs_stride
                } else {
                    row_bytes
                };
                let src = std::slice::from_raw_parts(ptr, cur_len as usize);
                for y in 0..(h as usize) {
                    let sy = if bottom_up { (h as usize) - 1 - y } else { y };
                    let s_row = &src[sy * effective_stride..sy * effective_stride + row_bytes];
                    let rgba_row = &mut rgba[y * row_bytes..(y + 1) * row_bytes];
                    let bgr_row = &mut bgr[y * (w as usize) * 3..(y + 1) * (w as usize) * 3];

                    for x in 0..(w as usize) {
                        let b = s_row[x * 4];
                        let g = s_row[x * 4 + 1];
                        let r = s_row[x * 4 + 2];
                        rgba_row[x * 4] = r;
                        rgba_row[x * 4 + 1] = g;
                        rgba_row[x * 4 + 2] = b;
                        rgba_row[x * 4 + 3] = 255;

                        bgr_row[x * 3] = b;
                        bgr_row[x * 3 + 1] = g;
                        bgr_row[x * 3 + 2] = r;
                    }
                }
            }
            let _ = media_buf.Unlock();
            return Ok(Some((
                FrameBuffer {
                    width: w,
                    height: h,
                    rgba,
                    bgr,
                },
                timestamp_100ns / 10_000,
            )));
        }
    }
}

pub fn spawn_video_thread(
    file_path: String,
    video_shared: Arc<VideoWorkerShared>,
    audio_shared: Arc<SharedAudioState>,
    init_ms: i64,
    fps: f64,
) -> JoinHandle<()> {
    std::thread::Builder::new()
        .name("myCamVideoDec".into())
        .spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Some((reader, w, h, _, _dur_ms, default_stride)) =
                open_video_reader(&file_path, init_ms)
            else {
                return;
            };

            let mut last_tick = Instant::now();
            let mut accum = 0.0f64;

            while !video_shared.stop_flag.load(Ordering::Relaxed) {
                let seek_ms = video_shared.seek_req_ms.swap(-1, Ordering::SeqCst);
                if seek_ms >= 0 {
                    let pv = int64_to_propvariant(seek_ms * 10_000);
                    let _ = reader.SetCurrentPosition(&GUID::zeroed(), &pv);
                    last_tick = Instant::now();
                    accum = 0.0;
                    if let Ok(Some((fb, pts_ms))) =
                        read_next_video_frame(&reader, w, h, default_stride)
                    {
                        if let Ok(mut lf) = video_shared.latest_frame.lock() {
                            *lf = Some(Arc::new(fb));
                        }
                        video_shared.current_time_ms.store(pts_ms, Ordering::Relaxed);
                        video_shared.frame_seq.fetch_add(1, Ordering::Release);
                    }
                }

                if !video_shared.is_playing.load(Ordering::Relaxed) {
                    last_tick = Instant::now();
                    std::thread::sleep(Duration::from_millis(12));
                    continue;
                }

                let now = Instant::now();
                let dt = now.duration_since(last_tick).as_secs_f64().min(0.25);
                last_tick = now;

                let speed = f64::from_bits(video_shared.speed_bits.load(Ordering::Relaxed))
                    .clamp(MIN_SPEED, MAX_SPEED);

                let mut rate_scale = 1.0;
                if audio_shared.audio_clock_active.load(Ordering::Relaxed) {
                    let audio_ms = audio_shared.audio_pos_ms.load(Ordering::Relaxed);
                    let video_ms = video_shared.current_time_ms.load(Ordering::Relaxed);
                    if audio_ms > 0 {
                        let drift_ms = video_ms - audio_ms;
                        if drift_ms > 220 && drift_ms < 2500 {
                            rate_scale = 0.72;
                        } else if drift_ms < -250 && drift_ms > -2500 {
                            rate_scale = 1.35;
                        }
                    }
                }

                accum += dt * fps * speed * rate_scale;
                let steps = accum.floor() as i32;
                if steps <= 0 {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                }
                accum -= steps as f64;

                let mut decoded_frame: Option<(FrameBuffer, i64)> = None;
                let mut end_of_stream = false;
                let mut io_error = false;

                let decode_count = steps.min(12);
                for i in 0..decode_count {
                    match read_next_video_frame(&reader, w, h, default_stride) {
                        Ok(Some(f)) => {
                            if i + 1 == decode_count {
                                decoded_frame = Some(f);
                            }
                        }
                        Ok(None) => {
                            end_of_stream = true;
                            break;
                        }
                        Err(()) => {
                            io_error = true;
                            break;
                        }
                    }
                }

                if end_of_stream || io_error {
                    if !Path::new(&file_path).exists() {
                        video_shared.file_deleted.store(true, Ordering::SeqCst);
                        break;
                    }
                    if video_shared.is_looping.load(Ordering::Relaxed) && end_of_stream {
                        let pv = int64_to_propvariant(0);
                        let _ = reader.SetCurrentPosition(&GUID::zeroed(), &pv);
                        accum = 0.0;
                        video_shared.current_time_ms.store(0, Ordering::Relaxed);
                        if let Ok(Some(f)) = read_next_video_frame(&reader, w, h, default_stride) {
                            decoded_frame = Some(f);
                        }
                    } else {
                        video_shared.is_playing.store(false, Ordering::SeqCst);
                        audio_shared.is_playing.store(false, Ordering::SeqCst);
                        continue;
                    }
                }

                if let Some((fb, pts_ms)) = decoded_frame {
                    if let Ok(mut lf) = video_shared.latest_frame.lock() {
                        *lf = Some(Arc::new(fb));
                    }
                    video_shared.current_time_ms.store(pts_ms, Ordering::Relaxed);
                    video_shared.frame_seq.fetch_add(1, Ordering::Release);
                }
            }
        })
        .expect("Failed to spawn video thread")
}
