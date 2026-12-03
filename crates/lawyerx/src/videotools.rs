//! The seven video tool windows ported from ShareX (docs/port/video-tools-spec.md), held in one
//! place so the shared dialog code only needs a line or two for all of them.

use crate::commands::Dialog;
use crate::mainwin::Request;
use crate::settings::Settings;
use crate::vtkit::VtRequest;
use std::path::PathBuf;

/// The windows this module owns.
pub fn owns(d: Dialog) -> bool {
    matches!(d, Dialog::VideoConverter | Dialog::VideoThumbnailer | Dialog::FFmpegOptions | Dialog::GifMaker | Dialog::GifTrimmer | Dialog::VideoPlayer | Dialog::VideoTrimmer)
}

pub fn title(d: Dialog) -> &'static str {
    match d {
        Dialog::VideoConverter => "LawyerX - Video Converter",
        Dialog::VideoThumbnailer => "LawyerX - Video Thumbnailer",
        Dialog::FFmpegOptions => "LawyerX - Screen recording options",
        Dialog::GifMaker => "LawyerX - Animated GIF maker",
        Dialog::GifTrimmer => "LawyerX - Animated GIF trimmer",
        Dialog::VideoPlayer => "LawyerX - Video player",
        Dialog::VideoTrimmer => "LawyerX - Video trimmer",
        _ => "LawyerX",
    }
}

/// ShareX's window sizes.
pub fn size(d: Dialog) -> (f32, f32) {
    match d {
        Dialog::VideoConverter => (850.0, 550.0),
        Dialog::VideoThumbnailer => (900.0, 650.0),
        Dialog::FFmpegOptions => (940.0, 720.0),
        Dialog::GifMaker => (1120.0, 650.0),
        Dialog::GifTrimmer | Dialog::VideoTrimmer => (900.0, 720.0),
        Dialog::VideoPlayer => (960.0, 600.0),
        _ => (800.0, 600.0),
    }
}

/// ShareX's minimum window sizes (MinWidth / MinHeight of each window).
pub fn min_size(d: Dialog) -> Option<(f32, f32)> {
    Some(match d {
        Dialog::VideoConverter => (700.0, 550.0),
        Dialog::VideoThumbnailer => (760.0, 580.0),
        Dialog::FFmpegOptions | Dialog::GifTrimmer | Dialog::VideoTrimmer => (760.0, 620.0),
        Dialog::GifMaker => (900.0, 560.0),
        Dialog::VideoPlayer => (540.0, 320.0),
        _ => return None,
    })
}

#[derive(Default)]
pub struct Tools {
    pub converter: crate::videoconv::VideoConverterWin,
    pub thumbnailer: crate::videothumb::VideoThumbnailerWin,
    pub options: crate::ffmpegopts::FFmpegOptionsWin,
    pub gif_maker: crate::gifmaker::GifMakerWin,
    pub gif_trimmer: crate::giftrim::GifTrimmerWin,
    pub player: crate::videoplayer::VideoPlayerWin,
    pub trimmer: crate::videotrim::VideoTrimmerWin,
    /// A closed window left an edit to save.
    pub save_pending: bool,
}

impl Tools {
    pub fn ui(&mut self, d: Dialog, ui: &mut egui::Ui, s: &mut Settings, dark: bool, out: &mut Vec<Request>) {
        let requests = match d {
            Dialog::VideoConverter => {
                self.converter.show(ui, s, dark);
                std::mem::take(&mut self.converter.requests)
            }
            Dialog::VideoThumbnailer => {
                self.thumbnailer.show(ui, s, dark);
                std::mem::take(&mut self.thumbnailer.requests)
            }
            Dialog::FFmpegOptions => {
                self.options.show(ui, s, dark);
                std::mem::take(&mut self.options.requests)
            }
            Dialog::GifMaker => {
                self.gif_maker.show(ui, dark);
                std::mem::take(&mut self.gif_maker.requests)
            }
            Dialog::GifTrimmer => {
                self.gif_trimmer.show(ui, dark);
                std::mem::take(&mut self.gif_trimmer.requests)
            }
            Dialog::VideoPlayer => {
                self.player.show(ui, dark);
                std::mem::take(&mut self.player.requests)
            }
            Dialog::VideoTrimmer => {
                self.trimmer.show(ui, s, dark);
                std::mem::take(&mut self.trimmer.requests)
            }
            _ => Vec::new(),
        };
        for r in requests {
            out.push(match r {
                VtRequest::Pick(p) => Request::Pick(p),
                VtRequest::Reveal(p) => Request::Reveal(p.to_string_lossy().into_owned()),
                VtRequest::Upload(p) => Request::UploadPath(p.to_string_lossy().into_owned()),
                VtRequest::Save => Request::SaveSettings,
                VtRequest::Close => Request::CloseDialog(d),
            });
        }
    }

