//! NV12 to BGRA, for reading recordings back (GIF conversion).
//!
//! Media Foundation's own RGB conversion took 520 of 617 ms for a 5 s 720p clip; the
//! H.264 decode itself took 93 ms. This does the conversion with 8.8 fixed-point integer
//! maths, two rows at a time (they share one chroma row), split across cores.

/// Which YUV matrix and range the video uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Matrix {
    pub bt709: bool,
    /// Studio range (Y 16-235, chroma 16-240), as encoders produce by default.
    pub limited: bool,
}

impl Default for Matrix {
    /// What LawyerX's recorder writes.
    fn default() -> Self {
        Self { bt709: true, limited: true }
    }
}

/// Coefficients in 1/256: (y scale, R from V, G from U, G from V, B from U).
fn coefficients(m: Matrix) -> (i32, i32, i32, i32, i32) {
    match (m.bt709, m.limited) {
        (true, true) => (298, 459, 55, 136, 541),
        (true, false) => (256, 403, 48, 120, 475),
        (false, true) => (298, 409, 100, 208, 516),
        (false, false) => (256, 359, 88, 183, 454),
    }
}

#[inline(always)]
fn clamp(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

/// Converts rows `rows` (even start) of an NV12 picture into `dst` (BGRA, `w * 4` per row,
/// `dst` starting at row `rows.start`).
fn convert_rows(y_plane: &[u8], uv_plane: &[u8], pitch: usize, w: usize, rows: std::ops::Range<usize>, m: Matrix, dst: &mut [u8]) {
    let (ys, rv, gu, gv, bu) = coefficients(m);
    let y_off = if m.limited { 16 } else { 0 };
    let pairs = w.div_ceil(2);
    // Chroma terms for one chroma row, shared by the two luma rows over it.
    let mut chroma: Vec<(i32, i32, i32)> = vec![(0, 0, 0); pairs];
    let mut chroma_row = usize::MAX;
    for y in rows.clone() {
        if y / 2 != chroma_row {
            chroma_row = y / 2;
            let uvrow = &uv_plane[chroma_row * pitch..chroma_row * pitch + pairs * 2];
            for (c, uv) in chroma.iter_mut().zip(uvrow.chunks_exact(2)) {
                let (u, v) = (uv[0] as i32 - 128, uv[1] as i32 - 128);
                *c = (bu * u, -gu * u - gv * v, rv * v);
            }
        }
        let yrow = &y_plane[y * pitch..y * pitch + w];
        let out = &mut dst[(y - rows.start) * w * 4..(y - rows.start + 1) * w * 4];
        let px = |o: &mut [u8], luma: u8, (cb, cg, cr): (i32, i32, i32)| {
            let l = (luma as i32 - y_off) * ys + 128;
            o[0] = clamp((l + cb) >> 8);
            o[1] = clamp((l + cg) >> 8);
            o[2] = clamp((l + cr) >> 8);
            o[3] = 255;
        };
        let mut o2 = out.chunks_exact_mut(8);
        let mut y2 = yrow.chunks_exact(2);
        for ((o, l), &c) in (&mut o2).zip(&mut y2).zip(&chroma) {
            let (a, b) = o.split_at_mut(4);
            px(a, l[0], c);
            px(b, l[1], c);
        }
        // An odd width leaves one pixel, using the last chroma pair.
        if let (Some(&l), true) = (y2.remainder().first(), !o2.into_remainder().is_empty()) {
            let o = &mut out[(w - 1) * 4..w * 4];
            px(o, l, chroma[pairs - 1]);
        }
    }
}
/// Converts a `w` x `h` NV12 picture (Y plane then interleaved UV plane, both `pitch`
/// bytes per row) to tightly packed BGRA in `dst` (`w * h * 4` bytes).
pub fn nv12_to_bgra(y_plane: &[u8], uv_plane: &[u8], pitch: usize, w: usize, h: usize, m: Matrix, dst: &mut [u8]) {
    // The last row of each plane may stop at the picture's width rather than the pitch.
    assert!(pitch >= w && y_plane.len() >= pitch * (h - 1) + w && uv_plane.len() >= pitch * (h.div_ceil(2) - 1) + w.div_ceil(2) * 2 && dst.len() == w * h * 4);
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    // Under ~0.5 MP a single core is quicker than starting threads.
    let parts = if w * h < 500_000 { 1 } else { cores };
    if parts == 1 {
        convert_rows(y_plane, uv_plane, pitch, w, 0..h, m, dst);
        return;
    }
    // Even row boundaries, so each part starts on a chroma row.
    let per = (h.div_ceil(parts) + 1) & !1;
    std::thread::scope(|s| {
        let mut rest = dst;
        let mut start = 0;
        while start < h {
            let end = (start + per).min(h);
            let (mine, tail) = rest.split_at_mut((end - start) * w * 4);
            rest = tail;
            s.spawn(move || convert_rows(y_plane, uv_plane, pitch, w, start..end, m, mine));
            start = end;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Float reference from the matrix definitions.
    fn reference(y: u8, u: u8, v: u8, m: Matrix) -> [u8; 3] {
        let (kr, kb) = if m.bt709 { (0.2126, 0.0722) } else { (0.299, 0.114) };
        let kg = 1.0 - kr - kb;
        let (yf, uf, vf) = if m.limited { ((y as f64 - 16.0) / 219.0, (u as f64 - 128.0) / 224.0, (v as f64 - 128.0) / 224.0) } else { (y as f64 / 255.0, (u as f64 - 128.0) / 255.0, (v as f64 - 128.0) / 255.0) };
        let r = yf + 2.0 * (1.0 - kr) * vf;
        let b = yf + 2.0 * (1.0 - kb) * uf;
        let g = (yf - kr * r - kb * b) / kg;
        let q = |c: f64| (c * 255.0).round().clamp(0.0, 255.0) as u8;
        [q(b), q(g), q(r)]
    }

    #[test]
    fn matches_the_matrix_definitions_within_one_level() {
        for m in [Matrix { bt709: true, limited: true }, Matrix { bt709: true, limited: false }, Matrix { bt709: false, limited: true }, Matrix { bt709: false, limited: false }] {
            for y in (16..=235).step_by(9) {
                for u in (16..=240).step_by(14) {
                    for v in (16..=240).step_by(14) {
                        let (yp, uv) = (vec![y as u8; 4], vec![u as u8, v as u8, u as u8, v as u8]);
                        let mut out = vec![0u8; 2 * 2 * 4];
                        nv12_to_bgra(&yp, &uv, 2, 2, 2, m, &mut out);
                        let want = reference(y as u8, u as u8, v as u8, m);
                        for c in 0..3 {
                            assert!((out[c] as i32 - want[c] as i32).abs() <= 1, "{m:?} yuv {y},{u},{v}: got {:?} want {want:?}", &out[..3]);
                        }
                        assert_eq!(out[3], 255);
                    }
                }
            }
        }
    }

    #[test]
    fn parallel_and_single_core_agree_with_odd_sizes_and_padding() {
        let (w, h, pitch): (usize, usize, usize) = (1001, 723, 1024);
        let yp: Vec<u8> = (0..pitch * h).map(|i| (i * 7 % 251) as u8).collect();
        let uv: Vec<u8> = (0..pitch * h.div_ceil(2)).map(|i| (i * 13 % 241) as u8).collect();
        let mut a = vec![0u8; w * h * 4];
        nv12_to_bgra(&yp, &uv, pitch, w, h, Matrix::default(), &mut a);
        let mut b = vec![0u8; w * h * 4];
        convert_rows(&yp, &uv, pitch, w, 0..h, Matrix::default(), &mut b);
        assert_eq!(a, b);
    }

    /// `cargo test -p lx-core --release yuv_speed -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn yuv_speed() {
        let (w, h): (usize, usize) = (1280, 720);
        let yp: Vec<u8> = (0..w * h).map(|i| (i * 7 % 251) as u8).collect();
        let uv: Vec<u8> = (0..w * h / 2).map(|i| (i * 13 % 241) as u8).collect();
        let mut out = vec![0u8; w * h * 4];
        for parallel in [false, true] {
            let t = std::time::Instant::now();
            for _ in 0..100 {
                if parallel {
                    nv12_to_bgra(&yp, &uv, w, w, h, Matrix::default(), &mut out);
                } else {
                    convert_rows(&yp, &uv, w, w, 0..h, Matrix::default(), &mut out);
                }
            }
            println!("1280x720 NV12 -> BGRA, {}: {:.2} ms per frame", if parallel { "all cores" } else { "one core" }, t.elapsed().as_secs_f64() * 10.0);
        }
        let t = std::time::Instant::now();
        for _ in 0..100 {
            std::hint::black_box(crate::Bitmap::new(1280, 720));
        }
        println!("allocating a 1280x720 bitmap: {:.2} ms", t.elapsed().as_secs_f64() * 10.0);
    }
}