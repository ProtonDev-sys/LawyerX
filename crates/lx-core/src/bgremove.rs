//! The image side of ShareX's Background remover (ShareX.Tools BackgroundRemovalService.cs):
//! the model's input tensor from an image, and the alpha mask from its output. The model itself
//! runs elsewhere (Windows ML in lx-platform).

use crate::Bitmap;

/// ImageNet mean and standard deviation (BRS:79-80).
const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];

/// The input size and layout from the model's first input shape (BRS ResolveInputShape): NCHW
/// or NHWC with 3 channels; free or missing sizes are 1024.
pub fn input_layout(dims: &[i64]) -> (u32, u32, bool) {
    let (mut w, mut h) = (1024u32, 1024u32);
    if dims.len() != 4 {
        return (w, h, false);
    }
    let channels_last = dims[1] != 3 && dims[3] == 3;
    let (hi, wi) = if channels_last { (1, 2) } else { (2, 3) };
    if dims[hi] > 0 {
        h = dims[hi] as u32;
    }
    if dims[wi] > 0 {
        w = dims[wi] as u32;
    }
    (w, h, channels_last)
}

/// Catmull-Rom weight (Skia's CatmullRom resampler: B = 0, C = 0.5).
fn cubic(x: f32) -> f32 {
    let x = x.abs();
    if x < 1.0 {
        1.5 * x * x * x - 2.5 * x * x + 1.0
    } else if x < 2.0 {
        -0.5 * x * x * x + 2.5 * x * x - 4.0 * x + 2.0
    } else {
        0.0
    }
}

/// Per output index: the first source index and four weights.
fn taps(n_in: u32, n_out: u32) -> Vec<(i64, [f32; 4])> {
    let scale = n_in as f32 / n_out as f32;
    (0..n_out)
        .map(|o| {
            let c = (o as f32 + 0.5) * scale - 0.5;
            let base = c.floor();
            let t = c - base;
            let w = [cubic(1.0 + t), cubic(t), cubic(1.0 - t), cubic(2.0 - t)];
            let s: f32 = w.iter().sum();
            (base as i64 - 1, w.map(|v| v / s))
        })
        .collect()
}

