# Decisions

Each entry: the choice, why, and what would make us revisit it. Newest last.

## D1. Rust, one native process

A resident tray process must idle small and answer a hotkey in milliseconds. Rust gives native
code with no runtime to start or garbage to collect, and one language for all three platforms.
A web-view shell (Tauri, Electron) was rejected: it adds 100 MB or more and hundreds of
milliseconds whenever a window opens, which is the capture-to-editor path.

## D2. Capture with DXGI Desktop Duplication, created per capture

Measured on the reference machine (`bench/capture-probe`, see benchmarks.md):

| Path | All three 2560x1440 monitors |
|---|---|
| GDI BitBlt (what ShareX's region capture calls) | 70 ms |
| Windows.Graphics.Capture, cold one-shot | about 75 ms per monitor |
| Desktop Duplication, device already created | 17 ms median, frames stay on the GPU |

Three facts shaped the design:

- **Creating a D3D11 device costs 50-100 ms.** So devices are created once at startup and kept.
- **A new duplication's first frame is always empty** (25 of 25 runs). The real image arrives with
  the compositor's next pass, 6-38 ms later. All monitors are therefore started together and
  polled together (`CaptureJob`), and each monitor's overlay is shown the moment its frame lands.
  An earlier draft of this document claimed 1 ms per monitor; that number timed the empty frame
  and was wrong. A capture made from it came out black, which is how the error was found.
- **The duplication is dropped after each capture.** Keeping one alive would give a valid frame in
  0.1 ms, but it occupies one of the four duplication slots Windows allows per session (which can
  lock out OBS), and by our understanding of the compositor it forces every desktop frame through
  an extra copy and can take games out of direct flip. That last point is reasoning, not a
  measurement. If measured cost turns out negligible, an opt-in "instant mode" is the follow-up.

Fallback is GDI BitBlt per monitor: when duplication is refused, when no valid frame arrives in
120 ms, and for rotated monitors (the duplicated surface is unrotated; GDI coordinates are not).

Revisit if: a platform update gives one-shot capture without the empty first frame.

## D3. egui for all interface, drawn by our own Direct3D 11 painter

egui is immediate-mode, so the capture overlay, editor canvas and ordinary panels are the same
kind of code, and it repaints only on input (zero idle CPU). We do not use egui's wgpu backend on
Windows. Our painter (`crates/lawyerx/src/gfx.rs`, about 450 lines) draws with the same D3D11
device that captures, so a frozen monitor frame is shown in the overlay as the texture it already
is: no upload, no readback. It also avoids loading wgpu, DX12 and a shader translator into a
process that should idle small. `egui-directx11` exists but trails egui by three releases.

Cost: on macOS and Linux the painter will be egui-wgpu, so two renderers exist. The interface code
above them is shared.

## D4. winit for windows and input

One windowing path on every OS, and `egui-winit` translates input for us. Windows-specific needs
(no redirection bitmap, no rounded corners, no show animation, skip taskbar) are reachable through
winit's extension traits or the raw HWND.

## D5. One overlay window per monitor, state in physical pixels

Each monitor gets its own borderless topmost window and swap chain. That handles mixed scale
factors, mixed refresh rates and monitors on different GPUs without special cases, and avoids a
single giant layered window (ShareX issue 9343 reports its region overlay cutting desktop frame
rate). Selection state lives in one `Session` in virtual-desktop physical pixels, so a drag can
cross monitors and the result is pixel-exact.

## D6. Clipboard: CF_DIB now, PNG on demand

`set_image` does one memcpy into a CF_DIB (bottom-up, opaque) and returns. The "PNG" format that
browsers, Office and Photoshop prefer is promised with delayed rendering and encoded only when an
application asks, or handed over early if the save pipeline already encoded it. CF_DIBV5 is not
published: applications disagree about its alpha.

## D7. System interface fonts, ShareX icons

LawyerX loads the OS's own UI font at run time (Segoe UI on Windows, as ShareX) and its monospace
font (Cascadia Mono). It ships no font files. Icons are ShareX's icon set (CC BY 3.0, credited in
`res/icons/NOTICE.md` and About), embedded as SVG and rasterised at the exact pixel size, so they
are crisp at any scale. (Superseded: Lucide icons, before the interface moved to ShareX's.)

## D8. Licence MIT, no GPL code

ShareX, Flameshot, Greenshot, ksnip (GPL-3.0) and Spectacle (GPL-2.0-or-later) are read for
behaviour and ideas only. Dependencies must be MIT, Apache-2.0, BSD, ISC, Zlib or similar.
This is a project-owner decision and easy to change while no outside code is included.

## D9. Stable Rust toolchain; no experimental build tools

`blaze` (formerly ra-jit) advertises rebuilds up to 92x faster than Cargo. It speeds up the
developer's edit-build loop, not the shipped program, has no Windows installer, pins its own
nightly compiler, and its own README says to keep Cargo as the final word. LawyerX builds with
stable Rust and Cargo. Checked 2026-12-03.

## D10. `windows` crate pinned to 0.61

The current release is 0.101, a large jump with breaking changes. 0.61 is what the code was written
and verified against. Upgrading is mechanical work with no user-visible benefit yet; scheduled in
the roadmap, not done blind.

## D11. A control channel instead of synthetic key presses

`lawyerx region` posts a command to the resident instance through a hidden window. It is the
command-line interface, and it is how tests drive the app without injecting keystrokes into
whatever the user is doing.

## D12. Give GPU memory back when a window closes

A tray app spends most of its life idle, so what it holds while idle matters more than its peak.
The AMD driver pools freed allocations and keeps charging them to the process. Closing the
editor once left 29 MB behind for good (`memprobe`). `Gfx::release_unused` runs after any window
closes: it waits up to 50 ms for the GPU to finish with released resources, then calls
`IDXGIDevice3::Trim`. Textures are uploaded through a staging copy, because ones created with
initial data were never released, trim or not.

## D13. GIFs are recorded as video, then converted

Colour quantisation is the expensive part of a GIF. Doing it per frame while recording would
compete with whatever is being recorded. LawyerX records an MP4 with the hardware encoder
(about 7% of one core at 720p60), then decodes it with Media Foundation and quantises after
recording stops: 0.5 s for a 2.4 s clip. ShareX converts in the same order, using ffmpeg;
LawyerX needs no external tool.

## D14. How the ShareX comparison is made fair

Both apps are triggered the same way, through their own command line (`lawyerx region`,
`ShareX -RectangleRegion`). Both are timed by Windows: overlay visible is the compositor's
present timestamp, and on clipboard is the clipboard sequence number. LawyerX's hotkey path is
measured as well, and reported separately. ShareX runs with `-sandbox`, so it uses its own
defaults and none of the user's settings. Uploads are blocked with ShareX's documented
`DisableUpload` registry switch for the length of the run.

## D15. The interface is ShareX's

The project owner rejected an original design ("doesn't look like ShareX at all") and asked for
ShareX's whole interface, improved only where needed. The main window, tray menu, task menu,
settings windows, region capture, image editor and toast now follow ShareX 22.5: the same
structure, names, icons and colours. ShareX's code is GPL and none of it is used; the layout was
rebuilt from ShareX's documented behaviour, its UI strings and measurements of its windows.
Departures are listed in `design-system.md` under "Where LawyerX differs", each with its reason.
