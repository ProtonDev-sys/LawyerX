//! The screen recorder's camera overlay (ShareX.ScreenRecordingLib/Video/CameraCapture and
//! CameraOverlay): a camera read through Media Foundation on its own thread, its newest frame
//! kept as BGRA, and drawn into each recorded frame with Direct2D, as a rectangle or a circle
//! in a corner.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use windows::core::{Interface, GUID};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_MULTITHREADED};

/// What the recording asks of the camera (RecordingOptions' Camera* fields).
#[derive(Clone, Debug, PartialEq)]
pub struct CameraOptions {
    /// The camera's symbolic link (`cameras`), or None for the first one.
    pub device: Option<String>,
    /// The capture size asked for (640x480, 1280x720 or 1920x1080).
    pub size: (u32, u32),
    pub fps: u32,
    /// TopLeft 0, TopRight 1, BottomLeft 2, BottomRight 3.
    pub corner: u8,
    pub circle: bool,
    /// Width of the overlay as a share of the recording's width, 5..50.
    pub width_percent: u32,
    pub margin: u32,
}

/// CameraCaptureDevices.GetCameras: (symbolic link, name) of each camera.
pub fn cameras() -> Vec<(String, String)> {
    let mut out = Vec::new();
    unsafe {
        let inited = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let _ = MFStartup(MF_VERSION, MFSTARTUP_LITE);
        for a in enumerate() {
            if let (Some(link), Some(name)) = (string(&a, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK), string(&a, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME)) {
                out.push((link, name));
            }
        }
        let _ = MFShutdown();
        if inited {
            CoUninitialize();
        }
    }
    out
}

unsafe fn enumerate() -> Vec<IMFActivate> {
    let mut attrs = None;
    if MFCreateAttributes(&mut attrs, 1).is_err() {
        return Vec::new();
    }
    let Some(attrs) = attrs else { return Vec::new() };
    if attrs.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID).is_err() {
        return Vec::new();
    }
    let mut list: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count = 0u32;
    if MFEnumDeviceSources(&attrs, &mut list, &mut count).is_err() || list.is_null() {
        return Vec::new();
    }
    let items: Vec<IMFActivate> = (0..count as usize).filter_map(|i| (*list.add(i)).take()).collect();
    CoTaskMemFree(Some(list as *const _));
    items
}

unsafe fn string(a: &IMFActivate, key: &GUID) -> Option<String> {
    let mut p = windows::core::PWSTR::null();
    let mut len = 0u32;
    a.GetAllocatedString(key, &mut p, &mut len).ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const _));
    s
}

