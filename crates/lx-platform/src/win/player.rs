//! Video playback with Media Foundation's media engine, as ShareX's WindowsMediaPlayer
//! (ShareX.Tools/Controls/Media/WindowsMediaPlayer.cs), for the video player and trimmer.
//!
//! The engine runs in frame-server mode on its own thread: it decodes (on the GPU when it can)
//! and plays the sound itself; each new frame is copied into a BGRA bitmap the window draws.
//! No window of its own is created.

use lx_core::Bitmap;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{implement, Interface, BSTR};
use windows::Win32::Foundation::{HANDLE, HMODULE, RECT};
use windows::Win32::Foundation::S_OK;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::SetEvent;

/// What the window sees of the engine.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// The file has opened and has a video stream (CanPlay).
    pub loaded: bool,
    pub duration: f64,
    pub position: f64,
    /// Playing (between the engine's Playing and Pause/Ended events).
    pub playing: bool,
    /// Native video size.
    pub width: u32,
    pub height: u32,
    pub error: Option<String>,
    /// The newest frame and its number (it changes when a new frame arrives).
    pub frame: Option<Arc<Bitmap>>,
    pub frame_serial: u64,
    /// A seek or frame step is being carried out by the engine.
    pub busy: bool,
    /// Seeks and steps asked for that the engine has not taken yet.
    pub queued: u32,
    /// Playback has been asked for (ShareX's IsPlaybackRequested): true from Play until Pause,
    /// a seek, a step or the end.
    pub play_requested: bool,
}

impl State {
    /// A seek or step is on its way: the position shown is the one asked for.
    pub fn seeking(&self) -> bool {
        self.busy || self.queued > 0
    }
}

enum Cmd {
    Play,
    Pause,
    Seek(f64),
    Step(bool),
    Volume(f64),
    Muted(bool),
    Quit,
}

/// A media engine playing one file. Dropping it shuts the engine down.
pub struct Player {
    tx: Sender<Cmd>,
    state: Arc<Mutex<State>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

#[implement(IMFMediaEngineNotify)]
struct Notify {
    tx: Mutex<Sender<(i32, u32)>>,
}

impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, param1: usize, param2: u32) -> windows::core::Result<()> {
        // Media Foundation holds its own lock here; only NOTIFYSTABLESTATE needs an answer now.
        if event as i32 == MF_MEDIA_ENGINE_EVENT_NOTIFYSTABLESTATE.0 {
            unsafe {
                let _ = SetEvent(HANDLE(param1 as *mut _));
            }
            return Ok(());
        }
        let _ = self.tx.lock().map(|t| t.send((event as i32, param2)));
        Ok(())
    }
}

fn err(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |e| format!("{what}: {}", e.message())
}

