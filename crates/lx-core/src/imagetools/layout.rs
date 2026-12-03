//! Combining, splitting, resizing and thumbnails, as ShareX's SkiaImageHelpers and
//! ImageResizerService do them (spec sections 1, 2, 3 and 5).

use super::draw::{draw_at, draw_image, Sampling};
use super::round_even;
use crate::bitmap::Bitmap;

/// `ImageCombinerAlignment`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    LeftOrTop,
    Center,
    RightOrBottom,
}

/// Where each image goes when combined (`SIO:1773-1855`), and the canvas size.
pub fn combine_layout(sizes: &[(u32, u32)], horizontal: bool, align: Align, space: u32, wrap_after: u32) -> (Vec<(i64, i64)>, (u32, u32)) {
    let space = space as i64;
    let wrap = wrap_after as usize;
    let (mut x, mut y) = (0i64, 0i64);
    let mut line = 0i64;
    let mut at = Vec::with_capacity(sizes.len());
    // Along the line and across it.
    let across = |s: &(u32, u32)| if horizontal { s.1 as i64 } else { s.0 as i64 };
    for (i, s) in sizes.iter().enumerate() {
        if wrap > 0 {
            if i % wrap == 0 {
                if i > 0 {
                    if horizontal {
                        x = 0;
                        y += line + space;
                    } else {
                        x += line + space;
                        y = 0;
                    }
                }
                line = sizes[i..(i + wrap).min(sizes.len())].iter().map(across).max().unwrap_or(0);
            }
        } else if i == 0 {
            line = sizes.iter().map(across).max().unwrap_or(0);
        }
        // Integer halves on each side, as C# does: (size / 2) - (image / 2).
        let offset = match align {
            Align::LeftOrTop => 0,
            Align::Center => line / 2 - across(s) / 2,
            Align::RightOrBottom => line - across(s),
        };
        if horizontal {
            at.push((x, y + offset));
            x += s.0 as i64 + space;
        } else {
            at.push((x + offset, y));
            y += s.1 as i64 + space;
        }
    }
    // Rectangle.Combine of the image rectangles: they all start at or after the origin.
    let right = at.iter().zip(sizes).map(|(p, s)| p.0 + s.0 as i64).max().unwrap_or(0);
    let bottom = at.iter().zip(sizes).map(|(p, s)| p.1 + s.1 as i64).max().unwrap_or(0);
    let left = at.iter().map(|p| p.0).min().unwrap_or(0).min(0);
    let top = at.iter().map(|p| p.1).min().unwrap_or(0).min(0);
    ((at.iter().map(|p| (p.0 - left, p.1 - top)).collect()), ((right - left) as u32, (bottom - top) as u32))
}

/// ShareX's CombineImages (`SIO:1773-1918`). Needs at least two images; `auto_fill` clears the
/// canvas to the first image's bottom-right pixel.
pub fn combine<B: std::borrow::Borrow<Bitmap>>(images: &[B], horizontal: bool, align: Align, space: u32, wrap_after: u32, auto_fill: bool) -> Option<Bitmap> {
    if images.len() < 2 {
        return None;
    }
    let sizes: Vec<(u32, u32)> = images.iter().map(|b| (b.borrow().width(), b.borrow().height())).collect();
    let (at, (w, h)) = combine_layout(&sizes, horizontal, align, space, wrap_after);
    if w == 0 || h == 0 {
        return None;
    }
    let first = images[0].borrow();
    let mut out = if auto_fill && first.width() > 0 && first.height() > 0 {
        let p = first.pixel(first.width() - 1, first.height() - 1);
        Bitmap::filled(w, h, p)
    } else {
        Bitmap::new(w, h)
    };
    for (b, (x, y)) in images.iter().zip(at) {
        draw_at(&mut out, b.borrow(), x, y);
    }
    Some(out)
}

