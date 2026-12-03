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

#[derive(Default)]
pub struct Tools {
    pub converter: crate::videoconv::VideoConverterWin,
    pub thumbnailer: crate::videothumb::VideoThumbnailerWin,
    pub options: crate::ffmpegopts::FFmpegOptionsWin,
    pub gif_maker: crate::gifmaker::GifMakerWin,
    pub gif_trimmer: crate::giftrim::GifTrimmerWin,
    pub player: crate::videoplayer::VideoPlayerWin,
    pub trimmer: crate::videotrim::VideoTrimmerWin,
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

    /// The window closed: the next one starts fresh, as ShareX opens a new window each time.
    pub fn closed(&mut self, d: Dialog) {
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