impl Player {
    /// Opens `path`. `repaint` is called whenever the state changes (from the engine's thread).
    /// `muted` starts it without sound (tests).
    pub fn open(path: &Path, volume: f64, muted: bool, repaint: impl Fn() + Send + 'static) -> Player {
        let (tx, rx) = channel();
        let state = Arc::new(Mutex::new(State::default()));
        let (s2, path) = (state.clone(), path.to_path_buf());
        let thread = std::thread::Builder::new()
            .name("lx-player".into())
            .spawn(move || {
                if let Err(e) = run(&path, volume, muted, rx, &s2, &repaint) {
                    s2.lock().unwrap_or_else(|x| x.into_inner()).error = Some(e);
                    repaint();
                }
            })
            .ok();
        Player { tx, state, thread }
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The state without copying the frame.
    pub fn peek<R>(&self, f: impl FnOnce(&State) -> R) -> R {
        f(&self.state.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn with(&self, f: impl FnOnce(&mut State)) {
        f(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()));
    }

    pub fn play(&self) {
        self.with(|s| s.play_requested = s.loaded);
        let _ = self.tx.send(Cmd::Play);
    }
    pub fn pause(&self) {
        self.with(|s| s.play_requested = false);
        let _ = self.tx.send(Cmd::Pause);
    }
    /// Seeks (pausing first, as ShareX does). The position reads as `seconds` at once.
    pub fn seek(&self, seconds: f64) {
        self.with(|s| {
            if s.loaded {
                s.position = seconds.clamp(0.0, s.duration);
                s.queued += 1;
                s.play_requested = false;
            }
        });
        let _ = self.tx.send(Cmd::Seek(seconds));
    }
    pub fn step(&self, forward: bool) {
        self.with(|s| {
            if s.loaded {
                s.queued += 1;
                s.play_requested = false;
            }
        });
        let _ = self.tx.send(Cmd::Step(forward));
    }
    pub fn set_volume(&self, v: f64) {
        let _ = self.tx.send(Cmd::Volume(v));
    }
    pub fn set_muted(&self, m: bool) {
        let _ = self.tx.send(Cmd::Muted(m));
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
        // Shutting the engine down can take a moment; the window does not wait for it.
        if let Some(t) = self.thread.take() {
            let _ = std::thread::Builder::new().name("lx-player-end".into()).spawn(move || {
                let _ = t.join();
            });
        }
    }
}

struct Mf;
impl Drop for Mf {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}

fn device() -> Result<(ID3D11Device, ID3D11DeviceContext), String> {
    let make = |driver, flags: D3D11_CREATE_DEVICE_FLAG| unsafe {
        let (mut d, mut c) = (None, None);
        D3D11CreateDevice(None, driver, HMODULE::default(), flags, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c)).map(|_| (d.unwrap(), c.unwrap()))
    };
    // The GPU with video decoding, else without, else Windows' software renderer (VMs, RDP).
    let (d, c) = make(D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT)
        .or_else(|_| make(D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_BGRA_SUPPORT))
        .or_else(|_| make(D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_BGRA_SUPPORT))
        .map_err(err("D3D11CreateDevice"))?;
    if let Ok(mt) = d.cast::<ID3D11Multithread>() {
        unsafe {
            let _ = mt.SetMultithreadProtected(true);
        }
    }
    Ok((d, c))
}

/// The textures a frame goes through: the engine draws into `target`, which is copied to
/// `staging` for reading.
struct Frames {
    target: ID3D11Texture2D,
    staging: ID3D11Texture2D,
    w: u32,
    h: u32,
}

fn frames(d: &ID3D11Device, w: u32, h: u32) -> Result<Frames, String> {
    let mut desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let mut target = None;
    unsafe { d.CreateTexture2D(&desc, None, Some(&mut target)) }.map_err(err("CreateTexture2D"))?;
    desc.Usage = D3D11_USAGE_STAGING;
    desc.BindFlags = 0;
    desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
    let mut staging = None;
    unsafe { d.CreateTexture2D(&desc, None, Some(&mut staging)) }.map_err(err("CreateTexture2D staging"))?;
    Ok(Frames { target: target.unwrap(), staging: staging.unwrap(), w, h })
}

fn read(c: &ID3D11DeviceContext, f: &Frames) -> Result<Bitmap, String> {
    unsafe {
        c.CopyResource(&f.staging, &f.target);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        c.Map(&f.staging, 0, D3D11_MAP_READ, 0, Some(&mut m)).map_err(err("Map"))?;
        let mut b = Bitmap::new(f.w, f.h);
        let row = f.w as usize * 4;
        let stride = b.stride();
        for y in 0..f.h as usize {
            let src = std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), row);
            b.bgra_mut()[y * stride..y * stride + row].copy_from_slice(src);
        }
        c.Unmap(&f.staging, 0);
        b.make_opaque();
        Ok(b)
    }
}

