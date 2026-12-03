//! Emoji glyphs drawn as ShareX draws them (Presentation/Emoji/WindowsEmojiBitmapRenderer.cs):
//! "Segoe UI Emoji" through DirectWrite into a Direct2D target on a WIC bitmap, colour fonts
//! on, white on transparent, grayscale antialiasing.

use lx_core::Bitmap;
use windows::core::w;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL};
use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapCacheOnLoad};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};

struct Factories {
    d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
    wic: IWICImagingFactory,
}

thread_local! {
    static FACTORIES: Option<Factories> = unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d2d = D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok();
        let dwrite = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED).ok();
        let wic = CoCreateInstance::<_, IWICImagingFactory>(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok();
        match (d2d, dwrite, wic) {
            (Some(d2d), Some(dwrite), Some(wic)) => Some(Factories { d2d, dwrite, wic }),
            _ => None,
        }
    };
}

/// `glyph` drawn at `font_size` from the top-left of a transparent `canvas` x `canvas`
/// square (premultiplied BGRA), or None if Direct2D is not available.
pub fn render_glyph(glyph: &str, canvas: u32, font_size: f32) -> Option<Bitmap> {
    if glyph.is_empty() || canvas == 0 {
        return None;
    }
    FACTORIES.with(|f| {
        let f = f.as_ref()?;
        unsafe {
            let bitmap = f.wic.CreateBitmap(canvas, canvas, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad).ok()?;
            let target = f.d2d.CreateWicBitmapRenderTarget(&bitmap, &D2D1_RENDER_TARGET_PROPERTIES::default()).ok()?;
            let white = D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
            let brush = target.CreateSolidColorBrush(&white, None).ok()?;
            let format = f.dwrite.CreateTextFormat(w!("Segoe UI Emoji"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, font_size, w!("en-us")).ok()?;
            let text: Vec<u16> = glyph.encode_utf16().collect();
            let layout = f.dwrite.CreateTextLayout(&text, &format, canvas as f32, canvas as f32).ok()?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            target.BeginDraw();
            target.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
            target.DrawTextLayout(windows_numerics::Vector2 { X: 0.0, Y: 0.0 }, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
            target.EndDraw(None, None).ok()?;
            let stride = canvas * 4;
            let mut px = vec![0u8; stride as usize * canvas as usize];
            bitmap.CopyPixels(std::ptr::null(), stride, &mut px).ok()?;
            Bitmap::from_bgra(canvas, canvas, px)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_emoji_draws_in_colour() {
        let Some(b) = render_glyph("\u{1F600}", 96, 63.0) else { return };
        let px: Vec<[u8; 4]> = (0..96).flat_map(|y| (0..96).map(move |x| (x, y))).map(|(x, y)| b.pixel(x, y)).collect();
        let visible = px.iter().filter(|p| p[3] > 0).count();
        assert!(visible > 500, "{visible} visible pixels");
        // The grinning face is yellow: red and green well above blue.
        assert!(px.iter().any(|p| p[3] == 255 && p[2] > 200 && p[1] > 150 && p[0] < 100), "has yellow");
    }
}
