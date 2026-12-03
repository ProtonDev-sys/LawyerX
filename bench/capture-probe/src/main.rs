//! capture-probe: times every plausible Windows capture path on the machine it runs on.
//!
//! Nothing here is product code. It exists so the capture architecture is chosen from
//! numbers instead of from memory. Output is plain text, one measurement per line.
// Byte-wise pixel loops read better as chunks_exact(4) than as_chunks; and a few worker
// entry points genuinely take many independent values.
#![allow(clippy::chunks_exact_to_as_chunks, clippy::too_many_arguments)]

#[cfg(not(windows))]
fn main() {
    eprintln!("capture-probe only measures Windows capture paths");
}

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    win::run()
}

#[cfg(windows)]
mod win {
    use std::time::{Duration, Instant};
    use windows::core::{Interface, Result};
    use windows::Foundation::TypedEventHandler;
    use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
    use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
    use windows::Graphics::DirectX::DirectXPixelFormat;
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Direct3D::*;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Dxgi::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::WinRT::Direct3D11::CreateDirect3D11DeviceFromDXGIDevice;
    use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
    use windows::Win32::UI::HiDpi::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    fn ms(t: Instant) -> f64 {
        t.elapsed().as_secs_f64() * 1000.0
    }

    struct Stats {
        v: Vec<f64>,
    }
    impl Stats {
        fn new() -> Self {
            Self { v: Vec::new() }
        }
        fn push(&mut self, x: f64) {
            self.v.push(x)
        }
        fn line(&mut self, label: &str) {
            if self.v.is_empty() {
                println!("  {label:<52} (no samples)");
                return;
            }
            self.v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let n = self.v.len();
            let med = self.v[n / 2];
            let p95 = self.v[((n as f64 * 0.95) as usize).min(n - 1)];
            println!(
                "  {label:<52} min {:>7.2}  med {:>7.2}  p95 {:>7.2}  max {:>7.2} ms  (n={n})",
                self.v[0],
                med,
                p95,
                self.v[n - 1]
            );
        }
    }

    struct Out {
        adapter: IDXGIAdapter1,
        adapter_name: String,
        output: IDXGIOutput1,
        name: String,
        rect: RECT,
        hmon: HMONITOR,
    }

    fn wstr(w: &[u16]) -> String {
        let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
        String::from_utf16_lossy(&w[..end])
    }

    fn enumerate() -> Result<Vec<Out>> {
        let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1()? };
        let mut outs = Vec::new();
        let mut ai = 0;
        while let Ok(adapter) = unsafe { factory.EnumAdapters1(ai) } {
            ai += 1;
            let ad = unsafe { adapter.GetDesc1()? };
            let adapter_name = wstr(&ad.Description);
            let mut oi = 0;
            let mut count = 0;
            while let Ok(output) = unsafe { adapter.EnumOutputs(oi) } {
                oi += 1;
                count += 1;
                let od = unsafe { output.GetDesc()? };
                let mut hdr = String::from("colorspace n/a");
                if let Ok(o6) = output.cast::<IDXGIOutput6>() {
                    if let Ok(d1) = unsafe { o6.GetDesc1() } {
                        hdr = format!(
                            "bits {} colorspace {} maxlum {:.0}",
                            d1.BitsPerColor, d1.ColorSpace.0, d1.MaxLuminance
                        );
                    }
                }
                let r = od.DesktopCoordinates;
                let mut dx = 0u32;
                let mut dy = 0u32;
                unsafe {
                    let _ = GetDpiForMonitor(od.Monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                }
                println!(
                    "  output {} on [{}]  {}x{} at ({},{})  dpi {}  rot {}  {}",
                    wstr(&od.DeviceName),
                    adapter_name,
                    r.right - r.left,
                    r.bottom - r.top,
                    r.left,
                    r.top,
                    dx,
                    od.Rotation.0,
                    hdr
                );
                outs.push(Out {
                    adapter: adapter.clone(),
                    adapter_name: adapter_name.clone(),
                    output: output.cast()?,
                    name: wstr(&od.DeviceName),
                    rect: r,
                    hmon: od.Monitor,
                });
            }
            println!(
                "  adapter [{}] flags {:#x} outputs {}",
                adapter_name, ad.Flags, count
            );
        }
        Ok(outs)
    }

