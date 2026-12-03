# Plan: full macOS support

Written 2026-12-04 on Windows 11, without a Mac. Nothing in this plan has run on a Mac. Every
macOS speed figure below is a target or a guess until someone measures it on real hardware, and
each such claim says so.

Status words used throughout:

- **Checked** means I ran it or read it in the code or source on this PC.
- **From docs** means Apple's documentation, the crate source in the cargo registry, or ShareX's
  `cross-platform` branch says so. Not run.
- **Unverified** means reasoning or memory. It needs a Mac before anyone relies on it.

## Summary

1. LawyerX has about 8,000 lines of Windows code in `crates/lx-platform/src/win` on `main`, and
   the sibling sessions are adding about 2,400 more (display diagnostics, printing, fonts,
   Windows ML, Inspect window, utility tools, video player). Each piece has a macOS equivalent
   except a short list of things macOS does not allow at all, listed in section 4.4.
2. Renderer: keep the Direct3D 11 painter on Windows and draw with `egui-wgpu` on Metal on
   macOS. This is what `docs/decisions.md` D3 already says. It departs from the brief's "one
   path", for a reason I checked: wgpu 30, the version `egui-wgpu` 0.38 uses, has no Direct3D 11
   backend, so the zero-copy frozen frame on Windows would need a DX12 interop copy, and DX12 plus
   wgpu plus naga in an idle tray process puts the 55 ms cold start and the 40 MB idle target at
   risk. Section 2 gives the gate that would move Windows to wgpu too.
3. Architecture: keep today's "same function names in each OS module" design. Add a `mac/`
   backend next to `win/`, move the five Windows types that leak through `os::*` behind neutral
   types, and add one contract file that names every `os::` function with its type. The contract
   makes API drift between `win/` and `mac/` a compile error that this Windows PC can catch with
   `cargo check --target aarch64-apple-darwin`.
4. ShareX 22.5 has no macOS release. ShareX's own unreleased macOS port lives on
   `upstream/cross-platform` (commit `97629135e`, 2026-12-01) in this repository's `upstream`
   remote. That branch is the reference for what "ShareX on macOS" means: its default Mac
   hotkeys, its menu bar icon, its Finder Quick Actions and its "not allowed by macOS" list.
5. Building on this PC works for the pure Rust parts. `lx-core` and `lx-platform` pass
   `cargo check` for both Mac targets once a stand-in C compiler satisfies two build scripts.
   `lawyerx` fails, as expected, because it calls Windows APIs directly. Real builds, tests and
   every hand check need a Mac or a GitHub macOS runner.
6. Work splits into one sequential step and then eight parallel sessions. Section 6 has the order.
   Section 7 defines "full macOS support" as a checklist that extends `tools/parity.ps1`.

## 0. Where this starts

- `docs/platforms.md` already sketches a Mac path: ScreenCaptureKit, `CGWindowListCopyWindowInfo`,
  Carbon hotkeys, `NSPasteboard`, Vision, egui-wgpu on Metal. This plan keeps all of it and fills
  in the rest.
- `docs/decisions.md` D3 already decided "on macOS and Linux the painter will be egui-wgpu, so two
  renderers exist".
- `crates/lx-platform/src/lib.rs` exports `win` as `os` under `#[cfg(windows)]` and nothing on
  other targets. That is why `lx-platform` compiles for macOS today. It is empty there.
- `crates/lawyerx/src/theme.rs` already has a `#[cfg(target_os = "macos")]` font branch that loads
  San Francisco and Menlo from `/System/Library/Fonts`.
- `winit` 0.30, `egui-winit` 0.38, `global-hotkey` 0.10 (Carbon `RegisterEventHotKey` on macOS),
  `tray-icon` 0.27 and `muda` 0.22 (`NSStatusItem` and `NSMenu`), `dirs`, `resvg`, `rusqlite` and
  `ureq` already support macOS. The lockfile already contains `objc2` 0.5 and 0.6 and the
  `objc2-app-kit`, `objc2-foundation`, `objc2-core-graphics`, `objc2-io-surface` and
  `objc2-metal` crates as transitive dependencies. Checked in `Cargo.lock`.

## 1. Inventory of Windows-only code

This is a snapshot of `main` at `1f5d83cbd` plus the sibling branches as of 2026-12-04. The nine
port sessions are still adding code, so Phase 1 starts by regenerating it with the commands at
the end of this section.

### 1.1 `crates/lx-platform/src/win` on `main`

