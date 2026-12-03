# Platforms

LawyerX is built and verified on Windows 11 only. This file records what the other platforms
allow, so the shared design does not assume something one of them forbids, and so nothing is
described as supported before it has run there.

## Status

| Platform | State |
|---|---|
| Windows 10 1903+ / 11 | Implemented. Verified on Windows 11 build 26300, one machine. |
| macOS | Not implemented. No Mac was available. |
| Linux X11 | Not implemented. |
| Linux Wayland | Not implemented. |

## Windows limits

- DRM-protected video is black in every capture API.
- The secure desktop (UAC prompts, lock screen) cannot be captured by a normal process.
- Windows allows four duplicating processes per session; LawyerX holds a slot only during a capture.
- Print Screen opens Snipping Tool by default on Windows 11 until the user turns off
  "Use the Print screen key to open screen capture".
- HDR, mixed scale factors, rotated monitors and multi-GPU output have code paths or fallbacks
  but were not testable on the reference machine as configured.

## macOS plan (from research, unverified)

| Need | Approach |
|---|---|
| One-shot capture | `SCScreenshotManager` per display (macOS 14+), `SCStream` for recording |
| Window list | `CGWindowListCopyWindowInfo` for geometry and z-order |
| Overlay | Borderless non-activating `NSPanel` per screen at a shielding window level |
| Hotkey | Carbon `RegisterEventHotKey` (no Accessibility permission) |
| Clipboard | `NSPasteboard` PNG and TIFF |
| OCR | Vision `VNRecognizeTextRequest` |
| Renderer | egui-wgpu on Metal |

Limits to document, not hide: Screen Recording permission with a monthly re-prompt since macOS 15;
development builds need a stable signing identity and an `.app` bundle or the permission is lost
on every rebuild; `CGWindowListCreateImage` is gone from the macOS 15 SDK.

## Linux plan (from research, unverified)

| Need | X11 | Wayland |
|---|---|---|
| Capture | XShm on the root window | Screenshot portal; `wlr-screencopy` or `ext-image-copy-capture` where present; KWin ScreenShot2 on KDE |
| Window list | EWMH `_NET_CLIENT_LIST_STACKING` | Compositor-specific only (Sway IPC, Hyprland); none on GNOME |
| Overlay | Override-redirect window | layer-shell where present; fullscreen toplevel on GNOME |
| Hotkey | `XGrabKey` | GlobalShortcuts portal where present; else the user binds a compositor key to `lawyerx region` |
| Clipboard | Selection owner | data-control where present; on GNOME the process must stay alive |
| Tray | StatusNotifierItem | Same; GNOME needs an extension, so a no-tray mode is required |
| OCR | Tesseract if installed | Same |

What will not work as designed: silent freeze-all-monitors on GNOME (portal shows a one-time
dialog), window snapping on GNOME Wayland, global hotkeys on Sway without a compositor binding.

## What the shared design already does for them

- `lx-core` has no OS calls.
- The app reaches the OS through `lx_platform::os`, one module per OS with the same names.
- Interface code is egui, which runs on all three.
- The command-line control channel doubles as the hotkey fallback where global shortcuts do not exist.
