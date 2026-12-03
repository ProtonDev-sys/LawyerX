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
- Uploads engine and ShareX `.sxcu` import (library level, tested against a local server).
- GDI fallback when Desktop Duplication is unavailable.

## How it has been checked

- 110+ automated tests. The editor and palette tests drive the real interface with synthetic
  input against a real Direct3D device, rendering offscreen, and assert on exported pixels.
- Every window has been looked at on the left monitor of the reference machine, started through
  `tools/dev.ps1` so it took no focus and no real input.
- **Not yet exercised by hand:** real mouse dragging in the overlay and editor, keyboard focus
  in the overlay, three monitors at once, and the real default hotkeys. The machine was in use.

## Next, in order

1. Destinations page and upload-after-capture (engine exists), copy link, history URL.
2. Screen recording (MP4, GIF): in progress.
3. Head-to-head benchmark against ShareX with `bench/latency`, when every screen can be used.
4. Pin to screen, colour picker mode, ruler, last-region capture, capture delay.
5. Workflows: named capture plus task lists bound to their own hotkeys.
6. Drag the capture card into other apps.
7. HDR capture path (FP16 duplication, tone-map with the display's SDR white level).
8. Installer, executable icon, update check that is off by default.
9. macOS and Linux backends (see platforms.md).
## Known gaps and debts

- Idle memory 52 MB against a 40 MB target. Suspects: font bytes copied per window, the full
  1 MB icon font, three overlay windows kept alive.
- Shaders are compiled at start (5 ms). Could be precompiled.
- Rotated monitors use the slower GDI path.
- DRM-protected video captures as black. This is Windows' doing and cannot be worked around.
- `windows` crate is 0.61; current is 0.101.
- macOS and Linux backends do not exist. See platforms.md.
- No head-to-head benchmark has been run yet. See benchmarks.md.