| Module | Lines | What it does on Windows | Used by | macOS equivalent | Permission | Size of Mac work |
|---|---|---|---|---|---|---|
| `mod.rs` `init_process` | 38 | Per-monitor DPI awareness v2, so every coordinate is a physical pixel | `main.rs` | Nothing to switch on. Coordinates need the model in section 3.3 instead | none | small |
| `gfx.rs` | 300 | One D3D11 device per GPU that drives a monitor, kept for the process lifetime. `list_monitors` via DXGI outputs: rect, scale, HDR, refresh. `release_unused` trims the driver pool. `texture_from_bgra` | app start, `CaptureJob`, painter, editor | One `MTLDevice`, since Macs drive all displays from one GPU in practice. Monitors from `NSScreen` and `CGDisplay*`: frame in points, `backingScaleFactor`, `maximumFramesPerSecond`, `maximumPotentialExtendedDynamicRangeColorComponentValue` for HDR | none | medium |
| `capture.rs` | 1006 | DXGI Desktop Duplication per monitor, started together and polled together (`CaptureJob`). Frames stay on the GPU as `ID3D11Texture2D`. Region readback. GDI BitBlt fallback and rotated-monitor handling. `compose` builds one bitmap across monitors | hotkey path, overlay, pins, scrolling capture, OCR region | ScreenCaptureKit. `SCScreenshotManager.captureSampleBuffer` per display (macOS 14+), filter from a cached `SCShareableContent`, own app excluded with `excludingApplications`. The sample buffer is an IOSurface-backed `CVPixelBuffer`. `CVMetalTextureCache` turns it into an `MTLTexture` without a copy. Window capture with `SCContentFilter(desktopIndependentWindow:)` gives transparency and an optional shadow. Readback through `CVPixelBufferLockBaseAddress`. From docs, unverified | Screen Recording | large |
| `clipboard.rs` | 568 | CF_DIB and "PNG" promised with delayed rendering, so copying costs nothing until something pastes. Text, file lists, reading images back | every copy action, clipboard upload, pins | `NSPasteboard`. Lazy data exists here too: `NSPasteboardItem.setDataProvider:forTypes:` for `public.png` and `public.tiff`. Files as `NSURL` objects. Reading images through ImageIO | none | medium |
| `dragdrop.rs` | 107 | Drag a file out of LawyerX using the shell's own data object | history, after-upload window | `NSView.beginDraggingSession(with:event:source:)` with an `NSURL` pasteboard writer. Needs the current mouse-down `NSEvent`, which winit does not hand out, so read `NSApp.currentEvent` | none | small |
| `image.rs` | 56 | WIC decoder: PNG, JPEG, GIF, BMP, TIFF, ICO, HEIC and WebP where installed | open file, pins, tools | ImageIO `CGImageSourceCreateWithURL`. PNG, JPEG, GIF, BMP, TIFF, ICO, HEIC and WebP ship with macOS 11+ | none | small |
| `install.rs` | 161 | `--install` copies to `%LOCALAPPDATA%\Programs`, Start menu shortcut, "Installed apps" entry | `main.rs` | A signed `.app` in a DMG that the user drags to Applications. `--install` and `--uninstall` print that and exit | none | small, packaging is separate |
| `ipc.rs` | 129 | Single instance, hidden message window, `WM_COPYDATA` commands from `lawyerx region`, display-change flag | CLI, `lx`, tests, display changes | A Unix domain socket at `$TMPDIR/lawyerx-<scope>.sock` with `flock` on a lock file for the single instance. Display changes from `CGDisplayRegisterReconfigurationCallback`. A `lawyerx://` URL scheme as an extra entry point for Shortcuts.app | none | small |
| `keyrec.rs` | 159 | Low-level keyboard hook while a shortcut is being recorded, so keys other programs registered still reach the settings window | hotkey settings | `NSEvent.addLocalMonitorForEvents` while the settings window has focus, plus unregistering LawyerX's own hotkeys while recording. A global `CGEventTap` would also see keys other apps registered but needs Input Monitoring, so avoid it. Report clashes with macOS's own shortcuts by reading `com.apple.symbolichotkeys` as ShareX's `MacSymbolicHotkeys.cs` does | none | small |
| `ocr.rs` | 1427 | `Windows.Media.Ocr`, tiled and banded over four threads, reading order | OCR hotkey, after-capture OCR, OCR window | Vision `VNRecognizeTextRequest`, accurate level, `revision` 3 on macOS 13+, languages from `supportedRecognitionLanguages`. Vision handles large images itself, so the tiling and banding stay Windows-only. The reading-order code in `lx-core` stays shared | none | medium |
| `record.rs` | 2450 | Windows.Graphics.Capture into Media Foundation H.264, GPU NV12 path and CPU fallback, WASAPI loopback, constant frame rate slots | screen recorder, GIF recorder | `SCStream` with `sourceRect` for the region, IOSurface frames appended to `AVAssetWriterInputPixelBufferAdaptor` with hardware H.264 through VideoToolbox. System audio from `SCStream` (`capturesAudio`, macOS 13+), microphone from `SCStream` on macOS 15+ or `AVCaptureDevice` before that. The constant frame rate logic moves to `lx-core` and is shared | Screen Recording, Microphone | large |
| `video.rs` | 497 | Media Foundation source reader decodes an MP4 to BGRA frames for the GIF encoder | GIF recording, video tools | `AVAssetReader` with an `AVAssetReaderTrackOutput` in `kCVPixelFormatType_32BGRA` | none | medium |
| `wins.rs` | 1123 | Window list and z-order for snapping, child controls, cursor position and image, foreground window, topmost toggle, overlay and tool window styles, display affinity, alpha, work area, file dialogs, shell open, reveal in Explorer, recycle bin, message box, autostart, Explorer menu, fullscreen detection, Print Screen ownership, scroll wheel injection | almost everything | Split per function in section 1.2 | mixed | large |

### 1.2 `wins.rs` function by function

| Function | macOS way | Notes |
|---|---|---|
| `snap_rects`, `list_windows`, `window_info`, `foreground_window` | `CGWindowListCopyWindowInfo` with `kCGWindowListOptionOnScreenOnly`, layer 0 only, bounds in points. Front app from `NSWorkspace.frontmostApplication` | Window titles need Screen Recording permission since macOS 10.15. Bounds do not |
| child-control snapping inside `snap_rects` | Accessibility API: `AXUIElementCopyElementAtPosition` under the cursor, then its parents' `AXPosition` and `AXSize` | Needs the Accessibility permission. Each AX call is a cross-process round trip, so do it lazily on hover with the existing timeout. Without permission, snap to windows only |
| `cursor_pos`, `set_cursor_pos`, `clip_cursor` | `NSEvent.mouseLocation` flipped to top-left origin, `CGWarpMouseCursorPosition`. No API confines the pointer to a rectangle | `clip_cursor` becomes a no-op. The overlay clamps the selection instead |
| `cursor_shot`, `draw_cursor`, `system_cursor_bitmap` | `NSCursor.currentSystemCursor` image and hot spot, drawn at the backing scale. ShareX's `ISystemGraphicsService` does the same | `res/cursors/*.cur` are Windows cursor files. On macOS use `NSCursor` built-ins such as `crosshairCursor`, `resizeUpDownCursor`, or load the PNGs into custom `NSCursor`s |
| `prepare_overlay_window`, `make_floating`, `make_tool_window`, `show_no_activate`, `hide_window`, `set_window_alpha` | Through the `NSWindow` behind winit's `AppKitWindowHandle`: borderless, `level` above `NSMainMenuWindowLevel` so the menu bar is covered (ShareX uses 1000, the screen-saver level), `collectionBehavior` `canJoinAllSpaces`, `fullScreenAuxiliary`, `stationary`, `ignoresCycle`, no shadow, `animationBehavior` none, `orderFrontRegardless` to show without activating, `alphaValue` | Without `fullScreenAuxiliary` the overlay does not appear over a full-screen app in its own Space |
| hide from capture in `make_floating` and `make_tool_window` | `NSWindow.sharingType = .none` for other apps' captures. For LawyerX's own captures, exclude its own app in the ScreenCaptureKit filter, which does not depend on `sharingType` | Unverified whether ScreenCaptureKit honours `.none` for third-party recorders on macOS 15 and later |
| `toggle_topmost_foreground` | Not possible. macOS gives no API to change another app's window level | Show ShareX's "not allowed by macOS" message |
| `bring_to_front`, `restore_if_minimized`, `search_window` | Own windows: `makeKeyAndOrderFront` and `NSApp.activate`. Other apps: `NSRunningApplication.activate`, which raises the whole app. Raising or un-minimizing one specific window of another app needs the Accessibility API (`kAXRaiseAction`, `kAXMinimizedAttribute`) | macOS activates apps, not windows |
| `monitor_rect_at`, `work_area_at` | `NSScreen.frame` and `visibleFrame`, which excludes the menu bar and the Dock | Converted to desktop units, section 3.3 |
| `scroll_wheel` | `CGEventCreateScrollWheelEvent` posted to the HID tap | Needs Accessibility. ShareX's `MacInputService` asks once per run |
| `shell_open`, `reveal_in_folder`, `recycle`, `ask_yes_no`, `open_keyboard_settings` | `NSWorkspace.open`, `activateFileViewerSelectingURLs`, `NSFileManager.trashItemAtURL`, `NSAlert`, `x-apple.systempreferences:com.apple.Keyboard-Settings.extension` | All small |
| `pick_file`, `pick_files`, `save_file`, `pick_folder` | `NSOpenPanel` and `NSSavePanel` as sheets on the owner window. Must run on the main thread | `rfd` (MIT) wraps these if hand-written panels take too long |
| `autostart_enabled`, `set_autostart` | `SMAppService.mainApp` on macOS 13+. A LaunchAgent plist in `~/Library/LaunchAgents` is the fallback ShareX uses | `SMAppService` shows the item in System Settings > General > Login Items |
| `explorer_menu_enabled`, `set_explorer_menu`, `refresh_explorer_menu`, `explorer_command` | Finder Quick Actions: Automator `.workflow` bundles in `~/Library/Services`, as ShareX's `FinderQuickAction.cs` writes them | Different place in the UI: right-click > Quick Actions. A Finder Sync or Share extension would need an app extension target and signing, so leave it for later |
| `print_screen_taken_by_windows` | Becomes "macOS owns this shortcut": check the chosen keys against `com.apple.symbolichotkeys` | Macs have no Print Screen key |
| `foreground_is_fullscreen` | Front app's frontmost layer-0 window covers its whole display in `CGWindowList` | Unverified for full-screen apps in their own Space |
| `set_background_mode` | `pthread_set_qos_class_self_np(QOS_CLASS_BACKGROUND)` | |
| `process_running` | `NSWorkspace.runningApplications` by executable name, or `proc_listpids` | |
| `loaded_modules_in` | `_dyld_image_count` and `_dyld_get_image_name` | Debug log only |

