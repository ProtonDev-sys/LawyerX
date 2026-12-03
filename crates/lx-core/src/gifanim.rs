//! Animated GIFs for ShareX's GIF tools: reading a GIF's blocks without decoding them (ShareX's
//! GifLosslessTrimmer), rendering any frame as it is shown (disposal honoured), and writing a
//! GIF whose frames each carry their own delay (ShareX's AnimatedGifCreator).
//!
//! Frames are rendered from canvas checkpoints taken every `CHECKPOINT` frames: a frame is one
//! small GIF made of the header and that frame's own blocks, decoded and drawn over the canvas.

use crate::bitmap::Bitmap;
use std::collections::HashMap;
use std::io::Write;

/// The errors ShareX reports (AnimatedGifTrimmer_* strings).
pub const INVALID: &str = "Select an animated GIF with at least two frames.";
pub const PLAIN_TEXT: &str = "This GIF contains a plain-text graphic block that the lossless trimmer cannot copy safely.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Extension,
    GraphicControl,
    Image,
}

#[derive(Clone, Copy, Debug)]
struct Block {
    offset: usize,
    len: usize,
    kind: Kind,
    /// The frame a graphic control or image block belongs to.
    frame: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
pub struct FrameInfo {
    /// Centiseconds as written (0 when the GIF says 0).
    pub delay: u16,
    pub covers_screen: bool,
    pub may_be_transparent: bool,
    pub disposal: u8,
    pub left: u16,
    pub top: u16,
    pub width: u16,
    pub height: u16,
    control: Option<usize>,
    image: usize,
}

/// A GIF's layout, read without decoding any image data (GifLosslessTrimmer.Parse).
#[derive(Clone, Debug)]
pub struct GifIndex {
    pub width: u16,
    pub height: u16,
    pub frames: Vec<FrameInfo>,
    pub looped: bool,
    pub repeat: u16,
    header_len: usize,
    blocks: Vec<Block>,
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8, String> {
        let v = *self.b.get(self.at).ok_or("The GIF ends early.")?;
        self.at += 1;
        Ok(v)
    }
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let s = self.b.get(self.at..self.at + n).ok_or("The GIF ends early.")?;
        self.at += n;
        Ok(s)
    }
    fn skip_sub_blocks(&mut self) -> Result<(), String> {
        loop {
            let n = self.byte()? as usize;
            if n == 0 {
                return Ok(());
            }
            self.take(n)?;
        }
    }
}

fn word(b: &[u8], i: usize) -> u16 {
    b[i] as u16 | (b[i + 1] as u16) << 8
}

/// The largest canvas accepted (pixels), so a tiny file cannot ask for gigabytes.
pub const MAX_PIXELS: u64 = 100_000_000;
pub const TOO_LARGE: &str = "This GIF is too large to open.";

impl GifIndex {
    /// An animated GIF: at least two frames (GifLosslessTrimmer.Parse).
    pub fn parse(b: &[u8]) -> Result<GifIndex, String> {
        Self::parse_min(b, 2)
    }