/// One camera frame, top-down BGRA.
#[derive(Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// A running camera: the newest frame, replaced as new ones arrive.
pub struct Camera {
    pub latest: Arc<Mutex<Option<Arc<Frame>>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Camera {
    /// Opens the camera and starts reading; fails with a message safe to show.
    pub fn start(o: &CameraOptions) -> Result<Camera, String> {
        let latest = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
        let (l2, s2, o2) = (latest.clone(), stop.clone(), o.clone());
        let thread = std::thread::Builder::new()
            .name("lx-record-camera".into())
            .spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let _ = MFStartup(MF_VERSION, MFSTARTUP_LITE);
                match open_reader(&o2) {
                    Ok((reader, w, h, stride)) => {
                        let _ = ready_tx.send(Ok(()));
                        read_frames(&reader, w, h, stride, &l2, &s2);
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                    }
                }
                let _ = MFShutdown();
                CoUninitialize();
            })
            .map_err(|e| e.to_string())?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Camera { latest, stop, thread: Some(thread) }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => Err("the camera thread ended".into()),
        }
    }

    pub fn frame(&self) -> Option<Arc<Frame>> {
        self.latest.lock().ok().and_then(|f| f.clone())
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The source reader on the chosen camera, set to the mode nearest the asked size and rate
/// (CameraCapture.ConfigureFormat's score), converted to RGB32. Returns it with the frame
/// size and stride.
unsafe fn open_reader(o: &CameraOptions) -> Result<(IMFSourceReader, u32, u32, i32), String> {
    let devices = enumerate();
    let chosen = devices.iter().find(|a| match &o.device {
        Some(id) if !id.is_empty() => string(a, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK).is_some_and(|l| l.eq_ignore_ascii_case(id)),
        _ => true,
    });
    let Some(chosen) = chosen else {
        return Err(if o.device.as_deref().is_some_and(|d| !d.is_empty()) {
            "The selected camera is unavailable. Select another camera or turn off the camera overlay.".into()
        } else {
            "No camera is available. Connect a camera or turn off the camera overlay.".into()
        });
    };
    let fail = |_| "Windows could not initialize the camera. Check camera permissions, whether another application is using it, and the selected capture mode.".to_string();
    let source: IMFMediaSource = chosen.ActivateObject().map_err(fail)?;
    let mut attrs = None;
    MFCreateAttributes(&mut attrs, 2).map_err(fail)?;
    let attrs = attrs.ok_or("no attributes")?;
    // Media Foundation decodes and converts to RGB32 itself.
    attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).map_err(fail)?;
    let reader = MFCreateSourceReaderFromMediaSource(&source, &attrs).map_err(fail)?;
    let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    // The native modes, scored as ShareX scores them.
    let (rw, rh) = (o.size.0 as f64, o.size.1 as f64);
    let fps_want = o.fps.max(1) as f64;
    let mut best: Option<(f64, u64, u64)> = None;
    for i in 0..512 {
        let Ok(t) = reader.GetNativeMediaType(stream, i) else { break };
        let (Ok(size), Ok(rate)) = (t.GetUINT64(&MF_MT_FRAME_SIZE), t.GetUINT64(&MF_MT_FRAME_RATE)) else { continue };
        let (w, h) = ((size >> 32) as f64, (size as u32) as f64);
        if w < 2.0 || h < 2.0 || w > 4096.0 || h > 4096.0 {
            continue;
        }
        let fps = (rate >> 32) as f64 / ((rate as u32).max(1)) as f64;
        let score = ((w * h) / (rw * rh)).ln().abs() * 2.0 + (w / h - rw / rh).abs() + (fps - fps_want).abs() / fps_want + if fps > fps_want { 1.0 } else { 0.0 };
        if best.is_none_or(|b| score < b.0) {
            best = Some((score, size, rate));
        }
    }
    let (_, size, rate) = best.ok_or("The camera did not provide a supported capture mode.")?;
    let out = MFCreateMediaType().map_err(fail)?;
    out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(fail)?;
    out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(fail)?;
    out.SetUINT64(&MF_MT_FRAME_SIZE, size).map_err(fail)?;
    out.SetUINT64(&MF_MT_FRAME_RATE, rate).map_err(fail)?;
    reader.SetCurrentMediaType(stream, None, &out).map_err(|_| "The camera did not provide a supported capture mode.".to_string())?;
    let _ = reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
    reader.SetStreamSelection(stream, true).map_err(fail)?;
    let (w, h) = ((size >> 32) as u32, size as u32);
    let current = reader.GetCurrentMediaType(stream).map_err(fail)?;
    let stride = current.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|s| s as i32).unwrap_or(w as i32 * 4);
    Ok((reader, w, h, stride))
}

unsafe fn read_frames(reader: &IMFSourceReader, w: u32, h: u32, stride: i32, latest: &Mutex<Option<Arc<Frame>>>, stop: &AtomicBool) {
    let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    let row = w as usize * 4;
    while !stop.load(Ordering::SeqCst) {
        let mut flags = 0u32;
        let mut sample = None;
        if reader.ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut sample)).is_err() {
            break;
        }
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 || flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
            break;
        }
        let Some(sample) = sample else { continue };
        let Ok(buffer) = sample.ConvertToContiguousBuffer() else { continue };
        let mut bgra = vec![0u8; row * h as usize];
        let copied = if let Ok(b2) = buffer.cast::<IMF2DBuffer>() {
            let mut scan = std::ptr::null_mut();
            let mut pitch = 0i32;
            if b2.Lock2D(&mut scan, &mut pitch).is_ok() {
                for y in 0..h as usize {
                    std::ptr::copy_nonoverlapping(scan.offset(y as isize * pitch as isize), bgra.as_mut_ptr().add(y * row), row);
                }
                let _ = b2.Unlock2D();
                true
            } else {
                false
            }
        } else {
            false
        };
        if !copied {
            let mut p = std::ptr::null_mut();
            let mut len = 0u32;
            if buffer.Lock(&mut p, None, Some(&mut len)).is_err() {
                continue;
            }
            // A negative default stride is a bottom-up image.
            for y in 0..h as usize {
                let src_row = if stride < 0 { h as usize - 1 - y } else { y };
                let at = src_row * stride.unsigned_abs() as usize;
                if at + row <= len as usize {
                    std::ptr::copy_nonoverlapping(p.add(at), bgra.as_mut_ptr().add(y * row), row);
                }
            }
            let _ = buffer.Unlock();
        }
        // RGB32 has no alpha: opaque.
        for px in bgra.chunks_exact_mut(4) {
            px[3] = 255;
        }
        if let Ok(mut l) = latest.lock() {
            *l = Some(Arc::new(Frame { width: w, height: h, bgra }));
        }
    }
}