### 1.3 Modules the sibling branches are adding

From `git diff main...<branch> -- crates/lx-platform` on 2026-12-04.

| Module, branch | What it does | macOS equivalent | Notes |
|---|---|---|---|
| `display.rs`, common-dialogs | Display diagnostics window: adapters, modes, DPI | `CGDisplayCopyAllDisplayModes`, `NSScreen`, and `NSScreen.localizedName` for the display name | Read only |
| `print.rs`, common-dialogs | Print dialog, default printer, one image page | `NSPrintOperation` with an image view, `NSPrintPanel`, `NSPrinter`. ShareX uses CUPS `lp` with no dialog | |
| `fonts.rs`, image-effects | Font file for a family and style via GDI `GetFontData` | CoreText: `CTFontDescriptorCreateWithAttributes`, then `kCTFontURLAttribute`, then read the file and find the face index in `.ttc` collections | |
| `winml.rs`, pin-capture | Runs the user's ONNX model with Windows ML for the background remover | macOS has no built-in ONNX runner. Core ML needs converted models. Options: ONNX Runtime's macOS dylib, which ShareX itself uses, or mark the background remover "not available on macOS" for now | Decision for Lars, see questions |
| `inspect.rs`, utility-tools | Inspect window: another window's title, class, process, styles, icon; set topmost and opacity on it; picker overlay | Read side through `CGWindowList` and `NSRunningApplication.icon`. Setting topmost, opacity or borderless on another app's window is not possible on macOS | ShareX lists the same limit |
| `tools.rs`, utility-tools | CNG hashes, file picker with a start folder, cursor position at drop, clipboard format snapshot, culture string order, ICMP ping, clear clipboard | Hashes in pure Rust in `lx-core`, which works on both and removes CNG. `NSOpenPanel.directoryURL`. `NSPasteboard.types`. `CFStringCompareWithOptionsAndLocale`. ICMP through `socket(AF_INET, SOCK_DGRAM, IPPROTO_ICMP)`, which macOS allows without root | Moving hashes to `lx-core` also helps Linux |
| `jobobj.rs`, video-tools | Child processes such as FFmpeg die with LawyerX through a Job Object | No job objects. Start children in their own process group and kill the group on exit. A crash or `panic = "abort"` skips that cleanup, so a watchdog thread in the child is not possible for FFmpeg. Accept the gap and document it | Partial |
| `pick.rs`, video-tools | Open dialog with several filters, start folder, multi-select | `NSOpenPanel` | |
| `player.rs`, video-tools | Media Foundation media engine in frame-server mode for the video player and trimmer | `AVPlayer` with `AVPlayerItemVideoOutput.copyPixelBuffer(forItemTime:)` gives BGRA frames and plays the sound itself | |
| `wins.rs` additions | `key_press`, `send_vscroll`, `top_level_at`, `first_day_of_week`, `pick_files` | `CGEventPost` with Accessibility; not possible for `send_vscroll` (ShareX: only Windows lets one app drive another's scroll bar); `CGWindowList` hit test; `NSCalendar.firstWeekday`; `NSOpenPanel` | |

### 1.4 Windows code outside `lx-platform`

The rule in `docs/architecture.md` is that `lawyerx` reaches the OS only through `lx_platform::os`,
except `gfx.rs`. These break the rule today, on `main`:

| Where | What | Fix |
|---|---|---|
| `crates/lawyerx/src/gfx.rs` | The whole D3D11 painter, 564 lines | Section 2 |
| `crates/lawyerx/src/app.rs` | `HWND` from the raw window handle (`hwnd_of`), `winit::platform::windows` attributes (`with_skip_taskbar`, `with_no_redirection_bitmap`, `with_undecorated_shadow`, `with_corner_preference`), `GetDoubleClickTime` twice, `windows::core::Error` in `grab` | Window attributes move into an `os::window_attrs(kind)` helper; `os::double_click_time()`; `os::Error` |
| `crates/lawyerx/src/app/uploads.rs` | `WindowExtWindows` | Same helper |
| `crates/lawyerx/src/main.rs` | `MessageBoxW` for fatal errors | `os::fatal_message` with `NSAlert` on macOS |
| `crates/lawyerx/src/memprobe.rs` | `GetProcessMemoryInfo` | `task_info(TASK_VM_INFO).phys_footprint` on macOS |
| `crates/lawyerx/src/pipeline.rs` | `CREATE_NO_WINDOW` through `std::os::windows::process::CommandExt`, already behind `#[cfg(windows)]` | Fine as is |
| `crates/lawyerx/src/bin/lx.rs` | Two `#[cfg(windows)]` blocks and a `#[cfg(not(windows))]` stub | Use `os::ipc` on both |
| `crates/lawyerx/src/theme.rs` | Font paths per OS, Mac branch already present | Check the Mac paths; `SFNS.ttf` is a variable font, so the `variable` flag matters |
| `crates/lawyerx/build.rs` | Builds the `.ico`, version info and manifest with `embed-resource` | Leave it; on macOS targets it should do nothing. Add `.icns` generation for the bundle from `logo.rs` |
| `crates/lawyerx/res/lawyerx.manifest`, `res/cursors/*.cur` | Windows manifest and cursor files | Mac uses `Info.plist` and `NSCursor` |
| `crates/lawyerx/src/sharex.rs` | Imports settings from `Documents\ShareX` | Same folder name in `~/Documents` works; the paths inside ShareX's JSON are Windows paths and need translating or dropping |
| `crates/lawyerx/src/settings.rs` | `%APPDATA%\LawyerX` through `dirs::config_dir` | `dirs` gives `~/Library/Application Support/LawyerX` on macOS, which is right. Portable mode's `data` folder must sit beside the `.app`, never inside it, or the signature breaks |
| About 23 checks of `ctrl` modifiers in `crates/lawyerx/src` against 22 of `command` | Ctrl as the shortcut modifier | egui's `command` is Ctrl on Windows and Cmd on macOS. Every editor and dialog shortcut that means "Ctrl" in ShareX should use `command`; Ctrl stays only where ShareX means the physical Ctrl key |
| `bench/capture-probe`, `bench/latency` | Windows-only benchmarks, `windows` under `cfg(windows)` | Add Mac modes later; they compile to nothing on macOS today |
| `tools/*.ps1`, `.github/workflows/ci.yml` | PowerShell scripts and a Windows-only CI job | PowerShell 7 runs on macOS, so `parity.ps1` can stay. `dev.ps1` drives a resident Windows process and needs a Mac counterpart. CI gains a macOS job |

Sibling branches add more of the same kind in `crates/lawyerx`: `WindowExtWindows` in three
branches, `std::os::windows::fs` and `::io` and `::process` in image-effects, utility-tools and
video-tools, and `windows::core::PCWSTR` in video-tools. Phase 1 catches all of them with the grep
below.

### 1.5 Regenerating this inventory

```powershell
git grep -n -E "windows::|std::os::windows|cfg\((not\()?windows|WindowExtWindows|HWND" -- crates bench
```

```powershell
git grep -h -o -E "os::[a-z_]+::[A-Za-z_]+" -- crates/lawyerx | Sort-Object | Get-Unique
```

The app also has its own `wins` module (`crates/lawyerx/src/uploadwins.rs` and friends define
`wins::Win`, `wins::UploadWins`, `wins::UpCmd`). Those are not OS calls; only `os::wins::*` and
`lx_platform::os::wins` are.

## 2. The renderer

### 2.1 What the D3D11 painter does that matters

`crates/lawyerx/src/gfx.rs` turns egui meshes into D3D11 draw calls. Three properties make
LawyerX fast, and any Mac renderer has to keep them:

1. **The frozen frame is never copied.** Desktop Duplication's texture is registered as an egui
   texture on the same device (`Painter::register_texture`). No upload, no readback until the
   user releases the selection.
2. **Startup is short.** Device creation runs on a thread, shaders compile in parallel, the
   painter costs 6 ms. Cold start to ready is 55.5 ms in-process (`docs/benchmarks.md`).
3. **One overlay frame costs 0.19-0.23 ms median** for a 2560x1440 monitor, measured by
   `cargo test --release bench_overlay_draw -- --ignored`, offscreen.

Plus the less visible parts: offscreen surfaces for exporting annotated images
(`create_offscreen`, `read_offscreen`, `read_offscreen_alpha`), two samplers per texture for the
editor's smooth and nearest views (`upload_bgra_pair`), an "opaque" shader for captured frames
whose alpha is undefined, and `Gfx::release_unused` after windows close (D12).

### 2.2 Options

| Option | Windows | macOS | Verdict |
|---|---|---|---|
| A. `egui-wgpu` everywhere | wgpu 30 has DX12, Vulkan, GL and Metal backends and no D3D11 backend (checked: `wgpu-hal-30.0.2/src` has `dx12`, `gles`, `metal`, `vulkan`, `noop`). Duplication textures live on a D3D11 device, so each frozen frame needs a shared NT handle, `OpenSharedResource1` on a D3D12 device, `wgpu::hal::dx12::Device::texture_from_raw`, and a keyed-mutex or fence handshake. That adds a GPU copy or a cross-API sync per monitor, loads DX12, wgpu and naga into the tray process, and redoes the work D2, D3 and D12 measured | Good, see C | Not now. Gate in 2.4 |
| B. Hand-written Metal painter for macOS, D3D11 kept | Unchanged | About the size of `gfx.rs`, written against `objc2-metal` and `CAMetalLayer`. Smallest startup and memory. LawyerX maintains a second painter forever | Fallback if C misses the Mac targets |
| C. `egui-wgpu` on Metal for macOS, D3D11 kept | Unchanged, so identical behaviour is free | `egui_wgpu::Renderer` 0.38 is already in the cargo registry and moves in step with egui 0.38. It has `register_native_texture` and `register_native_texture_with_sampler_options`. Frozen frames reach it without a copy through IOSurface, `CVMetalTextureCache`, `MTLTexture`, `wgpu::hal::metal::Device::texture_from_raw`, which takes an `objc2` 0.6 `MTLTexture` (checked in `wgpu-hal-30.0.2/src/metal/device.rs`). Also the base for a Linux port later | **Recommended** |

### 2.3 Recommendation

Option C. It is what D3 already decided, and the brief's "one path" goal costs more than it gives
today: Windows would trade a measured, finished painter for an interop copy and a heavier
process, and macOS gains nothing from Windows sharing its renderer. The interface code above the
painter is already shared; only the 564 lines of `gfx.rs` exist twice.

To keep the app code unaware of which painter it has, Phase 1 splits `gfx.rs` into
`gfx/d3d11.rs` and `gfx/metal.rs` (the egui-wgpu one), each exposing the same `Painter` and
`Surface` methods. `register_texture(&ID3D11Texture2D)` becomes `register_frame(&os::Frame)`, so
the frame's native type stays inside the backend. The editor's `Gpu` wrapper does not change.

On macOS the app uses `egui_wgpu::Renderer` directly with its own surface handling, not
`eframe`, because LawyerX manages many windows, overlay levels and warm hidden overlays itself.

### 2.4 Performance checks

All on a real Mac unless marked otherwise. Targets come from `docs/benchmarks.md`.

| Check | How | Pass |
|---|---|---|
| Overlay draw | Port `bench_overlay_draw` to the Metal painter, offscreen. Runs headless, so it can also run on a GitHub macOS runner, where it measures a virtual GPU | median under 0.3 ms, p95 under 1 ms, for one 2880x1800 Retina display |
| Frozen frame without a CPU copy | Count CPU copies in the capture-to-texture path with a debug counter; log time from ScreenCaptureKit completion to first present | zero CPU copies of the full frame |
| Painter startup | Log instance, adapter, device and pipeline creation, the way the Windows log shows "renderer 6" | under 30 ms, unverified guess for Metal |
| Cold start to ready | Same in-process log as Windows | under 150 ms target, 100 ms stretch |
| Idle memory | `phys_footprint` from `task_info` in `memprobe` | under 40 MB |
| Hotkey to overlay visible | Mac version of `bench/latency`, or the in-app log from command arrival | under 50 ms p95 |

If the Mac painter startup or idle memory misses by a wide margin, write option B.

The gate for moving Windows to wgpu as well, so only one painter remains: a spike branch with
`egui-wgpu` on DX12 on the reference machine that meets all of cold start in-process at most
60 ms, overlay draw median at most 0.25 ms, idle private memory at most 40 MB, and frozen frames
shown through a shared handle with no CPU copy, measured with the commands already in
`docs/benchmarks.md`. Until a run passes all four, Windows keeps D3D11.

## 3. Architecture

### 3.1 Keep the module-per-OS design, add a contract

Today `lx_platform::os` is `win` on Windows. The design stays: `lx-platform/src/mac/` gets the
same module and function names, and `lib.rs` exports it as `os` under
`#[cfg(target_os = "macos")]`. No traits and no `dyn` calls on the hot path.

A trait layer was considered and rejected. Traits add a type per service and generics or `dyn`
at every call site, and they protect against one thing only: the two backends drifting apart. A
contract file gives that protection more cheaply. `lx-platform/src/contract.rs` names every
public `os::` item with its full type:

```rust
const _: fn(&str) -> bool = os::clipboard::set_text;
const _: fn(&std::path::Path) -> Result<lx_core::Bitmap, String> = os::image::load;
```

It compiles for every target, so a signature that differs between `win/` and `mac/` fails
`cargo check --target aarch64-apple-darwin` on this Windows PC, with the stand-in compiler from
section 5. CI runs the same check.

A shared `lx-platform/src/common/` holds the neutral types:

| Today | Neutral replacement |
|---|---|
| `Frame.texture: ID3D11Texture2D`, `Gfx`, `Device`, `device_index_for_monitor`, `texture_from_bgra(&ID3D11Device, ...)` | `os::Frame` with private fields per backend. `Gfx::devices()` returns one device on macOS. `texture_from_bgra` moves into the painter |
| `windows::core::Error` in `app.rs` | `os::Error`, a small enum with a message |
| HWND as `isize` in about 20 functions (`prepare_overlay_window`, `make_floating`, `set_window_alpha`, `pick_file` owner, ...) | `&dyn raw_window_handle::HasWindowHandle`, or `os::WindowRef` built from winit's handle. On macOS it holds the `NSView` and finds its `NSWindow` |
| Virtual-key codes in `keyrec` and the hotkey settings | Keep ShareX's Windows `Keys` codes as the stored format, so settings and ShareX imports stay portable, and map Carbon `kVK_*` codes to them in `mac/keymap.rs`, as ShareX's `MacKeyMap.cs` does |
| `bool` and `Option` meaning "not available here" | `os::Support { Supported, NotSupported(reason), NeedsPermission(Permission) }`, after ShareX's `FeatureSupport`. The UI shows the reason instead of a dead button |

Plus a `mac/permissions.rs` with `screen_recording()`, `accessibility()`, `microphone()`, each
returning `Granted`, `Denied` or `Unknown`, and `request_*` functions.
`CGPreflightScreenCaptureAccess` cannot tell "not asked yet" from "denied" without prompting;
ShareX handles that by treating it as supported until the first refusal in the current run.

### 3.2 Threads

winit already runs the event loop on the main thread, which AppKit requires. Rules for `mac/`:

- `NSWindow`, `NSOpenPanel`, `NSAlert`, `NSStatusItem` and `NSMenu`: main thread only.
- ScreenCaptureKit, Vision, AVFoundation, ImageIO: any thread. Their completion handlers arrive on
  their own queues, so results go back through `EventLoopProxy<UserEvent>` as on Windows.
- `NSPasteboard` writes from the main thread. Lazy providers are called on the main thread too,
  so PNG encoding inside a provider blocks the UI. The Windows code has the same shape (D6) and
  answers with the PNG the save worker already encoded when there is one.

### 3.3 Coordinates

This is the hardest part of the port.

On Windows, per-monitor DPI awareness v2 gives one virtual desktop in physical pixels. Monitors
never overlap there, and `MonitorInfo.rect`, `Session`, window rects and the cursor all share it.
D5 depends on that.

macOS lays displays out in points. A Retina display at 1512x982 points holds 3024x1964 pixels;
an external 1x display beside it holds as many pixels as points. Multiplying each display by its
own scale makes them overlap, so a single physical-pixel desktop does not exist.

The model for macOS:

- **Desktop units** are global Quartz display points, top-left origin at the primary display,
  times `S`, where `S` is the largest `backingScaleFactor` of any connected display. That is 2 with
  any Retina display, 1 otherwise. macOS backing scales are whole numbers, so all display rects
  stay integers and `lx_core::Rect` stays `i32`.
- `MonitorInfo.rect` is in desktop units. `MonitorInfo.scale` stays the UI scale, which is the
  backing scale. A new `MonitorInfo.pixels_per_unit` is `backing / S`: 1.0 on Retina, 0.5 on a 1x
  display next to a Retina one, and always 1.0 on Windows.
- `Session` and everything in `lx-core` keep working in desktop units without change.
- A region inside one display comes out at that display's native pixels. A region across
  displays with different scales comes out at the larger scale, and `compose` resamples the lower
  one up.
- All conversion lives in `mac/geom.rs`: `NSEvent.mouseLocation` and `NSScreen` frames have a
  bottom-left origin and get flipped against the primary display's height; `CGWindowList` and
  `CGDisplayBounds` are already top-left.
- Overlay windows are placed with winit `LogicalPosition` and `LogicalSize` on macOS, because
  winit's physical sizes there use the window's current screen scale, which is wrong for a window
  being moved to another display. ShareX hit the same bug in Avalonia (lesson 31 in its
  `docs/cross-platform-learnings.md`: "dividing by RenderScaling halves every overlay on a Retina
  Mac").

Windows needs none of this. Its `S` is 1 and `pixels_per_unit` is 1.0 for every monitor.

### 3.4 Keeping Windows identical

- Phase 1 only moves code and changes types. No behaviour changes on Windows.
- Proof after Phase 1: `cargo test --workspace --release`, clippy, `tools/parity.ps1` with no
  changed statuses, and the in-app timings from `docs/benchmarks.md` (cold start, command to
  overlay, overlay draw, editor open) within 10% of the 2026-12-03 numbers.
- After that, `win/` changes only for Windows reasons. A Mac session that needs a new shared
  function adds it to `win/` with the existing Windows behaviour, to `mac/`, and to the contract.

### 3.5 What moves where

| From | To |
|---|---|
| Constant frame rate slot logic in `win/record.rs` | `lx-core/src/recording.rs`, shared |
| OCR reading order in `win/ocr.rs`, if it is not already in `lx-core::ocr` | `lx-core` |
| CNG hashing in `win/tools.rs` | Pure Rust in `lx-core::hash` |
| Window attribute and style code in `app.rs` | `os::window_attrs`, `os::wins::*` |
| `gfx.rs` | `gfx/d3d11.rs` and `gfx/metal.rs` |
| `MessageBoxW`, `GetDoubleClickTime`, `GetProcessMemoryInfo` | `os::` |

## 4. What "1:1 on macOS" means

ShareX 22.5 runs only on Windows. Its Avalonia code builds for macOS, but the macOS port is the
unreleased `upstream/cross-platform` branch. So "1:1 on macOS" means: the same windows, layout,
names, icons, colours and behaviour as on Windows, and where macOS forces a difference, the
difference ShareX's own macOS port chose. Where neither ShareX nor macOS has an answer, this
section says what LawyerX does.

### 4.1 Application shell

| Windows | macOS | Source |
|---|---|---|
| Tray icon with ShareX's menu | Menu bar icon (`NSStatusItem`) with the same menu. `tray-icon` already does this. Left click opens the menu; macOS has no double-click on status items, so ShareX's "tray double-click action" setting has nothing to bind to | `MacTrayService.cs` |
| Taskbar button while the main window is open | Dock icon. Clicking the Dock icon with no window open shows the main window. Dropping files on the Dock icon uploads them | ShareX test procedure, step 8 |
| No app menu | App menu next to the Apple menu: About LawyerX, Settings... (Cmd+,), Hide (Cmd+H), Quit (Cmd+Q). An Edit menu with the standard items so Cmd+C and Cmd+V work in text fields | ShareX test procedure, step 8 |
| Taskbar progress | Dock tile progress or badge | `DockProgressService.cs` |
| Explorer context menu | Finder Quick Actions "Upload with LawyerX" and "Edit with LawyerX" | `FinderQuickAction.cs` |
| Start with Windows | Open at login (`SMAppService`) | `LaunchAgentStartupService.cs` |
| `.sxcu` file association | `CFBundleDocumentTypes` in `Info.plist` | ShareX test procedure, step 5 |

### 4.2 Keys

Macs have no Print Screen key, and Cmd+Shift+3, 4 and 5 belong to macOS. ShareX's port uses
macOS's own capture keys with Option instead of Command (`ShareX/HotkeyManager.cs`,
`GetDefaultHotkeyList`):

| Task | Windows default | macOS default |
|---|---|---|
| Rectangle region | Ctrl+Print Screen | Option+Shift+4 |
| Full screen | Print Screen | Option+Shift+3 |
| Active window | Alt+Print Screen | Option+Shift+7 |
| Screen recording | Shift+Print Screen | Option+Shift+5 |
| GIF recording | Ctrl+Shift+Print Screen | Option+Shift+6 |

Elsewhere: Ctrl in ShareX's shortcuts becomes Cmd (egui's `command` modifier), Alt is shown as
Option, and the hotkey settings show Mac key symbols. A shortcut that macOS already uses gets a
clash message instead of failing silently.

