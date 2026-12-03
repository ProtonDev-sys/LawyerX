//! Minimal logger: one line per event, to a file and (when attached) the console.
//! LawyerX collects no telemetry; this log never leaves the machine.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

struct Logger {
    file: Mutex<Option<File>>,
    start: Instant,
}

impl log::Log for Logger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        // Dependencies are chatty at info level; keep their warnings and our own info.
        m.level() <= log::Level::Warn || m.target().starts_with("lawyerx") || m.target().starts_with("lx_")
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!("{:>10.3} {:<5} {}\n", self.start.elapsed().as_secs_f64(), record.level(), record.args());
        if let Some(f) = self.file.lock().unwrap().as_mut() {
            let _ = f.write_all(line.as_bytes());
        }
        let _ = std::io::stderr().write_all(line.as_bytes());
    }

    fn flush(&self) {}
}

pub fn init(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("lawyerx.log");
    // Keep one previous session for diagnosing "it broke last time".
    let _ = std::fs::rename(&path, dir.join("lawyerx.previous.log"));
    let logger = Logger { file: Mutex::new(File::create(&path).ok()), start: Instant::now() };
    if log::set_boxed_logger(Box::new(logger)).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    // A windowed app has no console, so a panic would otherwise vanish without a trace.
    std::panic::set_hook(Box::new(|info| {
        log::error!("panic: {info}");
    }));
}
