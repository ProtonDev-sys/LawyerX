//! ShareX's scrolling capture stitching (ScrollingCaptureManager.CombineImages): each new grab
//! is matched row by row against the bottom of the result, ignoring the sides and an
//! automatically found bottom edge, and the rows below the match are appended.

use crate::Bitmap;

/// ScrollingCaptureStatus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Failed,
    PartiallySuccessful,
    Successful,
}

/// The state kept between grabs of one capture.
#[derive(Clone, Debug)]
pub struct Combiner {
    pub status: Status,
    best_count: usize,
    best_index: usize,
    best_ignore_bottom: usize,
    pub auto_ignore_bottom_edge: bool,
}

impl Combiner {
    pub fn new(auto_ignore_bottom_edge: bool) -> Self {
        Self { status: Status::Failed, best_count: 0, best_index: 0, best_ignore_bottom: 0, auto_ignore_bottom_edge }
    }

    /// The result with `current` stitched below it, or None when it cannot be (the capture
    /// then ends with what it has). The first grab is the result as it is.
    pub fn combine(&mut self, result: Option<&Bitmap>, current: &Bitmap) -> Option<Bitmap> {
        let Some(result) = result else {
            self.status = Status::Successful;
            return Some(current.clone());
        };
        let (w, rh, ch) = (current.width() as usize, result.height() as usize, current.height() as usize);
        if current.width() != result.width() || ch > rh || ch == 0 || w == 0 {
            self.status = Status::Failed;
            return None;
        }
        let match_limit = ch / 2;
        let side = (50usize.max(w / 20)).min(w / 3);
        let cmp_from = side * 4;
        let cmp_len = (w - side * 2) * 4;
        // Rows of the result's last `ch` rows and of the grab, without the ignored sides.
        let rrow = |y: usize| &result.row((rh - ch + y) as u32)[cmp_from..cmp_from + cmp_len];
        let crow = |y: usize| &current.row(y as u32)[cmp_from..cmp_from + cmp_len];

        let ignore_max = ch / 3;
        let mut ignore_bottom = 50usize.max(ch / 10);
        if self.auto_ignore_bottom_edge {
            // The bottom rows that did not move (a status bar, a fixed footer).
            for i in 0..=ignore_max {
                if rrow(ch - 1 - i) != crow(ch - 1 - i) {
                    ignore_bottom += i;
                    break;
                }
            }
            ignore_bottom = ignore_bottom.max(self.best_ignore_bottom);
        }
        ignore_bottom = ignore_bottom.min(ignore_max);
        // The result's row matched against first, just above the ignored bottom (`rectBottom`,
        // a row of the whole result). ShareX can read above row 0 here; that stops the run.
        let rows = |y: usize| &result.row(y as u32)[cmp_from..cmp_from + cmp_len];
        let Some(bottom) = rh.checked_sub(ignore_bottom + 1) else {
            self.status = Status::Failed;
            return None;
        };

        let (mut match_count, mut match_index) = (0usize, 0usize);
        let mut cy = ch as isize - 1;
        while cy >= 0 && match_count < match_limit {
            let mut run = 0usize;
            let mut y = 0usize;
            while (cy as usize) >= y && run < match_limit && y <= bottom {
                if rows(bottom - y) == crow(cy as usize - y) {
                    run += 1;
                    y += 1;
                } else {
                    break;
                }
            }
            if run > match_count {
                match_count = run;
                match_index = cy as usize;
            }
            cy -= 1;
        }

        let mut best_guess = false;
        if match_count == 0 && self.best_count > 0 {
            match_count = self.best_count;
            match_index = self.best_index;
            ignore_bottom = self.best_ignore_bottom;
            best_guess = true;
        }
        if match_count > 0 {
            let match_height = ch - match_index - 1;
            if match_height > 0 {
                if match_count > self.best_count {
                    self.best_count = match_count;
                    self.best_index = match_index;
                    self.best_ignore_bottom = ignore_bottom;
                }
                let keep = rh - ignore_bottom;
                let mut out = Bitmap::new(w as u32, (keep + match_height) as u32);
                for y in 0..keep {
                    out.row_mut(y as u32).copy_from_slice(result.row(y as u32));
                }
                for y in 0..match_height {
                    out.row_mut((keep + y) as u32).copy_from_slice(current.row((match_index + 1 + y) as u32));
                }
                if best_guess {
                    self.status = Status::PartiallySuccessful;
                } else if self.status != Status::PartiallySuccessful {
                    self.status = Status::Successful;
                }
                return Some(out);
            }
        }
        self.status = Status::Failed;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tall "page" whose every row is distinct, with a fixed footer drawn over each view.
    fn page(h: u32) -> Bitmap {
        let mut b = Bitmap::new(300, h);
        for y in 0..h {
            for x in 0..300 {
                b.set_pixel(x, y, [(y * 7 % 251) as u8, (y * 13 % 241) as u8, (y / 3 % 256) as u8 ^ (x as u8 & 1), 255]);
            }
        }
        b
    }

    fn view(p: &Bitmap, top: u32, h: u32, footer: u32) -> Bitmap {
        let mut v = p.crop(crate::Rect::new(0, top as i32, 300, h as i32));
        for y in h - footer..h {
            for x in 0..300 {
                v.set_pixel(x, y, [9, 9, 9, 255]);
            }
        }
        v
    }

    #[test]
    fn first_grab_is_the_result() {
        let mut c = Combiner::new(true);
        let p = page(400);
        let r = c.combine(None, &view(&p, 0, 200, 0)).unwrap();
        assert_eq!(r.height(), 200);
        assert_eq!(c.status, Status::Successful);
    }

    #[test]
    fn scrolled_views_stitch_back_into_the_page() {
        let p = page(1000);
        let (h, footer) = (240u32, 30u32);
        let mut c = Combiner::new(true);
        let mut result: Option<Bitmap> = None;
        for top in (0..=600).step_by(90) {
            let v = view(&p, top, h, footer);
            result = Some(c.combine(result.as_ref(), &v).expect("stitches"));
        }
        let r = result.unwrap();
        assert_eq!(c.status, Status::Successful);
        // Everything above the last view's footer matches the page.
        let end = r.height() - footer;
        for y in 0..end {
            assert_eq!(r.row(y), p.row(y), "row {y}");
        }
        assert_eq!(end, 540 + h - footer, "the last view starts at 540");
    }

    #[test]
    fn mismatched_sizes_fail() {
        let p = page(400);
        let mut c = Combiner::new(false);
        let first = view(&p, 0, 200, 0);
        assert!(c.combine(Some(&first), &Bitmap::new(299, 200)).is_none());
        assert_eq!(c.status, Status::Failed);
        assert!(c.combine(Some(&first), &view(&p, 0, 201, 0).crop(crate::Rect::new(0, 0, 300, 201))).is_none());
    }

    #[test]
    fn no_match_reuses_the_best_one() {
        let p = page(1000);
        let mut c = Combiner::new(false);
        let a = view(&p, 0, 200, 0);
        let b = view(&p, 60, 200, 0);
        let r = c.combine(Some(&a), &b).unwrap();
        assert_eq!(c.status, Status::Successful);
        // A grab with nothing in common: the best match so far is used again.
        let noise = Bitmap::filled(300, 200, [1, 2, 3, 255]);
        let r2 = c.combine(Some(&r), &noise).unwrap();
        assert!(r2.height() > r.height() - 50);
        assert_eq!(c.status, Status::PartiallySuccessful);
    }
}