    fn device_for(adapter: &IDXGIAdapter1) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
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
        Ok((device.unwrap(), ctx.unwrap()))
    }

    fn staging(device: &ID3D11Device, w: u32, h: u32, fmt: DXGI_FORMAT) -> Result<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: fmt,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut tex = None;
        unsafe { device.CreateTexture2D(&desc, None, Some(&mut tex))? };
        Ok(tex.unwrap())
    }

    /// Copies a mapped staging texture into a tightly packed Vec. Returns bytes copied.
    fn read_staging(ctx: &ID3D11DeviceContext, tex: &ID3D11Texture2D, w: u32, h: u32, dst: &mut Vec<u8>) -> Result<usize> {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            ctx.Map(tex, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let row = (w * 4) as usize;
            dst.resize(row * h as usize, 0);
            let src = mapped.pData as *const u8;
            for y in 0..h as usize {
                std::ptr::copy_nonoverlapping(
                    src.add(y * mapped.RowPitch as usize),
                    dst.as_mut_ptr().add(y * row),
                    row,
                );
            }
            ctx.Unmap(tex, 0);
        }
        Ok(dst.len())
    }

    fn bench_gdi(outs: &[Out]) {
        println!("\n== GDI BitBlt ==");
        unsafe {
            let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            println!("  virtual desktop {vw}x{vh} at ({vx},{vy}) = {:.1} MB BGRA", (vw * vh * 4) as f64 / 1e6);
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(Some(screen));
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = vw;
            bi.bmiHeader.biHeight = -vh;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            let mut bits = std::ptr::null_mut();
            let dib = CreateDIBSection(Some(mem), &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            let old = SelectObject(mem, dib.into());

            let mut all = Stats::new();
            let mut all_layered = Stats::new();
            for i in 0..22 {
                let t = Instant::now();
                let _ = BitBlt(mem, 0, 0, vw, vh, Some(screen), vx, vy, SRCCOPY);
                let _ = GdiFlush();
                if i >= 2 {
                    all.push(ms(t));
                }
                let t = Instant::now();
                let _ = BitBlt(mem, 0, 0, vw, vh, Some(screen), vx, vy, SRCCOPY | CAPTUREBLT);
                let _ = GdiFlush();
                if i >= 2 {
                    all_layered.push(ms(t));
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            all.line("all monitors, one BitBlt (SRCCOPY)");
            all_layered.line("all monitors, one BitBlt (SRCCOPY|CAPTUREBLT)");

            for o in outs {
                let (w, h) = (o.rect.right - o.rect.left, o.rect.bottom - o.rect.top);
                let mut s = Stats::new();
                for i in 0..22 {
                    let t = Instant::now();
                    let _ = BitBlt(mem, 0, 0, w, h, Some(screen), o.rect.left, o.rect.top, SRCCOPY | CAPTUREBLT);
                    let _ = GdiFlush();
                    if i >= 2 {
                        s.push(ms(t));
                    }
                    std::thread::sleep(Duration::from_millis(15));
                }
                s.line(&format!("{} alone ({}x{})", o.name, w, h));
            }
            SelectObject(mem, old);
            let _ = DeleteObject(dib.into());
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
        }
    }

    fn bench_dd(outs: &[Out]) -> Result<()> {
        println!("\n== DXGI Desktop Duplication ==");
        // Device creation per distinct adapter.
        let mut devices: Vec<(String, ID3D11Device, ID3D11DeviceContext)> = Vec::new();
        for o in outs {
            if devices.iter().any(|d| d.0 == o.adapter_name) {
                continue;
            }
            let t = Instant::now();
            let (d, c) = device_for(&o.adapter)?;
            println!("  D3D11CreateDevice [{}]                         {:>7.2} ms", o.adapter_name, ms(t));
            let t = Instant::now();
            let (d2, _c2) = device_for(&o.adapter)?;
            println!("  D3D11CreateDevice [{}] (second time)           {:>7.2} ms", o.adapter_name, ms(t));
            drop(d2);
            devices.push((o.adapter_name.clone(), d, c));
        }

        let mut buf = Vec::new();
        // Cold path: create the duplication and take the first frame, repeatedly.
        for o in outs {
            let (_, device, _) = devices.iter().find(|d| d.0 == o.adapter_name).unwrap();
            let (w, h) = ((o.rect.right - o.rect.left) as u32, (o.rect.bottom - o.rect.top) as u32);
            let mut create = Stats::new();
            let mut first = Stats::new();
            let mut total = Stats::new();
            let mut fmt = DXGI_FORMAT_UNKNOWN;
            for _ in 0..15 {
                let t0 = Instant::now();
                let dup = match unsafe { o.output.DuplicateOutput(device) } {
                    Ok(d) => d,
                    Err(e) => {
                        println!("  {} DuplicateOutput failed: {e}", o.name);
                        break;
                    }
                };
                create.push(ms(t0));
                let t1 = Instant::now();
                let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
                let mut res = None;
                let r = unsafe { dup.AcquireNextFrame(1000, &mut info, &mut res) };
                first.push(ms(t1));
                total.push(ms(t0));
                if r.is_ok() {
                    let tex: ID3D11Texture2D = res.unwrap().cast()?;
                    let mut d = D3D11_TEXTURE2D_DESC::default();
                    unsafe { tex.GetDesc(&mut d) };
                    fmt = d.Format;
                    unsafe { dup.ReleaseFrame()? };
                }
                drop(dup);
                std::thread::sleep(Duration::from_millis(20));
            }
            println!("  -- {} [{}] {}x{} format {}", o.name, o.adapter_name, w, h, fmt.0);
            create.line("cold: DuplicateOutput");
            first.line("cold: first AcquireNextFrame");
            total.line("cold: DuplicateOutput + first frame");
        }

        // Warm path: keep every duplication alive, as a tray process could.
        println!("  -- warm (duplications kept alive)");
        let mut dups = Vec::new();
        for o in outs {
            let (_, device, _) = devices.iter().find(|d| d.0 == o.adapter_name).unwrap();
            dups.push(unsafe { o.output.DuplicateOutput(device)? });
        }
        // Drain the initial frame of each.
        for d in &dups {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut res = None;
            if unsafe { d.AcquireNextFrame(1000, &mut info, &mut res) }.is_ok() {
                unsafe { d.ReleaseFrame()? };
            }
        }
        let mut timeouts = 0;
        let mut got = 0;
        let mut acquire_all = Stats::new();
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(120));
            let t = Instant::now();
            for d in &dups {
                let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
                let mut res = None;
                match unsafe { d.AcquireNextFrame(0, &mut info, &mut res) } {
                    Ok(()) => {
                        got += 1;
                        unsafe { d.ReleaseFrame()? };
                    }
                    Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => timeouts += 1,
                    Err(e) => println!("  acquire error {e}"),
                }
            }
            acquire_all.push(ms(t));
        }
        acquire_all.line("warm: AcquireNextFrame(0) on all outputs");
        println!("  warm: frames returned {got}, timeouts (static screen) {timeouts}");

        // Readback cost: full frame and a typical region.
        for (o, dup) in outs.iter().zip(&dups) {
            let (_, device, ctx) = devices.iter().find(|d| d.0 == o.adapter_name).unwrap();
            let (w, h) = ((o.rect.right - o.rect.left) as u32, (o.rect.bottom - o.rect.top) as u32);
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut res = None;
            // The kept-alive duplication may time out on a static screen; that is itself a finding.
            let tex: Option<ID3D11Texture2D> = match unsafe { dup.AcquireNextFrame(50, &mut info, &mut res) } {
                Ok(()) => Some(res.unwrap().cast()?),
                Err(_) => None,
            };
            let Some(tex) = tex else {
                println!("  {} readback skipped: no new frame (static screen)", o.name);
                continue;
            };
            let mut d = D3D11_TEXTURE2D_DESC::default();
            unsafe { tex.GetDesc(&mut d) };
            if d.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
                println!("  {} format {} is not BGRA8; readback timing still shown", o.name, d.Format.0);
            }
            // GPU-side copy to a texture we own (what a frozen-frame overlay would sample from).
            let own_desc = D3D11_TEXTURE2D_DESC {
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
                ..d
            };
            let mut own = None;
            unsafe { device.CreateTexture2D(&own_desc, None, Some(&mut own))? };
            let own = own.unwrap();
            let t = Instant::now();
            unsafe {
                ctx.CopyResource(&own, &tex);
                ctx.Flush();
            }
            println!("  {} GPU copy to owned texture (submit)           {:>7.2} ms", o.name, ms(t));

            let full = staging(device, w, h, d.Format)?;
            let mut s_full = Stats::new();
            for _ in 0..10 {
                let t = Instant::now();
                unsafe { ctx.CopyResource(&full, &own) };
                read_staging(ctx, &full, w, h, &mut buf)?;
                s_full.push(ms(t));
            }
            s_full.line(&format!("{} full readback {}x{}", o.name, w, h));

            let (rw, rh) = (1280u32.min(w), 720u32.min(h));
            let region = staging(device, rw, rh, d.Format)?;
            let mut s_reg = Stats::new();
            for _ in 0..10 {
                let t = Instant::now();
                let bx = D3D11_BOX { left: 100, top: 100, front: 0, right: 100 + rw, bottom: 100 + rh, back: 1 };
                unsafe { ctx.CopySubresourceRegion(&region, 0, 0, 0, 0, &own, 0, Some(&bx)) };
                read_staging(ctx, &region, rw, rh, &mut buf)?;
                s_reg.push(ms(t));
            }
            s_reg.line(&format!("{} region readback {}x{}", o.name, rw, rh));
            unsafe { dup.ReleaseFrame()? };
        }
        Ok(())
    }

    fn bench_wgc(outs: &[Out]) -> Result<()> {
        println!("\n== Windows.Graphics.Capture ==");
        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        for o in outs {
            let (device, _ctx) = device_for(&o.adapter)?;
            let dxgi: IDXGIDevice = device.cast()?;
            let d3d: IDirect3DDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi)? }.cast()?;
            let mut setup = Stats::new();
            let mut first = Stats::new();
            let mut total = Stats::new();
            for _ in 0..10 {
                let t0 = Instant::now();
                let item: GraphicsCaptureItem = unsafe { interop.CreateForMonitor(o.hmon)? };
                let size = item.Size()?;
                let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
                    &d3d,
                    DirectXPixelFormat::B8G8R8A8UIntNormalized,
                    1,
                    size,
                )?;
                let (tx, rx) = std::sync::mpsc::channel::<Instant>();
                pool.FrameArrived(&TypedEventHandler::new(move |_, _| {
                    let _ = tx.send(Instant::now());
                    Ok(())
                }))?;
                let session = pool.CreateCaptureSession(&item)?;
                let _ = session.SetIsBorderRequired(false);
                let _ = session.SetIsCursorCaptureEnabled(false);
                setup.push(ms(t0));
                let t1 = Instant::now();
                session.StartCapture()?;
                match rx.recv_timeout(Duration::from_millis(2000)) {
                    Ok(at) => {
                        first.push((at - t1).as_secs_f64() * 1000.0);
                        total.push((at - t0).as_secs_f64() * 1000.0);
                    }
                    Err(_) => println!("  {} no frame within 2 s", o.name),
                }
                session.Close()?;
                pool.Close()?;
                std::thread::sleep(Duration::from_millis(30));
            }
            println!("  -- {} [{}]", o.name, o.adapter_name);
            setup.line("item + frame pool + session");
            first.line("StartCapture -> first frame");
            total.line("total cold one-shot");
        }
        Ok(())
    }

    /// Checks what a brand-new duplication actually delivers: is the first frame a real
    /// image, and if not, how long until one arrives?
    fn verify_first_frame(outs: &[Out]) -> Result<()> {
        println!("\n== First frame of a fresh duplication ==");
        let mut buf = Vec::new();
        for o in outs {
            let (device, ctx) = device_for(&o.adapter)?;
            let (w, h) = ((o.rect.right - o.rect.left) as u32, (o.rect.bottom - o.rect.top) as u32);
            let t0 = Instant::now();
            let dup = unsafe { o.output.DuplicateOutput(&device)? };
            for n in 0..4 {
                let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
                let mut res = None;
                let r = unsafe { dup.AcquireNextFrame(200, &mut info, &mut res) };
                let at = ms(t0);
                match r {
                    Ok(()) => {
                        let tex: ID3D11Texture2D = res.unwrap().cast()?;
                        let mut d = D3D11_TEXTURE2D_DESC::default();
                        unsafe { tex.GetDesc(&mut d) };
                        let st = staging(&device, w, h, d.Format)?;
                        unsafe { ctx.CopyResource(&st, &tex) };
                        read_staging(&ctx, &st, w, h, &mut buf)?;
                        let nonzero = buf.as_chunks::<4>().0.iter().step_by(997).filter(|p| p[0] != 0 || p[1] != 0 || p[2] != 0).count();
                        let sampled = buf.len() / 4 / 997;
                        println!(
                            "  {} acquire #{n} at {at:>6.2} ms: present_time {} accumulated {} -> {}/{} sampled pixels non-black",
                            o.name, info.LastPresentTime, info.AccumulatedFrames, nonzero, sampled
                        );
                        unsafe { dup.ReleaseFrame()? };
                    }
                    Err(e) => println!("  {} acquire #{n} at {at:>6.2} ms: {}", o.name, e.message()),
                }
            }
        }
        Ok(())
    }

    /// The honest cold number: time from "start duplicating every output" until every
    /// output has delivered a frame that really carries the desktop image
    /// (LastPresentTime != 0). The first frame of a new duplication can be empty.
    fn bench_dd_valid(outs: &[Out]) -> Result<()> {
        println!("\n== Desktop Duplication: time to a VALID frame (devices already created) ==");
        let mut devices: Vec<(String, ID3D11Device, ID3D11DeviceContext)> = Vec::new();
        for o in outs {
            if !devices.iter().any(|d| d.0 == o.adapter_name) {
                let (d, c) = device_for(&o.adapter)?;
                devices.push((o.adapter_name.clone(), d, c));
            }
        }
        let mut per: Vec<Stats> = outs.iter().map(|_| Stats::new()).collect();
        let mut all = Stats::new();
        let mut empties = vec![0u32; outs.len()];
        let mut timeouts = vec![0u32; outs.len()];
        for _ in 0..25 {
            std::thread::sleep(Duration::from_millis(60));
            let t0 = Instant::now();
            let mut dups = Vec::new();
            for o in outs {
                let (_, device, _) = devices.iter().find(|d| d.0 == o.adapter_name).unwrap();
                dups.push(unsafe { o.output.DuplicateOutput(device)? });
            }
            let mut done: Vec<Option<f64>> = vec![None; outs.len()];
            while done.iter().any(|d| d.is_none()) && t0.elapsed() < Duration::from_millis(250) {
                for (i, dup) in dups.iter().enumerate() {
                    if done[i].is_some() {
                        continue;
                    }
                    let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
                    let mut res = None;
                    if unsafe { dup.AcquireNextFrame(0, &mut info, &mut res) }.is_ok() {
                        if info.LastPresentTime != 0 {
                            done[i] = Some(ms(t0));
                        } else {
                            empties[i] += 1;
                        }
                        unsafe { dup.ReleaseFrame()? };
                    }
                }
                std::thread::yield_now();
            }
            for (i, d) in done.iter().enumerate() {
                match d {
                    Some(v) => per[i].push(*v),
                    None => timeouts[i] += 1,
                }
            }
            if done.iter().all(|d| d.is_some()) {
                all.push(done.iter().flatten().cloned().fold(0.0, f64::max));
            }
        }
        for (i, o) in outs.iter().enumerate() {
            per[i].line(&format!("{} valid frame", o.name));
            println!("    empty first frames seen: {}, never valid within 250 ms: {}", empties[i], timeouts[i]);
        }
        all.line("all outputs valid (run in parallel)");
        Ok(())
    }

    pub fn run() -> Result<()> {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        println!("== Displays ==");
        let outs = enumerate()?;
        let which = std::env::args().nth(1).unwrap_or_else(|| "all".into());
        if which == "all" || which == "verify" {
            if let Err(e) = verify_first_frame(&outs) {
                println!("  verify failed: {e}");
            }
        }
        if which == "all" || which == "valid" {
            if let Err(e) = bench_dd_valid(&outs) {
                println!("  valid-frame bench failed: {e}");
            }
        }
        if which == "all" || which == "gdi" {
            bench_gdi(&outs);
        }
        if which == "all" || which == "dd" {
            if let Err(e) = bench_dd(&outs) {
                println!("  desktop duplication failed: {e}");
            }
        }
        if which == "all" || which == "wgc" {
            if let Err(e) = bench_wgc(&outs) {
                println!("  WGC failed: {e}");
            }
        }
        Ok(())
    }
}