/// Resizes `planes` planes of `sw` x `sh` floats (plane after plane) to `dw` x `dh`, Catmull-Rom,
/// edges clamped.
pub fn resize_planes(src: &[f32], planes: usize, sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<f32> {
    let (sw_, sh_, dw_, dh_) = (sw as usize, sh as usize, dw as usize, dh as usize);
    if sw == dw && sh == dh {
        return src.to_vec();
    }
    let xt = taps(sw, dw);
    let yt = taps(sh, dh);
    let clampi = |i: i64, n: usize| i.clamp(0, n as i64 - 1) as usize;
    let mut out = vec![0f32; planes * dw_ * dh_];
    let mut mid = vec![0f32; dw_ * sh_];
    for p in 0..planes {
        let plane = &src[p * sw_ * sh_..(p + 1) * sw_ * sh_];
        for y in 0..sh_ {
            let row = &plane[y * sw_..(y + 1) * sw_];
            for (x, (b, w)) in xt.iter().enumerate() {
                mid[y * dw_ + x] = (0..4).map(|k| row[clampi(b + k as i64, sw_)] * w[k]).sum();
            }
        }
        let dst = &mut out[p * dw_ * dh_..(p + 1) * dw_ * dh_];
        for (y, (b, w)) in yt.iter().enumerate() {
            let rows: [usize; 4] = std::array::from_fn(|k| clampi(b + k as i64, sh_) * dw_);
            for x in 0..dw_ {
                dst[y * dw_ + x] = (0..4).map(|k| mid[rows[k] + x] * w[k]).sum();
            }
        }
    }
    out
}

/// The model's input (BRS CreateInputTensor): the image resized to `w` x `h`, RGB normalised
/// with the ImageNet mean and deviation, NCHW (or NHWC). Returns the shape and the values.
pub fn input_tensor(image: &Bitmap, w: u32, h: u32, channels_last: bool) -> (Vec<i64>, Vec<f32>) {
    let (iw, ih) = (image.width(), image.height());
    let n = (iw * ih) as usize;
    let mut planes = vec![0f32; 3 * n];
    for y in 0..ih {
        let row = image.row(y);
        for x in 0..iw {
            let i = (x * 4) as usize;
            let k = (y * iw + x) as usize;
            // BGRA, straight alpha.
            planes[k] = row[i + 2] as f32 / 255.0;
            planes[n + k] = row[i + 1] as f32 / 255.0;
            planes[2 * n + k] = row[i] as f32 / 255.0;
        }
    }
    let r = resize_planes(&planes, 3, iw, ih, w, h);
    let m = (w * h) as usize;
    let mut out = vec![0f32; 3 * m];
    for c in 0..3 {
        for k in 0..m {
            let v = (r[c * m + k].clamp(0.0, 1.0) - MEAN[c]) / STD[c];
            if channels_last {
                out[k * 3 + c] = v;
            } else {
                out[c * m + k] = v;
            }
        }
    }
    let shape = if channels_last { vec![1, h as i64, w as i64, 3] } else { vec![1, 3, h as i64, w as i64] };
    (shape, out)
}

/// The mask's size from the output shape (BRS ResolveOutputShape).
pub fn output_size(dims: &[i64]) -> (usize, usize) {
    let n = dims.len();
    if n >= 4 {
        let channels_last = dims[n - 1] == 1 && dims[n - 3] > 1;
        let (h, w) = if channels_last { (dims[n - 3], dims[n - 2]) } else { (dims[n - 2], dims[n - 1]) };
        (w.max(0) as usize, h.max(0) as usize)
    } else if n >= 2 {
        (dims[n - 1].max(0) as usize, dims[n - 2].max(0) as usize)
    } else {
        (1, 1)
    }
}

/// The alpha mask, 0..1 (BRS CreateMaskBitmap): logits get a sigmoid, then min-max scaling.
pub fn mask(values: &[f32], dims: &[i64]) -> Result<(u32, u32, Vec<f32>), String> {
    let (w, h) = output_size(dims);
    if w == 0 || h == 0 {
        return Err("The ONNX model returned an invalid mask size.".into());
    }
    let n = w * h;
    if values.len() < n {
        return Err("The ONNX model returned an incomplete mask.".into());
    }
    let mut v: Vec<f32> = values[..n].to_vec();
    let min = v.iter().copied().fold(f32::MAX, f32::min);
    if min < 0.0 {
        for x in &mut v {
            *x = 1.0 / (1.0 + (-*x).exp());
        }
    }
    let (min, max) = v.iter().fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    let range = (max - min).max(0.000001);
    for x in &mut v {
        *x = ((*x - min) / range).clamp(0.0, 1.0);
    }
    Ok((w as u32, h as u32, v))
}

/// The image with the mask as its alpha (DstIn): the mask resized to the image.
pub fn apply(image: &Bitmap, mask: &[f32], mw: u32, mh: u32) -> Bitmap {
    let (w, h) = (image.width(), image.height());
    let m = resize_planes(mask, 1, mw, mh, w, h);
    let mut out = image.clone();
    for y in 0..h {
        let row = out.row_mut(y);
        for x in 0..w {
            let i = (x * 4 + 3) as usize;
            let a = (m[(y * w + x) as usize].clamp(0.0, 1.0) * 255.0).round() / 255.0;
            row[i] = (row[i] as f32 * a).round() as u8;
        }
    }
    out
}

/// BackgroundRemovalModel.FormatFileSize: "512 B", "4.4 MB".
pub fn format_size(bytes: u64) -> String {
    let units = ["B", "KB", "MB", "GB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < units.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{v:.0} {}", units[u])
    } else {
        let t = format!("{v:.1}");
        let t = t.strip_suffix(".0").unwrap_or(&t).to_string();
        format!("{t} {}", units[u])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_as_sharex() {
        assert_eq!(input_layout(&[1, 3, 320, 320]), (320, 320, false));
        assert_eq!(input_layout(&[1, 512, 256, 3]), (256, 512, true));
        assert_eq!(input_layout(&[1, 3, -1, -1]), (1024, 1024, false));
        assert_eq!(input_layout(&[1, 3]), (1024, 1024, false));
        assert_eq!(output_size(&[1, 1, 320, 240]), (240, 320));
        assert_eq!(output_size(&[1, 320, 240, 1]), (240, 320));
        assert_eq!(output_size(&[64, 32]), (32, 64));
    }

    #[test]
    fn tensor_is_normalised() {
        let img = Bitmap::filled(4, 2, [0, 0, 255, 255]);
        let (shape, v) = input_tensor(&img, 2, 2, false);
        assert_eq!(shape, vec![1, 3, 2, 2]);
        assert!((v[0] - (1.0 - 0.485) / 0.229).abs() < 1e-4, "{}", v[0]);
        assert!((v[4] - (0.0 - 0.456) / 0.224).abs() < 1e-4);
        let (shape, v) = input_tensor(&img, 2, 2, true);
        assert_eq!(shape, vec![1, 2, 2, 3]);
        assert!((v[0] - (1.0 - 0.485) / 0.229).abs() < 1e-4);
        assert!((v[2] - (0.0 - 0.406) / 0.225).abs() < 1e-4);
    }

    #[test]
    fn masks_scale_and_apply() {
        let (w, h, m) = mask(&[-4.0, 0.0, 4.0, 0.0], &[1, 1, 2, 2]).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(m[0], 0.0);
        assert_eq!(m[2], 1.0);
        assert!((m[1] - 0.5).abs() < 0.01);
        assert!(mask(&[0.0; 3], &[1, 1, 2, 2]).is_err());
        let img = Bitmap::filled(4, 4, [10, 20, 30, 255]);
        let out = apply(&img, &[1.0, 1.0, 0.0, 0.0], 2, 2);
        assert_eq!(out.pixel(0, 0)[3], 255);
        assert_eq!(out.pixel(0, 3)[3], 0);
        assert_eq!(out.pixel(0, 0)[..3], [10, 20, 30]);
    }

    #[test]
    fn resize_keeps_flat_planes_flat() {
        let v = resize_planes(&[0.25; 12], 1, 4, 3, 9, 7);
        assert_eq!(v.len(), 63);
        assert!(v.iter().all(|x| (x - 0.25).abs() < 1e-5));
    }

    #[test]
    fn sizes_as_sharex() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(4_574_861), "4.4 MB");
        assert_eq!(format_size(2048), "2 KB");
        assert_eq!(format_size(224_005_088), "213.6 MB");
    }
}