### 4.3 Displays

- **Retina.** Captures are at full backing resolution. The overlay magnifier and the pixel grid
  work in physical pixels of the display under the cursor.
- **Several displays with different scales.** Section 3.3. Each display has its own overlay
  window, as on Windows (D5).
- **Notch.** MacBooks since 2021 have a camera housing in the menu bar. `NSScreen.safeAreaInsets`
  and `auxiliaryTopLeftArea` and `auxiliaryTopRightArea` (macOS 12+) describe it. The overlay
  still covers the full display, and captures include the menu bar on both sides of the notch.
  The recording bar, the actions toolbar, toasts and the overlay's info labels must not sit behind
  the notch.
- **Menu bar and Dock.** The work area is `visibleFrame`. The overlay covers both.
- **Spaces and full-screen apps.** Overlays and pins join all Spaces and show above full-screen
  apps (`collectionBehavior`, section 1.2). Stage Manager is not tested by anyone yet.
- **Toasts.** LawyerX's own toast window, in the corner ShareX's setting picks, inside
  `visibleFrame`. Not Notification Center, because ShareX's toast has its own buttons and preview.
  ShareX's port uses Notification Center through `osascript`; this is a deliberate difference
  because the Windows toast is already ported.

### 4.4 What cannot exist on macOS

