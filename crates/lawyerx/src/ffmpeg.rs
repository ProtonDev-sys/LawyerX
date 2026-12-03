//! Finding and running ffmpeg.exe, as ShareX's FFmpegCLIManager does
//! (ShareX.HelpersLib/Media/FFmpegCLIManager.cs). Used by the video converter, the video
//! thumbnailer, the video trimmer's export and the screen recording options' device list.
//! LawyerX never downloads ffmpeg; it uses one that is already on the PC.

use crate::tasksettings::TaskDoc;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const FFMPEG_OPTIONS: &str = "CaptureSettings.FFmpegOptions";

/// ShareX's `FFmpegOptions.FFmpegPath` (FFmpegOptions.cs:69-80): the custom path when it is on
/// and set, else `ffmpeg.exe` next to the program.
pub fn configured(doc: &TaskDoc) -> PathBuf {
    let custom = doc.str(&format!("{FFMPEG_OPTIONS}.CLIPath")).trim().to_string();
    if doc.bool(&format!("{FFMPEG_OPTIONS}.OverrideCLIPath")) && !custom.is_empty() {
        let p = PathBuf::from(expand(&custom));
        return if p.is_absolute() { p } else { exe_dir().join(p) };
    }
    exe_dir().join("ffmpeg.exe")
}

fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default()
}

