//! ShareX's Video converter (ShareX.Tools/Tools/VideoConverter): an input, a codec with its
//! quality or bitrate, an output folder and name, then ffmpeg with ShareX's arguments, the
//! progress, and the result's bitrate, size and resolution. Spec: docs/port/video-tools-spec.md
//! section 1.

use crate::commands::Dialog;
use crate::ffmpeg;
use crate::settings::Settings;
use crate::sx::Sx;
use crate::vtkit::{self as k, Dropdowns, Pick, PickKind, VtRequest};
use egui::{pos2, vec2, Rect as ERect};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

const OPTIONS: &str = "ToolsSettings.VideoConverterOptions";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    X264,
    X265,
    H264Nvenc,
    HevcNvenc,
    H264Amf,
    HevcAmf,
    H264Qsv,
    HevcQsv,
    Vp8,
    Vp9,
    Av1,
    Xvid,
    Gif,
    Webp,
    Apng,
}

/// The combo's items (VideoConverterViewModel.Codecs) with ShareX's JSON names.
pub const CODECS: [(Codec, &str, &str); 15] = [
    (Codec::X264, "H.264 / x264", "x264"),
    (Codec::X265, "H.265 / x265", "x265"),
    (Codec::H264Nvenc, "H.264 / NVENC", "h264_nvenc"),
    (Codec::HevcNvenc, "HEVC / NVENC", "hevc_nvenc"),
    (Codec::H264Amf, "H.264 / AMF", "h264_amf"),
    (Codec::HevcAmf, "HEVC / AMF", "hevc_amf"),
    (Codec::H264Qsv, "H.264 / Quick Sync", "h264_qsv"),
    (Codec::HevcQsv, "HEVC / Quick Sync", "hevc_qsv"),
    (Codec::Vp8, "VP8", "vp8"),
    (Codec::Vp9, "VP9", "vp9"),
    (Codec::Av1, "AV1", "av1"),
    (Codec::Xvid, "MPEG-4 / Xvid", "xvid"),
    (Codec::Gif, "GIF", "gif"),
    (Codec::Webp, "WebP", "webp"),
    (Codec::Apng, "APNG", "apng"),
];

impl Codec {
    pub fn shows_quality(self) -> bool {
        !matches!(self, Codec::Gif | Codec::Webp | Codec::Apng)
    }

    pub fn can_choose_rate(self) -> bool {
        matches!(self, Codec::X264 | Codec::X265 | Codec::Vp8 | Codec::Vp9 | Codec::Av1 | Codec::Xvid)
    }

    pub fn quality_range(self) -> (f64, f64) {
        let min = match self {
            Codec::Vp8 => 4.0,
            Codec::Xvid => 1.0,
            _ => 0.0,
        };
        let max = match self {
            Codec::Vp8 | Codec::Vp9 | Codec::Av1 => 63.0,
            Codec::Xvid => 31.0,
            _ => 51.0,
        };
        (min, max)
    }

    pub fn extension(self) -> &'static str {
        match self {
            Codec::Vp8 | Codec::Vp9 => "webm",
            Codec::Av1 => "mkv",
            Codec::Xvid => "avi",
            Codec::Gif => "gif",
            Codec::Webp => "webp",
            Codec::Apng => "apng",
            _ => "mp4",
        }
    }
}

/// The converter's choices (the view model's state that BuildArguments reads).
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub input: String,
    pub folder: String,
    pub name: String,
    pub codec: Codec,
    pub use_bitrate: bool,
    pub quality: f64,
    pub bitrate: f64,
    pub auto_open: bool,
}

impl Choice {
    /// VideoConverterViewModel.OutputFilePath.
    pub fn output(&self) -> String {
        if self.folder.trim().is_empty() || self.name.trim().is_empty() {
            return String::new();
        }
        let path = Path::new(&self.folder).join(&self.name);
        if Path::new(&self.name).extension().is_some_and(|e| !e.is_empty()) {
            path.to_string_lossy().into_owned()
        } else {
            path.with_extension(self.codec.extension()).to_string_lossy().into_owned()
        }
    }

