//! Reading QR codes from captures (Tools > Scan QR code).

use crate::bitmap::Bitmap;

/// A QR code for `text`, black on white with the standard four-module quiet zone,
/// `scale` pixels per module. `None` if the text is too long for any QR version.
pub fn encode(text: &str, scale: u32) -> Option<Bitmap> {
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    let n = code.width() as u32;
    let colors = code.to_colors();
    let quiet = 4;
    let side = (n + 2 * quiet) * scale.max(1);
    let mut b = Bitmap::filled(side, side, [255, 255, 255, 255]);
    for y in 0..n {
        for x in 0..n {
            if colors[(y * n + x) as usize] == qrcode::Color::Dark {
                for dy in 0..scale {
                    for dx in 0..scale {
                        b.set_pixel((x + quiet) * scale + dx, (y + quiet) * scale + dy, [0, 0, 0, 255]);
                    }
                }
            }
        }
    }
    Some(b)
}

/// ShareX's QR code content limit (TaskHelpers.CheckQRCodeContent): 2952 UTF-8 bytes.
pub fn content_ok(text: &str) -> bool {
    !text.is_empty() && text.len() <= 2952
}

/// The modules of `text` as ZXing.Net's QRCodeWriter makes them for ShareX: level L, one mode
/// for the whole text (numeric, alphanumeric, else bytes with a UTF-8 ECI), the smallest version
/// that fits.
fn zxing_code(text: &str) -> Option<qrcode::QrCode> {
    use qrcode::bits::Bits;
    use qrcode::{EcLevel, Version};
    let b = text.as_bytes();
    let numeric = b.iter().all(u8::is_ascii_digit);
    let alnum = b.iter().all(|c| c.is_ascii_digit() || c.is_ascii_uppercase() || b" $%*+-./:".contains(c));
    for v in 1..=40 {
        let mut bits = Bits::new(Version::Normal(v));
        let pushed = if numeric {
            bits.push_numeric_data(b)
        } else if alnum {
            bits.push_alphanumeric_data(b)
        } else {
            bits.push_eci_designator(26).and_then(|_| bits.push_byte_data(b))
        };
        if pushed.is_ok() && bits.push_terminator(EcLevel::L).is_ok() {
            return qrcode::QrCode::with_bits(bits, EcLevel::L).ok();
        }
    }
    None
}

/// ZXing's renderResult: the code with a `quiet` module margin, scaled by a whole number into a
/// `size` square (at least the code's own size) and centred. True is a dark pixel.
pub fn zxing_matrix(text: &str, size: u32, quiet: u32) -> Option<(u32, Vec<bool>)> {
    if !content_ok(text) {
        return None;
    }
    let code = zxing_code(text)?;
    let n = code.width() as u32;
    let colors = code.to_colors();
    let qr = n + 2 * quiet;
    let out = size.max(qr);
    let multiple = out / qr;
    let pad = (out - n * multiple) / 2;
    let mut m = vec![false; (out * out) as usize];
    for y in 0..n {
        for x in 0..n {
            if colors[(y * n + x) as usize] == qrcode::Color::Dark {
                for dy in 0..multiple {
                    let row = ((pad + y * multiple + dy) * out) as usize;
                    for dx in 0..multiple {
                        m[row + (pad + x * multiple + dx) as usize] = true;
                    }
                }
            }
        }
    }
    Some((out, m))
}

/// TaskHelpers.GenerateQRCode: black on white, `size` square, a one module margin.
pub fn zxing_bitmap(text: &str, size: u32) -> Option<Bitmap> {
    let (out, m) = zxing_matrix(text, size, 1)?;
    let mut b = Bitmap::filled(out, out, [255, 255, 255, 255]);
    for (i, dark) in m.iter().enumerate() {
        if *dark {
            b.set_pixel(i as u32 % out, i as u32 / out, [0, 0, 0, 255]);
        }
    }
    Some(b)
}

