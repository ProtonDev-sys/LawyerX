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

/// One recognised piece of text with its box, in image pixels (ShareX.OCR OCRTextRegion).
#[derive(Clone, Debug, PartialEq)]
pub struct TextRegion {
    pub text: String,
    /// Left, top, right, bottom.
    pub bounds: [f32; 4],
}

impl TextRegion {
    fn left(&self) -> f32 {
        self.bounds[0]
    }
    fn top(&self) -> f32 {
        self.bounds[1]
    }
    fn right(&self) -> f32 {
        self.bounds[2]
    }
    fn bottom(&self) -> f32 {
        self.bounds[3]
    }
    fn height(&self) -> f32 {
        self.bottom() - self.top()
    }
    fn mid_y(&self) -> f32 {
        (self.top() + self.bottom()) / 2.0
    }
}

/// A line of text (OCRTextLine): its regions side by side, its box, its typical text height, and
/// whether it starts a paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    pub text: String,
    pub bounds: [f32; 4],
    pub height: f32,
    pub starts_paragraph: bool,
}

const SAME_LINE_OVERLAP: f32 = 0.5;
const DEFAULT_LINE_GAP: f32 = 0.35;
const PARAGRAPH_GAP_MARGIN: f32 = 0.35;
const PARAGRAPH_HEIGHT_RATIO: f32 = 1.6;

impl OcrResult {
    /// Each recognised line as a region (Windows' OCR reads lines; ShareX's engine reads boxes
    /// of about a line).
    pub fn regions(&self) -> Vec<TextRegion> {
        self.lines
            .iter()
            .filter(|l| !l.words.is_empty())
            .map(|l| {
                let r = l.rect();
                TextRegion { text: l.text(), bounds: [r.x as f32, r.y as f32, (r.x + r.w) as f32, (r.y + r.h) as f32] }
            })
            .collect()
    }
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(|a, b| a.total_cmp(b));
    let m = v.len() / 2;
    if v.len() % 2 == 1 { v[m] } else { (v[m - 1] + v[m]) / 2.0 }
}

fn overlaps_horizontally(a: &TextLine, b: &TextLine) -> bool {
    a.bounds[2].min(b.bounds[2]) > a.bounds[0].max(b.bounds[0])
}

fn gap(upper: &TextLine, lower: &TextLine) -> f32 {
    lower.bounds[1] - upper.bounds[3]
}

/// OCRResult.GroupLines and MarkParagraphs: regions joined into lines (top to bottom, left to
/// right), and where paragraphs begin.
pub fn text_lines(regions: &[TextRegion]) -> Vec<TextLine> {
    let mut sorted: Vec<&TextRegion> = regions.iter().collect();
    sorted.sort_by(|a, b| a.mid_y().total_cmp(&b.mid_y()));
    let mut groups: Vec<Vec<&TextRegion>> = Vec::new();
    for r in sorted {
        let same = groups.last().is_some_and(|g| {
            let top = g.iter().map(|x| x.top()).fold(f32::INFINITY, f32::min);
            let bottom = g.iter().map(|x| x.bottom()).fold(f32::NEG_INFINITY, f32::max);
            let overlap = bottom.min(r.bottom()) - top.max(r.top());
            let h = (bottom - top).min(r.height());
            h > 0.0 && overlap >= h * SAME_LINE_OVERLAP
        });
        if same {
            groups.last_mut().unwrap().push(r);
        } else {
            groups.push(vec![r]);
        }
    }
    let mut lines: Vec<TextLine> = groups
        .into_iter()
        .map(|mut g| {
            g.sort_by(|a, b| a.left().total_cmp(&b.left()));
            let text = g.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join(" ");
            let mut b = g[0].bounds;
            for r in &g {
                b = [b[0].min(r.left()), b[1].min(r.top()), b[2].max(r.right()), b[3].max(r.bottom())];
            }
            TextLine { text, bounds: b, height: median(g.iter().map(|r| r.height()).collect()), starts_paragraph: false }
        })
        .collect();
    if lines.len() < 2 {
        return lines;
    }
    // The usual line spacing, from pairs that could share a paragraph.
    let mut gaps: Vec<f32> = Vec::new();
    for i in 1..lines.len() {
        let (p, l) = (&lines[i - 1], &lines[i]);
        let h = p.height.min(l.height);
        if h > 0.0 && p.height.max(l.height) / h < PARAGRAPH_HEIGHT_RATIO && overlaps_horizontally(p, l) {
            gaps.push(gap(p, l).max(0.0) / h);
        }
    }
    let line_gap = if gaps.len() < 2 {
        DEFAULT_LINE_GAP
    } else {
        gaps.sort_by(|a, b| a.total_cmp(b));
        gaps[(gaps.len() - 1) / 4]
    };
    for i in 1..lines.len() {
        let (p, l) = (lines[i - 1].clone(), &lines[i]);
        let h = p.height.min(l.height);
        let starts = h > 0.0 && (gap(&p, l) / h > (line_gap * 2.0).max(line_gap + PARAGRAPH_GAP_MARGIN) || p.height.max(l.height) / h >= PARAGRAPH_HEIGHT_RATIO || !overlaps_horizontally(&p, l));
        lines[i].starts_paragraph = starts;
    }
    lines
}

/// OCRResult.GetText: the lines on one line with spaces, or one per line with an empty line
/// before each paragraph when asked.
pub fn lines_text(lines: &[TextLine], single_line: bool, separate_paragraphs: bool) -> String {
    if single_line {
        return lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" ");
    }
    let mut out = String::new();
    for l in lines {
        if !out.is_empty() {
            out.push_str("\r\n");
            if separate_paragraphs && l.starts_paragraph {
                out.push_str("\r\n");
            }
        }
        out.push_str(&l.text);
    }
    out
}

/// URLHelpers.URLEncode: every UTF-8 byte but letters, digits and "-._~" as %XX.
pub fn url_encode(text: &str) -> String {
    let mut s = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    fn r(t: &str, l: f32, top: f32, right: f32, b: f32) -> TextRegion {
        TextRegion { text: t.into(), bounds: [l, top, right, b] }
    }

    #[test]
    fn lines_and_paragraphs_as_sharex_finds_them() {
        let regions = vec![
            r("Title", 10.0, 0.0, 200.0, 30.0),
            r("second", 70.0, 50.0, 140.0, 66.0),
            r("first", 10.0, 50.0, 60.0, 66.0),
            r("next line", 10.0, 72.0, 150.0, 88.0),
            r("third line", 10.0, 94.0, 150.0, 110.0),
            r("new block", 10.0, 150.0, 150.0, 166.0),
        ];
        let lines = text_lines(&regions);
        assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Title", "first second", "next line", "third line", "new block"]);
        assert_eq!(lines.iter().map(|l| l.starts_paragraph).collect::<Vec<_>>(), [false, true, false, false, true]);
        assert_eq!(lines_text(&lines, false, true), "Title\r\n\r\nfirst second\r\nnext line\r\nthird line\r\n\r\nnew block");
        assert_eq!(lines_text(&lines, false, false), "Title\r\nfirst second\r\nnext line\r\nthird line\r\nnew block");
        assert_eq!(lines_text(&lines, true, true), "Title first second next line third line new block");
        assert_eq!(url_encode("a b/é~"), "a%20b%2F%C3%A9~");
    }
}
