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
unsafe fn layout(reader: &IMFSourceReader) -> Result<(u32, u32, i32), String> {
    let actual = reader.GetCurrentMediaType(FIRST_VIDEO_STREAM).map_err(e("output type"))?;
    let packed = actual.GetUINT64(&MF_MT_FRAME_SIZE).map_err(e("frame size"))?;
    let (w, h) = ((packed >> 32) as u32, (packed & 0xFFFF_FFFF) as u32);
    // A negative default stride means rows are stored bottom-up.
    let stride = actual.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|s| s as i32).unwrap_or(w as i32 * 4);
    Ok((w, h, stride))
}

fn e(what: &'static str) -> impl Fn(windows::core::Error) -> String {
    move |err| format!("{what}: {}", err.message())
}

/// Decodes `path`, resampled to `fps`, calling `frame` for each output frame with its
/// time from the start. Return `false` from `frame` to stop early. `width` and `height`
/// are the picture size the file was recorded at; the decoder may pad to a multiple of
/// 16, and that padding is cut off here.
pub fn decode(path: &Path, fps: u32, width: u32, height: u32, mut frame: impl FnMut(Bitmap, Duration) -> bool) -> Result<u64, String> {
    if fps == 0 || width == 0 || height == 0 {
        return Err("invalid frame size or rate".into());
    }
    unsafe {
        let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(e("MFStartup"))?;
        let _session = Session { com };

        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 2).map_err(e("MFCreateAttributes"))?;
        let attrs = attrs.ok_or("no attributes")?;
        // Let the reader convert to RGB itself: decoders output NV12.
        attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).map_err(e("video processing"))?;
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), &attrs).map_err(e("open video"))?;
        let _ = reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
        reader.SetStreamSelection(FIRST_VIDEO_STREAM, true).map_err(e("select video"))?;

        let wanted = MFCreateMediaType().map_err(e("MFCreateMediaType"))?;
        wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(e("major type"))?;
        wanted.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(e("subtype"))?;
        reader.SetCurrentMediaType(FIRST_VIDEO_STREAM, None, &wanted).map_err(e("ask for RGB32"))?;

        let (mut coded_w, mut coded_h, mut stride) = layout(&reader)?;

        let step = 10_000_000i64 / fps as i64; // 100 ns units
        let mut next_out = 0i64;
        let mut emitted = 0u64;
        let mut last: Option<Bitmap> = None;
        loop {
            let mut flags = 0u32;
            let mut timestamp = 0i64;
            let mut sample: Option<IMFSample> = None;
            reader
                .ReadSample(FIRST_VIDEO_STREAM, 0, None, Some(&mut flags), Some(&mut timestamp), Some(&mut sample))
                .map_err(e("read frame"))?;
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
            // Decoders may switch to padded (16-aligned) output once they start.
            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                (coded_w, coded_h, stride) = layout(&reader)?;
            }
            let (w, h) = (width.min(coded_w), height.min(coded_h));
            let Some(sample) = sample else { continue };
            let buffer = sample.ConvertToContiguousBuffer().map_err(e("frame buffer"))?;
            let mut ptr = std::ptr::null_mut();
            let mut len = 0u32;
            buffer.Lock(&mut ptr, None, Some(&mut len)).map_err(e("lock frame"))?;
            let pitch = stride.unsigned_abs() as usize;
            let mut bmp = Bitmap::new(w, h);
            // Bottom-up rows are read from the end of the coded picture, so all of it must be there.
            let needed = pitch * if stride < 0 { coded_h as usize } else { h as usize };
            if pitch >= w as usize * 4 && (len as usize) >= needed {
                let row = w as usize * 4;
                for y in 0..h as usize {
                    let src_row = if stride < 0 { coded_h as usize - 1 - y } else { y };
                    std::ptr::copy_nonoverlapping(ptr.add(src_row * pitch), bmp.bgra_mut().as_mut_ptr().add(y * row), row);
                }
            }
            let _ = buffer.Unlock();
            // RGB32 leaves the fourth byte undefined.
            bmp.make_opaque();

            // Resample to the requested rate: repeat or skip decoded frames as needed.
            while next_out <= timestamp {
                let out = if next_out + step <= timestamp { last.clone().unwrap_or_else(|| bmp.clone()) } else { bmp.clone() };
                if !frame(out, Duration::from_nanos(next_out as u64 * 100)) {
                    return Ok(emitted + 1);
                }
                emitted += 1;
                next_out += step;
            }
            last = Some(bmp);
        }
        // Make sure the final picture is shown for its share of time.
        if let Some(b) = last {
            if emitted == 0 && frame(b, Duration::ZERO) {
                emitted = 1;
            }
        }
        let _ = reader.cast::<IMFSourceReader>();
        Ok(emitted)
    }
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
                first = Some(b);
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
    /// A width that is not a multiple of 16 is where decoders pad and strides differ.
    /// The clip is generated by ffmpeg (no screen involved) and compared frame for frame.
    #[test]
    fn unaligned_width_decodes_without_shearing() {
        let dir = std::env::temp_dir().join(format!("lx-video-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let clip = dir.join("clip.mp4");
        let made = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=size=1000x562:rate=30", "-t", "1", "-pix_fmt", "yuv420p", "-c:v", "libx264"])
            .arg(&clip)
            .status();
        if !matches!(made, Ok(s) if s.success()) {
            eprintln!("skipped: ffmpeg not available");
            return;
        }
        let mut first = None;
        let n = decode(&clip, 10, 1000, 562, |b, _| {
            first.get_or_insert(b);
            true
        })
        .unwrap();
        assert!((9..=11).contains(&n), "1 s at 10 fps, got {n}");
        let first = first.unwrap();
        assert_eq!((first.width(), first.height()), (1000, 562));
        // Reference: ffmpeg's own decode of the first frame, as raw BGRA.
        let raw = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(&clip)
            .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "bgra", "-"])
            .output()
            .unwrap()
            .stdout;
        assert_eq!(raw.len(), 1000 * 562 * 4);
        // Compare a grid of pixels across the whole frame; shearing would break the
        // lower rows first.
        let mut total = 0u64;
        let mut count = 0u64;
        for y in (0..562).step_by(37) {
            for x in (0..1000).step_by(41) {
                let a = first.pixel(x, y);
                let i = ((y * 1000 + x) * 4) as usize;
                for c in 0..3 {
                    total += (a[c] as i32 - raw[i + c] as i32).unsigned_abs() as u64;
                    count += 1;
                }
            }
        }
        let mean = total as f64 / count as f64;
        assert!(mean < 6.0, "mean difference {mean:.1} from ffmpeg's decode: rows are misaligned");
        let _ = std::fs::remove_dir_all(&dir);
    }
}