    fn parse_min(b: &[u8], min_frames: usize) -> Result<GifIndex, String> {
        let mut r = Reader { b, at: 0 };
        let header = r.take(13).map_err(|_| INVALID)?;
        if &header[..6] != b"GIF87a" && &header[..6] != b"GIF89a" {
            return Err(INVALID.into());
        }
        let (width, height) = (word(header, 6), word(header, 8));
        if width == 0 || height == 0 {
            return Err(INVALID.into());
        }
        let packed = header[10];
        if packed & 0x80 != 0 {
            r.take(3usize << ((packed & 7) + 1)).map_err(|_| INVALID)?;
        }
        let header_len = r.at;
        let (mut blocks, mut frames) = (Vec::new(), Vec::new());
        let (mut pending_control, mut pending_delay, mut pending_packed) = (None::<usize>, 10u16, 0u8);
        let (mut looped, mut repeat) = (false, 0u16);
        loop {
            let offset = r.at;
            match r.byte().map_err(|_| INVALID)? {
                0x21 => {
                    let label = r.byte().map_err(|_| INVALID)?;
                    if label == 0xF9 {
                        if pending_control.is_some() || r.byte().map_err(|_| INVALID)? != 4 {
                            return Err(INVALID.into());
                        }
                        let c = r.take(4).map_err(|_| INVALID)?.to_vec();
                        if r.byte().map_err(|_| INVALID)? != 0 {
                            return Err(INVALID.into());
                        }
                        pending_control = Some(blocks.len());
                        pending_packed = c[0];
                        pending_delay = word(&c, 1);
                        blocks.push(Block { offset, len: r.at - offset, kind: Kind::GraphicControl, frame: None });
                    } else {
                        if label == 0x01 {
                            return Err(PLAIN_TEXT.into());
                        }
                        if label == 0xFF {
                            // NETSCAPE2.0 / ANIMEXTS1.0: sub-block 1 holds the repeat count.
                            let save = r.at;
                            let id_ok = r.byte() == Ok(11) && r.take(11).is_ok_and(|id| id == b"NETSCAPE2.0" || id == b"ANIMEXTS1.0");
                            if id_ok && r.byte() == Ok(3) {
                                if let Ok(d) = r.take(3) {
                                    if d[0] == 1 {
                                        looped = true;
                                        repeat = word(d, 1);
                                    }
                                }
                            }
                            r.at = save;
                        }
                        r.skip_sub_blocks().map_err(|_| INVALID)?;
                        blocks.push(Block { offset, len: r.at - offset, kind: Kind::Extension, frame: None });
                    }
                }
                0x2C => {
                    let d = r.take(9).map_err(|_| INVALID)?.to_vec();
                    let (left, top, w, h) = (word(&d, 0), word(&d, 2), word(&d, 4), word(&d, 6));
                    if w == 0 || h == 0 || left as u32 + w as u32 > width as u32 || top as u32 + h as u32 > height as u32 {
                        return Err(INVALID.into());
                    }
                    if d[8] & 0x80 != 0 {
                        r.take(3usize << ((d[8] & 7) + 1)).map_err(|_| INVALID)?;
                    }
                    r.byte().map_err(|_| INVALID)?;
                    r.skip_sub_blocks().map_err(|_| INVALID)?;
                    let index = frames.len();
                    if let Some(c) = pending_control {
                        blocks[c].frame = Some(index);
                    }
                    blocks.push(Block { offset, len: r.at - offset, kind: Kind::Image, frame: Some(index) });
                    frames.push(FrameInfo {
                        delay: pending_delay,
                        covers_screen: left == 0 && top == 0 && w == width && h == height,
                        may_be_transparent: pending_packed & 1 != 0,
                        disposal: (pending_packed >> 2) & 7,
                        left,
                        top,
                        width: w,
                        height: h,
                        control: pending_control,
                        image: blocks.len() - 1,
                    });
                    pending_control = None;
                    pending_delay = 10;
                    pending_packed = 0;
                }
                0x3B => {
                    if pending_control.is_some() || frames.len() < min_frames {
                        return Err(INVALID.into());
                    }
                    return Ok(GifIndex { width, height, frames, looped, repeat, header_len, blocks });
                }
                _ => return Err(INVALID.into()),
            }
        }
    }

    /// A frame's delay in centiseconds, at least 1 (GifLosslessTrimmer.GetDelay).
    pub fn delay(&self, i: usize) -> u32 {
        (self.frames[i].delay as u32).max(1)
    }

    /// GLT:56-61.
    pub fn can_copy_selection(&self, first: usize, end: usize) -> bool {
        first == 0 || end == first + 1 || self.frames[first].disposal != 3
    }

    /// GLT:63-64.
    pub fn needs_visual_validation(&self, first: usize) -> bool {
        first > 0 && (!self.frames[first].covers_screen || self.frames[first].may_be_transparent)
    }