    /// VideoConverterViewModel.BuildArguments (VCVM:359-458), character for character.
    pub fn arguments(&self) -> String {
        let (qmin, qmax) = self.codec.quality_range();
        let q = (self.quality.round() as i64).clamp(qmin as i64, qmax as i64);
        let b = (self.bitrate as i64).max(0);
        let rate = |crf: String| if self.use_bitrate { format!("-b:v {b}k ") } else { crf };
        let mut a = format!("-i \"{}\" ", self.input);
        a += &match self.codec {
            Codec::X264 => format!("-c:v libx264 -preset medium {}-pix_fmt yuv420p -movflags +faststart ", rate(format!("-crf {q} "))),
            Codec::X265 => format!("-c:v libx265 -preset medium {}", rate(format!("-crf {q} "))),
            Codec::H264Nvenc => format!("-c:v h264_nvenc -preset p4 -tune hq -profile:v high -b:v {b}k "),
            Codec::HevcNvenc => format!("-c:v hevc_nvenc -preset p4 -tune hq -profile:v main -b:v {b}k "),
            Codec::H264Amf => format!("-c:v h264_amf -usage transcoding -profile main -quality balanced -b:v {b}k "),
            Codec::HevcAmf => format!("-c:v hevc_amf -usage transcoding -profile main -quality balanced -b:v {b}k "),
            Codec::H264Qsv => format!("-c:v h264_qsv -preset medium -b:v {b}k "),
            Codec::HevcQsv => format!("-c:v hevc_qsv -preset medium -b:v {b}k "),
            Codec::Vp8 => format!("-c:v libvpx {}", rate(format!("-crf {q} -b:v 100M "))),
            Codec::Vp9 => format!("-c:v libvpx-vp9 {}", rate(format!("-crf {q} -b:v 0 "))),
            Codec::Av1 => format!("-c:v libsvtav1 {}", rate(format!("-crf {q} "))),
            Codec::Xvid => format!("-c:v libxvid {}", rate(format!("-q:v {q} "))),
            Codec::Gif => "-lavfi \"palettegen=stats_mode=full[palette],[0:v][palette]paletteuse=dither=sierra2_4a\" ".into(),
            Codec::Webp => "-c:v libwebp -lossless 0 -preset default -loop 0 ".into(),
            Codec::Apng => "-f apng -plays 0 ".into(),
        };
        if matches!(self.codec, Codec::X265 | Codec::HevcNvenc | Codec::HevcAmf | Codec::HevcQsv) {
            a += "-tag:v hvc1 ";
        }
        let lower = self.input.to_ascii_lowercase();
        let animation_only = [".gif", ".webp", ".png", ".apng"].iter().any(|e| lower.ends_with(e));
        if !animation_only {
            a += match self.codec {
                Codec::X264 | Codec::X265 | Codec::H264Nvenc | Codec::HevcNvenc | Codec::H264Amf | Codec::HevcAmf | Codec::H264Qsv | Codec::HevcQsv => "-c:a aac -b:a 128k ",
                Codec::Vp8 | Codec::Vp9 => "-c:a libvorbis -q:a 3 ",
                Codec::Av1 => "-c:a libopus -b:a 128k ",
                Codec::Xvid => "-c:a libmp3lame -q:a 4 ",
                _ => "",
            };
        }
        a += &format!("-y \"{}\"", self.output());
        a
    }
}

/// VideoConversionOutputInfo (VCC:54-102).
#[derive(Clone, Debug, PartialEq)]
pub struct OutputInfo {
    pub size: u64,
    pub bitrate: Option<f64>,
    pub resolution: Option<(u32, u32)>,
}

pub fn output_info(ffmpeg_output: &str, size: u64) -> OutputInfo {
    let mut bitrate = None;
    for line in ffmpeg_output.lines() {
        if let Some(i) = line.find("Duration:") {
            let rest = &line[i..];
            if let Some(b) = rest.find("bitrate:") {
                let n: String = rest[b + 8..].trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
                if let Ok(v) = n.parse::<f64>() {
                    if v > 0.0 && rest[b + 8..].trim_start()[n.len()..].trim_start().starts_with("kb/s") {
                        bitrate = Some(v);
                    }
                }
            }
            if bitrate.is_none() {
                let d = rest["Duration:".len()..].trim_start();
                let t: String = d.chars().take_while(|c| c.is_ascii_digit() || *c == ':' || *c == '.').collect();
                if let Some(seconds) = ffmpeg::parse_time(&t) {
                    if seconds > 0.0 && size > 0 {
                        bitrate = Some(size as f64 * 8.0 / 1000.0 / seconds);
                    }
                }
            }
            break;
        }
    }
    let resolution = ffmpeg_output.lines().filter(|l| l.contains("Stream #")).find_map(|l| {
        let v = &l[l.find(": Video: ")? + 9..];
        v.split(", ").skip(1).find_map(|t| {
            let (w, h) = t.split_whitespace().next()?.split_once('x')?;
            let (w, h) = (w.parse::<u32>().ok()?, h.parse::<u32>().ok()?);
            (w > 0 && h > 0).then_some((w, h))
        })
    });
    OutputInfo { size, bitrate, resolution }
}

