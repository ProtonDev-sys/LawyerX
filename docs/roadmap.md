# Roadmap

Updated 2026-12-03.

## Works today (Windows, run and checked)

- Resident tray process with native menu, single instance, command line (`region`, `window`,
  `fullscreen`, `cancel`, `quit`).
- Global hotkeys from `settings.json`, with a logged warning when a combination is already taken.
- Region capture overlay on every monitor: frozen frame from the GPU, snap to the window under
  the pointer, free drag across monitors, size badge, magnifier with colour readout and
  coordinates, guides, key hints. Keys: Esc, Enter, Space (move selection), arrows (nudge the
  pointer 1 px, 10 px with Shift), C (copy colour), wheel (magnifier zoom).
- Active-window and all-screens capture without an overlay.
- Clipboard copy (CF_DIB immediately, PNG on demand) and PNG save to `Pictures/LawyerX/YYYY-MM`.
- GDI fallback when Desktop Duplication is unavailable.

## Checked only partly

- The overlay has been verified by screenshot on one monitor with a pretend pointer. Real mouse
  dragging, keyboard focus and three monitors together have unit tests for the logic but have not
  been exercised end to end, because the machine was in use.

## Next, in order

1. Post-capture thumbnail (drag out, click to edit, auto-dismiss), excluded from later captures.
2. Editor: arrow, rectangle, ellipse, line, pen, highlighter, text, step numbers, blur, pixelate,
   redact, crop, undo and redo; copy, save, pin.
3. History with search over OCR text, window title and app.
4. OCR (Windows.Media.Ocr) and sensitive-information detection with one-click redaction.
5. Settings window, hotkey editor, onboarding.
6. Workflows: named capture plus after-capture task lists bound to hotkeys.
7. Uploads: custom HTTP destinations, import of ShareX `.sxcu`, S3-compatible.
8. Screen recording (MP4 through Media Foundation) and GIF.
9. Pin to screen, colour picker mode, ruler.
10. HDR capture path (FP16 duplication, tone-map with the display's SDR white level).
11. Installer, executable icon, auto-start, update check that is off by default.

## Known gaps and debts

- Idle memory 52 MB against a 40 MB target. Suspects: font bytes copied per window, the full
  1 MB icon font, three overlay windows kept alive.
- Shaders are compiled at start (5 ms). Could be precompiled.
- Rotated monitors use the slower GDI path.
- DRM-protected video captures as black. This is Windows' doing and cannot be worked around.
- `windows` crate is 0.61; current is 0.101.
- macOS and Linux backends do not exist. See platforms.md.
- No head-to-head benchmark has been run yet. See benchmarks.md.