    /// The trimmed GIF's bytes: the header, every extension, and the kept frames' blocks
    /// (GLT:178-199). `progress` gets each frame's share of 100.
    pub fn copy(&self, bytes: &[u8], first: usize, end: usize, mut progress: impl FnMut(f64)) -> Result<Vec<u8>, String> {
        if !self.can_copy_selection(first, end) {
            return Err("This cut starts on a frame that needs earlier frames. Choose another start frame for lossless export.".into());
        }
        let mut out = Vec::with_capacity(bytes.len());
        out.extend_from_slice(&bytes[..self.header_len]);
        for b in &self.blocks {
            if b.kind != Kind::Extension && b.frame.is_none_or(|f| f < first || f >= end) {
                continue;
            }
            out.extend_from_slice(&bytes[b.offset..b.offset + b.len]);
            if b.kind == Kind::Image {
                let f = b.frame.unwrap_or(0);
                progress((f - first + 1) as f64 / (end - first) as f64 * 100.0);
            }
        }
        out.push(0x3B);
        Ok(out)
    }

    /// One frame as a GIF of its own: the header, its graphic control and image blocks.
    fn frame_gif(&self, bytes: &[u8], i: usize) -> Vec<u8> {
        let f = &self.frames[i];
        let mut out = Vec::new();
        out.extend_from_slice(&bytes[..self.header_len]);
        if let Some(c) = f.control {
            let b = self.blocks[c];
            out.extend_from_slice(&bytes[b.offset..b.offset + b.len]);
        }
        let b = self.blocks[f.image];
        out.extend_from_slice(&bytes[b.offset..b.offset + b.len]);
        out.push(0x3B);
        out
    }
}

/// Decodes one frame's pixels (RGBA of its own rectangle, transparent pixels at alpha 0).
fn decode_rect(gif: &[u8]) -> Result<Vec<u8>, String> {
    let mut o = gif::DecodeOptions::new();
    o.set_color_output(gif::ColorOutput::RGBA);
    // Frames up to the canvas limit (the crate's default stops at 50 MB).
    o.set_memory_limit(gif::MemoryLimit::Bytes(std::num::NonZeroU64::new(MAX_PIXELS * 4).expect("non-zero")));
    let mut d = o.read_info(std::io::Cursor::new(gif)).map_err(|e| e.to_string())?;
    let f = d.read_next_frame().map_err(|e| e.to_string())?.ok_or("no frame")?;
    Ok(f.buffer.to_vec())
}

/// Checkpoints are taken at least every 16 frames, further apart for big GIFs so that they
/// stay within this many bytes together.
const CHECKPOINT: usize = 16;
const CHECKPOINT_BUDGET: u64 = 256 * 1024 * 1024;

/// Renders frames of a GIF as it plays (SkiaAnimatedImage.GetFrame in ShareX).
pub struct GifFrames {
    pub index: GifIndex,
    bytes: std::sync::Arc<Vec<u8>>,
    /// Canvas (RGBA) before frame `i` is drawn, for every `every`th frame.
    checkpoints: HashMap<usize, Vec<u8>>,
    every: usize,
}

