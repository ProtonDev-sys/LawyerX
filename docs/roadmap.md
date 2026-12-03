# Roadmap

Updated 2026-12-03.

## Works today (Windows, run and checked)

- Resident tray process, single instance, command line: `region`, `window`, `fullscreen`, `edit`,
  `show`, `settings`, `palette`, `cancel`, `quit`.
- Global hotkeys, recorded in the Shortcuts page, with a warning when a combination is taken.
- Region capture overlay on every monitor: frozen frame from the GPU, snap to the window under the
  pointer, drag across monitors, size badge, magnifier with colour readout, guides, key hints.
- Active-window and all-screens capture without an overlay.
- Clipboard copy (CF_DIB immediately, PNG on demand) and PNG save to `Pictures/LawyerX/YYYY-MM`.
- Post-capture card: thumbnail in the corner, never takes focus, hidden from later captures. Drag it
  into another app to drop the file there.
- Editor: arrow, line, rectangle, ellipse, pen, highlighter, text, step numbers, blur, pixelate,
  redact, crop, select and move, undo and redo, zoom and pan. Export is rendered by the same code
  that draws the screen. Copy text from the image; find sensitive information and redact it.
- History: every capture gets a row, a thumbnail and its recognised text; search by text, title,
  app or file name; filter by app.
- Command palette: commands and captures in one searchable list, preview pane, action panel.
- Main window: History, After capture, Shortcuts, Settings (theme, start with Windows, privacy).
- Uploads: Destinations page, ShareX `.sxcu` import, upload after capture, link copied, URL kept in
  history. Tested end to end against a local server only.
- Screen recording: record an area to MP4 (hardware H.264, optional system audio) or GIF. The same
  overlay picks the area. A control bar (time, pause, stop) and a frame mark it, both invisible to
  capture. The file goes on the clipboard as a file, into history, and to the upload destination.
- Pin to screen (overlay P, card, editor, palette, `lawyerx pin`): opens where it was taken; drag,
  wheel zoom, Esc closes. Capture last region again.
- Workflows: named captures with their own shortcut, delay and steps (copy, save, upload, editor,
  pin, copy text, card). Delayed region capture (3 or 10 s) from the palette.
- `lx.exe` console tool: capture to file, OCR, monitor list, app commands. Works with no window.
- First-run welcome with the shortcuts, and a check of whether Windows owns Print Screen.
- Executable icon, version info and manifest (per-monitor DPI v2, long paths, UTF-8).
- GDI fallback when Desktop Duplication is unavailable.

## How it has been checked

- 142 automated tests (35 more ignored ones need a screen or run as measurements). The editor and palette tests drive the real interface with synthetic
  input against a real Direct3D device, rendering offscreen, and assert on exported pixels.
- Every window has been looked at on the left monitor of the reference machine, started through
  `tools/dev.ps1` so it took no focus and no real input.
- Two independent code reviews (2026-12-03): 9 and 16 findings. Every confirmed defect is fixed,
  and so are most of the plausible ones.
- Every main-window page, the editor and the palette are rendered offscreen in both themes by the
  tests and checked by eye.
- **Not yet exercised by hand**, because the machine was in use by other work:
  - real mouse dragging in the overlay, the editor, pins, and dragging the card out;
  - keyboard focus in the overlay, and the overlay on three monitors at once;
  - the real default hotkeys;
  - recording with audible system sound;
  - the ShareX comparison (`bench/compare.ps1 -Run`).

## Next, in order

1. Run `bench/compare.ps1 -Run` (head-to-head with ShareX) when every screen can be used.
2. Share one interface context across windows (about 15-20 MB less memory).
3. HDR capture path (FP16 duplication, tone-map with the display's SDR white level). Needs an HDR
   display turned on to verify.
4. Ruler and measuring tools in the overlay; scrolling capture.
5. Installer (MSIX or WiX) and signed releases; an update check that is off by default.
6. macOS and Linux backends (see platforms.md). Neither can be verified on this machine.
## Known gaps and debts

- Each window has its own interface context (fonts, glyph atlas): about 20 MB for seven windows.
  Sharing one context across windows would save most of it.
- Shaders are compiled at start (5 ms). Could be precompiled.
- Rotated monitors use the slower GDI path.
- DRM-protected video captures as black. This is Windows' doing and cannot be worked around.
- `windows` crate is 0.61; current is 0.101.
- macOS and Linux backends do not exist. See platforms.md.
- No head-to-head benchmark has been run yet. See benchmarks.md.
