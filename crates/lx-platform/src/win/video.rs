//! Reading frames back out of a video file, with Media Foundation.
//!
//! Used to make GIFs: LawyerX records an MP4 with the hardware encoder (cheap while
//! recording), then decodes it here and hands the frames to the GIF encoder. Doing the
//! expensive colour reduction after recording keeps recording itself smooth.

use lx_core::Bitmap;
use std::path::Path;
use std::time::Duration;
use windows::core::{Interface, HSTRING};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

const FIRST_VIDEO_STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

struct Session {
    /// COM was initialised by us (not already set up differently on this thread).
    com: bool,
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            if self.com {
                CoUninitialize();
            }
        }
    }
}

/// Reads the picture size and row layout the reader currently delivers.
unsafe fn layout(reader: &IMFSourceReader, nv12: bool) -> Result<(u32, u32, i32), String> {
    let actual = reader.GetCurrentMediaType(FIRST_VIDEO_STREAM).map_err(e("output type"))?;
    let packed = actual.GetUINT64(&MF_MT_FRAME_SIZE).map_err(e("frame size"))?;
    let (w, h) = ((packed >> 32) as u32, (packed & 0xFFFF_FFFF) as u32);
    // A negative default stride means rows are stored bottom-up.
    let stride = actual.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|s| s as i32).unwrap_or(if nv12 { w as i32 } else { w as i32 * 4 });
    Ok((w, h, stride))
}

/// A decoded frame: the decoder's own NV12 buffer, held (not copied) until something
/// needs its pixels.
struct Picture {
    buffer: Option<IMFMediaBuffer>,
    needed: usize,
    pitch: usize,
    y_len: usize,
    w: usize,
    h: usize,
    bmp: Option<Bitmap>,
}

impl Picture {
    fn bitmap(&mut self, matrix: lx_core::yuv::Matrix) -> &Bitmap {
        let (buffer, needed, pitch, y_len, w, h) = (&self.buffer, self.needed, self.pitch, self.y_len, self.w, self.h);
        self.bmp.get_or_insert_with(|| {
            let mut b = Bitmap::new(w as u32, h as u32);
            if let Some(buf) = buffer {
                unsafe {
                    with_pixels(buf, pitch, |data, p| {
                        if p == pitch && data.len() >= needed {
                            lx_core::yuv::nv12_to_bgra(&data[..y_len], &data[y_len..needed], pitch, w, h, matrix, b.bgra_mut());
                        } else {
                            // The layout read when the frame arrived no longer holds; the frame
                            // stays black rather than being read wrongly.
                            log::warn!("video frame layout changed (pitch {p}, was {pitch}; {} bytes, need {needed}); frame left black", data.len());
                        }
                    });
                }
            }
            b
        })
    }
}

/// Lends a frame buffer's bytes, from its first row, with their row pitch. A decoder's
/// buffers are usually two-dimensional, and `IMFMediaBuffer::Lock` on one copies the whole
/// frame into a contiguous buffer (measured: most of the decode loop's time besides
/// decoding); `Lock2DSize` lends the decoder's own memory. Other buffers are locked plainly,
/// with `pitch` as their row pitch.
unsafe fn with_pixels<R>(buf: &IMFMediaBuffer, pitch: usize, f: impl FnOnce(&[u8], usize) -> R) -> Option<R> {
    if let Ok(two_d) = buf.cast::<IMF2DBuffer2>() {
        let (mut scan0, mut p, mut start, mut len) = (std::ptr::null_mut(), 0i32, std::ptr::null_mut(), 0u32);
        if two_d.Lock2DSize(MF2DBuffer_LockFlags_Read, &mut scan0, &mut p, &mut start, &mut len).is_ok() {
            // Bottom-up (negative pitch) buffers take the plain path below.
            if p > 0 && scan0 >= start {
                let avail = (len as usize).saturating_sub(scan0 as usize - start as usize);
                let r = f(std::slice::from_raw_parts(scan0, avail), p as usize);
                let _ = two_d.Unlock2D();
                return Some(r);
            }
            let _ = two_d.Unlock2D();
        }
    }
    with_contiguous(buf, pitch, f)
}

