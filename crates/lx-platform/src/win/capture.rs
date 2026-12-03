//! Monitor capture.
//!
//! Primary path: DXGI Desktop Duplication. The frame stays on the GPU, so the overlay
//! can show it without a single CPU copy, and only the region the user finally selects
//! is read back. Measured at about 1 ms per monitor against 26 ms for GDI BitBlt.
//!
//! The duplication object is created for each capture and dropped straight after. It
//! is cheap to create, and holding one would occupy one of the four duplication slots
//! Windows allows per session, which could lock out OBS or another capture tool.
//!
//! Fallback path: GDI BitBlt, used when duplication is unavailable (remote desktop,
//! some virtual display drivers) and for rotated monitors, where the duplicated surface
//! is not rotated but GDI coordinates are.

use super::gfx::{texture_from_bgra, Gfx, Output};
use crate::types::MonitorInfo;
use lx_core::{Bitmap, Rect};
use windows::core::{Interface, Result};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    DesktopDuplication,
    Gdi,
}

/// A frozen image of one monitor, held as a GPU texture.
pub struct Frame {
    pub monitor: MonitorInfo,
    pub device_index: usize,
    pub texture: ID3D11Texture2D,
    pub source: Source,
}

impl Frame {
    pub fn width(&self) -> u32 {
        self.monitor.rect.w as u32
    }

    pub fn height(&self) -> u32 {
        self.monitor.rect.h as u32
    }

    /// Reads back the part of the frame inside `local` (coordinates relative to the
    /// monitor's top-left). Only that region crosses from GPU to CPU.
    pub fn read(&self, gfx: &Gfx, local: Rect) -> Result<Bitmap> {
        let bounds = Rect::new(0, 0, self.monitor.rect.w, self.monitor.rect.h);
        let Some(r) = local.intersect(&bounds) else {
            return Ok(Bitmap::new(0, 0));
        };
        let dev = gfx.device(self.device_index);
        let desc = D3D11_TEXTURE2D_DESC {
            Width: r.w as u32,
            Height: r.h as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut staging = None;
        unsafe { dev.device.CreateTexture2D(&desc, None, Some(&mut staging))? };
        let staging = staging.unwrap();
        let src_box = D3D11_BOX {
            left: r.x as u32,
            top: r.y as u32,
            front: 0,
            right: r.right() as u32,
            bottom: r.bottom() as u32,
            back: 1,
        };
        let mut out = Bitmap::new(r.w as u32, r.h as u32);
        unsafe {
            dev.ctx.CopySubresourceRegion(&staging, 0, 0, 0, 0, &self.texture, 0, Some(&src_box));
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            dev.ctx.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let row = r.w as usize * 4;
            let src = mapped.pData as *const u8;
            let dst = out.bgra_mut();
            for y in 0..r.h as usize {
                std::ptr::copy_nonoverlapping(src.add(y * mapped.RowPitch as usize), dst.as_mut_ptr().add(y * row), row);
            }
            dev.ctx.Unmap(&staging, 0);
        }
        // Duplication does not promise a meaningful alpha channel; screens are opaque.
        out.make_opaque();
        Ok(out)
    }
}

/// Captures a screen rectangle with GDI. Works everywhere a desktop exists.
pub fn gdi_capture(rect: Rect) -> Option<Bitmap> {
    if rect.is_empty() {
        return None;
    }
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let mem = CreateCompatibleDC(Some(screen));
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = rect.w;
        bi.bmiHeader.biHeight = -rect.h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut bits = std::ptr::null_mut();
        let result = match CreateDIBSection(Some(mem), &bi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(dib) if !bits.is_null() => {
                let old = SelectObject(mem, dib.into());
                let ok = BitBlt(mem, 0, 0, rect.w, rect.h, Some(screen), rect.x, rect.y, SRCCOPY | CAPTUREBLT).is_ok();
                let _ = GdiFlush();
                let out = if ok {
                    let len = rect.w as usize * rect.h as usize * 4;
                    let data = std::slice::from_raw_parts(bits as *const u8, len).to_vec();
                    Bitmap::from_bgra(rect.w as u32, rect.h as u32, data).map(|mut b| {
                        b.make_opaque();
                        b
                    })
                } else {
                    None
                };
                SelectObject(mem, old);
                let _ = DeleteObject(dib.into());
                out
            }
            _ => None,
        };
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        result
    }
}

