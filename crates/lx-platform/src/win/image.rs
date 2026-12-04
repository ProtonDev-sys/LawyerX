//! Reads image files through the Windows Imaging Component: PNG, JPEG, GIF (first frame),
//! BMP, TIFF, ICO, and HEIC/WebP where Windows has the codec.

use lx_core::Bitmap;
use windows::core::PCWSTR;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};

/// The largest image accepted, so a corrupt or hostile file cannot ask for gigabytes.
const MAX_PIXELS: u64 = 16384 * 16384;

/// HelpersOptions.RotateImageByExifOrientationData: images open turned the way their EXIF
/// orientation says (photos from phones and cameras).
static ROTATE_BY_EXIF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_rotate_by_exif(on: bool) {
    ROTATE_BY_EXIF.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The EXIF orientation (1 to 8) of a decoded frame, if it has one.
unsafe fn exif_orientation(frame: &windows::Win32::Graphics::Imaging::IWICBitmapFrameDecode) -> Option<u16> {
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Variant::VT_UI2;
    let reader = frame.GetMetadataQueryReader().ok()?;
    for query in [windows::core::w!("/app1/ifd/{ushort=274}"), windows::core::w!("/ifd/{ushort=274}")] {
        let mut v = PROPVARIANT::default();
        if reader.GetMetadataByName(query, &mut v).is_ok() {
            let inner = &v.Anonymous.Anonymous;
            let value = (inner.vt == VT_UI2).then(|| inner.Anonymous.uiVal);
            let _ = windows::Win32::System::Com::StructuredStorage::PropVariantClear(&mut v);
            if value.is_some() {
                return value;
            }
        }
    }
    None
}

/// The image turned upright for an EXIF orientation (2 to 8; anything else as it is).
pub fn orient(b: Bitmap, orientation: u16) -> Bitmap {
    match orientation {
        2 => b.flip_horizontal(),
        3 => b.rotate_180(),
        4 => b.flip_vertical(),
        5 => b.rotate_cw().flip_horizontal(),
        6 => b.rotate_cw(),
        7 => b.rotate_ccw().flip_horizontal(),
        8 => b.rotate_ccw(),
        _ => b,
    }
}

pub fn load(path: &std::path::Path) -> Result<Bitmap, String> {
    unsafe {
        // Usually already initialised on this thread; any outcome leaves COM usable.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).map_err(|e| e.message().to_string())?;
        let wide = super::wide(&path.to_string_lossy());
        let decoder = factory
            .CreateDecoderFromFilename(PCWSTR(wide.as_ptr()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)
            .map_err(|e| format!("not an image Windows can read ({})", e.message()))?;
        let frame = decoder.GetFrame(0).map_err(|e| e.message().to_string())?;
        let converter = factory.CreateFormatConverter().map_err(|e| e.message().to_string())?;
        converter.Initialize(&frame, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).map_err(|e| e.message().to_string())?;
        let (mut w, mut h) = (0u32, 0u32);
        converter.GetSize(&mut w, &mut h).map_err(|e| e.message().to_string())?;
        if w == 0 || h == 0 || w as u64 * h as u64 > MAX_PIXELS {
            return Err(format!("unsupported image size {w}x{h}"));
        }
        let stride = w * 4;
        let mut data = vec![0u8; stride as usize * h as usize];
        converter.CopyPixels(std::ptr::null(), stride, &mut data).map_err(|e| e.message().to_string())?;
        let b = Bitmap::from_bgra(w, h, data).ok_or_else(|| "decoded size mismatch".to_string())?;
        if ROTATE_BY_EXIF.load(std::sync::atomic::Ordering::Relaxed) {
            if let Some(o) = exif_orientation(&frame).filter(|o| (2..=8).contains(o)) {
                return Ok(orient(b, o));
            }
        }
        Ok(b)
    }
}

#[cfg(test)]
mod orient_tests {
    use super::*;

    #[test]
    fn every_exif_orientation_comes_out_upright() {
        // A 2x1 image "AB" stored as each orientation would store it.
        let a = [1, 1, 1, 255];
        let b = [2, 2, 2, 255];
        let mut upright = Bitmap::new(2, 1);
        upright.set_pixel(0, 0, a);
        upright.set_pixel(1, 0, b);
        // What a camera writes for each orientation: the upright image turned the other way.
        let stored = |o: u16| match o {
            2 => upright.flip_horizontal(),
            3 => upright.rotate_180(),
            4 => upright.flip_vertical(),
            // Transpose and transverse are their own inverses.
            5 => upright.rotate_cw().flip_horizontal(),
            6 => upright.rotate_ccw(),
            7 => upright.rotate_ccw().flip_horizontal(),
            8 => upright.rotate_cw(),
            _ => upright.clone(),
        };
        for o in 1..=8 {
            assert_eq!(orient(stored(o), o), upright, "orientation {o}");
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_a_png_written_by_the_encoder() {
        let mut b = lx_core::Bitmap::filled(7, 5, [10, 20, 30, 255]);
        b.set_pixel(3, 2, [200, 100, 50, 255]);
        let png = lx_core::encode::png_bytes(&b, lx_core::encode::PngEffort::Fast).unwrap();
        let dir = std::env::temp_dir().join(format!("lx-image-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.png");
        std::fs::write(&path, png).unwrap();
        let back = super::load(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((back.width(), back.height()), (7, 5));
        assert_eq!(back.pixel(3, 2), [200, 100, 50, 255]);
        assert!(super::load(std::path::Path::new("C:/definitely/not/here.png")).is_err());
    }
}