| ShareX feature | Why | What LawyerX shows |
|---|---|---|
| Always on top for another app's window (`ActiveWindowTopMost`, Inspect window) | No API changes another app's window level | "macOS does not let one app change another app's windows" |
| Opacity and borderless for another app's window (Inspect, `BorderlessWindow`, `ActiveWindowBorderless`) | Same | Same message |
| Driving another app's scroll bar (`send_vscroll`, scrolling capture's scroll-bar method) | Only Windows has `WM_VSCROLL` | Scrolling capture uses mouse-wheel events with the Accessibility permission |
| Capturing without asking | Screen Recording permission, then a quit and relaunch before it applies. macOS 15 re-asks monthly | A first-run screen that explains it and opens the right System Settings page |
| Child-control snapping without permission | Needs Accessibility | Window snapping only, until granted |
| Confining the pointer to a rectangle (`clip_cursor`) | No API | The selection is clamped instead |
| Windows ML background removal | No inbox ONNX runner | Depends on the ONNX Runtime decision |
| Windows OCR language packs | Vision has its own language list | Vision's list in the OCR window |
| Start menu and "Installed apps" entry | Mac apps are bundles in Applications | Drag-to-Applications DMG |
| Child processes killed by the OS when LawyerX crashes | No job objects | Process group, cleaned up on a normal exit only |
| Print Screen key | Mac keyboards have none | Mac defaults in 4.2 |