/// `%VAR%` expanded, as ShareX's GetAbsolutePath does through its folder variables.
pub(crate) fn expand(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('%') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('%') {
            Some(b) => {
                let name = &after[..b];
                match std::env::var(name) {
                    Ok(v) if !name.is_empty() => out.push_str(&v),
                    _ => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[b + 1..];
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Where LawyerX looks for ffmpeg.exe, in order: ShareX's rule (the task's custom path, else
/// next to lawyerx.exe), ShareX's own copy in its install folder, then PATH.
pub fn candidates(doc: &TaskDoc) -> Vec<PathBuf> {
    let mut out = vec![configured(doc)];
    for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
        if let Some(pf) = std::env::var_os(var) {
            out.push(PathBuf::from(pf).join("ShareX").join("ffmpeg.exe"));
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        out.extend(std::env::split_paths(&path).map(|d| d.join("ffmpeg.exe")));
    }
    out
}

/// The ffmpeg.exe the video tools use, if there is one.
pub fn locate(doc: &TaskDoc) -> Option<PathBuf> {
    // A custom path that is set but wrong is reported as ShareX does, not replaced.
    if doc.bool(&format!("{FFMPEG_OPTIONS}.OverrideCLIPath")) && !doc.str(&format!("{FFMPEG_OPTIONS}.CLIPath")).trim().is_empty() {
        let p = configured(doc);
        return is_exe(&p).then_some(p);
    }
    candidates(doc).into_iter().find(|p| is_exe(p))
}

fn is_exe(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && p.is_file()
}

/// ShareX's message when ffmpeg is missing (TaskHelpers.CheckFFmpeg).
pub fn missing_message(doc: &TaskDoc) -> String {
    format!("FFmpeg does not exist at the following path:\r\n{}", configured(doc).display())
}

#[derive(Default)]
struct State {
    output: String,
    duration: f64,
    percent: Option<f32>,
}

/// What a line of ffmpeg's output says about progress. `total` is the length of the encode in
/// seconds when known up front (the trimmer's `-progress pipe:1` lines), else the input's
/// `Duration:` line is used (FFmpegCLIManager.UpdateEncodeProgress).
fn progress_line(state: &mut State, line: &str, total: Option<f64>) {
    if let (Some(us), Some(total)) = (line.strip_prefix("out_time_us="), total) {
        if let Ok(us) = us.trim().parse::<i64>() {
            if total > 0.0 {
                state.percent = Some(((us as f64 / 1_000_000.0) / total * 100.0).clamp(0.0, 100.0) as f32);
            }
        }
        return;
    }
    if state.duration <= 0.0 {
        if let Some(d) = after(line, "Duration:").and_then(|r| {
            let r = r.trim_start();
            let end = r.find(',')?;
            r[end..].trim_start_matches(',').trim_start().starts_with("start:").then(|| parse_time(&r[..end]))?
        }) {
            state.duration = d;
        }
    } else if let Some(t) = after(line, "time=").and_then(|r| {
        let r = r.trim_start();
        let end = r.find(char::is_whitespace)?;
        r[end..].trim_start().starts_with("bitrate=").then(|| parse_time(&r[..end]))?
    }) {
        state.percent = Some((t / state.duration * 100.0) as f32);
    }
}

fn after<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    s.find(key).map(|i| &s[i + key.len()..])
}

/// `hh:mm:ss.ff` (TimeSpan.TryParse of ffmpeg's times) in seconds.
pub fn parse_time(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let h: f64 = parts[0].parse().ok()?;
    let m: f64 = parts[1].parse().ok()?;
    let sec: f64 = parts[2].parse().ok()?;
    (h >= 0.0 && (0.0..60.0).contains(&m) && (0.0..60.0).contains(&sec)).then_some(h * 3600.0 + m * 60.0 + sec)
}

/// A running ffmpeg.exe. Dropping it ends the process.
pub struct Run {
    child: Child,
    stdin: Option<ChildStdin>,
    state: Arc<Mutex<State>>,
    readers: Vec<std::thread::JoinHandle<()>>,
    stop_tries: u32,
    exit: Option<bool>,
}

impl Run {
    /// Starts ffmpeg with ShareX's argument string, passed as it is. `repaint` is asked to
    /// redraw whenever a line arrives.
    pub fn start(exe: &Path, args: &str, total: Option<f64>, repaint: Option<egui::Context>) -> std::io::Result<Run> {
        let mut cmd = Command::new(exe);
        cmd.raw_arg(args);
        Self::spawn(cmd, total, repaint)
    }

    /// Starts ffmpeg with separate arguments (quoted as needed).
    pub fn start_args(exe: &Path, args: &[String], total: Option<f64>, repaint: Option<egui::Context>) -> std::io::Result<Run> {
        let mut cmd = Command::new(exe);
        cmd.args(args);
        Self::spawn(cmd, total, repaint)
    }

    fn spawn(mut cmd: Command, total: Option<f64>, repaint: Option<egui::Context>) -> std::io::Result<Run> {
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(CREATE_NO_WINDOW);
        let mut child = cmd.spawn()?;
        // ffmpeg ends with LawyerX, however LawyerX ends.
        {
            use std::os::windows::io::AsRawHandle;
            lx_platform::os::jobobj::end_with_app(child.as_raw_handle() as isize);
        }
        let state = Arc::new(Mutex::new(State::default()));
        let mut readers = Vec::new();
        let outs: Vec<Box<dyn Read + Send>> = vec![Box::new(child.stdout.take().expect("piped")), Box::new(child.stderr.take().expect("piped"))];
        for out in outs {
            let state = state.clone();
            let repaint = repaint.clone();
            readers.push(std::thread::spawn(move || {
                // ffmpeg ends its progress lines with \r; both end a line, as .NET's reader does.
                let mut reader = BufReader::new(out);
                let mut buf = Vec::new();
                loop {
                    buf.clear();
                    let mut byte = [0u8; 1];
                    let mut eof = false;
                    loop {
                        match reader.read(&mut byte) {
                            Ok(0) | Err(_) => {
                                eof = true;
                                break;
                            }
                            Ok(_) if byte[0] == b'\n' || byte[0] == b'\r' => break,
                            Ok(_) => buf.push(byte[0]),
                        }
                    }
                    if !buf.is_empty() {
                        let line = String::from_utf8_lossy(&buf).into_owned();
                        let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                        s.output.push_str(&line);
                        s.output.push('\n');
                        // Keep the tail only; a long encode prints a line per frame batch.
                        if s.output.len() > 1 << 20 {
                            let cut = s.output.len() - (1 << 19);
                            let cut = (cut..s.output.len()).find(|i| s.output.is_char_boundary(*i)).unwrap_or(cut);
                            s.output.drain(..cut);
                        }
                        progress_line(&mut s, &line, total);
                        drop(s);
                        if let Some(c) = &repaint {
                            c.request_repaint();
                        }
                    }
                    if eof {
                        break;
                    }
                }
                let _ = reader.fill_buf();
            }));
        }
        let stdin = child.stdin.take();
        Ok(Run { child, stdin, state, readers, stop_tries: 0, exit: None })
    }

    /// The encode's progress in percent, once ffmpeg has said.
    pub fn percent(&self) -> Option<f32> {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).percent
    }

    pub fn output(&self) -> String {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).output.clone()
    }

    /// `Some(success)` once ffmpeg has exited (and its output is complete).
    pub fn finished(&mut self) -> Option<bool> {
        if self.exit.is_none() {
            if let Ok(Some(status)) = self.child.try_wait() {
                for r in self.readers.drain(..) {
                    let _ = r.join();
                }
                self.exit = Some(status.success());
            }
        }
        self.exit
    }

    /// Waits for ffmpeg to exit; returns whether it succeeded.
    pub fn wait(&mut self) -> bool {
        if self.exit.is_none() {
            let ok = self.child.wait().map(|s| s.success()).unwrap_or(false);
            for r in self.readers.drain(..) {
                let _ = r.join();
            }
            self.exit = Some(ok);
        }
        self.exit.unwrap_or(false)
    }

    /// Waits up to `limit`; kills ffmpeg if it is still running then.
    pub fn wait_for(&mut self, limit: Duration) -> bool {
        let until = Instant::now() + limit;
        while Instant::now() < until {
            if let Some(ok) = self.finished() {
                return ok;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        self.kill();
        self.wait()
    }

    /// Asks ffmpeg to stop as ShareX does: `q` on its input, and from the third try a kill.
    pub fn stop(&mut self) {
        if self.exit.is_some() {
            return;
        }
        if self.stop_tries >= 2 || self.stdin.is_none() {
            self.kill();
            return;
        }
        if let Some(stdin) = self.stdin.as_mut() {
            if stdin.write_all(b"q\n").and_then(|_| stdin.flush()).is_err() {
                self.kill();
            }
        }
        self.stop_tries += 1;
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        if self.exit.is_none() && matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// Runs ffmpeg to the end (or `limit`) and returns whether it succeeded and what it printed.
pub fn run_to_end(exe: &Path, args: &str, limit: Duration) -> (bool, String) {
    match Run::start(exe, args, None, None) {
        Ok(mut r) => {
            let ok = r.wait_for(limit);
            (ok, r.output())
        }
        Err(e) => (false, e.to_string()),
    }
}

/// The last non-empty line of ffmpeg's output (ShareX shows it when a conversion fails).
pub fn last_line(output: &str) -> Option<String> {
    output.lines().map(str::trim).rfind(|l| !l.is_empty()).map(str::to_string)
}

/// ShareX's VideoInfo (FFmpegCLIManager.GetVideoInfo).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VideoInfo {
    pub path: PathBuf,
    pub duration: f64,
    pub bitrate: u64,
    pub video_codec: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub audio_codec: String,
}

/// `ffmpeg -i "<video>"` output to VideoInfo; None when the duration/start/bitrate line is missing.
pub fn video_info(path: &Path, output: &str) -> Option<VideoInfo> {
    let mut info = VideoInfo { path: path.to_path_buf(), ..Default::default() };
    // Duration: (\d{2}:\d{2}:\d{2}\.\d{2}),.+?start: (\d+\.\d+),.+?bitrate: (\d+) kb/s
    let line = output.lines().find(|l| l.contains("Duration: "))?;
    let r = after(line, "Duration: ")?;
    let d = r.get(..11)?;
    if !r[11..].starts_with(',') {
        return None;
    }
    info.duration = parse_time(d)?;
    let s = after(r, "start: ")?;
    let start: String = s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    if !start.contains('.') || start.starts_with('.') || start.ends_with('.') {
        return None;
    }
    let b = after(s, "bitrate: ")?;
    let digits: String = b.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() || !b[digits.len()..].starts_with(" kb/s") {
        return None;
    }
    info.bitrate = digits.parse().ok()?;
    for l in output.lines() {
        let l = l.trim();
        if !l.starts_with("Stream #") {
            continue;
        }
        if info.video_codec.is_empty() {
            if let Some(v) = after(l, ": Video: ") {
                if let Some(paren) = v.find(" (") {
                    let codec = &v[..paren];
                    let rest = &v[paren..];
                    let size = rest.split(", ").skip(1).find_map(|t| {
                        let t = t.split_whitespace().next()?;
                        let (w, h) = t.split_once('x')?;
                        Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))
                    });
                    let fps = rest.split(", ").find_map(|t| t.strip_suffix(" fps").and_then(|n| n.trim().parse::<f64>().ok()));
                    if let (Some((w, h)), Some(fps)) = (size, fps) {
                        info.video_codec = codec.to_string();
                        info.width = w;
                        info.height = h;
                        info.fps = fps;
                    }
                }
            }
        }
        if info.audio_codec.is_empty() {
            if let Some(a) = after(l, ": Audio: ") {
                let end = [a.find(" ("), a.find(',')].into_iter().flatten().min();
                if let Some(end) = end {
                    info.audio_codec = a[..end].to_string();
                }
            }
        }
    }
    Some(info)
}

impl VideoInfo {
    /// VideoInfo.ToString (VideoInfo.cs:49-65). The duration is `hh:mm:s`, as ShareX writes it.
    pub fn summary(&self) -> String {
        let total = self.duration.max(0.0);
        let h = (total / 3600.0).floor() as u64;
        let m = ((total % 3600.0) / 60.0).floor() as u64;
        let s = (total % 60.0).floor() as u64;
        let name = self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut text = format!("Filename: {name}, Duration: {:02}:{:02}:{}, Bitrate: {} kb/s", h % 24, m, s, self.bitrate);
        if !self.video_codec.is_empty() {
            let fps = format!("{:.2}", self.fps);
            let fps = fps.trim_end_matches('0').trim_end_matches('.');
            text += &format!(", Video codec: {}, Resolution: {}x{}, FPS: {}", self.video_codec, self.width, self.height, fps);
        }
        if !self.audio_codec.is_empty() {
            text += &format!(", Audio codec: {}", self.audio_codec);
        }
        text
    }
}

/// DirectShow devices from `ffmpeg -list_devices true -f dshow -i dummy` (GetDirectShowDevices).
pub fn dshow_devices(output: &str) -> (Vec<String>, Vec<String>) {
    let (mut video, mut audio) = (Vec::new(), Vec::new());
    let mut is_audio = false;
    for line in output.lines() {
        if line.contains("] DirectShow video devices") {
            is_audio = false;
            continue;
        }
        if line.contains("] DirectShow audio devices") {
            is_audio = true;
            continue;
        }
        // \[(?:dshow|in#0) @ \w+\] +"(.+)"
        let Some(rest) = line.strip_prefix("[dshow @ ").or_else(|| line.strip_prefix("[in#0 @ ")) else { continue };
        let Some(close) = rest.find(']') else { continue };
        if !rest[..close].chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let after = &rest[close + 1..];
        if !after.starts_with(' ') {
            continue;
        }
        let after = after.trim_start_matches(' ');
        let Some(body) = after.strip_prefix('"') else { continue };
        let Some(end) = body.rfind('"') else { continue };
        if end == 0 {
            continue;
        }
        if line.ends_with("\" (video)") {
            is_audio = false;
        } else if line.ends_with("\" (audio)") {
            is_audio = true;
        }
        let name = body[..end].to_string();
        if is_audio {
            audio.push(name);
        } else {
            video.push(name);
        }
    }
    (video, audio)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_follows_duration_then_time() {
        let mut s = State::default();
        progress_line(&mut s, "  Duration: 00:00:20.00, start: 0.000000, bitrate: 1095 kb/s", None);
        assert_eq!(s.duration, 20.0);
        progress_line(&mut s, "frame=  942 fps=187 q=35.0 size=    3072kB time=00:00:05.00 bitrate= 660.5kbits/s speed=7.55x", None);
        assert_eq!(s.percent, Some(25.0));
        let mut t = State::default();
        progress_line(&mut t, "out_time_us=2500000", Some(10.0));
        assert_eq!(t.percent, Some(25.0));
    }

    #[test]
    fn video_info_reads_ffmpeg_summary() {
        let out = "Input #0, mov,mp4,m4a,3gp,3g2,mj2, from 'C:\\v\\clip.mp4':\n  Duration: 00:01:05.32, start: 0.000000, bitrate: 1095 kb/s\n  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709, progressive), 1920x1080 [SAR 1:1 DAR 16:9], 1000 kb/s, 29.97 fps, 29.97 tbr, 30k tbn (default)\n  Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706D), 48000 Hz, stereo, fltp, 93 kb/s (default)\n";
        let i = video_info(Path::new(r"C:\v\clip.mp4"), out).unwrap();
        assert_eq!((i.width, i.height, i.bitrate, i.video_codec.as_str(), i.audio_codec.as_str()), (1920, 1080, 1095, "h264", "aac"));
        assert!((i.duration - 65.32).abs() < 1e-9 && (i.fps - 29.97).abs() < 1e-9);
        assert_eq!(i.summary(), "Filename: clip.mp4, Duration: 00:01:5, Bitrate: 1095 kb/s, Video codec: h264, Resolution: 1920x1080, FPS: 29.97, Audio codec: aac");
        assert!(video_info(Path::new("x"), "Duration: N/A, start: 0.000000, bitrate: N/A").is_none());
    }

    #[test]
    fn devices_are_split_by_kind() {
        let out = "[dshow @ 000001] \"Integrated Camera\" (video)\n[dshow @ 000001]   Alternative name \"@device_pnp_x\"\n[dshow @ 000001] \"Microphone (Realtek)\" (audio)\n";
        let (v, a) = dshow_devices(out);
        assert_eq!(v, vec!["Integrated Camera".to_string()]);
        assert_eq!(a, vec!["Microphone (Realtek)".to_string()]);
    }

    #[test]
    fn custom_path_rule_is_sharex_rule() {
        let mut doc = TaskDoc::default();
        assert_eq!(configured(&doc), exe_dir().join("ffmpeg.exe"));
        doc.set("CaptureSettings.FFmpegOptions.OverrideCLIPath", true);
        doc.set("CaptureSettings.FFmpegOptions.CLIPath", r"D:\tools\ffmpeg.exe");
        assert_eq!(configured(&doc), PathBuf::from(r"D:\tools\ffmpeg.exe"));
        // A custom path that does not exist is reported, not swapped for another ffmpeg.
        assert_eq!(locate(&doc), None);
        assert!(missing_message(&doc).ends_with(r"D:\tools\ffmpeg.exe"));
        assert_eq!(last_line("a\nlast error\n\n"), Some("last error".into()));
    }

    /// Runs the ffmpeg on this PC, if any, headless: a 1 s test clip, its info, a stop request.
    #[test]
    fn runs_ffmpeg_when_present() {
        let Some(exe) = locate(&TaskDoc::default()) else {
            eprintln!("skipped: no ffmpeg on this PC");
            return;
        };
        let dir = std::env::temp_dir().join(format!("lx-ffmpeg-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let clip = dir.join("clip.mp4");
        let (ok, out) = run_to_end(&exe, &format!("-hide_banner -f lavfi -i testsrc=size=320x240:rate=10 -t 1 -pix_fmt yuv420p -y \"{}\"", clip.display()), Duration::from_secs(30));
        assert!(ok, "{out}");
        let (_, out) = run_to_end(&exe, &format!("-hide_banner -i \"{}\"", clip.display()), Duration::from_secs(30));
        let info = video_info(&clip, &out).expect("info");
        assert_eq!((info.width, info.height), (320, 240));
        // A long encode stops on request.
        let mut r = Run::start(&exe, &format!("-hide_banner -f lavfi -i testsrc=size=320x240:rate=10 -t 600 -y \"{}\"", dir.join("long.mp4").display()), None, None).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        r.stop();
        let start = Instant::now();
        r.wait_for(Duration::from_secs(10));
        assert!(start.elapsed() < Duration::from_secs(10));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
