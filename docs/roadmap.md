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
- Post-capture card: thumbnail in the corner, never takes focus, hidden from later captures.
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
- First-run welcome with the shortcuts, and a check of whether Windows owns Print Screen.
- Executable icon, version info and manifest (per-monitor DPI v2, long paths, UTF-8).
- GDI fallback when Desktop Duplication is unavailable.

## How it has been checked

- 110+ automated tests. The editor and palette tests drive the real interface with synthetic
  input against a real Direct3D device, rendering offscreen, and assert on exported pixels.
- Every window has been looked at on the left monitor of the reference machine, started through
  `tools/dev.ps1` so it took no focus and no real input.
- Independent code review (2026-12-03) found 9 defects; all confirmed ones are fixed.
- **Not yet exercised by hand:** real mouse dragging in the overlay and editor, keyboard focus
  in the overlay, three monitors at once, and the real default hotkeys. The machine was in use.

## Next, in order

1. Head-to-head benchmark against ShareX with `bench/latency`, when every screen can be used.
2. Colour picker mode, ruler, capture delay.
3. Workflows: named capture plus task lists bound to their own hotkeys.
4. Drag the capture card into other apps.
5. HDR capture path (FP16 duplication, tone-map with the display's SDR white level).
6. Installer, executable icon, update check that is off by default.
7. macOS and Linux backends (see platforms.md).
## Known gaps and debts

- Memory rises after use (idle 29 MB private, 58 MB after a capture, 106 MB with the editor open)
  and does not fully come back down.
- Shaders are compiled at start (5 ms). Could be precompiled.
- Rotated monitors use the slower GDI path.
- DRM-protected video captures as black. This is Windows' doing and cannot be worked around.
- `windows` crate is 0.61; current is 0.101.
- macOS and Linux backends do not exist. See platforms.md.
- No head-to-head benchmark has been run yet. See benchmarks.md.