## 5. Building and testing without a Mac

### 5.1 What I tried on this PC

Checked on 2026-12-04, Rust 1.99.1, with `rustup target add aarch64-apple-darwin
x86_64-apple-darwin`, against `main` at `1f5d83cbd`.

**Plain `cargo check` stops in two build scripts.** `libsqlite3-sys` 0.40 (bundled SQLite, used
by `rusqlite` for history) and `ring` 0.17 (TLS for `ureq` through `rustls`) compile C code, and
this PC has no C compiler for Apple targets and no macOS SDK. Both fail with
`failed to find tool "cc"`. Every crate that depends on `lx-core` stops there.

**With a stand-in compiler, the Rust code checks.** `cargo check` never links, so the build
scripts only need their output files to exist. I wrote a 20-line Rust program that writes an
empty file wherever `-o` points and an empty archive for `ar`, built it in the scratchpad, and
pointed `CC_aarch64_apple_darwin`, `AR_aarch64_apple_darwin` and the x86_64 pair at it. Nothing
was downloaded. Results, identical for both targets:

| Crate | Result |
|---|---|
| `lx-core` | 0 errors, 0 warnings |
| `lx-platform` | 0 errors, because `os` does not exist on macOS yet and the crate is empty there |
| `capture-probe`, `latency` | 0 errors; their code is all behind `cfg(windows)` |
| `lawyerx`, bin `lx` | Compiles, 2 unused-import warnings |
| `lawyerx`, bin `lawyerx` | 164 errors: 114 in `gfx.rs`, 19 in `app.rs`, 14 in `main.rs`, 6 in `services.rs`, 2 each in `toolwin.rs`, `recording.rs` and `app/uploads.rs`, 1 each in `overlay.rs`, `mainwin.rs`, `editor.rs` and `debuglog.rs`. All are "cannot find" errors: `windows::` paths, D3D11 types and the missing `os` module |

