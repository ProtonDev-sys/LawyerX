//! ShareX's ImageComparisonService (`CPS:32-145`, spec section 8): which pixels differ, as a
//! black and white preview at most `max_preview` on the long side, and how many match.

use crate::bitmap::Bitmap;

pub struct Comparison {
    /// White where pixels differ or only one image has pixels; black elsewhere; opaque.
    pub diff: Bitmap,
    pub matching: u64,
    pub total: u64,
}

impl Comparison {
    /// `SimilarityPercentage` (`CPR:45`).
    pub fn similarity(&self) -> f64 {
        if self.total > 0 {
            self.matching as f64 * 100.0 / self.total as f64
        } else {
            100.0
        }
    }
}

/// Premultiplied, as Skia holds decoded pixels: fully transparent pixels compare equal whatever
/// their colour.
#[inline]
fn premul(p: &[u8]) -> u32 {
    let a = p[3] as u32;
    if a == 255 {
        return u32::from_le_bytes([p[0], p[1], p[2], 255]);
    }
    let m = |c: u8| ((c as u32 * a + 127) / 255) as u8;
    u32::from_le_bytes([m(p[0]), m(p[1]), m(p[2]), a as u8])
}

pub fn compare(a: &Bitmap, b: &Bitmap, max_preview: u32) -> Comparison {
    let (width, height) = (a.width().max(b.width()) as u64, a.height().max(b.height()) as u64);
    if width == 0 || height == 0 {
        return Comparison { diff: Bitmap::filled(1, 1, [0, 0, 0, 255]), matching: 1, total: 1 };
    }
    let (cw, ch) = (a.width().min(b.width()) as usize, a.height().min(b.height()) as usize);
    let scale = (max_preview as f64 / width.max(height) as f64).min(1.0);
    let pw = (super::round_even(width as f64 * scale).max(1)) as usize;
    let ph = (super::round_even(height as f64 * scale).max(1)) as usize;
    let col: Vec<usize> = (0..cw).map(|x| (x as u64 * pw as u64 / width) as usize).collect();
    let first_extra_x = if (cw as u64) < width { (cw as u64 * pw as u64 / width) as usize } else { pw };
    let mut diff = Bitmap::filled(pw as u32, ph as u32, [0, 0, 0, 255]);
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    let per = ph.div_ceil(cores).max(1);
    let stride = pw * 4;
    let matching: u64 = std::thread::scope(|s| {
        let handles: Vec<_> = diff
            .bgra_mut()
            .chunks_mut(per * stride)
            .enumerate()
            .map(|(ci, part)| {
                let col = &col;
                s.spawn(move || {
                    let mut matched = 0u64;
                    for (k, row) in part.chunks_exact_mut(stride).enumerate() {
                        let py = ci * per + k;
                        let div_up = |v: u64| v.div_ceil(ph as u64) as usize;
                        let (y0, y1) = (div_up(py as u64 * height), div_up((py as u64 + 1) * height));
                        if y1 > ch {
                            row.fill(255);
                        } else if first_extra_x < pw {
                            row[first_extra_x * 4..].fill(255);
                        }
                        for y in y0..y1.min(ch) {
                            let (ra, rb) = (a.row(y as u32), b.row(y as u32));
                            for x in 0..cw {
                                if premul(&ra[x * 4..x * 4 + 4]) == premul(&rb[x * 4..x * 4 + 4]) {
                                    matched += 1;
                                } else {
                                    let px = col[x] * 4;
                                    row[px..px + 4].fill(255);
                                }
                            }
                        }
                    }
                    matched
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or(0)).sum()
    });
    Comparison { diff, matching, total: width * height }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_images_match_fully() {
        let a = Bitmap::filled(30, 20, [1, 2, 3, 255]);
        let c = compare(&a, &a.clone(), 2048);
        assert_eq!((c.matching, c.total), (600, 600));
        assert_eq!(c.similarity(), 100.0);
        assert!(c.diff.bgra().chunks_exact(4).all(|p| p == [0, 0, 0, 255]));
    }

    #[test]
    fn differences_and_extra_area_are_white() {
        let a = Bitmap::filled(4, 4, [0, 0, 0, 255]);
        let mut b = Bitmap::filled(6, 3, [0, 0, 0, 255]);
        b.set_pixel(1, 1, [9, 9, 9, 255]);
        let c = compare(&a, &b, 2048);
        // Canvas 6 x 4; common 4 x 3 with one difference.
        assert_eq!((c.diff.width(), c.diff.height()), (6, 4));
        assert_eq!(c.total, 24);
        assert_eq!(c.matching, 11);
        assert_eq!(c.diff.pixel(1, 1), [255, 255, 255, 255]);
        assert_eq!(c.diff.pixel(0, 0), [0, 0, 0, 255]);
        assert_eq!(c.diff.pixel(5, 0), [255, 255, 255, 255], "beyond the common width");
        assert_eq!(c.diff.pixel(0, 3), [255, 255, 255, 255], "beyond the common height");
        // Transparent pixels match whatever their colour.
        let t1 = Bitmap::filled(2, 2, [10, 20, 30, 0]);
        let t2 = Bitmap::filled(2, 2, [99, 0, 0, 0]);
        assert_eq!(compare(&t1, &t2, 2048).matching, 4);
    }

    #[test]
    fn large_diffs_are_scaled_down() {
        let a = Bitmap::filled(5000, 100, [0, 0, 0, 255]);
        let c = compare(&a, &a, 2048);
        assert_eq!((c.diff.width(), c.diff.height()), (2048, 41));
        assert_eq!(c.matching, 500_000);
    }
}