fn run(path: &Path, volume: f64, muted: bool, rx: Receiver<Cmd>, state: &Mutex<State>, repaint: &dyn Fn()) -> Result<(), String> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().map_err(err("CoInitializeEx"))?;
        if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
            CoUninitialize();
            return Err(format!("MFStartup: {}", e.message()));
        }
    }
    let _mf = Mf;
    let (dev, ctx) = device()?;
    let manager = unsafe {
        let mut token = 0u32;
        let mut m = None;
        MFCreateDXGIDeviceManager(&mut token, &mut m).map_err(err("MFCreateDXGIDeviceManager"))?;
        let m = m.unwrap();
        m.ResetDevice(&dev, token).map_err(err("ResetDevice"))?;
        m
    };
    let (etx, erx) = channel();
    let notify: IMFMediaEngineNotify = Notify { tx: Mutex::new(etx) }.into();
    let engine: IMFMediaEngineEx = unsafe {
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 3).map_err(err("MFCreateAttributes"))?;
        let attrs = attrs.unwrap();
        attrs.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager).map_err(err("DXGI manager"))?;
        attrs.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32).map_err(err("output format"))?;
        attrs.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify).map_err(err("callback"))?;
        let factory: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER).map_err(err("media engine factory"))?;
        let e = factory.CreateInstance(0, &attrs).map_err(err("media engine"))?;
        e.cast::<IMFMediaEngineEx>().map_err(err("media engine"))?
    };
    // OnVideoStreamTick through the vtable: only S_OK means a new frame (S_FALSE: none).
    let base: IMFMediaEngine = engine.cast().map_err(err("media engine"))?;
    let set = |f: &mut dyn FnMut(&mut State)| {
        f(&mut state.lock().unwrap_or_else(|e| e.into_inner()));
        repaint();
    };
    let mut tex: Option<Frames> = None;
    let mut last_pts = i64::MIN;
    let mut duration = 0.0f64;
    let mut seeking = false;
    let mut stepping = false;
    let mut play_when_ready = false;
    let mut pending_seek: Option<f64> = None;
    let mut pending_steps: i32 = 0;
    let mut force_frame = false;
    let mut last_position = Instant::now();
    let result = (|| -> Result<(), String> {
        unsafe {
            let _ = engine.SetAutoPlay(false);
            let _ = engine.SetPreload(MF_MEDIA_ENGINE_PRELOAD_AUTOMATIC);
            let _ = engine.SetVolume(volume.clamp(0.0, 1.0));
            let _ = engine.SetMuted(muted);
            let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
            engine.SetSource(&BSTR::from(full.to_string_lossy().as_ref())).map_err(err("SetSource"))?;
            engine.Load().map_err(err("Load"))?;
        }
        loop {
            // Commands.
            // Often while playing or busy; when paused, commands still wake it at once.
            let active = play_when_ready || seeking || stepping || pending_seek.is_some() || pending_steps != 0 || force_frame;
            let wait = Duration::from_millis(if duration > 0.0 && active { 5 } else { 30 });
            match rx.recv_timeout(wait) {
                Ok(Cmd::Quit) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
                Ok(cmd) => {
                    let mut cmds = vec![cmd];
                    while let Ok(c) = rx.try_recv() {
                        if matches!(c, Cmd::Quit) {
                            return Ok(());
                        }
                        cmds.push(c);
                    }
                    let taken = cmds.iter().filter(|c| matches!(c, Cmd::Seek(_) | Cmd::Step(_))).count() as u32;
                    if taken > 0 {
                        let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                        s.queued = s.queued.saturating_sub(taken);
                        // The engine now knows; its own busy flag covers it from here.
                        s.busy = true;
                    }
                    for c in cmds {
                        if duration <= 0.0 && !matches!(c, Cmd::Volume(_) | Cmd::Muted(_)) {
                            continue;
                        }
                        unsafe {
                            match c {
                                Cmd::Play => {
                                    if engine.IsEnded().as_bool() && !seeking && pending_seek.is_none() {
                                        pending_seek = Some(0.0);
                                    }
                                    play_when_ready = true;
                                }
                                Cmd::Pause => {
                                    play_when_ready = false;
                                    let _ = engine.Pause();
                                }
                                Cmd::Seek(t) => {
                                    play_when_ready = false;
                                    let _ = engine.Pause();
                                    pending_steps = 0;
                                    // Seeking exactly to the end has no frame; keep the last one.
                                    pending_seek = Some(t.clamp(0.0, (duration - 0.000001).max(0.0)));
                                }
                                Cmd::Step(fwd) => {
                                    play_when_ready = false;
                                    let _ = engine.Pause();
                                    pending_steps = (pending_steps + if fwd { 1 } else { -1 }).clamp(-60, 60);
                                }
                                Cmd::Volume(v) => {
                                    let _ = engine.SetVolume(v.clamp(0.0, 1.0));
                                }
                                Cmd::Muted(m) => {
                                    let _ = engine.SetMuted(m);
                                }
                                Cmd::Quit => {}
                            }
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            // Engine events.
            while let Ok((event, code)) = erx.try_recv() {
                let e = MF_MEDIA_ENGINE_EVENT(event);
                unsafe {
                    if e == MF_MEDIA_ENGINE_EVENT_CANPLAY && duration <= 0.0 {
                        let d = engine.GetDuration();
                        if !engine.HasVideo().as_bool() || !d.is_finite() || d <= 0.0 {
                            return Err("Select a video with a known, finite duration.".into());
                        }
                        duration = d;
                        let (mut w, mut h) = (0u32, 0u32);
                        let _ = engine.GetNativeVideoSize(Some(&mut w), Some(&mut h));
                        if w > 0 && h > 0 {
                            tex = Some(frames(&dev, w, h)?);
                        }
                        force_frame = true;
                        set(&mut |s| {
                            s.loaded = true;
                            s.duration = d;
                            s.width = w;
                            s.height = h;
                        });
                    } else if e == MF_MEDIA_ENGINE_EVENT_FORMATCHANGE && duration > 0.0 {
                        let (mut w, mut h) = (0u32, 0u32);
                        let _ = engine.GetNativeVideoSize(Some(&mut w), Some(&mut h));
                        if w > 0 && h > 0 && tex.as_ref().is_none_or(|t| (t.w, t.h) != (w, h)) {
                            tex = Some(frames(&dev, w, h)?);
                            force_frame = true;
                            set(&mut |s| {
                                s.width = w;
                                s.height = h;
                            });
                        }
                    } else if e == MF_MEDIA_ENGINE_EVENT_SEEKED {
                        seeking = false;
                        force_frame = true;
                    } else if e == MF_MEDIA_ENGINE_EVENT_FRAMESTEPCOMPLETED {
                        stepping = false;
                        force_frame = true;
                    } else if e == MF_MEDIA_ENGINE_EVENT_PLAYING {
                        if play_when_ready && !engine.IsPaused().as_bool() {
                            set(&mut |s| s.playing = true);
                        }
                    } else if e == MF_MEDIA_ENGINE_EVENT_PAUSE || e == MF_MEDIA_ENGINE_EVENT_ENDED {
                        if engine.IsPaused().as_bool() || engine.IsEnded().as_bool() {
                            if engine.IsEnded().as_bool() && !seeking && pending_seek.is_none() {
                                play_when_ready = false;
                            }
                            let p = engine.GetCurrentTime();
                            // A Pause that a seek or step sent may arrive late: it must not put
                            // back the old position over the one asked for.
                            let moving = seeking || stepping || pending_seek.is_some() || pending_steps != 0;
                            set(&mut |s| {
                                s.playing = false;
                                if p.is_finite() && !moving && s.queued == 0 {
                                    s.position = p.clamp(0.0, duration.max(0.0));
                                }
                            });
                        }
                    } else if e == MF_MEDIA_ENGINE_EVENT_ERROR || e == MF_MEDIA_ENGINE_EVENT_STREAMRENDERINGERROR || e == MF_MEDIA_ENGINE_EVENT_RESOURCELOST {
                        let hr = windows::core::HRESULT(code as i32);
                        return Err(if hr.is_err() { hr.message() } else { "Select a video with a known, finite duration.".into() });
                    }
                }
            }
            if duration <= 0.0 {
                continue;
            }
            // Pending operations, one at a time (RunPendingOperation).
            unsafe {
                if !seeking && !stepping {
                    if let Some(t) = pending_seek.take() {
                        seeking = true;
                        engine.SetCurrentTimeEx(t, MF_MEDIA_ENGINE_SEEK_MODE_NORMAL).map_err(err("seek"))?;
                    } else if pending_steps != 0 {
                        let fwd = pending_steps > 0;
                        pending_steps += if fwd { -1 } else { 1 };
                        stepping = true;
                        engine.FrameStep(fwd).map_err(err("frame step"))?;
                    } else if play_when_ready && engine.IsPaused().as_bool() {
                        engine.Play().map_err(err("play"))?;
                    }
                }
            }
            // A new frame.
            if let Some(f) = &tex {
                let mut pts = last_pts;
                let hr = unsafe { (Interface::vtable(&base).OnVideoStreamTick)(Interface::as_raw(&base), &mut pts) };
                if hr == S_OK || force_frame {
                    let dst = RECT { left: 0, top: 0, right: f.w as i32, bottom: f.h as i32 };
                    if unsafe { engine.TransferVideoFrame(&f.target, None, &dst, None) }.is_ok() {
                        last_pts = pts;
                        force_frame = false;
                        let b = Arc::new(read(&ctx, f)?);
                        let p = unsafe { engine.GetCurrentTime() };
                        set(&mut |s| {
                            s.frame = Some(b.clone());
                            s.frame_serial += 1;
                            if p.is_finite() && !seeking && !stepping && pending_seek.is_none() && s.queued == 0 {
                                s.position = p.clamp(0.0, duration);
                            }
                        });
                    }
                }
            }
            // The position while playing (every 33 ms, as ShareX's timer).
            // The state changes only when something in it changed, so a paused video costs
            // the window no redraws.
            let busy = seeking || stepping || pending_seek.is_some() || pending_steps != 0;
            let (shown_busy, shown_requested, shown_position) = state.lock().map(|s| (s.busy, s.play_requested, s.position)).unwrap_or_default();
            if busy != shown_busy || play_when_ready != shown_requested {
                set(&mut |s| {
                    s.busy = busy;
                    if s.queued == 0 {
                        s.play_requested = play_when_ready;
                    }
                });
            }
            if last_position.elapsed() >= Duration::from_millis(33) && !busy {
                last_position = Instant::now();
                let p = unsafe { engine.GetCurrentTime() };
                let playing = unsafe { !engine.IsPaused().as_bool() };
                if playing && p.is_finite() && (p - shown_position).abs() > 1e-6 {
                    set(&mut |s| {
                        if s.queued == 0 {
                            s.position = p.clamp(0.0, duration);
                        }
                    });
                }
            }
        }
    })();
    unsafe {
        let _ = engine.Shutdown();
    }
    result
}

/// NativeVideoThumbnails.CreateAsync: `count` frames at duration*i/count, fitted in 160x90
/// (even sizes), read with a source reader of their own. Call off the UI thread.
pub fn thumbnails(path: &Path, duration: f64, count: usize, cancel: &dyn Fn() -> bool) -> Result<Vec<(f64, Bitmap)>, String> {
    unsafe {
        let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
            if com {
                CoUninitialize();
            }
            return Err(format!("MFStartup: {}", e.message()));
        }
        let r = (|| -> Result<Vec<(f64, Bitmap)>, String> {
            let mut attrs = None;
            MFCreateAttributes(&mut attrs, 1).map_err(err("attributes"))?;
            let attrs = attrs.unwrap();
            attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1).map_err(err("attributes"))?;
            let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
            let reader = MFCreateSourceReaderFromURL(&windows::core::HSTRING::from(full.as_os_str()), &attrs).map_err(err("source reader"))?;
            let first = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            let _ = reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
            reader.SetStreamSelection(first, true).map_err(err("stream"))?;
            let native = reader.GetNativeMediaType(first, 0).map_err(err("media type"))?;
            let size = native.GetUINT64(&MF_MT_FRAME_SIZE).map_err(err("frame size"))?;
            let (w, h) = ((size >> 32) as u32, (size & 0xFFFF_FFFF) as u32);
            if w == 0 || h == 0 {
                return Err("no video".into());
            }
            let scale = (160.0 / w as f64).min(90.0 / h as f64);
            let tw = (((w as f64 * scale) as u32) & !1).max(2);
            let th = (((h as f64 * scale) as u32) & !1).max(2);
            let out = MFCreateMediaType().map_err(err("media type"))?;
            out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(err("media type"))?;
            out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(err("media type"))?;
            out.SetUINT64(&MF_MT_FRAME_SIZE, ((tw as u64) << 32) | th as u64).map_err(err("media type"))?;
            out.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1).map_err(err("media type"))?;
            reader.SetCurrentMediaType(first, None, &out).map_err(err("media type"))?;
            let mut thumbs = Vec::new();
            for i in 0..count {
                if cancel() {
                    return Err("cancelled".into());
                }
                let target = duration * i as f64 / count as f64;
                let pos = windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from((target * 10_000_000.0) as i64);
                reader.SetCurrentPosition(&windows::core::GUID::zeroed(), &pos).map_err(err("seek"))?;
                loop {
                    let (mut flags, mut ts) = (0u32, 0i64);
                    let mut sample = None;
                    reader.ReadSample(first, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut sample)).map_err(err("read"))?;
                    if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                        return Err("read error".into());
                    }
                    if let Some(s) = sample {
                        if ts >= (target * 10_000_000.0) as i64 {
                            let cur = reader.GetCurrentMediaType(first).map_err(err("media type"))?;
                            let sz = cur.GetUINT64(&MF_MT_FRAME_SIZE).map_err(err("frame size"))?;
                            let (cw, ch) = ((sz >> 32) as u32, (sz & 0xFFFF_FFFF) as u32);
                            let stride = cur.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|s| s as i32).unwrap_or(cw as i32 * 4);
                            let buf = s.ConvertToContiguousBuffer().map_err(err("buffer"))?;
                            let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
                            buf.Lock(&mut p, None, Some(&mut len)).map_err(err("lock"))?;
                            let data = std::slice::from_raw_parts(p, len as usize);
                            let mut b = Bitmap::new(cw, ch);
                            let row = cw as usize * 4;
                            let bstride = b.stride();
                            for y in 0..ch as usize {
                                // A negative stride stores rows bottom-up.
                                let sy = if stride < 0 { ch as usize - 1 - y } else { y };
                                let at = sy * stride.unsigned_abs() as usize;
                                if at + row <= data.len() {
                                    b.bgra_mut()[y * bstride..y * bstride + row].copy_from_slice(&data[at..at + row]);
                                }
                            }
                            let _ = buf.Unlock();
                            b.make_opaque();
                            thumbs.push((target, b));
                            break;
                        }
                    }
                    if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                        break;
                    }
                }
            }
            Ok(thumbs)
        })();
        let _ = MFShutdown();
        if com {
            CoUninitialize();
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays (muted) a clip made by the ffmpeg on this PC, if any: opens it, shows a frame,
    /// seeks, steps and makes the filmstrip. No window and no sound.
    #[test]
    fn plays_a_clip_headless() {
        let dir = std::env::temp_dir().join(format!("lx-player-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let clip = dir.join("clip.mp4");
        let made = std::process::Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=size=320x240:rate=25", "-t", "3", "-pix_fmt", "yuv420p", "-y"])
            .arg(&clip)
            .stdin(std::process::Stdio::null())
            .output();
        if !made.is_ok_and(|o| o.status.success()) {
            eprintln!("skipped: ffmpeg not available");
            return;
        }
        let p = Player::open(&clip, 0.0, true, || {});
        // Waits for a condition, however slow the machine is (other builds and tests may be
        // running); the deadline only stops a hang.
        let wait = |what: &str, f: &dyn Fn(&State) -> bool| {
            let until = Instant::now() + Duration::from_secs(120);
            while !p.peek(|s| f(s) || s.error.is_some()) {
                assert!(Instant::now() < until, "timed out waiting for {what}: {:?}", p.state());
                std::thread::sleep(Duration::from_millis(20));
            }
            let s = p.state();
            assert!(s.error.is_none(), "{what}: {:?}", s.error);
            s
        };
        let s = wait("the clip to open", &|s| s.loaded && s.frame.is_some());
        assert!((s.duration - 3.0).abs() < 0.2, "duration {}", s.duration);
        assert_eq!((s.width, s.height), (320, 240));
        let first = s.frame_serial;
        p.seek(1.5);
        // The position asked for shows at once, before the engine has done anything.
        assert!((p.state().position - 1.5).abs() < 1e-9);
        let s = wait("the seek", &|s| s.frame_serial > first && !s.seeking());
        // The engine lands on a frame next to the time asked for (25 fps: 0.04 s apart).
        assert!((s.position - 1.5).abs() < 0.25, "position {}", s.position);
        let before = s.frame_serial;
        p.step(true);
        wait("a frame step to show a new frame", &|s| s.frame_serial > before && !s.seeking());
        drop(p);
        let t = thumbnails(&clip, 3.0, 12, &|| false).unwrap();
        assert_eq!(t.len(), 12);
        assert_eq!((t[0].1.width(), t[0].1.height()), (120, 90));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