All of `lawyerx`'s dependencies checked for both Mac targets, including `winit`, `egui-winit`,
`tray-icon`, `muda`, `global-hotkey`, `arboard` and the `objc2` crates.

The 164 errors are a floor. rustc stops after name resolution, so type errors behind them only
appear once the names resolve. Phase 1 will find more.

**What this PC cannot do.** Link a Mac binary: that needs Apple's linker and SDK, and fetching
the SDK means downloading Apple software, which the rules here forbid and Apple's licence ties to
Apple hardware. Run anything for macOS. Check whether an Apple API behaves as its documentation
says.

**What it can do from now on.** Once Phase 1 lands, `cargo check --workspace --target
aarch64-apple-darwin` with the stand-in compiler on this PC catches a `mac/` function whose type
drifted from `win/`, a Windows type that leaked into shared code, and a missing `cfg`. The stand-in
is not in the repository yet. Phase 1 adds it as `tools/fakecc`, and the Windows-hosted CI job in
5.2 uses the same program.

### 5.2 CI on GitHub Actions

Add a `macos` job to `.github/workflows/ci.yml`:

```yaml
  macos:
    strategy:
      matrix:
        runner: [macos-latest, macos-15-intel]
    runs-on: ${{ matrix.runner }}
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: clippy
      - uses: Swatinem/rust-cache@v2
      - run: cargo test --workspace --release
      - run: cargo clippy --workspace --all-targets -- -D warnings
```

`macos-latest` is Apple silicon; `macos-15-intel` is the Intel image ShareX's own workflow uses
(from its `docs/cross-platform.md`). A third job on `windows-latest` runs
`cargo check --workspace --target aarch64-apple-darwin` with the stand-in compiler, which catches
contract drift without a macOS minute.

What a runner can and cannot do, unverified:

- It can build, run `lx-core` tests, run headless Metal tests such as the overlay draw benchmark,
  decode video with AVFoundation, run Vision OCR on a bundled image, and build the `.app` and DMG.
- It probably cannot grant Screen Recording or Accessibility to a fresh binary, so capture,
  snapping and hotkey tests stay `#[ignore]`d there, as screen tests are on the Windows runner.
- Its GPU is virtual, so its timings say nothing about real Macs.

### 5.3 What needs a real Mac

- Every permission flow: first prompt, quit and relaunch, denied state, the monthly re-prompt.
- Capture correctness on Retina, on a 1x external display, across both, with the notch.
- Every timing in 2.4.
- Overlays over full-screen apps, Spaces, Stage Manager, Mission Control.
- Hotkeys from other apps, clashes with system shortcuts, key recording.
- Menu bar icon, Dock, app menu, Finder Quick Actions, login item, `.sxcu` double-click.
- Recording with system audio and microphone, and a playback check of the files.
- Signed and notarized DMG opened on a second Mac.

ShareX's `docs/20261004-macos-test-procedure.md` on `upstream/cross-platform` is a ready hand-test
list in twelve steps. Phase 3 adapts it to LawyerX as `docs/handtest-macos.md`.

A development build needs a stable signing identity on the Mac. TCC ties the Screen Recording
grant to the code signature, so an ad-hoc signed binary loses it on every rebuild (already in
`docs/platforms.md`). A self-signed "LawyerX Dev" certificate in the Mac's keychain fixes that
for development.

## 6. Work plan

### Phase 1: compile on macOS, Windows unchanged

One session, after the nine port sessions have merged, because it touches `app.rs`, `gfx.rs` and
`lx-platform` everywhere.

- Neutral types from 3.1, `common/`, the contract file.
- `mac/` with every module and function from the contract as a stub that returns `None`, `false`
  or `NotSupported`. The app starts on a Mac and shows its windows, even though nothing captures.
- Split `gfx.rs` into `gfx/d3d11.rs` and a `gfx/metal.rs` skeleton.
- Move the window attributes, `MessageBoxW`, `GetDoubleClickTime` and `GetProcessMemoryInfo`
  behind `os::`.
- Switch shortcut checks from `ctrl` to `command` where ShareX means the command key.
- CI: the `macos` jobs and the Windows-hosted cross check.

Done when `cargo check --workspace --target aarch64-apple-darwin` and `x86_64-apple-darwin` show
zero errors on this PC with the stand-in compiler, the macOS CI jobs pass, and section 3.4's
Windows proof passes.

### Phase 2: the backends, in parallel

Each session owns its own files under `lx-platform/src/mac/` and, where named, under
`crates/lawyerx/src`. They share only the contract and the types fixed in Phase 1.

| Session | Owns | Needs from others |
|---|---|---|
| A. Renderer | `gfx/metal.rs`, surfaces, offscreen export, the Metal overlay benchmark | nothing |
| B. Capture | `mac/capture.rs`, `mac/gfx.rs` (monitors, `Gfx`), `mac/geom.rs`, `mac/permissions.rs` | A's `register_frame` for the zero-copy path. B can deliver CPU bitmaps first |
| C. Windows and overlay | `mac/wins.rs` window list, snapping, cursor, window levels and styles, work area, notch | B's `geom.rs` |
| D. Desktop services | `mac/clipboard.rs`, `mac/dragdrop.rs`, `mac/image.rs`, file panels, shell, `mac/print.rs`, `mac/fonts.rs` | nothing |
| E. Shell integration | `mac/ipc.rs`, `mac/keyrec.rs`, `mac/keymap.rs`, hotkey defaults and clashes, autostart, Quick Actions, app menu and Dock in `crates/lawyerx` | nothing |
| F. Recording and video | `mac/record.rs`, `mac/video.rs`, `mac/player.rs`, process groups | B's permission module |
| G. Text and tools | `mac/ocr.rs`, `mac/display.rs`, `mac/inspect.rs` read side, `mac/tools.rs`, hashes into `lx-core` | nothing |
| H. Packaging | `.app` bundle layout, `Info.plist`, `.icns` from `logo.rs`, universal binary with `lipo`, DMG, signing and notarization script, `tools/package-macos.sh` | nothing |

A, D, E, G and H can start on day one of Phase 2. B starts at the same time and finishes after A.
C follows B's coordinate module. F needs B's permission handling. Every Phase 2 session ends with
a CI run on both Mac runners. None of them can finish its hand checks without a Mac.

### Phase 3: on a Mac

Hand test with the adapted ShareX procedure, the performance checks in 2.4, and the gate result
for option B. Fill the macOS column of the parity report.

