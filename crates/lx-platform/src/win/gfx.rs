//! Direct3D 11 devices and display enumeration.
//!
//! Measured on the reference machine (docs/benchmarks.md): creating a D3D11 device costs
//! 57-99 ms, while duplicating an output on an existing device costs about 1 ms. So the
//! devices are created once at startup and kept; duplications are created per capture.

use crate::types::MonitorInfo;
use lx_core::Rect;
use windows::core::{Interface, Result};
use windows::Win32::Foundation::{HMODULE, LUID};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS, HMONITOR};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

pub struct Device {
    pub adapter: IDXGIAdapter1,
    pub device: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
    pub name: String,
    luid: LUID,
    /// Shaders that turn a rotated monitor's frame upright, made on first use.
    pub(crate) rotator: std::cell::OnceCell<Option<super::capture::Rotator>>,
    /// The HDR tone mapper for screenshots of HDR monitors, made on first use.
    pub(crate) tone_map: std::cell::OnceCell<Option<super::hdr::ToneMap>>,
}

/// One display output together with the device that can duplicate it.
pub struct Output {
    pub info: MonitorInfo,
    pub device_index: usize,
    pub output: IDXGIOutput1,
    pub hmonitor: HMONITOR,
    pub rotation: DXGI_MODE_ROTATION,
}

pub struct Gfx {
    factory: IDXGIFactory1,
    devices: Vec<Device>,
    outputs: Vec<Output>,
}

fn same_luid(a: LUID, b: LUID) -> bool {
    a.LowPart == b.LowPart && a.HighPart == b.HighPart
}

fn describe(output: &IDXGIOutput, od: &DXGI_OUTPUT_DESC) -> MonitorInfo {
    let r = od.DesktopCoordinates;
    let (mut dx, mut dy) = (96u32, 96u32);
    unsafe {
        let _ = GetDpiForMonitor(od.Monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    }
    let mut hdr = false;
    if let Ok(o6) = output.cast::<IDXGIOutput6>() {
        if let Ok(d1) = unsafe { o6.GetDesc1() } {
            hdr = d1.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
        }
    }
    let mut dm = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
    let refresh_hz = unsafe {
        if EnumDisplaySettingsW(windows::core::PCWSTR(od.DeviceName.as_ptr()), ENUM_CURRENT_SETTINGS, &mut dm).as_bool() {
            dm.dmDisplayFrequency as f32
        } else {
            60.0
        }
    };
    MonitorInfo {
        id: super::from_wide(&od.DeviceName),
        rect: Rect::from_ltrb(r.left, r.top, r.right, r.bottom),
        scale: dx as f32 / 96.0,
        primary: r.left == 0 && r.top == 0,
        hdr,
        refresh_hz,
    }
}

/// LAWYERX_MONITORS=DISPLAY1,DISPLAY2 limits LawyerX to those displays. It exists so
/// development and tests can stay off a screen that is in use.
fn wanted(m: &MonitorInfo) -> bool {
    let Ok(only) = std::env::var("LAWYERX_MONITORS") else { return true };
    let list: Vec<&str> = only.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    list.is_empty() || list.iter().any(|w| m.id.ends_with(w))
}

/// Every monitor, left to right, without creating a graphics device: a device costs
/// 50-100 ms, listing a few. For one-shot tools such as `lx`.
pub fn list_monitors() -> Result<Vec<MonitorInfo>> {
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1()? };
    let mut list = Vec::new();
    let mut ai = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(ai) } {
        ai += 1;
        let mut oi = 0;
        while let Ok(output) = unsafe { adapter.EnumOutputs(oi) } {
            oi += 1;
            if let Ok(od) = unsafe { output.GetDesc() } {
                if od.AttachedToDesktop.as_bool() {
                    list.push(describe(&output, &od));
                }
            }
        }
    }
    list.retain(wanted);
    // Left to right, then top to bottom: a stable, human order.
    list.sort_by_key(|m| (m.rect.x, m.rect.y));
    Ok(list)
}

fn create_device(adapter: &IDXGIAdapter1) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let mut device = None;
    let mut ctx = None;
    unsafe {
        D3D11CreateDevice(
            adapter,
            D3D_DRIVER_TYPE_UNKNOWN,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut ctx),
        )?;
    }
    let device: ID3D11Device = device.unwrap();
    // Recording and OCR hand textures to other threads; make the immediate context safe.
    if let Ok(mt) = device.cast::<ID3D11Multithread>() {
        unsafe {
            let _ = mt.SetMultithreadProtected(true);
        }
    }
    Ok((device, ctx.unwrap()))
}