enum Done {
    Ok(Option<OutputInfo>),
    Stopped,
    Failed(Option<String>),
}

struct Job {
    progress: Arc<Mutex<f32>>,
    stop: Arc<AtomicBool>,
    done: Receiver<Done>,
    output: String,
}

impl Drop for Job {
    fn drop(&mut self) {
        // Closing the window stops ffmpeg (the worker kills it once it sees this).
        self.stop.store(true, Ordering::SeqCst);
    }
}

pub struct VideoConverterWin {
    pub requests: Vec<VtRequest>,
    loaded: bool,
    c: Choice,
    status: String,
    progress: f32,
    result: Option<OutputInfo>,
    job: Option<Job>,
    dd: Dropdowns,
    missing: Option<String>,
    #[allow(clippy::type_complexity)]
    saved: Option<(String, String, String, String, f64, bool, f64, bool)>,
    gate: k::SaveGate,
}

impl Default for VideoConverterWin {
    fn default() -> Self {
        Self {
            requests: Vec::new(),
            loaded: false,
            c: Choice { input: String::new(), folder: String::new(), name: String::new(), codec: Codec::X264, use_bitrate: false, quality: 23.0, bitrate: 3000.0, auto_open: true },
            status: String::new(),
            progress: 0.0,
            result: None,
            job: None,
            dd: Dropdowns::default(),
            missing: None,
            saved: None,
            gate: k::SaveGate::default(),
        }
    }
}

fn codec_index(c: Codec) -> usize {
    CODECS.iter().position(|(x, _, _)| *x == c).unwrap_or(0)
}

impl VideoConverterWin {
    fn load(&mut self, s: &Settings) {
        let d = s.task_doc();
        let g = |f: &str| d.str(&format!("{OPTIONS}.{f}")).to_string();
        self.c.input = g("InputFilePath");
        self.c.folder = g("OutputFolderPath");
        self.c.name = g("OutputFileName");
        let codec = g("VideoCodec");
        self.c.codec = CODECS.iter().find(|(_, _, j)| codec.eq_ignore_ascii_case(j)).map(|(c, _, _)| *c).unwrap_or(Codec::X264);
        self.c.quality = d.num(&format!("{OPTIONS}.VideoQuality"));
        self.c.use_bitrate = d.bool(&format!("{OPTIONS}.VideoQualityUseBitrate"));
        self.c.bitrate = d.num(&format!("{OPTIONS}.VideoQualityBitrate"));
        self.c.auto_open = d.bool(&format!("{OPTIONS}.AutoOpenFolder"));
        self.status = if self.c.input.trim().is_empty() { "Choose a video or animation to get started.".into() } else { String::new() };
        if ffmpeg::locate(d).is_none() {
            self.missing = Some(ffmpeg::missing_message(d));
        }
        self.loaded = true;
    }

    /// PersistSettings (VCVM:347-357), saved when anything changed.
    fn persist(&mut self, s: &mut Settings, ctx: &egui::Context) {
        let codec = CODECS[codec_index(self.c.codec)].2.to_string();
        let now = (self.c.input.clone(), self.c.folder.clone(), self.c.name.clone(), codec.clone(), self.c.quality.round(), self.c.use_bitrate, self.c.bitrate.trunc(), self.c.auto_open);
        // Only this window's own edits are written, never a stale copy over other changes.
        if self.saved.as_ref() != Some(&now) {
            let first = self.saved.is_none();
            self.saved = Some(now.clone());
            if !first {
                self.write(s, now, codec);
                self.gate.changed();
            }
        }
        if self.gate.due(ctx) {
            self.requests.push(VtRequest::Save);
        }
    }

    #[allow(clippy::type_complexity)]
    fn write(&self, s: &mut Settings, now: (String, String, String, String, f64, bool, f64, bool), codec: String) {
        let t = s.task_mut();
        t.set(&format!("{OPTIONS}.InputFilePath"), now.0);
        t.set(&format!("{OPTIONS}.OutputFolderPath"), now.1);
        t.set(&format!("{OPTIONS}.OutputFileName"), now.2);
        t.set(&format!("{OPTIONS}.VideoCodec"), codec);
        t.set(&format!("{OPTIONS}.VideoQuality"), now.4 as i64);
        t.set(&format!("{OPTIONS}.VideoQualityUseBitrate"), now.5);
        t.set(&format!("{OPTIONS}.VideoQualityBitrate"), now.6 as i64);
        t.set(&format!("{OPTIONS}.AutoOpenFolder"), now.7);
    }