### Phase 4: differences and messages

Every "Not possible on macOS" row from 4.4 gets its message in the UI. `docs/platforms.md` is
updated from "unverified" to what was measured.

## 7. Definition of "full macOS support"

### 7.1 Parity report with a macOS column

Extend `tools/parity.ps1` with a `$mac` table next to `$windows` and `$jobs`. Each ShareX window,
hotkey task, after-capture task and after-upload task gets one of:

- **Yes**: works on macOS as on Windows, hand-tested on a Mac.
- **Differs**: works, with a documented macOS difference from section 4.
- **Not possible**: macOS forbids it, the reason is shown in the UI, and the row cites section 4.4.
- **Missing**: not done yet.

Full macOS support is: every row that is Ported or Yes on Windows is Yes, Differs or Not possible
on macOS, and no row is Missing. The report counts them the way it counts Windows rows today.

Rows known now to be Differs or Not possible, from ShareX's enums:

| Row | macOS status |
|---|---|
| Hotkey `ActiveWindowTopMost` | Not possible |
| Hotkeys `BorderlessWindow`, `ActiveWindowBorderless`; window `BorderlessWindowWindow` | Not possible |
| Window `InspectWindowWindow` | Differs: read only |
| Hotkey `ScrollingCapture`; windows `ScrollingCaptureWindow`, `ScrollingCaptureRegionWindow` | Differs: mouse wheel only, needs Accessibility |
| Hotkey `BackgroundRemover`; window `BackgroundRemoverWindow` | Not possible or Differs, after the ONNX Runtime decision |
| Hotkeys `PrintScreen`, `RectangleRegion`, `ActiveWindow`, `ScreenRecorder`, `ScreenRecorderGIF` | Differs: Mac default keys |
| Hotkey `ToggleTrayMenu` | Differs: opens the menu bar icon's menu |
| After capture `ShowInExplorer` | Differs: Reveal in Finder |
| Hotkey `OCR`, after capture `DoOCR`; window `OCRWindow` | Differs: Vision languages |
| Window `HotkeySettingsWindow` | Differs: Mac key names and clash check |
| Window `ApplicationSettingsWindow` | Differs: Integration tab shows Quick Actions and login item |
| Window `DisplayDiagnosticsWindow` | Differs: macOS display facts |
| Window `PrintWindow`, after capture `SendImageToPrinter` | Differs: macOS print panel |
| Window `NotificationWindow` | Differs: kept out of the notch |
| Windows `ScreenRecorderBarWindow`, `ActionsToolbarWindow` | Differs: kept out of the notch |

### 7.2 Platform checklist

Each item is tested on a Mac and ticked in `docs/handtest-macos.md`.

- [ ] Signed `.app` opens from the DMG on a Mac that has never seen it, without a Gatekeeper
      warning. Needs a Developer ID, see questions.
- [ ] Universal binary runs natively on Apple silicon and Intel.
- [ ] First capture asks for Screen Recording, the first-run screen explains the relaunch, and
      capture works after it.
- [ ] Region capture on a Retina display is pixel-exact against `screencapture -R` of the same
      area.
- [ ] Region across a Retina and a 1x display comes out at Retina scale with no seam.
- [ ] Overlay covers the menu bar and the notch area and appears over a full-screen app.
- [ ] Recording bar, toolbar, toasts and labels avoid the notch.
- [ ] Window snapping works without Accessibility; control snapping works with it.
- [ ] Default Mac hotkeys work from another app; a clash with Cmd+Shift+4 is reported.
- [ ] Menu bar icon, Dock icon, app menu, Cmd+Q, Cmd+, behave as section 4.1.
- [ ] Finder Quick Actions upload and edit; turning them off removes them.
- [ ] Open at login on and off, across a log out.
- [ ] Clipboard: paste into Preview, Safari, Slack and Pages; copy files into Finder.
- [ ] Recording: MP4 with system audio and microphone plays in QuickTime; GIF converts.
- [ ] OCR returns text for English and one CJK language.
- [ ] Timings in 2.4 meet their targets on the reference Mac, recorded in `docs/benchmarks.md`.
- [ ] CI green on `macos-latest` and `macos-15-intel`.

## 8. Questions only Lars can answer

1. Is there a Mac to test on? Apple silicon or Intel, which model, and which macOS version? Does
   it have a notch and an external display with a different scale?
2. Which macOS versions must LawyerX support? I suggest macOS 14 Sonoma and later:
   `SCScreenshotManager` needs 14. Supporting 12.3 and 13 means a slower capture path through
   `SCStream` one-shots.
3. Apple silicon only, or Intel as well? Intel doubles the test matrix. Apple stopped selling
   Intel Macs in 2023 and, from memory, has said macOS 26 is the last release for Intel Macs.
4. Signing and notarization: is there, or will there be, an Apple Developer Program membership
   ($99 a year) for a Developer ID certificate? Without it, every download shows a Gatekeeper
   warning and users must right-click > Open or clear the quarantine flag.
5. The bundle identifier, such as `com.<you>.lawyerx`. It is part of every TCC permission grant,
   so changing it later makes every user grant permissions again.
6. Background remover on macOS: ship ONNX Runtime's dylib (MIT, tens of MB, size unverified), use the user's own
   copy, or mark it "not available on macOS"?
7. Menu bar and Dock: should LawyerX show a Dock icon all the time, as ShareX's port does, or
   only while one of its windows is open?
8. UI font on macOS: San Francisco is the native choice and what ShareX's Avalonia build gets on a
   Mac. Its metrics differ from Segoe UI, so some ported layouts may need a few points more room.
   Is that acceptable, or should the layouts stay pixel-identical to Windows?
9. Is a GitHub macOS runner acceptable for CI? macOS minutes cost ten times Linux minutes on
   private repositories.

## Sources

- This repository: `crates/lx-platform/src/win/*`, `crates/lawyerx/src/{app,gfx,editor,theme,main,memprobe,pipeline}.rs`, `docs/{decisions,platforms,benchmarks,architecture}.md`, `tools/parity.ps1`, `Cargo.lock`.
- Sibling branches `c/app-windows-cf24a7`, `c/common-dialogs-53ebf5`, `c/image-effects-067a41`,
  `c/pin-capture-02092e`, `c/utility-tools-09bbfd`, `c/video-tools-c59cd8`, `c/integrate`.
- ShareX `upstream/cross-platform` at `97629135e`: `ShareX.Platform.MacOS/*.cs`,
  `ShareX/HotkeyManager.cs`, `docs/cross-platform.md`, `docs/cross-platform-learnings.md`,
  `docs/20261004-macos-test-procedure.md`.
- Crate sources in the local cargo registry: `wgpu-hal-30.0.2`, `egui-wgpu-0.38.0`.
- Apple API names are from memory of Apple's documentation and from the `objc2-*` crates in the
  registry. Each needs checking against the current SDK by whoever writes the code.