impl GifFrames {
    /// Reads the GIF and walks every frame once to take the checkpoints.
    pub fn open(bytes: Vec<u8>, mut cancel: impl FnMut() -> bool) -> Result<GifFrames, String> {
        let index = GifIndex::parse(&bytes)?;
        let canvas_bytes = index.width as u64 * index.height as u64 * 4;
        if canvas_bytes / 4 > MAX_PIXELS {
            return Err(TOO_LARGE.into());
        }
        let n = index.frames.len() as u64;
        let every = (n * canvas_bytes).div_ceil(CHECKPOINT_BUDGET).max(CHECKPOINT as u64) as usize;
        let mut g = GifFrames { index, bytes: std::sync::Arc::new(bytes), checkpoints: HashMap::new(), every };
        let mut canvas = vec![0u8; canvas_bytes as usize];
        for i in 0..g.index.frames.len() {
            if cancel() {
                return Err("cancelled".into());
            }
            if i % every == 0 {
                g.checkpoints.insert(i, canvas.clone());
            }
            let mut previous = None;
            g.draw(i, &mut canvas, &mut previous)?;
            g.dispose(i, &mut canvas, previous);
        }
        Ok(g)
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn draw(&self, i: usize, canvas: &mut [u8], previous: &mut Option<Vec<u8>>) -> Result<(), String> {
        let f = self.index.frames[i];
        if f.disposal == 3 {
            *previous = Some(canvas.to_vec());
        }
        let rgba = decode_rect(&self.index.frame_gif(&self.bytes, i))?;
        let cw = self.index.width as usize;
        let (fw, fh) = (f.width as usize, f.height as usize);
        for y in 0..fh {
            for x in 0..fw {
                let s = (y * fw + x) * 4;
                if s + 3 >= rgba.len() || rgba[s + 3] == 0 {
                    continue;
                }
                let d = ((f.top as usize + y) * cw + f.left as usize + x) * 4;
                canvas[d..d + 4].copy_from_slice(&rgba[s..s + 4]);
            }
        }
        Ok(())
    }

    fn dispose(&self, i: usize, canvas: &mut [u8], previous: Option<Vec<u8>>) {
        let f = self.index.frames[i];
        match f.disposal {
            2 => {
                let cw = self.index.width as usize;
                for y in f.top as usize..(f.top + f.height) as usize {
                    let a = (y * cw + f.left as usize) * 4;
                    canvas[a..a + f.width as usize * 4].fill(0);
                }
            }
            3 => {
                if let Some(p) = previous {
                    canvas.copy_from_slice(&p);
                }
            }
            _ => {}
        }
    }

    /// Frame `i` as shown, full size.
    pub fn render(&self, i: usize) -> Result<Bitmap, String> {
        let start = (i / self.every) * self.every;
        let mut canvas = self.checkpoints.get(&start).cloned().ok_or("no checkpoint")?;
        for j in start..i {
            let mut previous = None;
            self.draw(j, &mut canvas, &mut previous)?;
            self.dispose(j, &mut canvas, previous);
        }
        let mut previous = None;
        self.draw(i, &mut canvas, &mut previous)?;
        Bitmap::from_rgba(self.index.width as u32, self.index.height as u32, canvas).ok_or_else(|| "bad frame".into())
    }
}

/// The first frame of a GIF of any length, as shown (for checking a lossless cut's first frame,
/// which may be a one-frame GIF).
pub fn first_frame(bytes: &[u8]) -> Result<Bitmap, String> {
    let index = GifIndex::parse_min(bytes, 1)?;
    if index.width as u64 * index.height as u64 > MAX_PIXELS {
        return Err(TOO_LARGE.into());
    }
    let g = GifFrames { index, bytes: std::sync::Arc::new(bytes.to_vec()), checkpoints: [(0, Vec::new())].into(), every: usize::MAX };
    let mut canvas = vec![0u8; g.index.width as usize * g.index.height as usize * 4];
    let mut previous = None;
    g.draw(0, &mut canvas, &mut previous)?;
    Bitmap::from_rgba(g.index.width as u32, g.index.height as u32, canvas).ok_or_else(|| "bad frame".into())
}

/// Picks up to 256 colours for one frame: exact when it has that few, else NeuQuant.
/// Pixels under half alpha become the transparent index (the last one).
fn index_frame(b: &Bitmap) -> (Vec<u8>, Vec<u8>, Option<u8>) {
    let px = b.bgra();
    let transparent = px.chunks_exact(4).any(|p| p[3] < 128);
    let limit = if transparent { 255 } else { 256 };
    let mut map: HashMap<u32, u8> = HashMap::new();
    let mut exact = true;
    for p in px.chunks_exact(4) {
        if p[3] < 128 {
            continue;
        }
        let key = (p[2] as u32) << 16 | (p[1] as u32) << 8 | p[0] as u32;
        if !map.contains_key(&key) {
            if map.len() == limit {
                exact = false;
                break;
            }
            let n = map.len() as u8;
            map.insert(key, n);
        }
    }
    let (mut palette, indices): (Vec<u8>, Vec<u8>) = if exact {
        let mut pal = vec![0u8; map.len() * 3];
        for (k, &i) in &map {
            let i = i as usize * 3;
            pal[i] = (k >> 16) as u8;
            pal[i + 1] = (k >> 8) as u8;
            pal[i + 2] = *k as u8;
        }
        let idx = px.chunks_exact(4).map(|p| if p[3] < 128 { 0 } else { map[&((p[2] as u32) << 16 | (p[1] as u32) << 8 | p[0] as u32)] }).collect();
        (pal, idx)
    } else {
        let rgba: Vec<u8> = px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
        let nq = color_quant::NeuQuant::new(10, limit, &rgba);
        let pal = nq.color_map_rgb();
        let idx = rgba.chunks_exact(4).map(|p| nq.index_of(p) as u8).collect();
        (pal, idx)
    };
    let mut indices = indices;
    let t = if transparent {
        let t = (palette.len() / 3) as u8;
        palette.extend_from_slice(&[0, 0, 0]);
        for (i, p) in px.chunks_exact(4).enumerate() {
            if p[3] < 128 {
                indices[i] = t;
            }
        }
        Some(t)
    } else {
        None
    };
    // GIF tables have a power-of-two size of at least 2 entries.
    let mut n = 2;
    while n < palette.len() / 3 {
        n *= 2;
    }
    palette.resize(n * 3, 0);
    (palette, indices, t)
}

/// Writes an animated GIF frame by frame, each with its own delay (AnimatedGifCreator).
pub struct GifWriter<W: Write> {
    enc: gif::Encoder<W>,
    width: u16,
    height: u16,
}

impl<W: Write> GifWriter<W> {
    /// `repeat`: None plays once (no loop block); Some(0) forever; Some(n) n repeats.
    pub fn new(out: W, width: u32, height: u32, repeat: Option<u16>) -> Result<Self, String> {
        if width == 0 || height == 0 || width > 65535 || height > 65535 {
            return Err(format!("invalid GIF size {width}x{height}"));
        }
        let mut enc = gif::Encoder::new(out, width as u16, height as u16, &[]).map_err(|e| e.to_string())?;
        if let Some(r) = repeat {
            enc.set_repeat(if r == 0 { gif::Repeat::Infinite } else { gif::Repeat::Finite(r) }).map_err(|e| e.to_string())?;
        }
        Ok(Self { enc, width: width as u16, height: height as u16 })
    }