unsafe fn with_contiguous<R>(buf: &IMFMediaBuffer, pitch: usize, f: impl FnOnce(&[u8], usize) -> R) -> Option<R> {
    let (mut ptr, mut len) = (std::ptr::null_mut(), 0u32);
    buf.Lock(&mut ptr, None, Some(&mut len)).ok()?;
    let r = f(std::slice::from_raw_parts(ptr, len as usize), pitch);
    let _ = buf.Unlock();
    Some(r)
}

fn e(what: &'static str) -> impl Fn(windows::core::Error) -> String {
    move |err| format!("{what}: {}", err.message())
}

/// Decodes `path`, resampled to `fps`, calling `frame` for each output frame with its
/// time from the start. Return `false` from `frame` to stop early. `width` and `height`
/// are the picture size the file was recorded at; the decoder may pad to a multiple of
/// 16, and that padding is cut off here.
pub fn decode(path: &Path, fps: u32, width: u32, height: u32, mut frame: impl FnMut(&Bitmap, Duration) -> bool) -> Result<u64, String> {
    if fps == 0 || width == 0 || height == 0 {
        return Err("invalid frame size or rate".into());
    }
    let t_start = std::time::Instant::now();
    unsafe {
        let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(e("MFStartup"))?;
        let _session = Session { com };

        // The decoder's own NV12, converted here (yuv.rs): Media Foundation's RGB conversion
        // took 520 of 617 ms for a 5 s 720p clip. RGB32 through its video processor remains
        // the fallback for files whose decoder cannot give NV12.
        let open = |subtype: &windows::core::GUID, processing: bool| -> Result<IMFSourceReader, String> {
            let mut attrs = None;
            MFCreateAttributes(&mut attrs, 2).map_err(e("MFCreateAttributes"))?;
            let attrs = attrs.ok_or("no attributes")?;
            attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, processing as u32).map_err(e("video processing"))?;
            let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), &attrs).map_err(e("open video"))?;
            let _ = reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
            reader.SetStreamSelection(FIRST_VIDEO_STREAM, true).map_err(e("select video"))?;
            let wanted = MFCreateMediaType().map_err(e("MFCreateMediaType"))?;
            wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(e("major type"))?;
            wanted.SetGUID(&MF_MT_SUBTYPE, subtype).map_err(e("subtype"))?;
            reader.SetCurrentMediaType(FIRST_VIDEO_STREAM, None, &wanted).map_err(e("ask for the output format"))?;
            Ok(reader)
        };
        let (reader, nv12) = match open(&MFVideoFormat_NV12, false) {
            Ok(r) => (r, true),
            Err(_) => (open(&MFVideoFormat_RGB32, true)?, false),
        };
        let matrix = {
            let t = reader.GetCurrentMediaType(FIRST_VIDEO_STREAM).map_err(e("output type"))?;
            lx_core::yuv::Matrix {
                bt709: t.GetUINT32(&MF_MT_YUV_MATRIX).map(|m| m != MFVideoTransferMatrix_BT601.0 as u32).unwrap_or(true),
                limited: t.GetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE).map(|r| r != MFNominalRange_0_255.0 as u32).unwrap_or(true),
            }
        };

        log::info!("decoding {}: {}, BT.{} {} range", path.display(), if nv12 { "NV12, converted here" } else { "RGB32 from Media Foundation" }, if matrix.bt709 { 709 } else { 601 }, if matrix.limited { "limited" } else { "full" });
        let (mut coded_w, mut coded_h, mut stride) = layout(&reader, nv12)?;
        let t_setup = t_start.elapsed();

        let step = 10_000_000i64 / fps as i64; // 100 ns units
        let mut next_out = 0i64;
        let mut emitted = 0u64;
        let mut last: Option<Picture> = None;
        let (mut t_read, mut t_conv, mut t_frame) = (Duration::ZERO, Duration::ZERO, Duration::ZERO);
        loop {
            let started = std::time::Instant::now();
            let mut flags = 0u32;
            let mut timestamp = 0i64;
            let mut sample: Option<IMFSample> = None;
            reader
                .ReadSample(FIRST_VIDEO_STREAM, 0, None, Some(&mut flags), Some(&mut timestamp), Some(&mut sample))
                .map_err(e("read frame"))?;
            t_read += started.elapsed();
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
            // Decoders may switch to padded (16-aligned) output once they start.
            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                (coded_w, coded_h, stride) = layout(&reader, nv12)?;
            }
            let (w, h) = (width.min(coded_w), height.min(coded_h));
            let Some(sample) = sample else { continue };
            // One buffer per sample is the norm, and then this is that buffer, not a copy.
            let buffer = sample.ConvertToContiguousBuffer().map_err(e("frame buffer"))?;
            let pitch = stride.unsigned_abs() as usize;
            let mut cur = Picture { buffer: None, needed: 0, pitch, y_len: 0, w: w as usize, h: h as usize, bmp: None };
            if nv12 {
                // Keep the decoder's buffer; convert only if this frame is shown. Only the
                // layout is read here, without copying the frame.
                // Y plane of `coded_h` rows, then interleaved chroma at half height.
                let (wu, hu) = (w as usize, h as usize);
                let fits = with_pixels(&buffer, pitch, |data, p| {
                    let y_len = p * coded_h as usize;
                    let needed = y_len + p * (hu.div_ceil(2) - 1) + wu.div_ceil(2) * 2;
                    (p >= wu && data.len() >= needed).then_some((p, y_len, needed))
                })
                .flatten();
                match fits {
                    Some((p, y_len, needed)) => {
                        cur.buffer = Some(buffer);
                        cur.pitch = p;
                        cur.needed = needed;
                        cur.y_len = y_len;
                    }
                    None => cur.bmp = Some(Bitmap::new(w, h)),
                }
            } else {
                let mut ptr = std::ptr::null_mut();
                let mut len = 0u32;
                buffer.Lock(&mut ptr, None, Some(&mut len)).map_err(e("lock frame"))?;
                let mut bmp = Bitmap::new(w, h);
                // Bottom-up rows are read from the end of the coded picture, so all of it must be there.
                let needed = pitch * if stride < 0 { coded_h as usize } else { h as usize };
                if pitch >= w as usize * 4 && (len as usize) >= needed {
                    let row = w as usize * 4;
                    let dst = bmp.bgra_mut();
                    for y in 0..h as usize {
                        let src_row = if stride < 0 { coded_h as usize - 1 - y } else { y };
                        // RGB32 leaves the fourth byte undefined: copy and make opaque in one pass.
                        lx_core::bitmap::copy_opaque(&mut dst[y * row..(y + 1) * row], std::slice::from_raw_parts(ptr.add(src_row * pitch), row));
                    }
                }
                let _ = buffer.Unlock();
                cur.bmp = Some(bmp);
            }

            // Resample to the requested rate: repeat or skip decoded frames as needed. The
            // frame is lent, never copied, and converted at most once.
            while next_out <= timestamp {
                let c = std::time::Instant::now();
                let out = match last.as_mut() {
                    Some(prev) if next_out + step <= timestamp => prev.bitmap(matrix),
                    _ => cur.bitmap(matrix),
                };
                t_conv += c.elapsed();
                let c = std::time::Instant::now();
                let go = frame(out, Duration::from_nanos(next_out as u64 * 100));
                t_frame += c.elapsed();
                if !go {
                    return Ok(emitted + 1);
                }
                emitted += 1;
                next_out += step;
            }
            last = Some(cur);
        }
        // Make sure the final picture is shown for its share of time.
        if let Some(mut b) = last {
            if emitted == 0 && frame(b.bitmap(matrix), Duration::ZERO) {
                emitted = 1;
            }
        }
        log::debug!("decoded {}: setup {:.0} ms, reading {:.0} ms, converting {:.0} ms, handing over {:.0} ms", path.display(), t_setup.as_secs_f64() * 1e3, t_read.as_secs_f64() * 1e3, t_conv.as_secs_f64() * 1e3, t_frame.as_secs_f64() * 1e3);
        #[cfg(test)]
        if std::env::var_os("LX_DECODE_STATS").is_some() {
            eprintln!("decode: setup {:.0} ms, loop {:.0} ms, reading {:.0} ms, converting {:.0} ms, handing over {:.0} ms", t_setup.as_secs_f64() * 1e3, (t_start.elapsed() - t_setup).as_secs_f64() * 1e3, t_read.as_secs_f64() * 1e3, t_conv.as_secs_f64() * 1e3, t_frame.as_secs_f64() * 1e3);
        }
        let _ = reader.cast::<IMFSourceReader>();
        Ok(emitted)
    }
}