/// The SVG ShareX saves (BarcodeWriterSvg, ZXing's default four module margin): one black
/// rectangle per run of dark pixels on each row, on white.
pub fn zxing_svg(text: &str, size: u32) -> Option<String> {
    let (out, m) = zxing_matrix(text, size, 4)?;
    let mut s = format!("<?xml version=\"1.0\" standalone=\"no\"?>\n<svg width=\"{out}\" height=\"{out}\" viewBox=\"0 0 {out} {out}\" version=\"1.1\" xmlns=\"http://www.w3.org/2000/svg\">\n<rect x=\"0\" y=\"0\" width=\"{out}\" height=\"{out}\" fill=\"#FFFFFF\"/>\n");
    for y in 0..out {
        let mut x = 0;
        while x < out {
            if m[(y * out + x) as usize] {
                let start = x;
                while x < out && m[(y * out + x) as usize] {
                    x += 1;
                }
                s.push_str(&format!("<rect x=\"{start}\" y=\"{y}\" width=\"{}\" height=\"1\" fill=\"#000000\"/>\n", x - start));
            } else {
                x += 1;
            }
        }
    }
    s.push_str("</svg>\n");
    Some(s)
}

/// The texts of every QR code found in `bitmap`, top to bottom. Codes that are found but
/// cannot be read are left out.
pub fn decode(bitmap: &Bitmap) -> Vec<String> {
    let (w, h) = (bitmap.width() as usize, bitmap.height() as usize);
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let px = bitmap.bgra();
    // Luma (BT.601 weights in 1/256), which is what the detector works on.
    let luma: Vec<u8> = px.chunks_exact(4).map(|p| ((p[2] as u32 * 77 + p[1] as u32 * 150 + p[0] as u32 * 29) >> 8) as u8).collect();
    let mut img = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| luma[y * w + x]);
    let mut grids = img.detect_grids();
    grids.sort_by_key(|g| g.bounds.iter().map(|p| p.y).min().unwrap_or(0));
    grids.into_iter().filter_map(|g| g.decode().ok().map(|(_, text)| text)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_in_a_blank_image() {
        assert!(decode(&Bitmap::filled(200, 120, [255, 255, 255, 255])).is_empty());
        assert!(decode(&Bitmap::new(0, 0)).is_empty());
    }

    #[test]
    fn reads_what_it_writes() {
        for text in ["LawyerX", "https://example.com/a?b=c&d=e", "Grüße, 1234567890"] {
            let found = decode(&encode(text, 6).unwrap());
            assert_eq!(found, vec![text.to_string()]);
        }
    }

    #[test]
    fn sharex_codes_fill_the_size_and_read_back() {
        let b = zxing_bitmap("https://getsharex.com", 400).unwrap();
        assert_eq!((b.width(), b.height()), (400, 400));
        assert_eq!(decode(&b), vec!["https://getsharex.com".to_string()]);
        // Too small a size gives the code at its own size (21 modules + 2 margin for version 1).
        assert_eq!(zxing_bitmap("123", 1).unwrap().width(), 23);
        assert!(zxing_bitmap("", 100).is_none() && !content_ok(&"x".repeat(2953)));
        assert_eq!(decode(&zxing_bitmap("Grüße", 200).unwrap()), vec!["Grüße".to_string()]);
        let svg = zxing_svg("HELLO", 100).unwrap();
        assert!(svg.starts_with("<?xml") && svg.contains("width=\"100\"") && svg.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn reads_two_codes_top_to_bottom() {
        let (a, b) = (encode("first", 5).unwrap(), encode("second", 5).unwrap());
        let mut both = Bitmap::filled(a.width().max(b.width()), a.height() + b.height(), [255, 255, 255, 255]);
        both.blit(&a, 0, 0);
        both.blit(&b, 0, a.height() as i32);
        assert_eq!(decode(&both), vec!["first".to_string(), "second".to_string()]);
    }
}