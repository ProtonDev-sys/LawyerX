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
    fn reads_two_codes_top_to_bottom() {
        let (a, b) = (encode("first", 5).unwrap(), encode("second", 5).unwrap());
        let mut both = Bitmap::filled(a.width().max(b.width()), a.height() + b.height(), [255, 255, 255, 255]);
        both.blit(&a, 0, 0);
        both.blit(&b, 0, a.height() as i32);
        assert_eq!(decode(&both), vec!["first".to_string(), "second".to_string()]);
    }
}