impl Gfx {
    pub fn new() -> Result<Self> {
        let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1()? };
        let mut gfx = Self { factory, devices: Vec::new(), outputs: Vec::new() };
        gfx.refresh_outputs()?;
        if gfx.devices.is_empty() {
            // No adapter has an output (remote session, headless). Still give the UI a device.
            let adapter = unsafe { gfx.factory.EnumAdapters1(0)? };
            gfx.device_for(&adapter)?;
        }
        Ok(gfx)
    }

    fn device_for(&mut self, adapter: &IDXGIAdapter1) -> Result<usize> {
        let desc = unsafe { adapter.GetDesc1()? };
        if let Some(i) = self.devices.iter().position(|d| same_luid(d.luid, desc.AdapterLuid)) {
            return Ok(i);
        }
        let (device, ctx) = create_device(adapter)?;
        self.devices.push(Device {
            adapter: adapter.clone(),
            device,
            ctx,
            name: super::from_wide(&desc.Description),
            luid: desc.AdapterLuid,
            rotator: Default::default(),
            tone_map: Default::default(),
        });
        Ok(self.devices.len() - 1)
    }

    /// Re-reads the display topology. Cheap when nothing changed; call it before a
    /// capture so that a monitor plugged in a second ago is included.
    pub fn refresh_outputs(&mut self) -> Result<()> {
        let stale = !unsafe { self.factory.IsCurrent() }.as_bool();
        if !stale && !self.outputs.is_empty() {
            return Ok(());
        }
        // If enumeration fails part-way, the next call must try again from scratch.
        self.outputs.clear();
        if stale {
            self.factory = unsafe { CreateDXGIFactory1()? };
        }
        let mut outputs = Vec::new();
        let mut ai = 0;
        while let Ok(adapter) = unsafe { self.factory.EnumAdapters1(ai) } {
            ai += 1;
            let mut oi = 0;
            while let Ok(output) = unsafe { adapter.EnumOutputs(oi) } {
                oi += 1;
                let Ok(od) = (unsafe { output.GetDesc() }) else { continue };
                if !od.AttachedToDesktop.as_bool() {
                    continue;
                }
                let device_index = self.device_for(&adapter)?;
                outputs.push(Output { info: describe(&output, &od), device_index, output: output.cast()?, hmonitor: od.Monitor, rotation: od.Rotation });
            }
        }
        outputs.retain(|o| wanted(&o.info));
        outputs.sort_by_key(|o| (o.info.rect.x, o.info.rect.y));
        self.outputs = outputs;
        Ok(())
    }

    /// Forces the next `refresh_outputs` to re-enumerate (call on display-change events).
    pub fn invalidate_outputs(&mut self) {
        self.outputs.clear();
    }

    pub fn outputs(&self) -> &[Output] {
        &self.outputs
    }

    pub fn monitors(&self) -> Vec<MonitorInfo> {
        self.outputs.iter().map(|o| o.info.clone()).collect()
    }

    pub fn devices(&self) -> &[Device] {
        &self.devices
    }

    pub fn device(&self, index: usize) -> &Device {
        &self.devices[index]
    }

    /// The device that drives the given monitor, falling back to the first device.
    pub fn device_index_for_monitor(&self, monitor_id: &str) -> usize {
        self.outputs.iter().find(|o| o.info.id == monitor_id).map(|o| o.device_index).unwrap_or(0)
    }

    /// Makes Direct3D actually free resources that were released. D3D11 defers
    /// destruction until the next flush, and a hidden window never presents, so without
    /// this a closed overlay would keep its frame textures (15 MB per monitor) alive.
    pub fn release_unused(&self) {
        for d in &self.devices {
            unsafe {
                d.ctx.ClearState();
                // Released resources are destroyed only once the GPU has finished with
                // them. Wait for that (briefly) so the trim below can return their memory.
                let mut query = None;
                let desc = D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 };
                if d.device.CreateQuery(&desc, Some(&mut query)).is_ok() {
                    if let Some(q) = query {
                        d.ctx.End(&q);
                        d.ctx.Flush();
                        let until = std::time::Instant::now() + std::time::Duration::from_millis(50);
                        let mut done = 0u32;
                        // Not-ready is a success code too; the query writes TRUE once the GPU is done.
                        while d.ctx.GetData(&q, Some(&mut done as *mut u32 as *mut _), 4, 0).is_ok() && done == 0 && std::time::Instant::now() < until {
                            std::thread::yield_now();
                        }
                    }
                }
                d.ctx.Flush();
                // The driver pools freed allocations for reuse and keeps them charged to
                // us. Trim hands them back: the right call for a tray app going idle.
                if let Ok(dxgi) = d.device.cast::<IDXGIDevice3>() {
                    dxgi.Trim();
                }
            }
        }
    }

    /// Bounding box of all monitors.
    pub fn virtual_desktop(&self) -> Rect {
        self.outputs.iter().fold(Rect::default(), |acc, o| acc.union(&o.info.rect))
    }
}

/// Creates a BGRA texture from CPU pixels, usable as a shader resource.
///
/// The pixels go through a temporary staging texture rather than as initial data.
/// Measured on the AMD driver: memory behind a texture created with initial data stays
/// charged to the process after the texture is released, even after a trim (about
/// 15-30 MB per full-screen image). The staging path's memory is returned by `Gfx::release_unused`.
pub fn texture_from_bgra(device: &ID3D11Device, width: u32, height: u32, bgra: &[u8]) -> Result<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let staging_desc = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32, ..desc };
    unsafe {
        let mut tex = None;
        device.CreateTexture2D(&desc, None, Some(&mut tex))?;
        let tex = tex.unwrap();
        let mut staging = None;
        device.CreateTexture2D(&staging_desc, None, Some(&mut staging))?;
        let staging = staging.unwrap();
        let ctx = device.GetImmediateContext()?;
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        ctx.Map(&staging, 0, D3D11_MAP_WRITE, 0, Some(&mut mapped))?;
        let row = width as usize * 4;
        for y in 0..height as usize {
            std::ptr::copy_nonoverlapping(bgra.as_ptr().add(y * row), (mapped.pData as *mut u8).add(y * mapped.RowPitch as usize), row);
        }
        ctx.Unmap(&staging, 0);
        ctx.CopyResource(&tex, &staging);
        Ok(tex)
    }
}