/// ShareX's SplitImage (`SIO:1921-1946`): `columns` x `rows` tiles of `w / columns` x
/// `h / rows` (the remainder is dropped), row by row. Empty if a tile would be empty.
pub fn split(img: &Bitmap, rows: u32, columns: u32) -> Vec<Bitmap> {
    if rows == 0 || columns == 0 {
        return Vec::new();
    }
    let (tw, th) = (img.width() / columns, img.height() / rows);
    if tw == 0 || th == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity((rows * columns) as usize);
    for y in 0..rows {
        for x in 0..columns {
            out.push(img.crop(crate::Rect::new((x * tw) as i32, (y * th) as i32, tw as i32, th as i32)));
        }
    }
    out
}

/// `ImageResizeMode`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResizeMode {
    Fill,
    #[default]
    Fit,
    Stretch,
}

/// ShareX's ImageResizerService.Resize (`IRS:49-70`): exactly `w` x `h`, transparent where the
/// image does not reach.
pub fn resize(src: &Bitmap, w: u32, h: u32, mode: ResizeMode) -> Bitmap {
    let mut out = Bitmap::new(w.max(1), h.max(1));
    let (sw, sh) = (src.width() as f64, src.height() as f64);
    if sw == 0.0 || sh == 0.0 {
        return out;
    }
    let (fw, fh) = (w as f64, h as f64);
    match mode {
        ResizeMode::Stretch => draw_image(&mut out, src, [0.0, 0.0, sw, sh], [0.0, 0.0, fw, fh], Sampling::Mitchell, 1.0),
        ResizeMode::Fill => {
            // The centred crop of the destination's aspect (`IRS:110-123`), in float.
            let (sa, da) = (sw / sh, fw / fh);
            let r = if sa > da {
                let cw = (sh * da) as f32 as f64;
                [((sw - cw) / 2.0) as f32 as f64, 0.0, cw, sh]
            } else {
                let ch = (sw / da) as f32 as f64;
                [0.0, ((sh - ch) / 2.0) as f32 as f64, sw, ch]
            };
            draw_image(&mut out, src, r, [0.0, 0.0, fw, fh], Sampling::Mitchell, 1.0);
        }
        ResizeMode::Fit => {
            let (x, y, rw, rh) = fit_rect(src.width(), src.height(), w, h);
            draw_image(&mut out, src, [0.0, 0.0, sw, sh], [x as f64, y as f64, rw as f64, rh as f64], Sampling::Mitchell, 1.0);
        }
    }
    out
}

/// GetFitDestinationRectangle (`IRS:125-133`): x, y, width, height.
pub fn fit_rect(sw: u32, sh: u32, w: u32, h: u32) -> (i64, i64, i64, i64) {
    let s = (w as f64 / sw as f64).min(h as f64 / sh as f64);
    let rw = round_even(sw as f64 * s).max(1);
    let rh = round_even(sh as f64 * s).max(1);
    ((w as i64 - rw) / 2, (h as i64 - rh) / 2, rw, rh)
}

