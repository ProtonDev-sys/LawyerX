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
        Bitmap::from_bgra(w, h, data).ok_or_else(|| "decoded size mismatch".to_string())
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