    /// The window closed: the next one starts fresh, as ShareX opens a new window each time. An
    /// edit not yet saved (a text box still had the keyboard) is saved by the app (`save_pending`).
    pub fn closed(&mut self, d: Dialog) {
        self.save_pending |= match d {
            Dialog::VideoConverter => self.converter.save_pending(),
            Dialog::VideoThumbnailer => self.thumbnailer.save_pending(),
            Dialog::FFmpegOptions => self.options.save_pending(),
            _ => false,
        };
        match d {
            Dialog::VideoConverter => self.converter = Default::default(),
            Dialog::VideoThumbnailer => self.thumbnailer = Default::default(),
            Dialog::FFmpegOptions => self.options = Default::default(),
            Dialog::GifMaker => self.gif_maker = Default::default(),
            Dialog::GifTrimmer => self.gif_trimmer = Default::default(),
            Dialog::VideoPlayer => self.player = Default::default(),
            Dialog::VideoTrimmer => self.trimmer = Default::default(),
            _ => {}
        }
    }

    /// The answer to a file dialog a window asked for.
    pub fn picked(&mut self, d: Dialog, slot: &str, paths: Vec<PathBuf>) {
        match d {
            Dialog::VideoConverter => self.converter.picked(slot, paths),
            Dialog::VideoThumbnailer => self.thumbnailer.picked(slot, paths),
            Dialog::FFmpegOptions => self.options.picked(slot, paths),
            Dialog::GifMaker => self.gif_maker.picked(slot, paths),
            Dialog::GifTrimmer => self.gif_trimmer.picked(slot, paths),
            Dialog::VideoPlayer => self.player.picked(slot, paths),
            Dialog::VideoTrimmer => self.trimmer.picked(slot, paths),
            _ => {}
        }
    }

    /// Screen recording options are about to open for this task (a hotkey row, or the defaults).
    /// An open window keeps the task it was opened for.
    pub fn options_for(&mut self, row: Option<usize>) {
        if !self.options.is_open() {
            self.options.row = row;
        }
    }

    /// The window's title and fullscreen state, when they changed since they were last set.
    pub fn window_change(&mut self, d: Dialog) -> (Option<String>, Option<bool>) {
        match d {
            Dialog::VideoPlayer => self.player.window_change(),
            _ => (None, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::Dialog;

    const ALL: [Dialog; 7] = [Dialog::VideoConverter, Dialog::VideoThumbnailer, Dialog::FFmpegOptions, Dialog::GifMaker, Dialog::GifTrimmer, Dialog::VideoPlayer, Dialog::VideoTrimmer];

    /// Every tool window draws through the shared dialog code, headless, with ShareX's titles and sizes.
    #[test]
    fn every_window_draws_through_the_dialogs() {
        let ctx = egui::Context::default();
        let mut s = Settings::default();
        let mut dialogs = crate::dialogs::Dialogs::new();
        dialogs.video.options.no_device_scan = true;
        for d in ALL {
            assert!(owns(d));
            assert!(crate::dialogs::title(d).starts_with("LawyerX - "));
            let (w, h) = crate::dialogs::size(d);
            let (mw, mh) = min_size(d).unwrap();
            assert!(mw <= w && mh <= h, "{d:?}");
            for _ in 0..2 {
                let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h))), ..Default::default() }, |ui| {
                    dialogs.video.ui(d, ui, &mut s, true, &mut dialogs.requests);
                });
                out.textures_delta.clear();
            }
            dialogs.closed(d);
        }
        assert!(!owns(Dialog::About));
        assert_eq!(min_size(Dialog::About), None);
    }

    /// A dropped file, as egui-winit makes one from winit's DroppedFile.
    #[derive(Debug)]
    struct Dropped(std::path::PathBuf);

    impl egui::DroppedFile for Dropped {
        fn path(&self) -> &std::path::Path {
            &self.0
        }
        fn bytes(&self) -> Result<Vec<u8>, String> {
            Ok(Vec::new())
        }
    }

    /// A file dropped on the converter becomes its input (DragDrop in ShareX).
    #[test]
    fn a_dropped_file_is_taken() {
        let dir = std::env::temp_dir().join(format!("lx-vt-drop-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("dropped.mp4");
        std::fs::write(&f, b"x").unwrap();
        let ctx = egui::Context::default();
        let mut s = Settings::default();
        let mut t = Tools::default();
        let mut out = Vec::new();
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(850.0, 550.0))), dropped_files: vec![std::sync::Arc::new(Dropped(f.clone()))], ..Default::default() };
        let mut o = ctx.run_ui(input, |ui| t.ui(Dialog::VideoConverter, ui, &mut s, true, &mut out));
        o.textures_delta.clear();
        assert_eq!(t.converter.input_for_test(), f.to_string_lossy());
        // A pick answer goes to the window that asked.
        t.picked(Dialog::VideoConverter, "folder", vec![dir.clone()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