    /// Adds a full frame shown for `delay_cs` centiseconds.
    pub fn frame(&mut self, b: &Bitmap, delay_cs: u16) -> Result<(), String> {
        if b.width() != self.width as u32 || b.height() != self.height as u32 {
            return Err(format!("frame is {}x{}, expected {}x{}", b.width(), b.height(), self.width, self.height));
        }
        let (palette, indices, transparent) = index_frame(b);
        let frame = gif::Frame {
            width: self.width,
            height: self.height,
            delay: delay_cs,
            // ShareX's frames restore the background, so transparent areas don't keep the last frame.
            dispose: gif::DisposalMethod::Background,
            transparent,
            palette: Some(palette),
            buffer: std::borrow::Cow::Owned(indices),
            ..Default::default()
        };
        self.enc.write_frame(&frame).map_err(|e| e.to_string())
    }

    pub fn finish(self) -> Result<W, String> {
        self.enc.into_inner().map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, bgra: [u8; 4]) -> Bitmap {
        Bitmap::filled(w, h, bgra)
    }

    fn make(frames: &[(Bitmap, u16)], repeat: Option<u16>) -> Vec<u8> {
        let mut w = GifWriter::new(Vec::new(), frames[0].0.width(), frames[0].0.height(), repeat).unwrap();
        for (b, d) in frames {
            w.frame(b, *d).unwrap();
        }
        w.finish().unwrap()
    }

