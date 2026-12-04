//! ShareX's Screen recording options (ShareX.ScreenCaptureLib/Presentation/FFmpegOptions): the
//! FFmpeg executable, capture sources, video and audio encoders, extra arguments and the ffmpeg
//! command they make, for the task being edited. Spec: docs/port/video-tools-spec.md section 3.
//!
//! The options are used when "Use built-in screen recorder" is off (`ffrecord`); the FFmpeg
//! executable is also what the video tools use. "Get recorder devices" (which downloads a
//! third-party DirectShow driver) is the one greyed button.

use crate::commands::Dialog;
use crate::ffmpeg;
use crate::settings::Settings;
use crate::sx::Sx;
use crate::tasksettings::{self as ts, TaskDoc};
use crate::vtkit::{self as k, Pick, PickKind, VtRequest};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect as ERect, Sense, Stroke, StrokeKind};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

const P: &str = "CaptureSettings.FFmpegOptions";

pub const VIDEO_CODECS: [(&str, &str); 14] = [("libx264", "H.264 / x264"), ("libx265", "H.265 / x265"), ("libvpx", "VP8"), ("libvpx_vp9", "VP9"), ("libxvid", "MPEG-4 / Xvid"), ("h264_nvenc", "H.264 / NVENC"), ("hevc_nvenc", "HEVC / NVENC"), ("h264_amf", "H.264 / AMF"), ("hevc_amf", "HEVC / AMF"), ("h264_qsv", "H.264 / Quick Sync"), ("hevc_qsv", "HEVC / Quick Sync"), ("gif", "GIF"), ("libwebp", "WebP"), ("apng", "APNG")];
pub const AUDIO_CODECS: [(&str, &str); 4] = [("libvoaacenc", "AAC"), ("libopus", "Opus"), ("libvorbis", "Vorbis"), ("libmp3lame", "MP3")];
const X264_PRESETS: [(&str, &str); 10] = [("ultrafast", "Ultra fast"), ("superfast", "Super fast"), ("veryfast", "Very fast"), ("faster", "Faster"), ("fast", "Fast"), ("medium", "Medium"), ("slow", "Slow"), ("slower", "Slower"), ("veryslow", "Very slow"), ("placebo", "Placebo")];
const NVENC_PRESETS: [(&str, &str); 7] = [("p1", "Fastest (lowest quality)"), ("p2", "Faster (lower quality)"), ("p3", "Fast (low quality)"), ("p4", "Medium (medium quality)"), ("p5", "Slow (good quality)"), ("p6", "Slower (better quality)"), ("p7", "Slowest (best quality)")];
const NVENC_TUNES: [(&str, &str); 4] = [("hq", "High quality"), ("ll", "Low latency"), ("ull", "Ultra low latency"), ("lossless", "Lossless")];
const STATS_MODES: [(&str, &str); 3] = [("full", "Full frame"), ("diff", "Changed regions only"), ("single", "Each frame separately")];
const DITHERS: [(&str, &str); 9] = [("none", "None"), ("bayer", "bayer"), ("heckbert", "heckbert"), ("floyd_steinberg", "floyd_steinberg"), ("sierra2", "sierra2"), ("sierra2_4a", "sierra2_4a"), ("sierra3", "sierra3"), ("burkes", "burkes"), ("atkinson", "atkinson")];
const AMF_USAGES: [(&str, &str); 6] = [("transcoding", "Generic transcoding"), ("ultralowlatency", "Ultra low latency transcoding"), ("lowlatency", "Low latency transcoding"), ("webcam", "Webcam"), ("high_quality", "High quality transcoding"), ("lowlatency_high_quality", "Low latency, high quality transcoding")];
const AMF_QUALITIES: [(&str, &str); 3] = [("speed", "Prefer speed"), ("balanced", "Balanced"), ("quality", "Prefer quality")];
const QSV_PRESETS: [(&str, &str); 7] = [("veryfast", "Very fast"), ("faster", "Faster"), ("fast", "Fast"), ("medium", "Medium"), ("slow", "Slow"), ("slower", "Slower"), ("veryslow", "Very slow")];

/// The codec summary and hint (FOW.cs:626-646).
pub fn codec_text(codec: &str) -> (&'static str, &'static str) {
    match codec {
        "libx264" => ("H.264 software encoding", "The best default for broad playback compatibility."),
        "libx265" => ("H.265 software encoding", "Smaller files than H.264, with slower encoding and less playback support."),
        "libvpx" => ("VP8 software encoding", "Creates WebM files for web-focused workflows."),
        "libvpx_vp9" => ("VP9 software encoding", "Efficient WebM output with higher CPU usage."),
        "libxvid" => ("MPEG-4 / Xvid", "A legacy encoder for AVI compatibility."),
        "h264_nvenc" => ("H.264 NVIDIA encoding", "Uses a supported NVIDIA GPU to reduce CPU usage."),
        "hevc_nvenc" => ("HEVC NVIDIA encoding", "Efficient GPU encoding with more limited playback compatibility."),
        "h264_amf" => ("H.264 AMD encoding", "Uses a supported AMD GPU to reduce CPU usage."),
        "hevc_amf" => ("HEVC AMD encoding", "Efficient GPU encoding with more limited playback compatibility."),
        "h264_qsv" => ("H.264 Intel Quick Sync", "Uses supported Intel graphics hardware to reduce CPU usage."),
        "hevc_qsv" => ("HEVC Intel Quick Sync", "Efficient Intel hardware encoding with more limited playback compatibility."),
        "gif" => ("Animated GIF", "Widely supported, but produces larger files and does not include audio."),
        "libwebp" => ("Animated WebP", "Compact animated images with no audio track."),
        "apng" => ("Animated PNG", "High-quality animation with large files and no audio track."),
        _ => ("Video encoding", ""),
    }
}

fn get_s(d: &TaskDoc, f: &str) -> String {
    d.str(&format!("{P}.{f}")).to_string()
}

fn get_n(d: &TaskDoc, f: &str) -> f64 {
    d.num(&format!("{P}.{f}"))
}

fn get_b(d: &TaskDoc, f: &str) -> bool {
    d.bool(&format!("{P}.{f}"))
}

fn is_animated(codec: &str) -> bool {
    matches!(codec, "gif" | "libwebp" | "apng")
}

/// FFmpegOptions.Extension (FO:82-129).
pub fn extension(d: &TaskDoc) -> &'static str {
    if !get_s(d, "VideoSource").is_empty() {
        match get_s(d, "VideoCodec").as_str() {
            "libvpx" | "libvpx_vp9" => "webm",
            "libxvid" => "avi",
            "gif" => "gif",
            "libwebp" => "webp",
            "apng" => "apng",
            _ => "mp4",
        }
    } else if !get_s(d, "AudioSource").is_empty() {
        match get_s(d, "AudioCodec").as_str() {
            "libopus" => "opus",
            "libvorbis" => "ogg",
            "libmp3lame" => "mp3",
            _ => "m4a",
        }
    } else {
        "mp4"
    }
}

/// The recording the preview command is made for (TaskSettingsPageBuilder.cs:664-673).
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub fps: u32,
    pub area: (i32, i32, i32, i32),
    pub duration: f32,
    pub cursor: bool,
    pub output: String,
}

