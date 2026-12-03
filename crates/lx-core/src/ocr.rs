//! Text recognised in an image. Produced by each platform's OCR engine, consumed by
//! search (history), copy-text, and sensitive-information detection.
//! All rectangles are in pixels of the image that was recognised.

use crate::geom::Rect;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OcrWord {
    pub text: String,
    pub rect: Rect,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct OcrLine {
    pub words: Vec<OcrWord>,
}

impl OcrLine {
    pub fn text(&self) -> String {
        self.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
    }

    pub fn rect(&self) -> Rect {
        self.words.iter().fold(Rect::default(), |acc, w| acc.union(&w.rect))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct OcrResult {
    pub lines: Vec<OcrLine>,
    /// BCP-47 tag of the language the engine used, e.g. `en-US`.
    pub language: String,
}

impl OcrResult {
    /// All text, one recognised line per text line.
    pub fn text(&self) -> String {
        self.lines.iter().map(|l| l.text()).collect::<Vec<_>>().join("\n")
    }

    pub fn is_empty(&self) -> bool {
        self.lines.iter().all(|l| l.words.is_empty())
    }
}