    /// LoadInput (VCVM:223-239).
    pub fn load_input(&mut self, path: &Path) {
        self.c.input = path.to_string_lossy().into_owned();
        if self.c.folder.trim().is_empty() {
            self.c.folder = path.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        }
        if self.c.name.trim().is_empty() {
            self.c.name = format!("{}-output", path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        }
        self.result = None;
        self.status.clear();
    }

    /// An edit is in the settings but not yet saved to disk.
    pub fn save_pending(&self) -> bool {
        self.gate.pending()
    }

    pub fn picked(&mut self, slot: &str, paths: Vec<PathBuf>) {
        let Some(p) = paths.into_iter().next() else { return };
        if self.job.is_some() {
            return;
        }
        match slot {
            "input" => self.load_input(&p),
            "folder" => self.c.folder = p.to_string_lossy().into_owned(),
            _ => {}
        }
    }

    fn encoding(&self) -> bool {
        self.job.is_some()
    }

    /// StartEncodingAsync (VCVM:241-315).
    fn start(&mut self, s: &Settings, ctx: &egui::Context) {
        if self.encoding() {
            return;
        }
        if !Path::new(&self.c.input).is_file() {
            self.status = "Select an existing input file.".into();
            return;
        }
        if self.c.folder.trim().is_empty() || !Path::new(&self.c.folder).is_dir() {
            self.status = "Select an existing output folder.".into();
            return;
        }
        if self.c.name.trim().is_empty() {
            self.status = "Enter an output file name.".into();
            return;
        }
        let Some(exe) = ffmpeg::locate(s.task_doc()) else {
            self.missing = Some(ffmpeg::missing_message(s.task_doc()));
            return;
        };
        self.progress = 0.0;
        self.result = None;
        self.status = "Converting video...".into();
        let args = self.c.arguments();
        let output = self.c.output();
        let progress = Arc::new(Mutex::new(0.0f32));
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = channel();
        let (p2, s2, out2, ctx2) = (progress.clone(), stop.clone(), output.clone(), ctx.clone());
        std::thread::spawn(move || {
            let done = match ffmpeg::Run::start(&exe, &args, None, Some(ctx2.clone())) {
                Err(e) => Done::Failed(Some(e.to_string())),
                Ok(mut run) => {
                    let mut asked: Option<std::time::Instant> = None;
                    let ok = loop {
                        if let Some(ok) = run.finished() {
                            break ok;
                        }
                        if s2.load(Ordering::SeqCst) {
                            match asked {
                                None => {
                                    run.stop();
                                    asked = Some(std::time::Instant::now());
                                }
                                // ffmpeg did not stop on "q": end it.
                                Some(t) if t.elapsed() > std::time::Duration::from_secs(5) => run.kill(),
                                _ => {}
                            }
                        }
                        if let Some(pc) = run.percent() {
                            *p2.lock().unwrap_or_else(|e| e.into_inner()) = pc.clamp(0.0, 100.0);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    };
                    let stopped = s2.load(Ordering::SeqCst);
                    if ok && !stopped {
                        // GetVideoConversionOutputInfo: no result when the file is not there.
                        Done::Ok(std::fs::metadata(&out2).ok().filter(|m| m.is_file()).map(|m| {
                            let (_, probe) = ffmpeg::run_to_end(&exe, &format!("-hide_banner -i \"{out2}\""), std::time::Duration::from_secs(30));
                            output_info(&probe, m.len())
                        }))
                    } else if stopped {
                        Done::Stopped
                    } else {
                        Done::Failed(ffmpeg::last_line(&run.output()))
                    }
                }
            };
            let _ = tx.send(done);
            ctx2.request_repaint();
        });
        self.job = Some(Job { progress, stop, done: rx, output });
    }

    fn poll(&mut self) {
        let Some(job) = &self.job else { return };
        self.progress = *job.progress.lock().unwrap_or_else(|e| e.into_inner());
        let done = match job.done.try_recv() {
            Ok(d) => d,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            // The worker ended without an answer.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Done::Failed(None),
        };
        let output = job.output.clone();
        // The worker has finished; dropping the job no longer touches ffmpeg.
        self.job = None;
        match done {
            Done::Ok(info) => {
                self.progress = 100.0;
                self.result = info;
                self.status = format!("Conversion complete: {output}");
                if self.c.auto_open {
                    self.requests.push(VtRequest::Reveal(PathBuf::from(&output)));
                }
            }
            Done::Stopped => {
                self.progress = 0.0;
                self.status = "Conversion stopped.".into();
            }
            Done::Failed(msg) => {
                self.progress = 0.0;
                self.status = match msg {
                    Some(m) if !m.trim().is_empty() => format!("Video conversion failed: {m}"),
                    _ => "Video conversion failed.".into(),
                };
            }
        }
    }

    fn stop(&mut self) {
        if let Some(job) = &self.job {
            self.status = "Stopping conversion...".into();
            job.stop.store(true, Ordering::SeqCst);
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, s: &mut Settings, dark: bool) {
        let sx = Sx::of(dark);
        if !self.loaded {
            self.load(s);
        }
        self.poll();
        let idle = !self.encoding();
        if idle {
            if let Some(p) = k::dropped(ui).into_iter().next() {
                self.load_input(&p);
            }
        } else {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, sx.bg_main);
        let inner = full.shrink(16.0);
        let modal = self.missing.is_some();
        let live = idle && !modal;

        // Row 3: footer.
        let foot_h = 40.0;
        let foot = ERect::from_min_max(pos2(inner.min.x, inner.max.y - foot_h), inner.max);
        // Row 2: result.
        let res = ERect::from_min_max(pos2(inner.min.x, foot.min.y - 12.0 - if self.encoding() { 14.0 } else { 0.0 } - 66.0), pos2(inner.max.x, foot.min.y - 12.0 - if self.encoding() { 14.0 } else { 0.0 }));
        // Row 0: input.
        let top = ERect::from_min_size(inner.min, vec2(inner.width(), 64.0));
        let mid = ERect::from_min_max(pos2(inner.min.x, top.max.y + 12.0), pos2(inner.max.x, res.min.y - 12.0));

        // Input panel.
        k::panel(ui, &sx, top);
        let row = top.shrink(12.0);
        let hw = k::text_w(ui, "Input file", &k::semi(15.0));
        k::label(ui, ERect::from_min_size(row.min, vec2(hw, row.height())), "Input file", k::semi(15.0), sx.text);
        let bw = k::button_w(ui, None, "Browse...");
        let browse = ERect::from_min_max(pos2(row.max.x - bw, row.min.y), row.max);
        let shown = if self.c.input.trim().is_empty() { "No file selected" } else { self.c.input.as_str() };
        k::label(ui, ERect::from_min_max(pos2(row.min.x + hw + 12.0, row.min.y), pos2(browse.min.x - 12.0, row.max.y)), shown, k::normal(13.0), sx.text_secondary);
        if k::button(ui, &sx, browse, "browse", None, "Browse...", live, None).clicked() {
            let start = Path::new(&self.c.input).parent().map(Path::to_path_buf);
            self.requests.push(VtRequest::Pick(Pick::new(Dialog::VideoConverter, "input", PickKind::File, "Select video or animation").filter("Video and animation files", "*.mp4;*.mkv;*.webm;*.avi;*.mov;*.m4v;*.wmv;*.gif;*.webp;*.png;*.apng").start(start)));
        }

        // Middle: encoding (360 wide) and output.
        let left = ERect::from_min_size(mid.min, vec2(360.0f32.min(mid.width() / 2.0), mid.height()));
        let right = ERect::from_min_max(pos2(left.max.x + 12.0, mid.min.y), mid.max);
        k::panel(ui, &sx, left);
        k::panel(ui, &sx, right);
        let l = left.shrink(16.0);
        let mut y = l.min.y;
        k::label(ui, ERect::from_min_size(pos2(l.min.x, y), vec2(l.width(), 20.0)), "Encoding", k::semi(15.0), sx.text);
        y += 20.0 + 10.0;
        k::label(ui, ERect::from_min_size(pos2(l.min.x, y), vec2(l.width(), 17.0)), "Video encoder", k::normal(13.0), sx.text_secondary);
        y += 17.0 + 5.0;
        let combo = ERect::from_min_size(pos2(l.min.x, y), vec2(l.width(), k::H));
        if k::combo_box(ui, &sx, combo, "codec", CODECS[codec_index(self.c.codec)].1, live).clicked() {
            let names: Vec<String> = CODECS.iter().map(|c| c.1.to_string()).collect();
            self.dd.open("codec", combo, &names, codec_index(self.c.codec), &[]);
        }
        y += k::H + 18.0;
        if self.c.codec.shows_quality() {
            k::label(ui, ERect::from_min_size(pos2(l.min.x, y), vec2(l.width(), 20.0)), "Quality", k::semi(15.0), sx.text);
            y += 20.0 + 10.0;
            if self.c.codec.can_choose_rate() {
                let t = "Use a target bitrate";
                let r = ERect::from_min_size(pos2(l.min.x, y), vec2(k::check_w(ui, t, &k::normal(13.0)), 32.0));
                k::check(ui, &sx, r, "bitrate-check", t, &mut self.c.use_bitrate, live, k::normal(13.0));
                y += 32.0 + 10.0;
            }
            let (qmin, qmax) = self.c.codec.quality_range();
            if self.c.codec.can_choose_rate() && !self.c.use_bitrate {
                let r = ERect::from_min_size(pos2(l.min.x, y), vec2(l.width(), 17.0));
                k::label(ui, r, "Constant quality", k::normal(13.0), sx.text_secondary);
                let v = format!("{:.0}", self.c.quality);
                ui.painter().text(pos2(r.max.x, r.center().y), egui::Align2::RIGHT_CENTER, v, k::semi(13.0), sx.text_secondary);
                y += 17.0;
                let sr = ERect::from_min_size(pos2(l.min.x, y), vec2(l.width(), 32.0));
                k::slider(ui, &sx, sr, "quality", &mut self.c.quality, qmin, qmax, 1.0, live);
                y += 32.0;
                let r = ERect::from_min_size(pos2(l.min.x, y), vec2(l.width(), 16.0));
                k::label(ui, r, "Higher quality", k::normal(12.0), sx.text_secondary);
                ui.painter().text(pos2(r.max.x, r.center().y), egui::Align2::RIGHT_CENTER, "Smaller file", k::normal(12.0), sx.text_secondary);
            } else {
                k::label(ui, ERect::from_min_size(pos2(l.min.x, y), vec2(l.width(), 17.0)), "Target bitrate", k::normal(13.0), sx.text_secondary);
                y += 17.0 + 5.0;
                let kw = k::text_w(ui, "kbps", &k::normal(13.0));
                let nr = ERect::from_min_size(pos2(l.min.x, y), vec2(l.width() - kw - 8.0, k::H));
                k::number(ui, &sx, nr, "bitrate", &mut self.c.bitrate, 100.0, 100000.0, 100.0, live);
                k::label(ui, ERect::from_min_max(pos2(nr.max.x + 8.0, y), pos2(l.max.x, y + k::H)), "kbps", k::normal(13.0), sx.text_secondary);
            }
        }

        let r = right.shrink(16.0);
        let mut y = r.min.y;
        k::label(ui, ERect::from_min_size(pos2(r.min.x, y), vec2(r.width(), 20.0)), "Output", k::semi(15.0), sx.text);
        y += 30.0;
        k::label(ui, ERect::from_min_size(pos2(r.min.x, y), vec2(r.width(), 17.0)), "Folder", k::normal(13.0), sx.text_secondary);
        y += 22.0;
        let fb = ERect::from_min_size(pos2(r.max.x - 40.0, y), vec2(40.0, k::H));
        k::text_box(ui, &sx, ERect::from_min_max(pos2(r.min.x, y), pos2(fb.min.x - 8.0, y + k::H)), "folder", &mut self.c.folder, "Choose an output folder", live, false);
        if k::button(ui, &sx, fb, "folder-btn", Some("folder-open"), "", live, None).clicked() {
            let start = Some(PathBuf::from(&self.c.folder));
            self.requests.push(VtRequest::Pick(Pick::new(Dialog::VideoConverter, "folder", PickKind::Folder, "Select output folder").start(start)));
        }
        y += k::H + 12.0;
        k::label(ui, ERect::from_min_size(pos2(r.min.x, y), vec2(r.width(), 17.0)), "File name", k::normal(13.0), sx.text_secondary);
        y += 22.0;
        k::text_box(ui, &sx, ERect::from_min_size(pos2(r.min.x, y), vec2(r.width(), k::H)), "name", &mut self.c.name, "video-output", live, false);
        y += k::H + 8.0;
        k::label(ui, ERect::from_min_size(pos2(r.min.x, y), vec2(r.width(), 17.0)), &self.c.output(), k::normal(13.0), sx.text_secondary);
        y += 17.0 + 12.0;
        let t = "Open the output folder when finished";
        k::check(ui, &sx, ERect::from_min_size(pos2(r.min.x, y), vec2(k::check_w(ui, t, &k::normal(13.0)).min(r.width()), 32.0)), "auto-open", t, &mut self.c.auto_open, live, k::normal(13.0));

        // Result.
        k::panel(ui, &sx, res);
        let rr = ERect::from_min_max(pos2(res.min.x + 16.0, res.min.y + 12.0), pos2(res.max.x - 16.0, res.max.y - 12.0));
        let hw = k::text_w(ui, "Result", &k::semi(15.0)) + 12.0;
        k::label(ui, ERect::from_min_size(rr.min, vec2(hw, rr.height())), "Result", k::semi(15.0), sx.text);
        let col_w = (rr.width() - hw - 24.0 * 3.0) / 3.0;
        let has = self.result.is_some();
        let values = match &self.result {
            Some(i) => [i.bitrate.map(|b| format!("{} kbps", k::thousands(b.round() as u64))).unwrap_or("-".into()), k::size_string(i.size), i.resolution.map(|(w, h)| format!("{w} × {h}")).unwrap_or("-".into())],
            None => ["-".into(), "-".into(), "-".into()],
        };
        for (i, (name, value)) in ["Average bitrate", "File size", "Resolution"].iter().zip(values.iter()).enumerate() {
            let x = rr.min.x + hw + 24.0 + i as f32 * (col_w + 24.0);
            let top_y = rr.center().y - (17.0 + 5.0 + 20.0) / 2.0;
            k::label(ui, ERect::from_min_size(pos2(x, top_y), vec2(col_w, 17.0)), name, k::normal(13.0), sx.text_secondary);
            k::label(ui, ERect::from_min_size(pos2(x, top_y + 22.0), vec2(col_w, 20.0)), value, k::semi(15.0), if has { sx.text } else { sx.text_secondary.gamma_multiply(0.75) });
        }

        // Footer.
        if self.encoding() {
            k::progress(ui, &sx, ERect::from_min_size(pos2(inner.min.x, foot.min.y - 14.0), vec2(inner.width(), 6.0)), Some(self.progress / 100.0));
        }
        let (icon, text) = if self.encoding() { ("stop", "Stop encoding") } else { ("play", "Start encoding") };
        let bw = k::button_w(ui, Some(icon), text);
        let br = ERect::from_min_max(pos2(foot.max.x - bw, foot.min.y), foot.max);
        k::wrapped(ui, ERect::from_min_max(pos2(foot.min.x, foot.center().y - 9.0), pos2(br.min.x - 12.0, foot.max.y)), &self.status, k::normal(13.0), sx.text_secondary);
        if k::button(ui, &sx, br, "start", Some(icon), text, !modal, None).clicked() {
            if self.encoding() {
                self.stop();
            } else {
                self.start(s, ui.ctx());
            }
        }

        if let Some(("codec", i)) = self.dd.show(ui.ctx(), dark) {
            self.c.codec = CODECS[i.min(CODECS.len() - 1)].0;
            let (qmin, qmax) = self.c.codec.quality_range();
            self.c.quality = self.c.quality.clamp(qmin, qmax);
        }
        if let Some(msg) = self.missing.clone() {
            if k::message_card(ui, &sx, full, "missing", "FFmpeg is missing", &msg, false) {
                self.missing = None;
                self.requests.push(VtRequest::Close);
            }
        }
        self.persist(s, &ui.ctx().clone());
    }

    #[cfg(test)]
    pub fn input_for_test(&self) -> String {
        self.c.input.clone()
    }

    #[cfg(test)]
    pub fn set_for_test(&mut self, c: Choice, status: &str, result: Option<OutputInfo>) {
        self.loaded = true;
        self.c = c;
        self.status = status.into();
        self.result = result;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(codec: Codec) -> Choice {
        Choice { input: r"C:\v\in.mp4".into(), folder: r"C:\out".into(), name: "in-output".into(), codec, use_bitrate: false, quality: 23.0, bitrate: 3000.0, auto_open: true }
    }

    #[test]
    fn arguments_match_sharex() {
        assert_eq!(choice(Codec::X264).arguments(), r#"-i "C:\v\in.mp4" -c:v libx264 -preset medium -crf 23 -pix_fmt yuv420p -movflags +faststart -c:a aac -b:a 128k -y "C:\out\in-output.mp4""#);
        let mut c = choice(Codec::X265);
        c.use_bitrate = true;
        assert_eq!(c.arguments(), r#"-i "C:\v\in.mp4" -c:v libx265 -preset medium -b:v 3000k -tag:v hvc1 -c:a aac -b:a 128k -y "C:\out\in-output.mp4""#);
        let mut c = choice(Codec::Vp8);
        c.quality = 2.0;
        assert_eq!(c.arguments(), r#"-i "C:\v\in.mp4" -c:v libvpx -crf 4 -b:v 100M -c:a libvorbis -q:a 3 -y "C:\out\in-output.webm""#);
        assert_eq!(choice(Codec::HevcNvenc).arguments(), r#"-i "C:\v\in.mp4" -c:v hevc_nvenc -preset p4 -tune hq -profile:v main -b:v 3000k -tag:v hvc1 -c:a aac -b:a 128k -y "C:\out\in-output.mp4""#);
        let mut c = choice(Codec::Gif);
        c.input = r"C:\v\a.GIF".into();
        c.name = "x.gif".into();
        assert_eq!(c.arguments(), r#"-i "C:\v\a.GIF" -lavfi "palettegen=stats_mode=full[palette],[0:v][palette]paletteuse=dither=sierra2_4a" -y "C:\out\x.gif""#);
        assert_eq!(choice(Codec::Av1).arguments(), r#"-i "C:\v\in.mp4" -c:v libsvtav1 -crf 23 -c:a libopus -b:a 128k -y "C:\out\in-output.mkv""#);
        let mut c = choice(Codec::Xvid);
        c.quality = 40.0;
        assert_eq!(c.arguments(), r#"-i "C:\v\in.mp4" -c:v libxvid -q:v 31 -c:a libmp3lame -q:a 4 -y "C:\out\in-output.avi""#);
    }

    #[test]
    fn output_path_and_input_defaults() {
        let mut w = VideoConverterWin::default();
        w.load_input(Path::new(r"D:\clips\talk.mkv"));
        assert_eq!((w.c.folder.as_str(), w.c.name.as_str()), (r"D:\clips", "talk-output"));
        assert_eq!(w.c.output(), r"D:\clips\talk-output.mp4");
        w.c.name = "final.mov".into();
        assert_eq!(w.c.output(), r"D:\clips\final.mov");
        w.c.folder.clear();
        assert_eq!(w.c.output(), "");
    }

    #[test]
    fn result_is_read_from_ffmpeg() {
        let probe = "Input #0, gif, from 'x.gif':\n  Duration: 00:00:02.00, start: 0.000000, bitrate: N/A\n  Stream #0:0: Video: gif, bgra, 640x360, 10 fps, 10 tbr, 100 tbn\n";
        let i = output_info(probe, 250_000);
        assert_eq!(i.resolution, Some((640, 360)));
        assert_eq!(i.bitrate, Some(1000.0));
        let i = output_info("  Duration: 00:00:10.00, start: 0.000000, bitrate: 1234 kb/s\n", 9);
        assert_eq!(i.bitrate, Some(1234.0));
        assert_eq!(k::size_string(1_234_567), "1.23 MB");
        assert_eq!(k::size_string(999), "999 B");
        assert_eq!(k::thousands(1234567), "1,234,567");
    }

    #[test]
    fn checks_run_in_sharex_order() {
        let mut w = VideoConverterWin::default();
        let ctx = egui::Context::default();
        let s = Settings::default();
        w.c.input = r"Z:\does\not\exist.mp4".into();
        w.start(&s, &ctx);
        assert_eq!(w.status, "Select an existing input file.");
        assert!(w.job.is_none());
    }
}

#[cfg(test)]
mod run_tests {
    use super::*;

    /// A real conversion with the ffmpeg on this PC, if any: a 1 s clip to GIF, with its result.
    #[test]
    fn converts_with_ffmpeg() {
        let s = Settings::default();
        let Some(exe) = ffmpeg::locate(s.task_doc()) else {
            eprintln!("skipped: no ffmpeg on this PC");
            return;
        };
        let dir = std::env::temp_dir().join(format!("lx-conv-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let clip = dir.join("clip.mp4");
        let (ok, out) = ffmpeg::run_to_end(&exe, &format!("-hide_banner -f lavfi -i testsrc=size=160x90:rate=10 -t 1 -pix_fmt yuv420p -y \"{}\"", clip.display()), std::time::Duration::from_secs(60));
        assert!(ok, "{out}");
        let mut w = VideoConverterWin { loaded: true, ..Default::default() };
        w.load_input(&clip);
        w.c.codec = Codec::Gif;
        w.c.auto_open = false;
        let ctx = egui::Context::default();
        w.start(&s, &ctx);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while w.job.is_some() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(50));
            w.poll();
        }
        assert!(w.status.starts_with("Conversion complete: "), "{}", w.status);
        let r = w.result.clone().unwrap();
        assert_eq!(r.resolution, Some((160, 90)));
        assert!(r.size > 0 && r.bitrate.is_some());
        assert!(dir.join("clip-output.gif").is_file());
        assert!(w.requests.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