fn gdi_frame(gfx: &Gfx, out: &Output) -> Option<Frame> {
    let bitmap = gdi_capture(out.info.rect)?;
    let dev = gfx.device(out.device_index);
    let texture = texture_from_bgra(&dev.device, bitmap.width(), bitmap.height(), bitmap.bgra()).ok()?;
    Some(Frame { monitor: out.info.clone(), device_index: out.device_index, texture, source: Source::Gdi })
}

enum Slot {
    /// Waiting for the compositor to deliver a frame that carries the desktop image.
    Waiting(IDXGIOutputDuplication),
    Done(Frame),
    /// Duplication is not usable for this output; GDI will be used.
    Fallback,
    Taken,
}

/// A capture of every monitor, in progress.
///
/// A new duplication's first frame is always empty (measured: 25 of 25 on the reference
/// machine); the real image arrives with the compositor's next pass, 6-38 ms later. So
/// all duplications are started together and polled together, which makes the total
/// wait the slowest monitor's, not the sum. Callers show each monitor as it arrives.
pub struct CaptureJob {
    slots: Vec<Slot>,
    started: std::time::Instant,
}

/// How long to wait for the compositor before falling back to GDI for a monitor.
const DUPLICATION_DEADLINE: std::time::Duration = std::time::Duration::from_millis(120);

impl CaptureJob {
    pub fn start(gfx: &mut Gfx) -> Self {
        Self::start_for(gfx, None)
    }

    /// Like `start`, but only monitors that overlap `area` are captured; the others
    /// are skipped at no cost. `None` means every monitor.
    pub fn start_for(gfx: &mut Gfx, area: Option<Rect>) -> Self {
        if let Err(e) = gfx.refresh_outputs() {
            log::error!("display enumeration failed: {e}");
        }
        let slots = gfx
            .outputs()
            .iter()
            .map(|out| {
                if area.map(|a| a.intersect(&out.info.rect).is_none()).unwrap_or(false) {
                    return Slot::Taken;
                }
                if out.rotation != DXGI_MODE_ROTATION_IDENTITY && out.rotation != DXGI_MODE_ROTATION_UNSPECIFIED {
                    return Slot::Fallback;
                }
                let dev = gfx.device(out.device_index);
                match unsafe { out.output.DuplicateOutput(&dev.device) } {
                    Ok(dup) => Slot::Waiting(dup),
                    Err(e) => {
                        log::warn!("{}: desktop duplication unavailable ({e}), using GDI", out.info.id);
                        Slot::Fallback
                    }
                }
            })
            .collect();
        Self { slots, started: std::time::Instant::now() }
    }

    pub fn pending(&self) -> bool {
        self.slots.iter().any(|s| matches!(s, Slot::Waiting(_) | Slot::Fallback | Slot::Done(_)))
    }

    /// Advances the capture and returns the frames that became ready, each with the
    /// index of its monitor in `gfx.outputs()`. Never blocks for more than a moment.
    pub fn poll(&mut self, gfx: &Gfx) -> Vec<(usize, Frame)> {
        let timed_out = self.started.elapsed() > DUPLICATION_DEADLINE;
        let mut ready = Vec::new();
        for (i, out) in gfx.outputs().iter().enumerate() {
            let Some(slot) = self.slots.get_mut(i) else { break };
            if let Slot::Waiting(dup) = slot {
                match try_take(gfx, out, dup) {
                    Ok(Some(frame)) => *slot = Slot::Done(frame),
                    Ok(None) if timed_out => {
                        log::warn!("{}: no frame from the compositor in {:?}, using GDI", out.info.id, DUPLICATION_DEADLINE);
                        *slot = Slot::Fallback;
                    }
                    Ok(None) => {}
                    Err(e) => {
                        log::warn!("{}: desktop duplication failed ({e}), using GDI", out.info.id);
                        *slot = Slot::Fallback;
                    }
                }
            }
            if matches!(slot, Slot::Fallback) {
                *slot = match gdi_frame(gfx, out) {
                    Some(f) => Slot::Done(f),
                    None => {
                        log::error!("{}: could not be captured", out.info.id);
                        Slot::Taken
                    }
                };
            }
            if matches!(slot, Slot::Done(_)) {
                if let Slot::Done(frame) = std::mem::replace(slot, Slot::Taken) {
                    ready.push((i, frame));
                }
            }
        }
        ready
    }
}

