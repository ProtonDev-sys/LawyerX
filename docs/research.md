# Research notes

Gathered 2026-12-03 by research agents from project repositories, issue trackers and vendor
documentation. Items marked (unverified) were not confirmed in a primary source.

## Competing tools

| Tool | Licence | Stack | Capture | Recurring complaints |
|---|---|---|---|---|
| ShareX 22.5 | GPL-3.0 | C#, WinForms | GDI wrapper (`CaptureRectangleGDI`); HDR handled by colour-correcting the GDI result | Region capture takes about 2 s to start (issue 7784). Region overlay cuts desktop frame rate with VRR (9343). HDR brightness (8895, 8293, 7992). Overlay hidden under always-on-top windows (9373). Dense interface. |
| Flameshot | GPL-3.0+ | C++, Qt 6 | Screenshot first, then fullscreen (unverified) | Start delay up to 3 s (1962, 4591, 4837). Hotkey fails after idle (5078). Fractional-scaling bugs (3792). Leaks (2829, 893). |
| Greenshot | GPL-3.0 | .NET Framework | GDI (unverified), Windows only | Mixed-DPI bugs open for years (227, 540, 605, 370). No HDR (542). Slow releases. |
| Spectacle | GPL-2.0-or-later (probable) | C++, Qt 6, KDE | KWin ScreenShot2 on Wayland (unverified) | Not researched |
| ksnip | GPL-3.0 | C++, Qt | X11, portals | One maintainer, 343 open issues, Wayland failures (1128, 1026), scaling (817, 943) |

No published latency benchmark exists for any of them. The memory figures found online disagree
with each other and are treated as noise.

## Opportunities, most valuable first

1. Overlay in well under 100 ms, every time, including the first press after idle.
2. No frame-rate cost from the overlay.
3. Correct per-monitor DPI handling.
4. Correct HDR tone mapping by default.
5. Stay above always-on-top windows.
6. Floating post-capture thumbnail that can be dragged into other apps (CleanShot X has it; no
   open-source Windows tool does).
7. Built-in OCR and automatic redaction of sensitive text (no open-source tool found with
   auto-redaction).
8. Search across past captures by the text inside them.
9. A simpler surface than ShareX with the same depth underneath.
10. Pin to screen without leaks.
11. Scrolling capture that works.
12. Customisable editor shortcuts and wheel-to-resize annotations (ShareX 9272, 8930).
13. Reliable Wayland capture.
14. Import of existing ShareX uploader definitions, so switching costs nothing.

## Must not regress

ShareX's upload and workflow automation, region modes (last region, active window, monitor),
magnifier and colour picker, recording and GIF; Flameshot's command line and annotate-then-copy
in one step; the instant feel of Win+Shift+S.

## Windows capture facts

- `AcquireNextFrame` times out when nothing changed; a frame can carry only pointer updates
  (`LastPresentTime` zero).
- Duplication is lost on mode change and desktop switch (`ACCESS_LOST`) and must be recreated.
- At most four duplicating processes per session; one duplication per output per process.
- The device must be created on the adapter that owns the output.
- `DuplicateOutput` always converts to BGRA8; `DuplicateOutput1` can return FP16 on HDR desktops.
- SDR white level: `DISPLAYCONFIG_SDR_WHITE_LEVEL`, nits = value / 1000 x 80.
- Rotated outputs are delivered unrotated.
- Windows.Graphics.Capture borderless capture needs consent (`RequestAccessAsync(Borderless)`).
- `Windows.Media.Ocr` returns lines and words with rectangles, only for installed languages;
  the newer `TextRecognizer` needs an NPU.
- Clipboard: publish "PNG" plus CF_DIB; CF_DIBV5 alpha handling varies between applications.

## Rust build tooling

`blaze` (was ra-jit, indexable-inc, YC-backed, 3.1k stars) claims incremental builds up to 92x
faster than Cargo. macOS on Apple silicon and Linux only; no Windows installer; uses its own
nightly; the README advises keeping Cargo as the final word. It affects build time only, never
the speed of the built program. Not adopted (decisions.md D9).
