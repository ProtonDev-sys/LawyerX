# Architecture

## Crates

| Crate | Role | May depend on |
|---|---|---|
| `crates/lx-core` | Platform-neutral logic: geometry, bitmaps, encoding, and (as they land) annotations, history, redaction, uploads, workflows. No OS calls. Everything unit-tested. | pure-Rust libraries |
| `crates/lx-platform` | OS services behind one module per OS with the same function names: capture, window list, clipboard, control channel, later OCR and recording. Only `win/` exists. | `lx-core`, the OS |
| `crates/lawyerx` | The application: event loop, windows, renderer, interface. | both |
| `bench/capture-probe` | Measures raw capture APIs. Evidence for decisions.md. | the OS |
| `bench/latency` | External stopwatch for any screenshot app. Knows nothing about LawyerX. | `lx-core`, the OS |

Rule: `lx-core` never names an operating system; `lawyerx` reaches the OS only through
`lx_platform::os`, except the renderer (`gfx.rs`), which is Direct3D by nature.

## Process model

One resident process, one UI thread running a winit event loop. The UI thread owns all windows,
all GPU work and the clipboard. Slow work (PNG encoding, disk, later OCR, uploads, history writes)
runs on worker threads that report back with `EventLoopProxy<UserEvent>`.

A second `lawyerx <command>` process is only a messenger: it posts the command to the resident
instance's hidden control window and exits (`lx_platform::os::ipc`).

## Startup (what is kept warm)

1. D3D11 device per GPU adapter that has a monitor (`Gfx`). Kept for the life of the process.
2. Painter per device: shaders, states, buffers (`gfx::Painter`).
3. Fonts read from the OS font folder, shared by every window.
4. One hidden overlay window per monitor, with swap chain and egui context, and one warm-up frame
   drawn so glyphs and GPU buffers exist.
5. Global hotkeys, tray icon, control channel.

## The hotkey path

`App::begin_region` in `crates/lawyerx/src/app.rs`:

1. Record foreground window and cursor position.
2. `CaptureJob::start`: duplicate every output at once.
3. While the compositor produces frames (about 10-17 ms): fit overlay windows to the monitors and
   list top-level windows for snapping.
4. As each monitor's frame arrives: register the GPU texture with that window, draw, present,
   show. The monitor under the cursor takes keyboard focus.
5. After everything is on screen: read the frames back to CPU for the colour readout.

On release (`App::finish_overlay`): read back only the selected region, put it on the clipboard,
hide the overlay, then hand the bitmap to the save worker.

## Overlay

`crates/lawyerx/src/overlay.rs`. `Session` holds the state machine in physical pixels and is
unit-tested without any window. `draw` renders one monitor's view of the session and feeds that
window's input back in. When the session changes through one window, the others are asked to
redraw (`Session::revision`).

## Rendering

`gfx::Painter::paint` turns egui's clipped meshes into D3D11 draw calls. Textures egui creates are
RGBA8; captured frames are registered directly as BGRA8 shader resources and drawn with an
"opaque" pixel shader because duplication does not define alpha. Windows repaint only when egui
asks (`request_repaint`) or input arrives; the overlay presents without vsync so the newest
pointer position is shown.

## Windows

| Kind | File | Notes |
|---|---|---|
| Overlay | `overlay.rs` | One per monitor, created at startup and kept hidden |
| After-capture toast | `toast.rs` | No focus, hidden from capture, reused |
| Editor | `editor.rs` | One per opened capture |
| Main window | `mainwin.rs` | ShareX's left menu (`commands.rs`, drawn by `menus.rs`), captures as thumbnails or a list |
| Settings and history windows | `dialogs.rs` | Hotkey, Application, Task, Custom uploader settings; History; Image history; About |
| Command palette | `palette.rs` | Kept hidden after first use |
| Recording bar and frame | `recbar.rs`, `recording.rs` | No focus, hidden from capture |

The main window, the tray menu and the task menu are all built from `commands::Builder`, so
they cannot disagree. `shots.rs` renders every window offscreen for checking by eye.

## Background work (`services.rs`)

| Thread | Does |
|---|---|
| `lx-store` | Owns `history.db`; encodes and saves, thumbnails, history rows, searches. Jobs in order |
| `lx-ocr` | Text recognition for the search index and for editor requests |
| `lx-upload` | One per upload, so a slow server holds up nothing else |
| `lx-record-finish` | Finalises a recording and converts GIFs |

Replies carry the capture's sequence number, so a late reply never updates a newer capture's toast.

## Files on disk

Settings home, first match: `LAWYERX_HOME`, a `data` folder beside the executable (portable mode),
else the per-user config directory (`%APPDATA%\LawyerX`).

| Path | Content |
|---|---|
| `settings.json` | User settings, readable JSON |
| `logs/lawyerx.log`, `lawyerx.previous.log` | Local log with timings. Never uploaded |
| `Pictures/LawyerX/YYYY-MM/` | Saved captures (configurable) |
| `Videos/LawyerX/YYYY-MM/` | Recordings and GIFs (configurable) |
| `history.db` | History and search index (SQLite with FTS5) |

## Development and test switches

| Variable | Effect |
|---|---|
| `LAWYERX_HOME` | Use this folder for settings and logs |
| `LAWYERX_MONITORS=DISPLAY1` | Use only these displays |
| `LAWYERX_TEST_NOFOCUS=1` | Overlay does not take keyboard focus |
| `LAWYERX_TEST_CURSOR=x,y` | Pretend the pointer starts here |
| `LAWYERX_TEST_SELECT=x,y,w,h` | The overlay picks this area at once (no mouse needed) |
| `LAWYERX_TEST_CAPTURABLE=1` | Floating windows are not hidden from capture, so tests can screenshot them |

Debug builds refuse to start without `LAWYERX_HOME`. Always go through `tools/dev.ps1`, which sets all of the above.

## Conventions

- Coordinates are physical pixels of the virtual desktop unless a name says otherwise.
- `Bitmap` is BGRA8, top row first, tightly packed.
- Errors on the hot path are logged and degrade to a fallback; they never panic.
- Comments say why, not what.
- A feature is not done until it has run on a real desktop and its timing is in benchmarks.md.