fn escape(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn input_device(a: &mut String, device: &str, audio: bool) {
    a.push_str(&format!("-f {device} -thread_queue_size 1024 -rtbufsize 256M "));
    if audio {
        a.push_str("-audio_buffer_size 80 ");
    }
}

/// ScreenRecordingOptions.GetFFmpegArgs (SRO:85-338) for the options window's preview.
pub fn command(d: &TaskDoc, p: &Preview, custom: bool) -> Option<String> {
    args(d, &Job { preview: p.clone(), lossless: false, input: None, monitors: Vec::new() }, custom)
}

/// What ffmpeg is run for: recording an area (into `preview.output`), or, with `input`,
/// encoding a lossless first pass with the options.
#[derive(Clone, Debug)]
pub struct Job {
    pub preview: Preview,
    /// ScreenRecordTwoPassEncoding's first pass: x264 ultrafast, -qp 0, to an .mp4.
    pub lossless: bool,
    pub input: Option<String>,
    /// The screens (x, y, w, h), primary first, for ddagrab's output index; empty for the
    /// preview (output 0 at the area's size).
    pub monitors: Vec<(i32, i32, i32, i32)>,
}

/// FFmpegOptions.VideoCodec.
pub fn get_codec(d: &TaskDoc) -> String {
    get_s(d, "VideoCodec")
}

/// FFmpegOptions.IsAnimatedImage.
pub fn animated(d: &TaskDoc) -> bool {
    is_animated(&get_s(d, "VideoCodec"))
}

/// FFmpegOptions.IsSourceSelected.
pub fn source_selected(d: &TaskDoc) -> bool {
    !get_s(d, "VideoSource").is_empty() || !get_s(d, "AudioSource").is_empty()
}

/// ScreenRecordingOptions.GetFFmpegCommands: the custom command (placeholders filled) when it
/// is on and this is not a lossless pass, else the built one.
pub fn commands(d: &TaskDoc, j: &Job) -> Option<String> {
    let custom = get_s(d, "CustomCommands");
    let c = if !j.lossless && get_b(d, "UseCustomCommands") && !custom.is_empty() {
        let p = &j.preview;
        let (x, y, w, h) = p.area;
        let out = std::path::Path::new(&p.output).with_extension(extension(d)).to_string_lossy().into_owned();
        let mut c = custom;
        for (k, v) in [("$fps$", p.fps.to_string()), ("$area_x$", x.to_string()), ("$area_y$", y.to_string()), ("$area_width$", w.to_string()), ("$area_height$", h.to_string()), ("$cursor$", if p.cursor { "1".into() } else { "0".into() }), ("$duration$", format!("{:.1}", p.duration)), ("$output$", out)] {
            c = replace_ignore_case(&c, k, &v);
        }
        c
    } else {
        args(d, j, false)?
    };
    Some(c.trim().to_string())
}

fn replace_ignore_case(s: &str, from: &str, to: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while let Some(at) = lower[i..].find(from) {
        out.push_str(&s[i..i + at]);
        out.push_str(to);
        i += at + from.len();
    }
    out.push_str(&s[i..]);
    out
}

/// ScreenRecorder.FFmpegEncodeAsGIF: a lossless recording to a GIF through a palette.
pub fn gif_args(d: &TaskDoc, input: &str, output: &str) -> String {
    let mut a = format!("-i \"{input}\" -lavfi \"palettegen=stats_mode={}[palette],[0:v][palette]paletteuse=dither={}", get_s(d, "GIFStatsMode"), get_s(d, "GIFDither"));
    if get_s(d, "GIFDither") == "bayer" {
        a.push_str(&format!(":bayer_scale={}", get_n(d, "GIFBayerScale")));
    }
    if get_s(d, "GIFStatsMode") == "single" {
        a.push_str(":new=1");
    }
    a.push_str(&format!("\" -y \"{output}\""));
    a
}

/// ScreenRecordingOptions.GetFFmpegArgs (SRO:85-338).
pub fn args(d: &TaskDoc, j: &Job, custom: bool) -> Option<String> {
    let p = &j.preview;
    let recording = j.input.is_none();
    let video = get_s(d, "VideoSource");
    let audio_src = get_s(d, "AudioSource");
    let codec = get_s(d, "VideoCodec");
    let has_video = !video.is_empty();
    let has_audio = !audio_src.is_empty() && (!has_video || !is_animated(&codec));
    if recording && !has_video && !has_audio {
        return None;
    }
    let fps = if custom { "$fps$".to_string() } else { p.fps.to_string() };
    let mut a = String::new();
    if let Some(input) = &j.input {
        a.push_str(&format!("-i \"{input}\" "));
    } else if has_video {
        if video.eq_ignore_ascii_case("gdigrab") {
            if has_audio {
                input_device(&mut a, "dshow", true);
                a.push_str(&format!("-i audio={} ", escape(&audio_src)));
            }
            let (x, y, w, h) = p.area;
            let v = |s: &str, n: i32| if custom { s.to_string() } else { n.to_string() };
            let cursor = if custom { "$cursor$".to_string() } else if p.cursor { "1".into() } else { "0".into() };
            input_device(&mut a, "gdigrab", false);
            a.push_str(&format!("-framerate {fps} -offset_x {} -offset_y {} -video_size {}x{} -draw_mouse {cursor} -i desktop ", v("$area_x$", x), v("$area_y$", y), v("$area_width$", w), v("$area_height$", h)));
        } else if video.eq_ignore_ascii_case("ddagrab") {
            if has_audio {
                input_device(&mut a, "dshow", true);
                a.push_str(&format!("-i audio={} ", escape(&audio_src)));
            }
            // The screen holding most of the area, and the area on it; the preview area is
            // the primary screen: output 0 at its own origin.
            let (mut idx, mut ox, mut oy, (_, _, mut w, mut h), mut best) = (0, 0, 0, p.area, 0i64);
            for (i, m) in j.monitors.iter().enumerate() {
                let (ax, ay, aw, ah) = p.area;
                let (l, t) = (ax.max(m.0), ay.max(m.1));
                let (r, b) = ((ax + aw).min(m.0 + m.2), (ay + ah).min(m.1 + m.3));
                let size = (r - l).max(0) as i64 * (b - t).max(0) as i64;
                if size > best {
                    best = size;
                    (idx, ox, oy, w, h) = (i, l - m.0, t - m.1, r - l, b - t);
                }
            }
            if !is_animated(&codec) {
                w -= w % 2;
                h -= h % 2;
            }
            input_device(&mut a, "lavfi", false);
            a.push_str(&format!("-i ddagrab=output_idx={idx}:draw_mouse={}:framerate={fps}:offset_x={ox}:offset_y={oy}:video_size={w}x{h}:output_fmt=bgra", p.cursor));
            if codec != "h264_nvenc" && codec != "hevc_nvenc" {
                a.push_str(",hwdownload,format=bgra");
            }
            a.push(' ');
        } else {
            input_device(&mut a, "dshow", has_audio);
            a.push_str(&format!("-framerate {fps} -i video={}", escape(&video)));
            if has_audio {
                a.push_str(&format!(":audio={} ", escape(&audio_src)));
            } else {
                a.push(' ');
            }
        }
    } else if has_audio {
        input_device(&mut a, "dshow", true);
        a.push_str(&format!("-i audio={} ", escape(&audio_src)));
    }
    let user = get_s(d, "UserArgs");
    if !user.is_empty() {
        a.push_str(&user);
        a.push(' ');
    }
    if has_video && j.lossless {
        a.push_str(&format!("-c:v libx264 -r {fps} -preset ultrafast -tune zerolatency -qp 0 "));
    } else if has_video {
        if codec != "apng" {
            let c = if codec == "libvpx_vp9" { "libvpx-vp9" } else { codec.as_str() };
            a.push_str(&format!("-c:v {c} -r {fps} "));
        }
        match codec.as_str() {
            "libx264" | "libx265" => {
                a.push_str(&format!("-preset {} ", get_s(d, "x264_Preset")));
                if recording {
                    a.push_str("-tune zerolatency ");
                }
                if get_b(d, "x264_Use_Bitrate") {
                    a.push_str(&format!("-b:v {}k ", get_n(d, "x264_Bitrate")));
                } else {
                    a.push_str(&format!("-crf {} ", get_n(d, "x264_CRF")));
                }
                a.push_str("-pix_fmt yuv420p -movflags +faststart ");
            }
            "libvpx" | "libvpx_vp9" => a.push_str(&format!("{}-b:v {}k -pix_fmt yuv420p ", if recording { "-deadline realtime " } else { "" }, get_n(d, "VPx_Bitrate"))),
            "libxvid" => a.push_str(&format!("-qscale:v {} ", get_n(d, "XviD_QScale"))),
            "h264_nvenc" | "hevc_nvenc" => a.push_str(&format!("-preset {} -tune {} -b:v {}k -movflags +faststart ", get_s(d, "NVENC_Preset"), get_s(d, "NVENC_Tune"), get_n(d, "NVENC_Bitrate"))),
            "h264_amf" | "hevc_amf" => a.push_str(&format!("-usage {} -quality {} -b:v {}k -pix_fmt yuv420p ", get_s(d, "AMF_Usage"), get_s(d, "AMF_Quality"), get_n(d, "AMF_Bitrate"))),
            "h264_qsv" | "hevc_qsv" => a.push_str(&format!("-preset {} -b:v {}k ", get_s(d, "QSV_Preset"), get_n(d, "QSV_Bitrate"))),
            "libwebp" => a.push_str("-lossless 0 -preset default -loop 0 "),
            "apng" => a.push_str("-f apng -plays 0 "),
            _ => {}
        }
        if matches!(codec.as_str(), "libx265" | "hevc_nvenc" | "hevc_amf" | "hevc_qsv") {
            a.push_str("-tag:v hvc1 ");
        }
    }
    if has_audio {
        match get_s(d, "AudioCodec").as_str() {
            "libopus" => a.push_str(&format!("-c:a libopus -b:a {}k ", get_n(d, "Opus_Bitrate"))),
            "libvorbis" => a.push_str(&format!("-c:a libvorbis -qscale:a {} ", get_n(d, "Vorbis_QScale"))),
            "libmp3lame" => a.push_str(&format!("-c:a libmp3lame -qscale:a {} ", get_n(d, "MP3_QScale"))),
            _ => a.push_str(&format!("-c:a aac -ac 2 -b:a {}k ", get_n(d, "AAC_Bitrate"))),
        }
    }
    if p.duration > 0.0 {
        let t = if custom { "$duration$".to_string() } else { format!("{:.1}", p.duration) };
        a.push_str(&format!("-t {t} "));
    }
    a.push_str("-y ");
    let out = if custom { "$output$".to_string() } else { std::path::Path::new(&p.output).with_extension(if j.lossless { "mp4" } else { extension(d) }).to_string_lossy().into_owned() };
    a.push_str(&format!("\"{out}\""));
    Some(a)
}

/// Set by Task settings' "Screen recording options..." button; read by its window.
pub static OPEN_REQUESTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

const TABS: [(&str, &str); 4] = [("monitor", "Sources"), ("video", "Video"), ("audio", "Audio"), ("terminal", "Advanced")];

struct Devices {
    video: Vec<String>,
    audio: Vec<String>,
    status: String,
}

pub struct FFmpegOptionsWin {
    pub requests: Vec<VtRequest>,
    /// The hotkey row whose task is edited, or None for the default task settings.
    pub row: Option<usize>,
    doc: Option<TaskDoc>,
    tab: usize,
    confirm_reset: bool,
    devices: Option<Devices>,
    looking: Option<Receiver<Devices>>,
    preview: Preview,
    /// Tests skip running ffmpeg for the device list.
    pub no_device_scan: bool,
    /// The FFmpegOptions last written, so only this window's own edits are written.
    saved: Option<serde_json::Value>,
    /// The device list should be read again (with the options as they are now).
    rescan: bool,
    /// The hotkey row's keys and task when the window opened: a row that moved is not written.
    row_key: Option<(String, crate::jobs::Job)>,
    gate: k::SaveGate,
    /// The open drop-down and the values its entries stand for.
    drop: k::Dropdowns,
    drop_values: Vec<serde_json::Value>,
}

impl Default for FFmpegOptionsWin {
    fn default() -> Self {
        Self { requests: Vec::new(), row: None, doc: None, tab: 0, confirm_reset: false, devices: None, looking: None, preview: Preview { fps: 30, area: (0, 0, 1920, 1080), duration: 0.0, cursor: true, output: "output.mp4".into() }, no_device_scan: false, saved: None, rescan: false, row_key: None, gate: k::SaveGate::default(), drop: k::Dropdowns::default(), drop_values: Vec::new() }
    }
}


impl FFmpegOptionsWin {
    fn read(&self, s: &Settings) -> TaskDoc {
        match self.row.filter(|i| *i < s.workflows.len()) {
            Some(i) => s.row_doc(&s.workflows[i]),
            None => s.task_doc().clone(),
        }
    }

    /// The hotkey row this window edits is still where it was.
    fn row_valid(&self, s: &Settings) -> bool {
        match self.row {
            None => true,
            Some(i) => s.workflows.get(i).map(|w| (w.hotkey.clone(), w.job)) == self.row_key,
        }
    }

    /// Writes only CaptureSettings.FFmpegOptions into the task, leaving everything else as it is.
    fn write(&self, s: &mut Settings, options: &serde_json::Value) {
        match self.row {
            Some(i) if self.row_valid(s) => {
                let mut d = s.row_doc(&s.workflows[i]);
                d.set(P, options.clone());
                s.workflows[i].task = ts::cleaned(&d);
            }
            Some(_) => {}
            None => s.task_mut().set(P, options.clone()),
        }
    }

    /// The window has been shown (it read its task).
    pub fn is_open(&self) -> bool {
        self.doc.is_some()
    }

    /// An edit is in the settings but not yet saved to disk.
    pub fn save_pending(&self) -> bool {
        self.gate.pending()
    }

    pub fn picked(&mut self, slot: &str, paths: Vec<PathBuf>) {
        let (Some(doc), Some(p)) = (self.doc.as_mut(), paths.into_iter().next()) else { return };
        if slot == "ffmpeg" {
            doc.set(&format!("{P}.OverrideCLIPath"), true);
            doc.set(&format!("{P}.CLIPath"), p.to_string_lossy().into_owned());
            self.devices = None;
            self.rescan = true;
        }
    }

    /// RefreshSourcesAsync (FOW.cs:361-461): lists DirectShow devices with ffmpeg, off the UI thread.
    fn refresh(&mut self, doc: &TaskDoc, ctx: &egui::Context) {
        let path = ffmpeg::configured(doc);
        let found = ffmpeg::locate(doc);
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let scan = !self.no_device_scan;
        std::thread::spawn(move || {
            let d = match found {
                None => Devices { video: Vec::new(), audio: Vec::new(), status: format!("FFmpeg was not found at {}", path.display()) },
                Some(exe) => {
                    let (_, out) = if scan { ffmpeg::run_to_end(&exe, "-list_devices true -f dshow -i dummy", std::time::Duration::from_secs(20)) } else { (true, String::new()) };
                    let (video, audio) = ffmpeg::dshow_devices(&out);
                    let n = video.len() + audio.len();
                    let status = match n {
                        0 => "No DirectShow devices found. Desktop capture is ready.".to_string(),
                        1 => "1 DirectShow device found.".to_string(),
                        n => format!("{n} DirectShow devices found."),
                    };
                    Devices { video, audio, status }
                }
            };
            let _ = tx.send(d);
            ctx.request_repaint();
        });
        self.looking = Some(rx);
    }

    fn video_sources(&self) -> Vec<(String, String)> {
        let mut v = vec![(String::new(), "None".to_string()), ("gdigrab".into(), "Desktop capture (GDI)".into()), ("ddagrab".into(), "Desktop capture (Desktop Duplication API)".into())];
        if let Some(d) = &self.devices {
            v.extend(d.video.iter().map(|x| (x.clone(), format!("dshow ({x})"))));
        }
        v
    }

    fn audio_sources(&self) -> Vec<(String, String)> {
        let mut v = vec![(String::new(), "None".to_string())];
        if let Some(d) = &self.devices {
            v.extend(d.audio.iter().map(|x| (x.clone(), format!("dshow ({x})"))));
        }
        v
    }

    pub fn show(&mut self, ui: &mut egui::Ui, s: &mut Settings, dark: bool) {
        let sx = Sx::of(dark);
        if self.doc.is_none() {
            let doc = self.read(s);
            let d = &doc;
            let monitor = lx_platform::os::list_monitors().ok().and_then(|m| m.into_iter().find(|m| m.primary)).map(|m| (m.rect.x, m.rect.y, m.rect.w, m.rect.h));
            self.preview = Preview {
                fps: d.num("CaptureSettings.ScreenRecordFPS") as u32,
                area: monitor.unwrap_or((0, 0, 1920, 1080)),
                duration: if d.bool("CaptureSettings.ScreenRecordFixedDuration") { d.num("CaptureSettings.ScreenRecordDuration") as f32 } else { 0.0 },
                cursor: d.bool("CaptureSettings.ScreenRecordShowCursor"),
                output: "output.mp4".into(),
            };
            self.saved = doc.get(P).cloned();
            self.row_key = self.row.and_then(|i| s.workflows.get(i)).map(|w| (w.hotkey.clone(), w.job));
            self.doc = Some(doc);
            self.rescan = true;
        }
        if !self.row_valid(s) {
            // The hotkey was removed or moved: its options window closes rather than write elsewhere.
            self.requests.push(VtRequest::Close);
            return;
        }
        if let Some(rx) = &self.looking {
            if let Ok(d) = rx.try_recv() {
                self.devices = Some(d);
                self.looking = None;
                // A stored source that is not listed falls back (FOW.cs:416-428).
                let (vs, as_) = (self.video_sources(), self.audio_sources());
                let doc = self.doc.as_mut().expect("loaded");
                if !vs.iter().any(|(v, _)| v.eq_ignore_ascii_case(&get_s(doc, "VideoSource"))) {
                    doc.set(&format!("{P}.VideoSource"), "gdigrab");
                }
                if !as_.iter().any(|(v, _)| v.eq_ignore_ascii_case(&get_s(doc, "AudioSource"))) {
                    doc.set(&format!("{P}.AudioSource"), "");
                }
            }
        }
        // The task as it is now, with this window's own FFmpegOptions over it.
        let mut doc = self.read(s);
        if let Some(mine) = self.doc.as_ref().and_then(|d| d.get(P)).cloned() {
            doc.set(P, mine);
        }
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);

        // Header.
        let header = ERect::from_min_size(full.min, vec2(full.width(), 88.0));
        p.rect_filled(header, 0.0, sx.bg_toolbar);
        p.hline(header.x_range(), header.max.y - 0.5, Stroke::new(1.0, sx.border));
        let hc = ERect::from_min_max(pos2(header.min.x + 20.0, header.min.y + 18.0), pos2(header.max.x - 20.0, header.max.y - 18.0));
        let tile = ERect::from_min_size(pos2(hc.min.x, hc.center().y - 22.0), vec2(44.0, 44.0));
        p.rect_filled(tile, CornerRadius::same(10), sx.accent);
        k::icon(ui, "video", tile.center(), 22.0, sx.on_accent);
        let tx = tile.max.x + 14.0;
        p.text(pos2(tx, hc.center().y - 1.5), Align2::LEFT_BOTTOM, "Screen recording", k::semi(24.0), sx.text);
        p.text(pos2(tx, hc.center().y + 1.5), Align2::LEFT_TOP, "Choose what to capture and how FFmpeg should encode it.", k::normal(13.0), sx.text_secondary);
        if self.confirm_reset {
            let rw = k::button_w(ui, None, "Reset");
            let cw = k::button_w(ui, None, "Cancel");
            let r = ERect::from_min_size(pos2(hc.max.x - rw, hc.center().y - 20.0), vec2(rw, 40.0));
            let c = ERect::from_min_size(pos2(r.min.x - 8.0 - cw, r.min.y), vec2(cw, 40.0));
            p.text(pos2(c.min.x - 8.0, hc.center().y), Align2::RIGHT_CENTER, "Reset all options?", k::semi(13.0), sx.text_secondary);
            if k::button(ui, &sx, c, "reset-cancel", None, "Cancel", true, None).clicked() {
                self.confirm_reset = false;
            }
            // Class "primary": the accent button.
            let resp = ui.interact(r, ui.scope_id().with("reset-ok"), Sense::click());
            p.rect_filled(r, CornerRadius::same(4), if resp.hovered() { sx.accent_end } else { sx.accent });
            p.text(r.center(), Align2::CENTER_CENTER, "Reset", k::normal(13.0), sx.on_accent);
            if resp.clicked() {
                // ResetOptionsAsync (FOW.cs:501-513): defaults, keeping the path override.
                let keep = (get_b(&doc, "OverrideCLIPath"), get_s(&doc, "CLIPath"));
                let defaults = ts::sharex_defaults().get("CaptureSettings").and_then(|c| c.get("FFmpegOptions")).cloned().unwrap_or_default();
                doc.set(P, defaults);
                doc.set(&format!("{P}.OverrideCLIPath"), keep.0);
                doc.set(&format!("{P}.CLIPath"), keep.1);
                self.confirm_reset = false;
                self.rescan = true;
            }
        } else {
            let w = k::button_w(ui, Some("reset"), "Reset options");
            let r = ERect::from_min_size(pos2(hc.max.x - w, hc.center().y - 20.0), vec2(w, 40.0));
            if k::button(ui, &sx, r, "reset", Some("reset"), "Reset options", true, Some("Reset encoding options")).clicked() {
                self.confirm_reset = true;
            }
        }

        // Tab strip.
        let body = ERect::from_min_max(pos2(full.min.x + 16.0, header.max.y + 16.0), pos2(full.max.x - 16.0, full.max.y - 16.0));
        let widths: Vec<f32> = TABS.iter().map(|(_, t)| 11.0 + 15.0 + 6.0 + k::text_w(ui, t, &k::semi(13.0)) + 11.0).collect();
        let strip = ERect::from_min_size(body.min, vec2(widths.iter().sum::<f32>() + 3.0 * 4.0 + 8.0, 37.0));
        p.rect_filled(strip, CornerRadius::same(6), sx.bg_toolbar);
        let mut x = strip.min.x + 4.0;
        for (i, ((icon, text), w)) in TABS.iter().zip(widths.iter()).enumerate() {
            let r = ERect::from_min_size(pos2(x, strip.min.y + 4.0), vec2(*w, 29.0));
            let resp = ui.interact(r, ui.scope_id().with(("ffo-tab", i)), Sense::click());
            let selected = self.tab == i;
            if selected {
                p.rect_filled(r, CornerRadius::same(4), sx.accent);
            } else if resp.hovered() {
                p.rect_filled(r, CornerRadius::same(4), sx.control_hover);
            }
            let ink = if selected { sx.on_accent } else { sx.text_secondary };
            k::icon(ui, icon, pos2(r.min.x + 11.0 + 7.5, r.center().y), 15.0, ink);
            p.text(pos2(r.min.x + 11.0 + 15.0 + 6.0, r.center().y), Align2::LEFT_CENTER, *text, k::semi(13.0), ink);
            if resp.clicked() {
                self.tab = i;
            }
            x += w + 3.0;
        }

        let page = ERect::from_min_max(pos2(body.min.x, strip.max.y + 8.0), body.max);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(page).id_salt(("ffo-page", self.tab)));
        child.set_clip_rect(page);
        egui::ScrollArea::vertical().id_salt(("ffo-scroll", self.tab)).auto_shrink([false, false]).show(&mut child, |ui| {
            let w = page.width() - 4.0;
            match self.tab {
                0 => self.sources(ui, &sx, &mut doc, w),
                1 => self.video(ui, &sx, &mut doc, w),
                2 => self.audio(ui, &sx, &mut doc, w),
                _ => self.advanced(ui, &sx, &mut doc, w, page.height() - 4.0),
            }
        });

        if let Some((field, i)) = self.drop.show(ui.ctx(), dark) {
            if let Some(v) = self.drop_values.get(i).cloned() {
                doc.set(&format!("{P}.{field}"), v);
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.confirm_reset {
                self.confirm_reset = false;
            } else {
                self.requests.push(VtRequest::Close);
            }
        }
        let mine = doc.get(P).cloned().unwrap_or_default();
        if self.saved.as_ref() != Some(&mine) {
            self.write(s, &mine);
            self.saved = Some(mine);
            self.gate.changed();
        }
        if self.gate.due(ui.ctx()) {
            self.requests.push(VtRequest::Save);
        }
        if std::mem::take(&mut self.rescan) {
            self.devices = None;
            self.refresh(&doc, ui.ctx());
        }
        self.doc = Some(doc);
    }

    fn sources(&mut self, ui: &mut egui::Ui, sx: &Sx, doc: &mut TaskDoc, w: f32) {
        let h1 = 16.0 + 21.0 + 14.0 + 32.0 + 14.0 + 40.0 + 16.0;
        let h2 = 16.0 + 40.0 + 14.0 + 62.0 + 14.0 + 64.0 + 16.0;
        let (all, _) = ui.allocate_exact_size(vec2(w, h1 + 12.0 + h2 + 4.0), Sense::hover());
        let c1 = ERect::from_min_size(all.min + vec2(2.0, 2.0), vec2(w - 2.0, h1));
        k::card(ui, c1, 8, sx.bg_panel, sx.border);
        let c = c1.shrink(16.0);
        let mut y = c.min.y;
        k::label(ui, ERect::from_min_size(pos2(c.min.x, y), vec2(c.width(), 21.0)), "FFmpeg executable", k::semi(16.0), sx.text);
        y += 21.0 + 14.0;
        let mut over = get_b(doc, "OverrideCLIPath");
        let t = "Use a custom FFmpeg path";
        if k::check(ui, sx, ERect::from_min_size(pos2(c.min.x, y), vec2(k::check_w(ui, t, &k::normal(13.0)), 32.0)), "custom-path", t, &mut over, true, k::normal(13.0)) {
            doc.set(&format!("{P}.OverrideCLIPath"), over);
            self.rescan = true;
        }
        y += 32.0 + 14.0;
        let br = ERect::from_min_size(pos2(c.max.x - 40.0, y), vec2(40.0, 40.0));
        let mut path = get_s(doc, "CLIPath");
        if k::text_box(ui, sx, ERect::from_min_max(pos2(c.min.x, y), pos2(br.min.x - 8.0, y + 40.0)), "path", &mut path, "Path to ffmpeg.exe", over, false).changed() {
            doc.set(&format!("{P}.CLIPath"), path.clone());
        }
        if k::button(ui, sx, br, "browse", Some("folder-open"), "", over, Some("Browse for ffmpeg.exe")).clicked() {
            let cur = ffmpeg::configured(doc);
            let start = cur.parent().filter(|d| d.is_dir()).map(|d| d.to_path_buf()).or_else(|| std::env::var_os("ProgramFiles").map(PathBuf::from));
            self.requests.push(VtRequest::Pick(Pick::new(Dialog::FFmpegOptions, "ffmpeg", PickKind::File, "Browse for ffmpeg.exe").filter("FFmpeg executable", "*.exe").start(start)));
        }

        let c2 = ERect::from_min_size(pos2(c1.min.x, c1.max.y + 12.0), vec2(w - 2.0, h2));
        k::card(ui, c2, 8, sx.bg_panel, sx.border);
        let c = c2.shrink(16.0);
        let mut y = c.min.y;
        let rw = k::button_w(ui, Some("refresh"), "Refresh devices");
        k::label(ui, ERect::from_min_size(pos2(c.min.x, y), vec2(c.width() - rw - 12.0, 40.0)), "Capture sources", k::semi(16.0), sx.text);
        let looking = self.looking.is_some();
        if k::button(ui, sx, ERect::from_min_size(pos2(c.max.x - rw, y), vec2(rw, 40.0)), "refresh", Some("refresh"), "Refresh devices", !looking, None).clicked() {
            self.rescan = true;
        }
        y += 40.0 + 14.0;
        let half = (c.width() - 12.0) / 2.0;
        let vs = self.video_sources();
        let as_ = self.audio_sources();
        let cur_v = get_s(doc, "VideoSource");
        let cur_a = get_s(doc, "AudioSource");
        let vname = vs.iter().find(|(v, _)| v.eq_ignore_ascii_case(&cur_v)).map(|x| x.1.clone()).unwrap_or_else(|| if cur_v.is_empty() { "None".into() } else { format!("dshow ({cur_v})") });
        let aname = as_.iter().find(|(v, _)| v.eq_ignore_ascii_case(&cur_a)).map(|x| x.1.clone()).unwrap_or_else(|| if cur_a.is_empty() { "None".into() } else { format!("dshow ({cur_a})") });
        for (i, (label, shown)) in [("Video source", vname), ("Audio source", aname)].into_iter().enumerate() {
            let x = c.min.x + i as f32 * (half + 12.0);
            k::label(ui, ERect::from_min_size(pos2(x, y), vec2(half, 17.0)), label, k::semi(13.0), k::dim(sx.text_secondary));
            let r = ERect::from_min_size(pos2(x, y + 22.0), vec2(half, 40.0));
            if k::combo_box(ui, sx, r, ("source", i), &shown, true).clicked() {
                let (list, cur) = if i == 0 { (&vs, &cur_v) } else { (&as_, &cur_a) };
                let names: Vec<String> = list.iter().map(|x| x.1.clone()).collect();
                let at = list.iter().position(|(v, _)| v.eq_ignore_ascii_case(cur)).unwrap_or(0);
                self.drop_values = list.iter().map(|x| serde_json::Value::from(x.0.clone())).collect();
                self.drop.open(if i == 0 { "VideoSource" } else { "AudioSource" }, r, &names, at, &[]);
            }
        }
        y += 62.0 + 14.0;
        let info = ERect::from_min_size(pos2(c.min.x, y), vec2(c.width(), 64.0));
        k::card(ui, info, 6, sx.bg_toolbar, sx.border);
        let ic = info.shrink(12.0);
        k::icon(ui, "info", pos2(ic.min.x + 6.5, ic.center().y), 13.0, sx.accent_icon);
        let gw = k::button_w(ui, None, "Get recorder devices");
        let status = if looking { "Looking for capture devices...".to_string() } else { self.devices.as_ref().map(|d| d.status.clone()).unwrap_or_else(|| "Looking for capture devices...".into()) };
        k::label(ui, ERect::from_min_max(pos2(ic.min.x + 23.0, ic.min.y), pos2(ic.max.x - gw - 10.0, ic.max.y)), &status, k::normal(12.0), sx.text_secondary);
        let gr = ERect::from_min_size(pos2(ic.max.x - gw, ic.center().y - 20.0), vec2(gw, 40.0));
        k::button_soon(ui, sx, gr, "get-devices", None, "Get recorder devices");
    }

    /// A labelled combo for one option (`field`) out of `list` (value, name).
    #[allow(clippy::too_many_arguments)]
    fn combo(&mut self, ui: &mut egui::Ui, sx: &Sx, doc: &TaskDoc, x: f32, y: &mut f32, w: f32, label: &str, list: &[(&str, &'static str)], field: &'static str, tip: Option<&str>) {
        k::label(ui, ERect::from_min_size(pos2(x, *y), vec2(w, 17.0)), label, k::semi(13.0), sx.text_secondary);
        let r = ERect::from_min_size(pos2(x, *y + 22.0), vec2(w, 40.0));
        let cur = get_s(doc, field);
        let mut resp = k::combo_box(ui, sx, r, field, Self::name_of(list, &cur), true);
        if let Some(t) = tip {
            resp = resp.on_hover_text(t);
        }
        if resp.clicked() {
            let names: Vec<String> = list.iter().map(|x| x.1.to_string()).collect();
            let at = list.iter().position(|(j, _)| j.eq_ignore_ascii_case(&cur)).unwrap_or(0);
            self.drop_values = list.iter().map(|x| serde_json::Value::from(x.0)).collect();
            self.drop.open(field, r, &names, at, &[]);
        }
        *y += 62.0;
    }

    /// A labelled number box for one option.
    #[allow(clippy::too_many_arguments)]
    fn number(ui: &mut egui::Ui, sx: &Sx, doc: &mut TaskDoc, x: f32, y: &mut f32, label: &str, field: &'static str, min: f64, max: f64) {
        k::label(ui, ERect::from_min_size(pos2(x, *y), vec2(300.0, 17.0)), label, k::semi(13.0), sx.text_secondary);
        let r = ERect::from_min_size(pos2(x, *y + 22.0), vec2(150.0, 40.0));
        let mut v = get_n(doc, field);
        if k::number(ui, sx, r, field, &mut v, min, max, 1.0, true) {
            doc.set(&format!("{P}.{field}"), v.round() as i64);
        }
        *y += 62.0;
    }

    fn hint(ui: &mut egui::Ui, sx: &Sx, x: f32, y: &mut f32, w: f32, text: &str) {
        *y += k::wrapped(ui, ERect::from_min_size(pos2(x, *y), vec2(w, 100.0)), text, k::normal(12.0), k::dim(sx.text_secondary));
    }

    fn name_of(list: &[(&str, &'static str)], v: &str) -> &'static str {
        list.iter().find(|(j, _)| j.eq_ignore_ascii_case(v)).map(|x| x.1).unwrap_or("")
    }

    fn video(&mut self, ui: &mut egui::Ui, sx: &Sx, doc: &mut TaskDoc, w: f32) {
        let codec = get_s(doc, "VideoCodec");
        let (summary, hint) = codec_text(&codec);
        let right_w = w - 2.0 - 300.0 - 12.0;
        let summary_h = k::wrapped_height(ui, summary, k::semi(13.0), 300.0 - 56.0) + 4.0 + k::wrapped_height(ui, hint, k::normal(12.0), 300.0 - 56.0);
        let left_h = 16.0 + 21.0 + 12.0 + 40.0 + 12.0 + 12.0 + summary_h + 12.0 + 16.0;
        // The encoder panel's height depends on the codec.
        let painter = ui.painter().clone();
        let ih = |text: &str| painter.layout(text.to_string(), k::normal(12.0), Color32::WHITE, (right_w - 32.0).max(1.0)).size().y;
        let panel_h = match codec.as_str() {
            "libx264" | "libx265" => {
                let mut h = 62.0 + 12.0;
                if X264_PRESETS.iter().position(|(j, _)| *j == get_s(doc, "x264_Preset")).unwrap_or(0) > 4 {
                    h += 24.0 + ih("Slow presets can cause dropped frames during screen recording. Fast or faster is recommended.").max(13.0) + 12.0;
                }
                h + 32.0 + 12.0 + 62.0 + if get_b(doc, "x264_Use_Bitrate") { 0.0 } else { 6.0 + ih("Lower values improve quality and increase file size. 0 is lossless; 28 is the ShareX default.") }
            }
            "libvpx" | "libvpx_vp9" => 62.0,
            "libxvid" => 62.0 + 8.0 + ih("1 gives the highest quality and largest file; 31 gives the lowest quality and smallest file."),
            "h264_nvenc" | "hevc_nvenc" | "h264_amf" | "hevc_amf" => 3.0 * 62.0 + 24.0,
            "gif" => 2.0 * 62.0 + 12.0 + if get_s(doc, "GIFDither") == "bayer" { 12.0 + 62.0 + 6.0 + ih("Higher values produce more visible banding. The default is 2.") } else { 0.0 },
            "h264_qsv" | "hevc_qsv" => 2.0 * 62.0 + 12.0,
            _ => 24.0 + ih("This encoder does not require additional settings.").max(13.0),
        };
        let right_h = 16.0 + 21.0 + 14.0 + panel_h + 16.0;
        let (all, _) = ui.allocate_exact_size(vec2(w, left_h.max(right_h) + 4.0), Sense::hover());
        let lc = ERect::from_min_size(all.min + vec2(2.0, 2.0), vec2(300.0, left_h));
        k::card(ui, lc, 8, sx.bg_panel, sx.border);
        let c = lc.shrink(16.0);
        let mut y = c.min.y;
        k::label(ui, ERect::from_min_size(pos2(c.min.x, y), vec2(c.width(), 21.0)), "Video encoder", k::semi(16.0), sx.text);
        y += 21.0 + 12.0;
        let r = ERect::from_min_size(pos2(c.min.x, y), vec2(c.width(), 40.0));
        if k::combo_box(ui, sx, r, "video-codec", Self::name_of(&VIDEO_CODECS, &codec), true).clicked() {
            let names: Vec<String> = VIDEO_CODECS.iter().map(|x| x.1.to_string()).collect();
            let at = VIDEO_CODECS.iter().position(|(j, _)| *j == codec).unwrap_or(0);
            self.drop_values = VIDEO_CODECS.iter().map(|x| serde_json::Value::from(x.0)).collect();
            self.drop.open("VideoCodec", r, &names, at, &[]);
        }
        y += 40.0 + 12.0;
        let info = ERect::from_min_size(pos2(c.min.x, y), vec2(c.width(), summary_h + 24.0));
        k::card(ui, info, 6, sx.bg_toolbar, sx.border);
        let ic = info.shrink(12.0);
        let sh = k::wrapped(ui, ic, summary, k::semi(13.0), sx.text_secondary);
        k::wrapped(ui, ERect::from_min_max(pos2(ic.min.x, ic.min.y + sh + 4.0), ic.max), hint, k::normal(12.0), sx.text_secondary);

        let rc = ERect::from_min_size(pos2(lc.max.x + 12.0, lc.min.y), vec2(right_w, right_h));
        k::card(ui, rc, 8, sx.bg_panel, sx.border);
        let c = rc.shrink(16.0);
        let mut y = c.min.y;
        k::label(ui, ERect::from_min_size(pos2(c.min.x, y), vec2(c.width(), 21.0)), "Encoder settings", k::semi(16.0), sx.text);
        y += 21.0 + 14.0;
        let (x, cw) = (c.min.x, c.width());
        match codec.as_str() {
            "libx264" | "libx265" => {
                let preset = get_s(doc, "x264_Preset");
                self.combo(ui, sx, doc, x, &mut y, cw, "Preset", &X264_PRESETS, "x264_Preset", Some("Faster presets encode more reliably in real time but produce larger files."));
                y += 12.0;
                if X264_PRESETS.iter().position(|(j, _)| *j == preset).unwrap_or(0) > 4 {
                    let text = "Slow presets can cause dropped frames during screen recording. Fast or faster is recommended.";
                    let h = ih(text).max(13.0) + 24.0;
                    let wr = ERect::from_min_size(pos2(x, y), vec2(cw, h));
                    k::card(ui, wr, 6, sx.bg_toolbar, k::GOLDENROD);
                    k::icon(ui, "warning", pos2(x + 12.0 + 6.5, y + 12.0 + 6.5), 13.0, k::GOLDENROD);
                    k::wrapped(ui, ERect::from_min_max(pos2(x + 12.0 + 21.0, y + 12.0), pos2(wr.max.x - 12.0, wr.max.y)), text, k::normal(12.0), sx.text_secondary);
                    y += h + 12.0;
                }
                let mut ub = get_b(doc, "x264_Use_Bitrate");
                let t = "Use a target bitrate instead of constant quality";
                let r = ERect::from_min_size(pos2(x, y), vec2(k::check_w(ui, t, &k::normal(13.0)), 32.0));
                if k::check(ui, sx, r, "x264-bitrate", t, &mut ub, true, k::normal(13.0)) {
                    doc.set(&format!("{P}.x264_Use_Bitrate"), ub);
                }
                y += 32.0 + 12.0;
                if ub {
                    Self::number(ui, sx, doc, x, &mut y, "Target bitrate (kbps)", "x264_Bitrate", 1.0, 100000.0);
                } else {
                    Self::number(ui, sx, doc, x, &mut y, "Constant Rate Factor (CRF)", "x264_CRF", 0.0, 51.0);
                    y += 6.0;
                    Self::hint(ui, sx, x, &mut y, cw, "Lower values improve quality and increase file size. 0 is lossless; 28 is the ShareX default.");
                }
            }
            "libvpx" | "libvpx_vp9" => Self::number(ui, sx, doc, x, &mut y, "Target bitrate (kbps)", "VPx_Bitrate", 1.0, 100000.0),
            "libxvid" => {
                Self::number(ui, sx, doc, x, &mut y, "Variable bitrate quality", "XviD_QScale", 1.0, 31.0);
                y += 8.0;
                Self::hint(ui, sx, x, &mut y, cw, "1 gives the highest quality and largest file; 31 gives the lowest quality and smallest file.");
            }
            "h264_nvenc" | "hevc_nvenc" => {
                self.combo(ui, sx, doc, x, &mut y, cw, "Preset", &NVENC_PRESETS, "NVENC_Preset", None);
                y += 12.0;
                self.combo(ui, sx, doc, x, &mut y, cw, "Tune", &NVENC_TUNES, "NVENC_Tune", None);
                y += 12.0;
                Self::number(ui, sx, doc, x, &mut y, "Target bitrate (kbps)", "NVENC_Bitrate", 1.0, 100000.0);
            }
            "gif" => {
                self.combo(ui, sx, doc, x, &mut y, cw, "Palette mode", &STATS_MODES, "GIFStatsMode", None);
                y += 12.0;
                self.combo(ui, sx, doc, x, &mut y, cw, "Dithering mode", &DITHERS, "GIFDither", None);
                if get_s(doc, "GIFDither") == "bayer" {
                    y += 12.0;
                    Self::number(ui, sx, doc, x, &mut y, "Bayer scale", "GIFBayerScale", 0.0, 5.0);
                    y += 6.0;
                    Self::hint(ui, sx, x, &mut y, cw, "Higher values produce more visible banding. The default is 2.");
                }
            }
            "h264_amf" | "hevc_amf" => {
                self.combo(ui, sx, doc, x, &mut y, cw, "Usage", &AMF_USAGES, "AMF_Usage", None);
                y += 12.0;
                self.combo(ui, sx, doc, x, &mut y, cw, "Quality", &AMF_QUALITIES, "AMF_Quality", None);
                y += 12.0;
                Self::number(ui, sx, doc, x, &mut y, "Target bitrate (kbps)", "AMF_Bitrate", 1.0, 100000.0);
            }
            "h264_qsv" | "hevc_qsv" => {
                self.combo(ui, sx, doc, x, &mut y, cw, "Preset", &QSV_PRESETS, "QSV_Preset", None);
                y += 12.0;
                Self::number(ui, sx, doc, x, &mut y, "Target bitrate (kbps)", "QSV_Bitrate", 1.0, 100000.0);
            }
            _ => {
                let text = "This encoder does not require additional settings.";
                let h = ih(text).max(13.0) + 24.0;
                let r = ERect::from_min_size(pos2(x, y), vec2(cw, h));
                k::card(ui, r, 6, sx.bg_toolbar, sx.border);
                k::icon(ui, "circle-check", pos2(x + 12.0 + 6.5, y + h / 2.0), 13.0, sx.accent_icon);
                k::wrapped(ui, ERect::from_min_max(pos2(x + 12.0 + 21.0, y + 12.0), pos2(r.max.x - 12.0, r.max.y)), text, k::normal(12.0), sx.text_secondary);
            }
        }
    }

    fn audio(&mut self, ui: &mut egui::Ui, sx: &Sx, doc: &mut TaskDoc, w: f32) {
        let animated = is_animated(&get_s(doc, "VideoCodec"));
        let warn = "Animated image formats do not include audio. Choose a video format to enable audio encoding.";
        let wh = k::wrapped_height(ui, warn, k::normal(12.0), 300.0 - 32.0 - 45.0).max(13.0) + 24.0;
        let left_h = 16.0 + 21.0 + 12.0 + 40.0 + if animated { 12.0 + wh } else { 0.0 } + 16.0;
        let codec = get_s(doc, "AudioCodec");
        let right_h = 16.0 + 21.0 + 14.0 + 62.0 + if codec == "libmp3lame" { 6.0 + 16.0 } else { 0.0 } + 16.0;
        let (all, _) = ui.allocate_exact_size(vec2(w, left_h.max(right_h) + 4.0), Sense::hover());
        let lc = ERect::from_min_size(all.min + vec2(2.0, 2.0), vec2(300.0, left_h));
        k::card(ui, lc, 8, sx.bg_panel, sx.border);
        let c = lc.shrink(16.0);
        let mut y = c.min.y;
        k::label(ui, ERect::from_min_size(pos2(c.min.x, y), vec2(c.width(), 21.0)), "Audio encoder", k::semi(16.0), sx.text);
        y += 21.0 + 12.0;
        let r = ERect::from_min_size(pos2(c.min.x, y), vec2(c.width(), 40.0));
        if k::combo_box(ui, sx, r, "audio-codec", Self::name_of(&AUDIO_CODECS, &codec), true).clicked() {
            let names: Vec<String> = AUDIO_CODECS.iter().map(|x| x.1.to_string()).collect();
            let at = AUDIO_CODECS.iter().position(|(j, _)| *j == codec).unwrap_or(0);
            self.drop_values = AUDIO_CODECS.iter().map(|x| serde_json::Value::from(x.0)).collect();
            self.drop.open("AudioCodec", r, &names, at, &[]);
        }
        y += 40.0 + 12.0;
        if animated {
            let wr = ERect::from_min_size(pos2(c.min.x, y), vec2(c.width(), wh));
            k::card(ui, wr, 6, sx.bg_toolbar, k::GOLDENROD);
            k::icon(ui, "warning", pos2(wr.min.x + 18.5, wr.min.y + 18.5), 13.0, k::GOLDENROD);
            k::wrapped(ui, ERect::from_min_max(pos2(wr.min.x + 33.0, wr.min.y + 12.0), pos2(wr.max.x - 12.0, wr.max.y)), warn, k::normal(12.0), sx.text_secondary);
        }
        let rc = ERect::from_min_size(pos2(lc.max.x + 12.0, lc.min.y), vec2(w - 2.0 - 312.0, right_h));
        k::card(ui, rc, 8, sx.bg_panel, sx.border);
        let c = rc.shrink(16.0);
        let mut y = c.min.y;
        k::label(ui, ERect::from_min_size(pos2(c.min.x, y), vec2(c.width(), 21.0)), "Encoder settings", k::semi(16.0), sx.text);
        y += 21.0 + 14.0;
        let n = |f: &str, def: f64, list: &[i64]| {
            let v = get_n(doc, f) as i64;
            if list.contains(&v) { v } else { def as i64 }
        };
        let (label, field, list): (&str, &'static str, Vec<i64>) = match codec.as_str() {
            "libopus" => ("Bitrate (kbps)", "Opus_Bitrate", (1..=16).map(|x| x * 32).collect()),
            "libvorbis" => ("Quality", "Vorbis_QScale", (0..=10).collect()),
            "libmp3lame" => ("Quality", "MP3_QScale", (0..=9).collect()),
            _ => ("Bitrate (kbps)", "AAC_Bitrate", (2..=10).map(|x| x * 32).collect()),
        };
        let def = match field { "Vorbis_QScale" => 3.0, "MP3_QScale" => 4.0, _ => 128.0 };
        let value = n(field, def, &list);
        k::label(ui, ERect::from_min_size(pos2(c.min.x, y), vec2(c.width(), 17.0)), label, k::semi(13.0), sx.text_secondary);
        let r = ERect::from_min_size(pos2(c.min.x, y + 22.0), vec2(c.width(), 40.0));
        if k::combo_box(ui, sx, r, "audio-setting", &value.to_string(), true).clicked() {
            let names: Vec<String> = list.iter().map(|v| v.to_string()).collect();
            let at = list.iter().position(|v| *v == value).unwrap_or(0);
            self.drop_values = list.iter().map(|v| serde_json::Value::from(*v)).collect();
            self.drop.open(field, r, &names, at, &[]);
        }
        y += 62.0;
        if codec == "libmp3lame" {
            y += 6.0;
            Self::hint(ui, sx, c.min.x, &mut y, c.width(), "Lower values produce higher quality.");
        }
    }

    fn advanced(&mut self, ui: &mut egui::Ui, sx: &Sx, doc: &mut TaskDoc, w: f32, page_h: f32) {
        let tip = "Custom command placeholders: $fps$, $area_x$, $area_y$, $area_width$, $area_height$, $cursor$, $duration$, and $output$.";
        let h1 = 16.0 + 21.0 + 10.0 + 40.0 + 16.0;
        let tip_h = k::wrapped_height(ui, tip, k::normal(12.0), w - 2.0 - 32.0 - 24.0) + 24.0;
        let h2 = (16.0 + 32.0 + 10.0 + tip_h + 10.0 + 260.0 + 16.0f32).max(page_h - h1 - 12.0 - 4.0);
        let (all, _) = ui.allocate_exact_size(vec2(w, h1 + 12.0 + h2 + 4.0), Sense::hover());
        let c1 = ERect::from_min_size(all.min + vec2(2.0, 2.0), vec2(w - 2.0, h1));
        k::card(ui, c1, 8, sx.bg_panel, sx.border);
        let c = c1.shrink(16.0);
        k::label(ui, ERect::from_min_size(c.min, vec2(c.width(), 21.0)), "Additional arguments", k::semi(16.0), sx.text);
        let r = ERect::from_min_size(pos2(c.min.x, c.min.y + 31.0), vec2(c.width(), 40.0));
        let mut user = get_s(doc, "UserArgs");
        if k::text_box(ui, sx, r, "user-args", &mut user, "Example: -vf scale=1920:-2", true, false).changed() {
            doc.set(&format!("{P}.UserArgs"), user);
        }

        let c2 = ERect::from_min_size(pos2(c1.min.x, c1.max.y + 12.0), vec2(w - 2.0, h2));
        k::card(ui, c2, 8, sx.bg_panel, sx.border);
        let c = c2.shrink(16.0);
        let mut y = c.min.y;
        let t = "Use custom commands";
        let cw = k::check_w(ui, t, &k::normal(13.0));
        k::label(ui, ERect::from_min_size(pos2(c.min.x, y), vec2(c.width() - cw - 12.0, 32.0)), "FFmpeg command", k::semi(16.0), sx.text);
        let mut custom = get_b(doc, "UseCustomCommands");
        let r = ERect::from_min_size(pos2(c.max.x - cw, y), vec2(cw, 32.0));
        if k::check(ui, sx, r, "custom-commands", t, &mut custom, true, k::normal(13.0)) {
            doc.set(&format!("{P}.UseCustomCommands"), custom);
            // FOW: turning it on starts from the built command, with placeholders.
            if custom && get_s(doc, "CustomCommands").is_empty() {
                let c = command(doc, &self.preview, true).unwrap_or_default();
                doc.set(&format!("{P}.CustomCommands"), c);
            }
        }
        y += 32.0 + 10.0;
        let tr = ERect::from_min_size(pos2(c.min.x, y), vec2(c.width(), tip_h));
        k::card(ui, tr, 6, sx.bg_toolbar, sx.border);
        k::wrapped(ui, tr.shrink(12.0), tip, k::normal(12.0), sx.text_secondary);
        y += tip_h + 10.0;
        // The command: the built one (read-only), or the custom one to edit.
        let box_r = ERect::from_min_max(pos2(c.min.x, y), c.max);
        let p = ui.painter();
        p.rect_filled(box_r, CornerRadius::same(4), if custom { sx.control } else { sx.control_disabled });
        p.rect_stroke(box_r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        if custom {
            let mut text = get_s(doc, "CustomCommands");
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(box_r.shrink2(vec2(8.0, 6.0))).id_salt("ffo-custom"));
            child.visuals_mut().extreme_bg_color = Color32::TRANSPARENT;
            child.visuals_mut().override_text_color = Some(sx.text);
            let edit = egui::TextEdit::multiline(&mut text).font(crate::theme::mono(13.0)).frame(egui::Frame::NONE).desired_width(box_r.width() - 16.0).desired_rows(10);
            if child.add_sized(box_r.shrink2(vec2(8.0, 6.0)).size(), edit).changed() {
                doc.set(&format!("{P}.CustomCommands"), text);
            }
        } else {
            let text = command(doc, &self.preview, false).unwrap_or_default();
            k::wrapped(ui, box_r.shrink2(vec2(8.0, 6.0)), &text, crate::theme::mono(13.0), if sx.dark { k::dim(sx.text) } else { Color32::from_rgb(0x2A, 0x2A, 0x2A) });
        }
    }

    #[cfg(test)]
    pub fn set_tab(&mut self, tab: usize) {
        self.tab = tab;
        self.no_device_scan = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview() -> Preview {
        Preview { fps: 30, area: (0, 0, 1920, 1080), duration: 0.0, cursor: true, output: "output.mp4".into() }
    }

    #[test]
    fn recording_commands_follow_sharex() {
        let mut d = TaskDoc::default();
        d.set("CaptureSettings.FFmpegOptions.VideoSource", "ddagrab");
        // Two screens, primary first; the area sits mostly on the second.
        let j = Job { preview: Preview { fps: 30, area: (1950, 100, 801, 600), duration: 0.0, cursor: false, output: "C:/v/rec".into() }, lossless: false, input: None, monitors: vec![(0, 0, 1920, 1080), (1920, 0, 2560, 1440)] };
        let c = commands(&d, &j).unwrap();
        assert!(c.contains("-i ddagrab=output_idx=1:draw_mouse=false:framerate=30:offset_x=30:offset_y=100:video_size=800x600:output_fmt=bgra,hwdownload,format=bgra "), "{c}");
        // The lossless first pass.
        let l = commands(&d, &Job { lossless: true, ..j.clone() }).unwrap();
        assert!(l.ends_with("-c:v libx264 -r 30 -preset ultrafast -tune zerolatency -qp 0 -y \"C:/v/rec.mp4\""), "{l}");
        // The second pass: from the file, without the real-time tune.
        let e = args(&d, &Job { input: Some("C:/v/rec-lossless.mp4".into()), ..j.clone() }, false).unwrap();
        assert_eq!(e, "-i \"C:/v/rec-lossless.mp4\" -c:v libx264 -r 30 -preset ultrafast -crf 28 -pix_fmt yuv420p -movflags +faststart -y \"C:/v/rec.mp4\"");
        // Custom commands, placeholders filled in any case; never for the lossless pass.
        d.set("CaptureSettings.FFmpegOptions.UseCustomCommands", true);
        d.set("CaptureSettings.FFmpegOptions.CustomCommands", " -framerate $FPS$ -video_size $area_width$x$area_height$ -y \"$output$\" ");
        assert_eq!(commands(&d, &j).unwrap(), "-framerate 30 -video_size 801x600 -y \"C:/v/rec.mp4\"");
        assert!(commands(&d, &Job { lossless: true, ..j.clone() }).unwrap().contains("-qp 0"));
        assert_eq!(gif_args(&d, "a.mp4", "b.gif"), "-i \"a.mp4\" -lavfi \"palettegen=stats_mode=full[palette],[0:v][palette]paletteuse=dither=sierra2_4a\" -y \"b.gif\"");
    }

    #[test]
    fn default_command_is_sharex_gdigrab_x264() {
        let d = TaskDoc::default();
        assert_eq!(
            command(&d, &preview(), false).unwrap(),
            "-f gdigrab -thread_queue_size 1024 -rtbufsize 256M -framerate 30 -offset_x 0 -offset_y 0 -video_size 1920x1080 -draw_mouse 1 -i desktop -c:v libx264 -r 30 -preset ultrafast -tune zerolatency -crf 28 -pix_fmt yuv420p -movflags +faststart -y \"output.mp4\""
        );
        assert_eq!(
            command(&d, &preview(), true).unwrap(),
            "-f gdigrab -thread_queue_size 1024 -rtbufsize 256M -framerate $fps$ -offset_x $area_x$ -offset_y $area_y$ -video_size $area_width$x$area_height$ -draw_mouse $cursor$ -i desktop -c:v libx264 -r $fps$ -preset ultrafast -tune zerolatency -crf 28 -pix_fmt yuv420p -movflags +faststart -y \"$output$\""
        );
    }

    #[test]
    fn audio_and_codecs_follow_sharex() {
        let mut d = TaskDoc::default();
        d.set(&format!("{P}.AudioSource"), "Microphone (Realtek)");
        d.set(&format!("{P}.VideoCodec"), "libvpx_vp9");
        let mut p = preview();
        p.duration = 5.0;
        assert_eq!(
            command(&d, &p, false).unwrap(),
            "-f dshow -thread_queue_size 1024 -rtbufsize 256M -audio_buffer_size 80 -i audio=\"Microphone (Realtek)\" -f gdigrab -thread_queue_size 1024 -rtbufsize 256M -framerate 30 -offset_x 0 -offset_y 0 -video_size 1920x1080 -draw_mouse 1 -i desktop -c:v libvpx-vp9 -r 30 -deadline realtime -b:v 3000k -pix_fmt yuv420p -c:a aac -ac 2 -b:a 128k -t 5.0 -y \"output.webm\""
        );
        // Animated formats drop audio.
        d.set(&format!("{P}.VideoCodec"), "apng");
        assert_eq!(command(&d, &p, false).unwrap(), "-f gdigrab -thread_queue_size 1024 -rtbufsize 256M -framerate 30 -offset_x 0 -offset_y 0 -video_size 1920x1080 -draw_mouse 1 -i desktop -f apng -plays 0 -t 5.0 -y \"output.apng\"");
        d.set(&format!("{P}.VideoSource"), "");
        d.set(&format!("{P}.AudioSource"), "");
        assert_eq!(command(&d, &p, false), None);
        assert_eq!(codec_text("hevc_qsv").0, "HEVC Intel Quick Sync");
    }

    #[test]
    fn edits_the_row_being_edited() {
        let mut s = Settings::default();
        let mut w = FFmpegOptionsWin::default();
        // Only FFmpegOptions is written; another change to the task stays.
        s.task_mut().set("CaptureSettings.ScreenRecordFPS", 60);
        let mut v = s.task_doc().get(P).cloned().unwrap();
        v["OverrideCLIPath"] = true.into();
        w.write(&mut s, &v);
        assert!(get_b(s.task_doc(), "OverrideCLIPath"));
        assert_eq!(s.task_doc().num("CaptureSettings.ScreenRecordFPS"), 60.0);
        // A hotkey row that moved away is not written.
        w.row = Some(0);
        w.row_key = Some(("Ctrl + Nothing".into(), crate::jobs::Job::None));
        assert!(!w.row_valid(&s));
        w.picked("ffmpeg", vec![PathBuf::from(r"D:ffmpeg.exe")]);
        assert!(w.doc.is_none());
    }
}