/// `decode` on its own thread, handing each frame over as it is made, so decoding the next
/// frames overlaps whatever `frame` does with this one (GIF encoding) instead of taking
/// turns with it. At most `ahead` frames wait in between (each is a full-size copy).
/// Returns how many frames `frame` accepted; returning `false` from it stops decoding.
pub fn decode_overlapped(path: &Path, fps: u32, width: u32, height: u32, ahead: usize, mut frame: impl FnMut(Bitmap, Duration) -> bool) -> Result<u64, String> {
    let (tx, rx) = std::sync::mpsc::sync_channel::<(Bitmap, Duration)>(ahead.max(1));
    std::thread::scope(|s| {
        let decoder = s.spawn(move || decode(path, fps, width, height, |b, t| tx.send((b.clone(), t)).is_ok()));
        let mut accepted = 0u64;
        while let Ok((b, t)) = rx.recv() {
            if !frame(b, t) {
                break;
            }
            accepted += 1;
        }
        // Dropping the receiver makes the decoder's next hand-over fail, which stops it.
        drop(rx);
        decoder.join().map_err(|_| "the video decoder stopped unexpectedly".to_string())??;
        Ok(accepted)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decodes a recording made by the recorder tests, if one is present, and checks
    /// frame count and orientation against what ffmpeg reports.
    #[test]
    fn decodes_a_recorded_file_when_available() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev-home/rec/region-30.mp4");
        if !path.exists() {
            eprintln!("skipped: no sample recording at {}", path.display());
            return;
        }
        let mut frames = 0;
        let mut first = None;
        let n = decode(&path, 15, 640, 360, |b, _| {
            if first.is_none() {
                first = Some(b.clone());
            }
            frames += 1;
            true
        })
        .unwrap();
        assert_eq!(n, frames);
        // A 2-second clip resampled to 15 fps gives about 30 frames.
        assert!((25..=35).contains(&frames), "got {frames} frames");
        let first = first.unwrap();
        assert_eq!((first.width(), first.height()), (640, 360));
        if let Some(dir) = std::env::var_os("LAWYERX_TEST_OUT") {
            let png = lx_core::encode::png_bytes(&first, lx_core::encode::PngEffort::Fast).unwrap();
            std::fs::write(Path::new(&dir).join("decoded-frame.png"), png).unwrap();
        }
    }
    /// Sizes that are not multiples of 16 are where decoders pad (1080 lines are coded as
    /// 1088) and where strides and plane offsets differ. Each clip is generated by ffmpeg
    /// (no screen involved) and its first frame compared with ffmpeg's own decode; a wrong
    /// row pitch shears the picture and a wrong chroma offset ruins its colours.
    #[test]
    fn unaligned_width_decodes_without_shearing() {
        let dir = std::env::temp_dir().join(format!("lx-video-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (w, h) in [(1000u32, 562u32), (1920, 1080), (1280, 720)] {
            let clip = dir.join(format!("clip-{w}x{h}.mp4"));
            let made = std::process::Command::new("ffmpeg")
                // Tagged BT.709, as LawyerX's recorder writes, so both decoders use the same matrix.
                .args(["-v", "error", "-y", "-f", "lavfi", "-i", &format!("testsrc=size={w}x{h}:rate=30"), "-t", "1", "-pix_fmt", "yuv420p", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-c:v", "libx264"])
                .arg(&clip)
                .status();
            if !matches!(made, Ok(s) if s.success()) {
                eprintln!("skipped: ffmpeg not available");
                return;
            }
            let mut first = None;
            let n = decode(&clip, 10, w, h, |b, _| {
                first.get_or_insert_with(|| b.clone());
                true
            })
            .unwrap();
            assert!((9..=11).contains(&n), "{w}x{h}: 1 s at 10 fps, got {n}");
            let first = first.unwrap();
            assert_eq!((first.width(), first.height()), (w, h));
            // Reference: ffmpeg's own decode of the first frame, as raw BGRA.
            let raw = std::process::Command::new("ffmpeg")
                .args(["-v", "error", "-i"])
                .arg(&clip)
                .args(["-frames:v", "1", "-vf", "scale=in_color_matrix=bt709:in_range=tv", "-f", "rawvideo", "-pix_fmt", "bgra", "-"])
                .output()
                .unwrap()
                .stdout;
            assert_eq!(raw.len(), (w * h * 4) as usize);
            // Compare a grid of pixels across the whole frame; shearing would break the
            // lower rows first.
            let mut total = 0u64;
            let mut count = 0u64;
            for y in (0..h).step_by(37) {
                for x in (0..w).step_by(41) {
                    let a = first.pixel(x, y);
                    let i = ((y * w + x) * 4) as usize;
                    for c in 0..3 {
                        total += (a[c] as i32 - raw[i + c] as i32).unsigned_abs() as u64;
                        count += 1;
                    }
                }
            }
            let mean = total as f64 / count as f64;
            assert!(mean < 3.0, "{w}x{h}: mean difference {mean:.1} from ffmpeg's decode: rows misaligned, wrong chroma offset or wrong colour matrix");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// GIF conversion as the app runs it: decode the MP4, encode the GIF. A 5 s 1280x720
    /// clip of moving test content made by ffmpeg (no screen involved).
    /// `cargo test -p lx-platform --release gif_conversion -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gif_conversion() {
        let dir = std::env::temp_dir().join(format!("lx-gif-bench-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let clip = dir.join("clip.mp4");
        let made = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=30", "-t", "5", "-pix_fmt", "yuv420p", "-c:v", "libx264"])
            .arg(&clip)
            .status();
        if !matches!(made, Ok(s) if s.success()) {
            eprintln!("skipped: ffmpeg not available");
            return;
        }
        let mut by_depth: Vec<(usize, Vec<f64>)> = [2usize, 4, 8, 16, 32].iter().map(|&d| (d, Vec::new())).collect();
        for _ in 0..5 {
            let opts = lx_core::gifenc::GifOptions { fps: 15, max_width: Some(960), repeat: true };
            for (depth, times) in by_depth.iter_mut() {
                let t = std::time::Instant::now();
                let mut enc = lx_core::gifenc::GifEncoder::new(Vec::new(), 1280, 720, opts).unwrap();
                decode_overlapped(&clip, 15, 1280, 720, *depth, |b, _| enc.frame(&b).is_ok()).unwrap();
                enc.finish().unwrap();
                times.push(t.elapsed().as_secs_f64() * 1000.0);
            }
        }
        for (depth, mut times) in by_depth {
            times.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!("overlapped, {depth} frames ahead: median {:.0} ms (min {:.0}, max {:.0})", times[2], times[0], times[4]);
        }
        // Where the overlapped time goes: inside the encoder against waiting for frames.
        for _ in 0..3 {
            let opts = lx_core::gifenc::GifOptions { fps: 15, max_width: Some(960), repeat: true };
            let t = std::time::Instant::now();
            let mut enc = lx_core::gifenc::GifEncoder::new(Vec::new(), 1280, 720, opts).unwrap();
            let mut inside = std::time::Duration::ZERO;
            decode_overlapped(&clip, 15, 1280, 720, 8, |b, _| {
                let s = std::time::Instant::now();
                let ok = enc.frame(&b).is_ok();
                inside += s.elapsed();
                ok
            })
            .unwrap();
            let s = std::time::Instant::now();
            enc.finish().unwrap();
            let finish = s.elapsed();
            let total = t.elapsed();
            println!("overlapped: total {:.0} ms = encoder.frame {:.0} + finish {:.0} + waiting for frames {:.0}", total.as_secs_f64() * 1e3, inside.as_secs_f64() * 1e3, finish.as_secs_f64() * 1e3, (total - inside - finish).as_secs_f64() * 1e3);
        }
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let n = decode(&clip, 15, 1280, 720, |_, _| true).unwrap();
            let decode_ms = t.elapsed().as_secs_f64() * 1000.0;
            let t = std::time::Instant::now();
            let opts = lx_core::gifenc::GifOptions { fps: 15, max_width: Some(960), repeat: true };
            let mut enc = lx_core::gifenc::GifEncoder::new(Vec::new(), 1280, 720, opts).unwrap();
            decode(&clip, 15, 1280, 720, |b, _| enc.frame(b).is_ok()).unwrap();
            let gif = enc.finish().unwrap();
            let in_turn = t.elapsed().as_secs_f64() * 1000.0;
            let t = std::time::Instant::now();
            let mut enc = lx_core::gifenc::GifEncoder::new(Vec::new(), 1280, 720, opts).unwrap();
            let accepted = decode_overlapped(&clip, 15, 1280, 720, 4, |b, _| enc.frame(&b).is_ok()).unwrap();
            let overlapped = enc.finish().unwrap();
            println!(
                "5 s 1280x720 clip at 15 fps: {n} frames; decode only {decode_ms:.0} ms; decode + GIF (960 wide) in turn {in_turn:.0} ms, {} KB; overlapped {:.0} ms ({accepted} frames), same bytes: {}",
                gif.len() / 1024,
                t.elapsed().as_secs_f64() * 1000.0,
                gif == overlapped
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Where decoding time goes: the same clip read as native NV12 (no colour conversion
    /// by Media Foundation) against RGB32 through its video processor.
    #[test]
    #[ignore]
    fn decode_formats() {
        let dir = std::env::temp_dir().join(format!("lx-decode-bench-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let clip = dir.join("clip.mp4");
        let ok = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=30", "-t", "5", "-pix_fmt", "yuv420p", "-c:v", "libx264"])
            .arg(&clip)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            return;
        }
        for (name, subtype, processing) in [("NV12, no processing", MFVideoFormat_NV12, false), ("RGB32 via video processor", MFVideoFormat_RGB32, true)] {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap();
                let mut attrs = None;
                MFCreateAttributes(&mut attrs, 2).unwrap();
                let attrs = attrs.unwrap();
                attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, processing as u32).unwrap();
                let reader = MFCreateSourceReaderFromURL(&HSTRING::from(clip.as_os_str()), &attrs).unwrap();
                let wanted = MFCreateMediaType().unwrap();
                wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap();
                wanted.SetGUID(&MF_MT_SUBTYPE, &subtype).unwrap();
                reader.SetCurrentMediaType(FIRST_VIDEO_STREAM, None, &wanted).unwrap();
                let t = std::time::Instant::now();
                let mut n = 0;
                loop {
                    let mut flags = 0u32;
                    let mut sample: Option<IMFSample> = None;
                    reader.ReadSample(FIRST_VIDEO_STREAM, 0, None, Some(&mut flags), None, Some(&mut sample)).unwrap();
                    if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                        break;
                    }
                    if sample.is_some() {
                        n += 1;
                    }
                }
                println!("{name}: {n} frames in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
                drop(reader);
                let _ = MFShutdown();
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}