/// CameraOverlay.GetBounds: where the overlay goes in a `width` x `height` recording, and the
/// part of the camera image it shows (a centred square for a circle).
pub fn bounds(o: &CameraOptions, cam: (u32, u32), width: u32, height: u32) -> (lx_core::Rect, lx_core::Rect) {
    let (w, h) = (width as i32, height as i32);
    let margin = (o.margin as i32).min(0.max(w.min(h) / 2 - 1));
    let (aw, ah) = (w - margin * 2, h - margin * 2);
    let mut tw = (w * o.width_percent as i32 / 100).clamp(2, aw.max(2));
    let mut th = if o.circle { tw } else { ((tw as i64 * cam.1 as i64) / cam.0.max(1) as i64).max(2) as i32 };
    if th > ah {
        th = ah.max(2);
        tw = if o.circle { th } else { ((th as i64 * cam.0 as i64) / cam.1.max(1) as i64).max(2) as i32 };
    }
    let x = if matches!(o.corner, 1 | 3) { w - margin - tw } else { margin };
    let y = if matches!(o.corner, 2 | 3) { h - margin - th } else { margin };
    let src = if o.circle {
        let side = cam.0.min(cam.1) as i32;
        lx_core::Rect::new((cam.0 as i32 - side) / 2, (cam.1 as i32 - side) / 2, side, side)
    } else {
        lx_core::Rect::new(0, 0, cam.0 as i32, cam.1 as i32)
    };
    (lx_core::Rect::new(x, y, tw, th), src)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overlay_sits_in_its_corner_at_its_share_of_the_width() {
        let o = CameraOptions { device: None, size: (1280, 720), fps: 30, corner: 3, circle: false, width_percent: 20, margin: 20 };
        let (r, src) = bounds(&o, (1280, 720), 1920, 1080);
        assert_eq!((r.w, r.h), (384, 216));
        assert_eq!((r.x, r.y), (1920 - 20 - 384, 1080 - 20 - 216));
        assert_eq!((src.w, src.h), (1280, 720));
        let c = CameraOptions { corner: 0, circle: true, ..o };
        let (r, src) = bounds(&c, (1280, 720), 1920, 1080);
        assert_eq!((r.x, r.y, r.w, r.h), (20, 20, 384, 384));
        assert_eq!((src.x, src.y, src.w, src.h), (280, 0, 720, 720));
    }
}

/// Draws the camera into a recording's frame texture with Direct2D (the texture must be a
/// BGRA render target on a device created with BGRA support).
pub struct Overlay {
    target: windows::Win32::Graphics::Direct2D::ID2D1RenderTarget,
    bitmap: Option<(windows::Win32::Graphics::Direct2D::ID2D1Bitmap, u32, u32)>,
    options: CameraOptions,
    size: (u32, u32),
}