/// Takes the duplication's current frame if it carries a desktop image.
fn try_take(gfx: &Gfx, out: &Output, dup: &IDXGIOutputDuplication) -> Result<Option<Frame>> {
    let dev = gfx.device(out.device_index);
    let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
    let mut res = None;
    match unsafe { dup.AcquireNextFrame(0, &mut info, &mut res) } {
        Ok(()) => {}
        Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(None),
        Err(e) => return Err(e),
    }
    // LastPresentTime is zero for frames that only report pointer movement, and for the
    // empty frame every new duplication starts with.
    if info.LastPresentTime == 0 {
        unsafe { dup.ReleaseFrame()? };
        return Ok(None);
    }
    let src: ID3D11Texture2D = res.unwrap().cast()?;
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    unsafe { src.GetDesc(&mut desc) };
    if desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
        unsafe { dup.ReleaseFrame()? };
        return Err(windows::core::Error::new(windows::Win32::Foundation::E_FAIL, format!("unexpected surface format {}", desc.Format.0)));
    }
    let own_desc = D3D11_TEXTURE2D_DESC {
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
        MipLevels: 1,
        ArraySize: 1,
        ..desc
    };
    let mut own = None;
    unsafe {
        dev.device.CreateTexture2D(&own_desc, None, Some(&mut own))?;
        let own = own.unwrap();
        dev.ctx.CopyResource(&own, &src);
        // Submit the copy before the surface goes back to the compositor.
        dev.ctx.Flush();
        dup.ReleaseFrame()?;
        Ok(Some(Frame { monitor: out.info.clone(), device_index: out.device_index, texture: own, source: Source::DesktopDuplication }))
    }
}

/// Freezes every monitor and waits until all are captured. Frames are returned left to
/// right. Use `CaptureJob` directly to act on each monitor as soon as it is ready.
pub fn capture_all(gfx: &mut Gfx) -> Vec<Frame> {
    capture_area(gfx, None)
}

/// Captures the monitors that overlap `area` (all of them for `None`).
pub fn capture_area(gfx: &mut Gfx, area: Option<Rect>) -> Vec<Frame> {
    let mut job = CaptureJob::start_for(gfx, area);
    let mut frames: Vec<(usize, Frame)> = Vec::new();
    while job.pending() {
        frames.extend(job.poll(gfx));
        if job.pending() {
            std::thread::yield_now();
        }
    }
    frames.sort_by_key(|(i, _)| *i);
    frames.into_iter().map(|(_, f)| f).collect()
}
/// Builds one bitmap for `area` (virtual-desktop coordinates) out of the frames it
/// touches. Parts of `area` that lie on no monitor stay transparent black.
pub fn compose(gfx: &Gfx, frames: &[&Frame], area: Rect) -> Result<Bitmap> {
    if area.is_empty() {
        return Ok(Bitmap::new(0, 0));
    }
    // Fast path: the whole area is on one monitor, so the readback is the result.
    if let Some(f) = frames.iter().find(|f| f.monitor.rect.contains_rect(&area)) {
        return f.read(gfx, area.translate(-f.monitor.rect.x, -f.monitor.rect.y));
    }
    let mut out = Bitmap::new(area.w as u32, area.h as u32);
    for f in frames {
        if let Some(part) = area.intersect(&f.monitor.rect) {
            let piece = f.read(gfx, part.translate(-f.monitor.rect.x, -f.monitor.rect.y))?;
            out.blit(&piece, part.x - area.x, part.y - area.y);
        }
    }
    Ok(out)
}