/// ShareX's CreateThumbnail (`SIH:370-382`): a centred cover crop scaled to `w` x `h`.
pub fn thumbnail(src: &Bitmap, w: u32, h: u32) -> Bitmap {
    let mut out = Bitmap::new(w.max(1), h.max(1));
    let (sw, sh) = (src.width() as f32, src.height() as f32);
    if sw == 0.0 || sh == 0.0 {
        return out;
    }
    let scale = (w as f32 / sw).max(h as f32 / sh);
    let (cw, ch) = (w as f32 / scale, h as f32 / scale);
    draw_image(&mut out, src, [((sw - cw) / 2.0) as f64, ((sh - ch) / 2.0) as f64, cw as f64, ch as f64], [0.0, 0.0, w as f64, h as f64], Sampling::Mitchell, 1.0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, v: u8) -> Bitmap {
        Bitmap::filled(w, h, [v, v, v, 255])
    }

    #[test]
    fn combined_images_follow_sharex_layout() {
        // Vertical, left aligned, no wrap: stacked at x 0.
        let (at, size) = combine_layout(&[(40, 10), (20, 30)], false, Align::LeftOrTop, 4, 0);
        assert_eq!(at, vec![(0, 0), (0, 14)]);
        assert_eq!(size, (40, 44));
        // Centred: integer halves on each side (40/2 - 21/2 = 20 - 10 = 10).
        let (at, _) = combine_layout(&[(40, 10), (21, 5)], false, Align::Center, 0, 0);
        assert_eq!(at[1], (10, 10));
        // Horizontal, bottom aligned.
        let (at, size) = combine_layout(&[(10, 40), (10, 25)], true, Align::RightOrBottom, 2, 0);
        assert_eq!(at, vec![(0, 0), (12, 15)]);
        assert_eq!(size, (22, 40));
        // Wrap after two, horizontal: the second line starts below the tallest of the first.
        let (at, size) = combine_layout(&[(10, 5), (10, 8), (7, 3)], true, Align::LeftOrTop, 1, 2);
        assert_eq!(at, vec![(0, 0), (11, 0), (0, 9)]);
        assert_eq!(size, (21, 12));
        // Wrap, vertical: the next column starts right of the widest of the first.
        let (at, _) = combine_layout(&[(6, 10), (9, 10), (5, 5)], false, Align::LeftOrTop, 0, 2);
        assert_eq!(at[2], (9, 0));
    }

    #[test]
    fn combining_needs_two_images_and_can_fill_the_background() {
        assert!(combine(&[solid(4, 4, 1)], false, Align::LeftOrTop, 0, 0, true).is_none());
        let mut a = solid(4, 2, 50);
        a.set_pixel(3, 1, [9, 8, 7, 255]);
        let b = solid(2, 2, 60);
        let out = combine(&[a.clone(), b.clone()], false, Align::LeftOrTop, 1, 0, true).unwrap();
        assert_eq!((out.width(), out.height()), (4, 5));
        assert_eq!(out.pixel(0, 2), [9, 8, 7, 255], "the gap takes the first image's last pixel");
        assert_eq!(out.pixel(3, 4), [9, 8, 7, 255], "beside the narrow image too");
        let plain = combine(&[a, b], false, Align::LeftOrTop, 1, 0, false).unwrap();
        assert_eq!(plain.pixel(3, 4)[3], 0, "transparent without auto fill");
    }

    #[test]
    fn splitting_drops_the_remainder() {
        let mut img = solid(10, 7, 0);
        img.set_pixel(3, 0, [1, 2, 3, 255]);
        let tiles = split(&img, 2, 3);
        assert_eq!(tiles.len(), 6);
        assert!(tiles.iter().all(|t| (t.width(), t.height()) == (3, 3)));
        assert_eq!(tiles[1].pixel(0, 0), [1, 2, 3, 255], "second tile of the first row starts at x 3");
        assert!(split(&solid(2, 2, 0), 3, 1).is_empty());
    }

    #[test]
    fn resize_modes_place_the_image_as_sharex() {
        let src = solid(200, 100, 200);
        let fit = resize(&src, 100, 100, ResizeMode::Fit);
        assert_eq!(fit_rect(200, 100, 100, 100), (0, 25, 100, 50));
        assert_eq!(fit.pixel(50, 10)[3], 0, "letterbox is transparent");
        assert_eq!(fit.pixel(50, 50), [200, 200, 200, 255]);
        let fill = resize(&src, 100, 100, ResizeMode::Fill);
        assert!(fill.bgra().chunks_exact(4).all(|p| p[3] == 255), "fill covers everything");
        let stretch = resize(&src, 30, 90, ResizeMode::Stretch);
        assert_eq!((stretch.width(), stretch.height()), (30, 90));
        assert_eq!(stretch.pixel(0, 0), [200, 200, 200, 255]);
    }

    #[test]
    fn thumbnails_crop_the_centre() {
        // Left third red, middle blue, right third green: a square thumbnail is all blue.
        let mut src = Bitmap::new(300, 100);
        for y in 0..100 {
            for x in 0..300 {
                src.set_pixel(x, y, if x < 100 { [0, 0, 255, 255] } else if x < 200 { [255, 0, 0, 255] } else { [0, 255, 0, 255] });
            }
        }
        let t = thumbnail(&src, 50, 50);
        assert_eq!((t.width(), t.height()), (50, 50));
        assert_eq!(t.pixel(25, 25), [255, 0, 0, 255]);
        assert_eq!(t.pixel(2, 25)[0], 255, "edges still inside the blue third");
    }
}