impl Overlay {
    pub fn new(texture: &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D, width: u32, height: u32, options: CameraOptions) -> Result<Overlay, String> {
        use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
        use windows::Win32::Graphics::Direct2D::*;
        use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
        use windows::Win32::Graphics::Dxgi::IDXGISurface;
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).map_err(|e| format!("Direct2D: {e}"))?;
            let surface: IDXGISurface = texture.cast().map_err(|e| format!("Direct2D surface: {e}"))?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let target = factory.CreateDxgiSurfaceRenderTarget(&surface, &props).map_err(|e| format!("Direct2D target: {e}"))?;
            target.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            Ok(Overlay { target, bitmap: None, options, size: (width, height) })
        }
    }

    /// Draws `frame` in its corner. A new frame is uploaded; the last one is drawn again
    /// when there is none newer.
    pub fn draw(&mut self, frame: Option<&Frame>) {
        use windows::Win32::Graphics::Direct2D::Common::*;
        use windows::Win32::Graphics::Direct2D::*;
        use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
        unsafe {
            if let Some(f) = frame {
                let same = self.bitmap.as_ref().is_some_and(|(_, w, h)| (*w, *h) == (f.width, f.height));
                if !same {
                    let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
                    self.bitmap = self.target.CreateBitmap(D2D_SIZE_U { width: f.width, height: f.height }, Some(f.bgra.as_ptr() as *const _), f.width * 4, &props).ok().map(|b| (b, f.width, f.height));
                } else if let Some((b, _, _)) = &self.bitmap {
                    let _ = b.CopyFromMemory(None, f.bgra.as_ptr() as *const _, f.width * 4);
                }
            }
            let Some((bitmap, cw, ch)) = &self.bitmap else { return };
            let (dst, src) = bounds(&self.options, (*cw, *ch), self.size.0, self.size.1);
            let d = D2D_RECT_F { left: dst.x as f32, top: dst.y as f32, right: dst.right() as f32, bottom: dst.bottom() as f32 };
            let s = D2D_RECT_F { left: src.x as f32, top: src.y as f32, right: src.right() as f32, bottom: src.bottom() as f32 };
            self.target.BeginDraw();
            if self.options.circle {
                // CameraCircleShader: the centred square, through a round mask.
                let (kx, ky) = (dst.w as f32 / src.w.max(1) as f32, dst.h as f32 / src.h.max(1) as f32);
                let brush_props = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
                if let Ok(brush) = self.target.CreateBitmapBrush(bitmap, Some(&brush_props), None) {
                    let m = windows_numerics::Matrix3x2 { M11: kx, M12: 0.0, M21: 0.0, M22: ky, M31: dst.x as f32 - src.x as f32 * kx, M32: dst.y as f32 - src.y as f32 * ky };
                    brush.SetTransform(&m);
                    let e = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: (d.left + d.right) / 2.0, Y: (d.top + d.bottom) / 2.0 }, radiusX: dst.w as f32 / 2.0, radiusY: dst.h as f32 / 2.0 };
                    self.target.FillEllipse(&e, &brush);
                }
            } else {
                self.target.DrawBitmap(bitmap, Some(&d), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&s));
            }
            let _ = self.target.EndDraw(None, None);
        }
    }
}

#[cfg(test)]
mod overlay_tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;

    #[test]
    fn the_camera_is_drawn_round_in_its_corner() {
        unsafe {
            let (mut dev, mut ctx) = (None, None);
            if D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx)).is_err() {
                return;
            }
            let (dev, ctx) = (dev.unwrap(), ctx.unwrap());
            let desc = D3D11_TEXTURE2D_DESC { Width: 200, Height: 100, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, CPUAccessFlags: 0, MiscFlags: 0 };
            let mut tex = None;
            dev.CreateTexture2D(&desc, None, Some(&mut tex)).unwrap();
            let tex = tex.unwrap();
            let o = CameraOptions { device: None, size: (640, 480), fps: 30, corner: 3, circle: true, width_percent: 40, margin: 10 };
            let mut ov = Overlay::new(&tex, 200, 100, o).unwrap();
            let frame = Frame { width: 64, height: 48, bgra: [0u8, 0, 255, 255].repeat(64 * 48) };
            ov.draw(Some(&frame));
            let staging_desc = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..desc };
            let mut st = None;
            dev.CreateTexture2D(&staging_desc, None, Some(&mut st)).unwrap();
            let st = st.unwrap();
            ctx.CopyResource(&st, &tex);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut m)).unwrap();
            let px = |x: usize, y: usize| std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize + x * 4), 4).to_vec();
            // 40% of 200 = 80 wide, a circle 80 x 80 would not fit 100 - 20: 80 high fits.
            let (cx, cy) = (200 - 10 - 40, 100 - 10 - 40);
            let centre = px(cx, cy);
            let corner = px(200 - 10 - 79, 100 - 10 - 79);
            let outside = px(5, 5);
            ctx.Unmap(&st, 0);
            assert_eq!(&centre[..3], &[0, 0, 255], "red in the middle of the circle");
            assert_eq!(corner[2], 0, "the square's corner is outside the circle");
            assert_eq!(outside, vec![0, 0, 0, 0], "the rest is untouched");
        }
    }
}