    #[test]
    fn writes_delays_and_repeat_and_reads_them_back() {
        let bytes = make(&[(solid(8, 6, [0, 0, 255, 255]), 50), (solid(8, 6, [0, 255, 0, 255]), 7), (solid(8, 6, [255, 0, 0, 255]), 120)], Some(3));
        let idx = GifIndex::parse(&bytes).unwrap();
        assert_eq!((idx.width, idx.height, idx.frames.len()), (8, 6, 3));
        assert_eq!(idx.frames.iter().map(|f| f.delay).collect::<Vec<_>>(), vec![50, 7, 120]);
        assert!(idx.looped && idx.repeat == 3);
        let once = make(&[(solid(4, 4, [1, 2, 3, 255]), 10), (solid(4, 4, [3, 2, 1, 255]), 10)], None);
        assert!(!GifIndex::parse(&once).unwrap().looped);
        let g = GifFrames::open(bytes, || false).unwrap();
        assert_eq!(g.render(1).unwrap().pixel(3, 3), [0, 255, 0, 255]);
        assert_eq!(g.render(2).unwrap().pixel(0, 0), [255, 0, 0, 255]);
    }

    #[test]
    fn lossless_copy_keeps_the_kept_frames_bytes() {
        let frames: Vec<(Bitmap, u16)> = (0..20u8).map(|i| (solid(5, 5, [i * 10, 0, 0, 255]), 10 + i as u16)).collect();
        let bytes = make(&frames, Some(0));
        let idx = GifIndex::parse(&bytes).unwrap();
        let cut = idx.copy(&bytes, 3, 7, |_| {}).unwrap();
        let c = GifIndex::parse(&cut).unwrap();
        assert_eq!(c.frames.iter().map(|f| f.delay).collect::<Vec<_>>(), vec![13, 14, 15, 16]);
        assert!(c.looped && c.repeat == 0);
        let g = GifFrames::open(cut, || false).unwrap();
        assert_eq!(g.render(0).unwrap().pixel(2, 2), [30, 0, 0, 255]);
        // Frames past a checkpoint render the same as walking from the start.
        let all = GifFrames::open(bytes, || false).unwrap();
        assert_eq!(all.render(17).unwrap().pixel(0, 0), [170, 0, 0, 255]);
        assert!(GifIndex::parse(b"GIF89a").is_err());
        // A one-frame cut still has a first frame to check.
        let single = all.index.copy(all.bytes(), 5, 6, |_| {}).unwrap();
        assert!(GifIndex::parse(&single).is_err());
        assert_eq!(first_frame(&single).unwrap().pixel(0, 0), [50, 0, 0, 255]);
        // A tiny file claiming a huge screen is refused, not allocated.
        let mut huge = make(&[(solid(1, 1, [1, 1, 1, 255]), 10), (solid(1, 1, [2, 2, 2, 255]), 10)], None);
        huge[6..10].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF]);
        assert_eq!(GifFrames::open(huge, || false).err().as_deref(), Some(TOO_LARGE));
    }

    #[test]
    fn transparency_and_many_colours() {
        let mut b = Bitmap::new(32, 32);
        for y in 0..32 {
            for x in 0..32 {
                b.set_pixel(x, y, [(x * 8) as u8, (y * 8) as u8, ((x + y) * 4) as u8, if x < 4 { 0 } else { 255 }]);
            }
        }
        let bytes = make(&[(b.clone(), 10), (b, 10)], Some(0));
        let g = GifFrames::open(bytes, || false).unwrap();
        let f = g.render(0).unwrap();
        assert_eq!(f.pixel(1, 1)[3], 0);
        assert_eq!(f.pixel(10, 10)[3], 255);
    }
}
