# Region capture: behaviour and look spec (ShareX 22.5, Avalonia)

Checklist for a 1:1 Rust port of the full-screen region capture overlay. Everything here is taken from the
ShareX 22.5 source in `reference/sharex`. File references are relative to that folder. `RCW` means
`ShareX.ScreenCaptureLib/Presentation/RegionCapture/RegionCaptureWindow.axaml.cs`, `RCW.axaml` its XAML,
`RSO` means `RegionSelectionOverlay.cs`, `MPG` means `MagnifierPixelGrid.cs` (same folder).

## 0. Scope, units and conventions

### 0.1 What uses which window

There are three different full-screen overlays in 22.5. Only the first is "region capture" proper.

| Overlay | Class | Screen | Used by |
|---|---|---|---|
| Region capture | `RegionCaptureWindow` | frozen screenshot | Capture region, Capture last region (fallback), OCR, Pin to screen (from screen), QR scan (region), Analyze image, screen recording (region), auto capture region pick, scrolling capture window pick, "Select region..." in task settings, editor "New from screenshot region" |
| Transparent region | `RegionCaptureTransparentWindow` | live desktop | Capture region (transparent) only |
| Screen color picker | `ShareX.Avalonia/Windows/ScreenColorPickerWindow` | live desktop | Screen color picker hotkey (`ToolsIntegration.PickScreenColorAsync`), the color picker dialog's screen pick (`ColorPickerWindow.axaml.cs:252`), the image editor colour panel's screen pick (`ColorPickerPanel.axaml.cs:215`, default options) |

The screen color picker does **not** use the region capture window in 22.5. It is specified separately in section 9.
The transparent window is specified in section 8.

### 0.2 Units

Three coordinate spaces are used. Every size below is tagged with one of them.

- **[img]** screenshot pixels. Origin is the top-left of `ScreenBounds`. One [img] unit is exactly one physical
  screen pixel. The selection overlay, resize nodes, window hover and all selection maths live here.
- **[dip]** Avalonia device independent pixels of the overlay window. `[dip] = [img] / RenderScaling`, where
  `RenderScaling` is the one scale of the whole overlay window (see 1.3). HUD (magnifier, info labels) and toolbar
  live here.
- **[screen]** physical desktop coordinates (virtual screen). `[screen] = [img] + ScreenBounds.Location`.

HUD and toolbar sizes are additionally multiplied by the **monitor factor** `F = monitorScaling / windowScaling`
(`RCW:1225-1233`), where `monitorScaling` is the scaling of the monitor the element is on. On a single monitor or
same-DPI setup `F = 1`. So a HUD size of N [dip] is `N * monitorScaling` physical px on its monitor.

### 0.2.1 Two different "valid" tests

- **non-empty**: `w > 0 && h > 0` (`RegionSelectionOverlay.IsValid`). Used by all overlay drawing (2.2-2.6), the
  size label (2.11) and `ActiveRectangle`. So the outline, the centre crosshair and the size label appear from the
  first dragged pixel.
- **capturable**: `w >= 5 && h >= 5` (`MinimumSize`), freehand also >= 3 points (`HasValidSelection`,
  `RCW:2448-2459`). Used by input, resize nodes, hover blocking, completion on release, Delete and Enter.

Where this spec says "valid selection" in sections 2.x it means non-empty; in 3.x-6.x it means capturable.

### 0.3 Theme colours used by the overlay

Resolved from `ShareX.Avalonia/Theming/ShareXTheme.axaml` and `ThemeManager.cs`. The window uses the app theme
(`RequestedThemeVariant = ThemeManager.GetCurrentTheme()`, `RCW:137`), default ShareX Dark.

| Resource | Dark | Light |
|---|---|---|
| `ShareX.Brush.Accent.Start` (accent, "FillStart") | `#09AAFF` (default accent) | `#09AAFF` |
| `ShareX.Brush.Accent` (gradient 0,0 to 1,1) | `#09AAFF` to `#0899E6` | same |
| `ShareX.Brush.Accent.Foreground` (on accent) | `#111111` | `#111111` |
| `ShareX.Brush.Text` | `#D8DADB` | `#4E4E4E` |
| `ShareX.Brush.Text.Secondary` | `#D8DADB` | `#4E4E4E` |
| `ShareX.Brush.Background.Main` | `#272727` | `#F5F5F7` |
| `ShareX.Brush.Background.Toolbar` | `#222222` | `#FDFDFD` |
| `ShareX.Brush.Border` | `#1F1F1F` | `#E5E5E8` |
| `ShareX.Brush.Control.Background` | `#2E2E2E` | `#F5F5F7` |
| `ShareX.Brush.Control.Background.Hover` | `#3A3A3A` | `#EBEBEF` |
| `ShareX.Brush.Separator` | `#333333` | `#E3E3E3` |
| `ShareX.FontFamily.Default` | `Segoe UI`, fallback Inter | same |

The accent is user configurable (`ApplicationThemeOptions.DefaultAccentColorHex = "#09AAFF"`). At runtime
`ThemeManager.ApplyAccentColor` (`ThemeManager.cs:343-380`) replaces `Accent.Start` with `AccentPalette.FillStart`
(the accent, nudged only if 4.5:1 text contrast against it fails), `Accent` gradient end with `FillStart` darkened
10% (each channel `* 0.9`, rounded), and `Accent.Foreground` with `OnFill` (`#FFFFFF` or `#111111`). For the default
accent `FillStart = #09AAFF`, `FillEnd = #0899E6`, `OnFill = #111111`.

**Halo colour** (`AccentPalette.GetHaloColor`, `AccentPalette.cs:125-134`): black or white, whichever has the higher
WCAG contrast ratio with the accent (`(Lmax+0.05)/(Lmin+0.05)`, sRGB relative luminance with the 0.03928 threshold).
Ties go to black. Non-solid brush with gradient: first stop; no colour: black. For `#09AAFF` the halo is black.

## 1. Window setup

### 1.1 Who builds the request

`AvaloniaRegionCaptureRequest` (`AvaloniaRegionCaptureRequest.cs`):

| Field | Meaning |
|---|---|
| `Screenshot` | frozen `SKBitmap`, ownership moves to the window |
| `ScreenshotIsOpaque` | all alpha 255; lets the canvas draw the bitmap directly without a copy |
| `ScreenBounds` | [screen] rectangle the screenshot covers |
| `RegionCaptureOptions` | live options object; the window **mutates** it (magnifier size/count, toolbar position, toolbar button size) |
| `ImageEditorOptions` | annotation tool settings |
| `EnableAnnotations` | default `true`; shows the toolbar and allows annotation tools |
| `AllowMultipleRegions` | default `false`; gates `MultiRegionMode` |
| `CursorBitmap`, `CursorPosition` | optional captured cursor, inserted as an image annotation at `CursorPosition` [img] |

Two builders exist:

**A. `ShareX/CaptureHelpers/CaptureRegion.cs:54-128` (Capture region, Capture last region fallback)**
- `screenshot = TaskHelpers.GetScreenshot(taskSettings)` (honours `HDRScreenshotColorCorrection`), then
  `CaptureCursor = false`.
- `ScreenBounds = ActiveMonitorMode ? monitor under the cursor : union of all monitor bounds`.
- Screenshot = `CaptureActiveMonitor()` or `CaptureFullscreen()` of exactly those bounds.
- If `CaptureSettings.ShowCursor` and the cursor is visible: `CursorData.ToBitmap(...)` becomes `CursorBitmap`,
  `CursorPosition = cursorData.DrawPosition - ScreenBounds.Location`.
- `RegionCaptureOptions = taskSettings.CaptureSettingsReference.RegionCaptureOptions` (the real, saved settings
  object, so in-overlay changes persist).
- `ImageEditorOptions = taskSettings.ToolsSettingsReference.ImageEditorOptions`.
- `EnableAnnotations = !AdvancedSettings.RegionCaptureDisableAnnotation` (default `false`, so annotations on).
- `AllowMultipleRegions = true`. `ScreenshotIsOpaque = true`.

**B. `ShareX.ScreenCaptureLib/RegionCaptureTasks.cs:129-159` (every other caller)**
- `options ??= new RegionCaptureOptions()`.
- `new Screenshot { CaptureCursor = false }`: **no HDR correction** (default `false`), no cursor annotation.
- Same bounds/screenshot logic as A. `ImageEditorOptions = new ImageEditorOptions()`.
- `EnableAnnotations = false`, `AllowMultipleRegions = false` (so `MultiRegionMode` is ignored, quick capture
  applies as configured), `ScreenshotIsOpaque = true`.

### 1.2 Window type and count

- **One window**, never one per monitor. It covers `ScreenBounds`: the union of all monitors, or only the active
  monitor when `ActiveMonitorMode` (monitor containing the cursor at capture start, `CaptureHelpers.GetActiveScreenBounds`).
- Borderless (`WindowDecorations="None"`), `CanResize=false`, `ShowInTaskbar=false`, `Topmost=true` in release builds
  (`RCW:139-141`), window background and root grid `Black` (`RCW.axaml:11,48`). Title "Region capture"
  (`Strings.BaseRegionForm_InitializeComponent_Region_capture`).
- **Frozen**: the screenshot is taken before the window is created and shown under the overlay. Gaps in non
  rectangular monitor layouts are black (GDI `BitBlt(SRCCOPY|CAPTUREBLT)` from the desktop DC into a zeroed DIB, alpha
  forced to 255; `WindowsImageInterop.Capture`).
- Live mode exists only as the separate transparent window (section 8).

### 1.3 DPI handling

Observable behaviour to reproduce:
- The window is exactly `ScreenBounds` in physical pixels, at `ScreenBounds.Location`.
- It has **one** scale for its whole lifetime: the DPI of the monitor that `MonitorFromRect(ScreenBounds,
  MONITOR_DEFAULTTONEAREST)` returns (the monitor it overlaps most). It must never rescale when Windows sends
  `WM_DPICHANGED`.
- The screenshot is shown 1:1: one screenshot pixel on one physical pixel (editor `Zoom = 1`, `DpiScale = scaling`,
  `RCW:2589-2606`).
- Selection overlay and resize nodes are in [img] (`LayoutTransform = Scale(1/scaling)`, `RCW:2593`), so a 1 unit
  pen is one physical pixel.
- HUD and toolbar are in [dip] times the monitor factor `F` of the monitor they are on (0.2).
- Custom cursors are re-created at the scaling of the monitor under the pointer whenever it changes by >= 0.001
  (`RCW:1236-1252`).

Avalonia workarounds behind this (port only the effect, not necessarily the mechanism), `RCW:2555-2585`,
`RegionCaptureFixedScale.cs`:
1. Set `Position` once, while the HWND is still small, to the top-left of the DPI anchor monitor
   (`GetDpiAnchor`), so Avalonia and Windows agree on the scale.
2. Subclass the HWND (`SetWindowSubclass`, id `0x53585343` "SXSC") and swallow `WM_DPICHANGED` (`0x02E0`, return 0);
   remove the subclass on `WM_NCDESTROY` (`0x0082`).
3. `Width = ScreenBounds.Width / RenderScaling`, `Height = ScreenBounds.Height / RenderScaling`.
4. `EnsureWindowPosition`: if `GetWindowRect` is not at `ScreenBounds.X/Y`, `SetWindowPos(x, y, 0, 0,
   SWP_NOSIZE|SWP_NOZORDER|SWP_NOACTIVATE)` (`Helpers.cs:919-935`).
5. On `Opened` steps 3 and 4 run again, and if `RenderScaling` changed since the transforms were built, the
   transforms and cursors are rebuilt (`RCW:573-578`).

### 1.4 HDR

No HDR rendering in the overlay. The frozen screenshot is an 8-bit BGRA `SKBitmap`. Only builder A applies
`HDRScreenshotColorCorrection` (task setting, default off), which calls `HDRScreenCapture.ApplyColorCorrection` on
the captured bitmap before the overlay opens (DXGI output capture of HDR outputs, tone mapped into the SDR bitmap).
Builder B callers (OCR, pin, recording region, ...) never apply it. The tone-mapping maths is out of scope here
(see section 10).

### 1.5 Open sequence

`RegionCaptureIntegration.CaptureAsync` posts to the UI thread: `ImageEditorIntegration.Initialize()`, new window,
`await window.CaptureAsync()` (`RegionCaptureIntegration.cs:55-96`).

Constructor (`RCW:135-160`, `380-433`):
1. Theme set, XAML loaded, topmost (release).
2. Tunnel handlers with `handledEventsToo` for PointerPressed/Moved/Released and KeyDown (toolbar follow logic,
   annotation-mode mouse actions).
3. `_imageWidth/_imageHeight = max(1, ScreenBounds.Width/Height)`.
4. `ActiveMonitorMode` -> `LockCursorToWindow`: on every `Activated`, `ClipCursor(GetWindowRect)`; on
   `Deactivated` and `Closed`, `ClipCursor(NULL)` (`Helpers.cs:937-953`).
5. Editor view model created with file menu, task buttons, bottom toolbar, toolbars, start screen, continue
   workflow and auto-expand canvas all off. Host toolbar items set (section 5). Toolbar hidden when
   `!EnableAnnotations`. Tool options row off. Compact toolbar applied.
6. Input surface sized `_imageWidth x _imageHeight` [img]. Overlay: dim alpha, `DimAllExceptSelection`,
   `ShowCenterCrosshair`, `ShowCursorCrosshair = ShowScreenCrosshair`.
7. Cursor = crosshair at the DPI-anchor monitor scaling. 8 resize nodes created (hidden).
8. Magnifier shape applied, magnifier/info visibility from options. Region tool active, shape Rectangle, the
   Rectangle region toolbar item marked active.

`CaptureAsync` (`RCW:162-185`): `ConfigureInitialPixelBounds` (1.3), then `PrepareWorkspace` before `Show()` so the
first frame already has the screenshot: pixel transforms, editor in fullscreen-workspace mode (no margins, hidden
scrollbars), screenshot loaded (directly if opaque), cursor bitmap inserted as an image annotation (not marked dirty).
Startup exception: window closes, task faults with it.

`Opened` (`RCW:563-617`):
1. Pixel size and position re-applied (1.3).
2. If a cursor annotation was inserted, `ActivateRegionTool()` (inserting an image switches the editor tool).
3. `Activate()`, `Focus()`, input surface focused.
4. Cursor position read (`GetCursorPos`), stored as last pointer point (clamped to [img] bounds). The OS cursor is
   **not** moved.
5. Toolbar positioned for the cursor's monitor (5.5). HUD updated at the cursor (magnifier and info appear
   immediately, before any mouse move).
6. Window list loaded in the background (section 4).
7. After `RegionCaptureOptions.InputDelay = 500` ms, `_keyboardInputEnabled = true` (1.6).

Cursor appearance on open: custom crosshair (`ShareX.Avalonia/Assets/Crosshair.cur`, 32x32, 1 bpp, hotspot 15,15).
No window transition is disabled on open.

### 1.6 What the 500 ms input delay gates

Only keyboard handling inside `RegionCaptureWindow.OnKeyDown` and the toolbar-follow tunnel handler:
Tab region hotkey, Ctrl+H, Shift during creation, Enter, Space, `~`, arrows, Delete (`RCW:240-258`), and "a key
stops the toolbar following the pointer" (`RCW:1469`). **Not gated**: Escape (handled on KeyUp, `RCW:340`), all mouse
input and the wheel. Inferred, not verified at runtime: editor shortcuts that fall through to the editor (5.7),
including letter tool hotkeys, are not gated either, because the window's `OnKeyDown` returns without handling them
during the delay.

### 1.7 Warm-up

At app idle the main window calls `RegionCaptureIntegration.WarmUp()` (`MainWindow.axaml.cs:319`): builds a hidden
window with a 64x64 blank screenshot, default options, runs `PrepareWorkspace`, measure/arrange and one off-screen
render, then closes it. Purpose: first real capture opens as fast as later ones. User settings are not touched.

### 1.8 Transparent mode

"Capture region (transparent)" uses a different, much simpler window over the live desktop. See section 8.

## 2. Drawing

### 2.1 Layer order (bottom to top), `RCW.axaml:48-159`

1. Window/root background `#000000`.
2. Editor workspace: the screenshot at 1:1, then annotations (including the cursor image annotation).
3. Region layer in [img] (hidden in annotation mode unless a region exists and quick capture is off, 3.9):
   a. `RegionSelectionOverlay`: dim, region outlines, centre crosshair, screen crosshair (2.2-2.6).
   b. Resize nodes canvas (2.7).
4. HUD canvas in [dip], not hit-testable: magnifier panel (magnifier + pointer info) then selection info label
   (the label draws above the magnifier when they overlap).
5. Toolbar canvas in [dip] (section 5).

### 2.2 Overlay render order (`RSO:257-351`)

Each `Render`:
1. `surface = (0, 0, imageWidth, imageHeight)` [img].
2. `active = ActiveRectangle ∩ surface`, where `ActiveRectangle` is the selection bounds if valid (w>0 and h>0),
   else the hover rectangle. `activeRegion` = the selection with clipped bounds, or `(HoverShape, active)`.
3. `extraHover` = hover rectangle ∩ surface, only when `ShowHoverWithSelection` (multi-region mode, idle) and a
   valid selection exists and hover != selection bounds.
4. Dim (2.3).
5. Outline every added multi-region region (clipped to surface).
6. Outline `extraHover`.
7. Outline `activeRegion`; then, if `ShowCenterCrosshair` and the selection (not just a hover) is valid, the centre
   crosshair of the selection bounds.
8. If `ShowCursorCrosshair`, the screen crosshair.

The overlay redraws only when one of its properties changes (selection, hover rect, hover shape, regions, flags,
dim alpha, accent) or the cursor position changes while the screen crosshair is on.

### 2.3 Background dim

- Brush: solid `ARGB(a, 0, 0, 0)`. `a = 0` if `BackgroundDimStrength <= 0`, else
  `clamp(round(BackgroundDimStrength / 100 * 255), 0, 255)` (`RCW:2619-2627`, .NET `Math.Round` = banker's rounding).
  Default `BackgroundDimStrength = 20` -> `a = 51` -> `#33000000`. Strength 100 -> fully black.
- No dim at all when `a == 0`.
- `undimmed` = nothing if `DimAllExceptSelection && (IsSelectionPending || no valid selection)`; else `active`.
  So by default the hovered window is shown undimmed ("spotlight"); with `DimAllExceptSelection` (default `false`) a
  hover, and a press on a hover that has not been released or dragged, stays dimmed and is only outlined.
- Cases (`RSO:276-320`):
  1. Any non-rectangle involved (active region is ellipse/freehand, extra hover is an ellipse, or any added region is
     not a rectangle): fill one geometry = surface minus (all added regions, `activeRegion` if `undimmed` valid, and
     `extraHover` as `HoverShape` unless `DimAllExceptSelection`) via repeated `CombinedGeometry(Exclude)`. Freehand
     geometry uses the EvenOdd fill rule.
  2. Else, if there are added regions or an extra hover: rectangles = added region bounds, `undimmed`, and
     `extraHover` unless `DimAllExceptSelection`; the uncovered part of the surface is split into non-overlapping
     rectangles (`GetUncoveredRectangles`, vertical column sweep over all distinct left/right edges, each column
     filled top to bottom between merged spans) and each is filled once. No double dimming, no seams.
  3. Else if `undimmed` is valid: four rectangles around it (top full width, left and right at the clear rect's
     height, bottom full width); empty ones skipped.
  4. Else fill the whole surface.
- Added multi-region regions are always undimmed, even with `DimAllExceptSelection`.

### 2.4 Region outline ("ant" border)

- Pens (`RSO:250-253, 362-390`):
  - Base pen: `AccentBrush` (accent `FillStart`), thickness 1 [img], solid.
  - Dash pen: halo colour with alpha 230 (`#E6000000` for a black halo, `#E6FFFFFF` for white), thickness 1,
    dash array `[5, 5]` (in pen widths = 5 px on, 5 px off), dash offset 0.
- **No animation.** The dash offset is constant 0; there is no marching-ants timer.
- Rectangle: outline rect = `(x + 0.5, y + 0.5, max(0, w - 1), max(0, h - 1))` [img] so the 1 px line covers the
  outermost pixel row/column of the region. Draw the base pen rectangle, then four separate dash lines:
  top-left to top-right, top-left to bottom-left, top-right to bottom-right, bottom-left to bottom-right. Each line
  starts its dash pattern at its own start point.
- Ellipse: `EllipseGeometry` of the same deflated rect; base pen then dash pen over the whole geometry.
- Freehand: polygon through the points offset by (+0.5, +0.5), closed; base pen then dash pen. Fewer than 2 points:
  nothing.
- Same style for the selection, a hovered window/control, added regions and the extra hover. There is no different
  colour for hover vs selection.

### 2.5 Centre crosshair (`RSO:415-430`)

Drawn only for a valid selection (not a hover), when `ShowCenterCrosshair` (default `true`).
- `cx = floor(center.X)`, `cy = floor(center.Y)` of the selection bounds [img].
- A "pixel cross": horizontal bar `(cx - 10, cy, 21, 1)` and vertical bar `(cx, cy - 10, 1, 21)` [img], filled.
- First the halo-colour cross at `(cx - 1, cy - 1)` (opaque halo, no alpha), then the accent cross at `(cx, cy)`.

### 2.6 Screen crosshair (`RSO:392-413`)

When `ShowScreenCrosshair` (default `false`) and the region tool is active (hidden in annotation mode).
- `x = clamp(floor(cursor.X), 0, w - 1) + 0.5`, `y = clamp(floor(cursor.Y), 0, h - 1) + 0.5` [img].
- Four ant lines (base accent pen, then the dash pen): `(0, y)-(x - 5, y)`, `(x + 5, y)-(w, y)`,
  `(x, 0)-(x, y - 5)`, `(x, y + 5)-(x, h)`. Gap 5 px each side of the cursor pixel centre. A line whose end is not
  past its start on either axis is skipped.
- Spans the whole window (all monitors).

### 2.7 Resize nodes (`SelectionResizeNode.cs`, `RCW:480-516`)

- 8 nodes: TopLeft, TopCenter, TopRight, RightCenter, BottomRight, BottomCenter, BottomLeft, LeftCenter.
- Each: 15 x 15 [img] (= physical px), white fill, corner radius 10 (renders as a circle), box shadow offset 0,0,
  blur 8, spread 0, `#64000000`; z-index 2; no layout rounding.
- Centred on the selection bounds' corners and edge midpoints (`Left/Center.X/Right`, `Top/Center.Y/Bottom`, no 0.5
  offset): top-left of the node = position - 7.5.
- Cursor over a node: open hand (`openhand.cur`, 32x32, hotspot 7,5, scaled to monitor scaling).
- Visible only when idle, quick capture is off, the selection is capturable (>= 5 x 5) and not freehand (3.6).

### 2.8 Hovered window/control highlight

No separate style: the hovered rectangle (clipped to the screenshot) is the `ActiveRectangle` when there is no valid
selection, so it is drawn with the ant outline (2.4), undimmed (unless `DimAllExceptSelection`), and its size label
is shown (2.11). With the ellipse region tool the hover is drawn and undimmed as the inscribed ellipse. No hover
with the freehand tool.

### 2.9 Magnifier (`RCW.axaml:72-113`, `RCW:435-478, 1855-2035`, `MPG`)

Visible when `ShowMagnifier` (default `true`) and not hidden by the wheel (3.8), region tool active.

Geometry, all [dip] before the monitor factor `F`:
- `MagnifierSize` clamped to 50..500 (default 150) and written back to the options. `outer = MagnifierSize + 2`.
- Circle (default): white filled ellipse `outer x outer`; content `MagnifierSize x MagnifierSize` centred in it
  (1 [dip] white ring) and clipped to an ellipse; black ellipse stroke thickness 1 of size `MagnifierSize` on top
  (stroke inside the content circle).
- Square (`UseSquareMagnifier`): white filled square `outer x outer`, content not clipped, black 1 [dip] border
  of size `MagnifierSize` (aliased edges).

Content:
- A `count x count` BGRA premultiplied bitmap, drawn stretched to `MagnifierSize` with nearest-neighbour sampling.
- `count = NormalizeMagnifierPixelCount(MagnifierPixelCount)` (`RCW:2010-2035`):
  `max = clamp(floor(MagnifierSize * RenderScaling / 3), 3, 35)`, made odd by `-1` if even;
  `count = clamp(requested, 3, max)`, made odd by `+1` if below max else `-1`. Written back to options. Default 15.
- Sampling (`RCW:1928-1965`): centre `(round(p.X), round(p.Y))` [img]; each cell
  `(clamp(cx + i - count/2, 0, w - 1), clamp(cy + j - count/2, 0, h - 1))`: edge pixels repeat near the edges.
  Pixels come from the **raw screenshot** (`GetWorkspacePixel`), not annotations and not the cursor annotation.
- Default: 15 cells over 150 [dip] = 10 [dip] per cell.

Pixel grid overlay (`MPG:61-142`), computed in physical pixels, all snapped with round-half-away-from-zero.
`origin` = the control's top-left in window [dip] times `RenderScaling` only; sizes use `scale = RenderScaling * F`
(the panel's render transform M11). Draw order: tint band, then grid lines, then centre outline; every rectangle is
drawn separately, so where a grid line crosses another or the band, the alphas compound (crossings and the band get
darker):
- `left, top, right, bottom` = physical edges of the 150-ish content box; cell boundary `k` at
  `snap(origin + k * size * scale / count)`; `c = count / 2` (centre index); `cL, cT, cR, cB` = centre cell edges.
- Centre-cell band, accent brush at opacity `75/255` (about 29.4%), four rectangles (half-open physical ranges):
  `[left, cL) x [cT, cB - 1)`, `[cR, right) x [cT, cB - 1)`, `[cL, cR - 1) x [top, cT)`, `[cL, cR - 1) x [cB, bottom)`.
  This tints the centre row and column outside the centre cell.
- Grid lines: for `k = 1 .. count-1`, a 1 physical px vertical line covering `[xk - 1, xk)` over the full height and a
  1 px horizontal line `[yk - 1, yk)` over the full width, colour `#4B000000` (black, alpha 75). Lines sit on the
  physical pixel just before each cell boundary.
- Centre cell outline: black 1 px rectangle outline with outer bounds `[cL - 1, cR) x [cT - 1, cB)`, then white 1 px
  outline inside it `[cL, cR - 1) x [cT, cB - 1)`.
- The grid is inside the content, so the circle clip applies.

Placement (`RCW:1880-1886, 2124-2162`):
- `pointer = imagePoint / max(1, RenderScaling)` [dip]; area = bounds [dip] of the monitor containing the pointer
  (`GetMonitorBounds`, clipped to the window; whole window if none).
- Offset `18 * F` [dip]. Panel size = laid-out size (fallback `outer` wide, `outer + 53` high) times `F`.
- `x = pointer.X + offset`; if `x + width > area.Right`, `x = pointer.X - width - offset`.
  `y = pointer.Y + offset`; if `y + height > area.Bottom`, `y = pointer.Y - height - offset`.
- Clamp to `[area.Left, max(area.Left, area.Right - width)]` and the same for Y.
- Snap to whole physical pixels: `round(v * RenderScaling) / RenderScaling`.
- The panel is a vertical stack, spacing 10 [dip]: magnifier, then the pointer info label centred horizontally under it.
  It is scaled by `F` around its top-left.
- Updated on every pointer move in the region tool, during every interaction (also while dragging), and on wheel.

### 2.10 Pointer info label

- Visible when `ShowInfo` (default `true`), region tool active. If the magnifier is hidden but info is on, the panel
  is just this label at the same placement.
- Border: padding 7,4 [dip], corner radius 5, background `Background.Main`, border 1 [dip] `Border` colour.
- Text: font size 12 [dip], SemiBold, `Text` colour, centred, default font family.
- Content (`RCW:1896-1926`), with `ix = clamp(round(p.X), 0, w-1)`, `iy` likewise, `sx/sy` = [screen] of that pixel:
  - `UseCustomInfoText == false` (default): `X: {sx} Y: {sy}`.
  - `UseCustomInfoText == true` and `CustomInfoText` not empty: `CodeMenuEntryPixelInfo.Parse(CustomInfoText, color, (sx, sy))`
    with the raw screenshot pixel colour (2.10.1). Default custom text `X: $x, Y: $y$nR: $r, G: $g, B: $b$nHex: $hex`.
  - `UseCustomInfoText == true` and text empty: `RGB: {r}, {g}, {b}\nHex: {RRGGBB}\nX: {sx} Y: {sy}` (newline =
    `Environment.NewLine`).

#### 2.10.1 `$` codes (`ShareX.HelpersLib/NameParser/CodeMenuEntryPixelInfo.cs:68-114`)

Replacements run in exactly this order (order matters, `$r` would otherwise eat `$r255`). "ci" = case-insensitive,
"cs" = case-sensitive (ordinal).

1. `$r255`, `$g255`, `$b255` (ci) -> decimal 0-255.
2. `$rHEX`, `$gHEX`, `$bHEX` (cs) -> `X2` upper hex.
3. `$rhex`, `$ghex`, `$bhex` (ci) -> lower hex (any remaining case variant becomes lower).
4. `$HEX` (cs) -> `RRGGBB` upper.
5. `$hex` (ci) -> `rrggbb` lower.
6. `$c100`, `$m100`, `$y100`, `$k100` (ci) -> CMYK x100 rounded to 2 decimals (away from zero), current culture
   formatting. CMYK: black -> (0,0,0,1); else `c = 1 - R/255` etc., `k = min(c,m,y)`, `c = (c - k)/(1 - k)`.
7. `$name` (ci) -> closest known colour name (`ColorHelpers.GetColorName`, proper-cased with spaces, e.g. "Alice blue").
8. `$x`, `$y` (ci) -> [screen] position.
9. `$n` (ci) -> newline.
10. `$r1{n}`, `$g1{n}`, `$b1{n}` (ci, n clamped 0..15) -> `round(c/255, n)` away from zero.
11. `$r1`, `$g1`, `$b1` (ci) -> 3 decimals.
12. `$r`, `$g`, `$b` (ci) -> decimal 0-255 (legacy).

Descriptions (for a code menu): Red/Green/Blue color (0-255); Red/Green/Blue hex color value (00-FF / 00-ff);
Hex color value (Uppercase / Lowercase); Cyan/Magenta/Yellow/Key color (0-100); Color name; X position; Y position;
New line; Red/Green/Blue color (0-1). Specify decimal precision with {n}, defaults to 3.

### 2.11 Selection size label (`RCW:2037-2091`)

- Visible when `ShowInfo` and `ActiveRectangle` is valid: the selection, or the hovered window when nothing is
  selected. Hidden in annotation mode and when the selection is cleared.
- Same border and text style as 2.10 (padding 7,4, radius 5, 12 SemiBold), not centred.
- Text: `X: {sx} Y: {sy} W: {w} H: {h}` with `w = max(1, round(width))`, `h = max(1, round(height))`,
  `sx = ScreenBounds.X + round(sel.X)`, `sy` likewise ([screen]).
- Placement [dip], `s = max(1, RenderScaling)`, size = laid-out size (fallback 100 x 36) times `F`:
  - Preferred: below the selection, `y = sel.Bottom / s + 8 * F`, on the monitor containing `(sel.Left, max(sel.Top, sel.Bottom - 1))`.
  - If `y + height > area.Bottom`: above, `y = sel.Top / s - height`, monitor of `(sel.Left, sel.Top)` (its `F`).
  - `x = clamp(sel.Left / s, area.Left, max(area.Left, area.Right - width))`, `y` clamped likewise.
  - Scaled by `F` around its top-left.
- Refreshed on every hover change, selection change, and HUD update.

### 2.12 Things that are not drawn

No marching animation, no handles in quick-capture mode, no per-monitor outlines, no "Press Esc" hint text, no
FPS/debug text, no crosshair lines in the magnifier other than the centre band, no colour swatch in the region
overlay.

## 3. Input

### 3.1 State

- Tool: **region tool** (default) or **annotation tool** (an editor tool, only with `EnableAnnotations`).
- Region shape: Rectangle (default), Ellipse or Freehand (toolbar items, section 5). Remembered while the window lives.
- Interaction (`RCW:2636-2643`): `None`, `PendingHover` (pressed on a hovered window, not yet dragged), `Creating`,
  `Moving`, `Resizing`.
- Selection: one `CaptureRegion(Shape, Bounds [img], Points?)`. Valid (`RCW:2448-2459`) when
  `Bounds.Width >= 5 && Bounds.Height >= 5` (`MinimumSize = 5`) and, for freehand, at least 3 points.
- Added regions (multi-region mode only): list, the selection is the one being drawn/edited.
- Effective modes: `IsMultiRegionMode = AllowMultipleRegions && MultiRegionMode` (default `false`);
  `IsQuickCapture = QuickCapture && !IsMultiRegionMode` (default `QuickCapture = true`).
- All pointer positions are clamped to `[0, w] x [0, h]` [img] (`RCW:2540-2546`).

### 3.2 Left button in the region tool (`RCW:731-979`)

Press (only `PointerUpdateKind.LeftButtonPressed`), checks in order:
1. `ClickCount >= 2` and the point is inside the selection or any added region (shape-exact test, 3.10): **complete
   now** with all regions.
2. Pressed on a resize node: `Resizing`, apply immediately.
3. Inside a valid selection: `Moving`.
4. Inside an added region (topmost = last added first): that region is taken out of the list, the current valid
   selection is added to the list, the pressed region becomes the selection, `Moving`.
5. A hover rectangle exists: current selection added to the list (multi only), selection = `(HoverShape, hoverRect)`
   with the hovered window remembered as the selected candidate, `PendingHover` (overlay `IsSelectionPending = true`).
6. Otherwise: current selection added to the list (multi only); new empty selection of the current shape (freehand:
   point list starts with the press point); `Creating`.

Then for `Creating`/`PendingHover` the press point becomes the creation anchor and "Ctrl was held at press" is
recorded. Resize nodes are hidden. Moving/Resizing switch the cursor to the closed hand (`closedhand.cur`, 32x32,
hotspot 7,5). The pointer is captured.

Move (every pointer move; the HUD updates first):
- `None`: update the hover (section 4).
- `PendingHover`: when the distance from the press point is >= 4 [img] (Euclidean), switch to `Creating`, forget
  the candidate, start a new empty selection of `HoverShape` and update it as below.
- `Creating`, freehand: add the point unless equal to the last one. With Shift held the last point is replaced
  instead (the segment from the previous point follows the pointer: a straight edge); the first Shift move appends,
  later Shift moves replace. Bounds = min/max of the points (width = max - min, no +1).
- `Creating`, rectangle/ellipse (`RCW:1778-1834`):
  - Ctrl held and the selection already has a size and (already moving, or Ctrl was not held at the previous update):
    **move** the whole selection by the pointer delta since the last update (clamped inside the image) and shift the
    anchor by the same amount. So Ctrl held at press does not move until it is released and pressed again.
  - Otherwise the selection is the pixel rectangle from the anchor to the pointer (`CreatePixelRectangle`,
    `RSO:539-557`): both points rounded to whole pixels and clamped to `[0, w-1]`, `x = min`, `w = |dx| + 1`. Both end
    pixels are included (dragging from the first to the last pixel of a 1920 px screen gives 1920).
  - Shift: square. `side = max(|dx|, |dy|)` limited by the room in the drag direction
    (`dx < 0 ? anchor.X : w - 1 - anchor.X`, same for Y), then the pixel rectangle to `anchor ± side`.
  - Pressing or releasing Shift during creation re-applies this at the last creation point immediately
    (`RCW:261-267, 332-338`). Releasing Ctrl resets the Ctrl-move state (`RCW:325-330`).
- `Moving`: selection = start region offset by (pointer - press point), clamped so it stays inside the image;
  freehand points move with it.
- `Resizing`: `SelectionResizeNode.Resize(start bounds, node, pointer - node position)` with minimum size 1 x 1 [img]:
  right/bottom edges add the delta, left/top edges move by `min(size - 1, delta)`. No clamping beyond intersecting with
  the image. No aspect lock.
- Every selection change is intersected with the image bounds and refreshes nodes and the size label.

Release (only `LeftButtonReleased`, and only if an interaction is running):
1. Release capture, `None`, cursor back to crosshair, Ctrl state reset.
2. Freehand: the point list is frozen into the selection.
3. If the selection is not valid: if a hover rectangle exists use it (with the candidate), else clear the selection.
4. Valid selection and quick capture: **complete** with that one region (no added regions exist in quick mode).
5. Otherwise show the resize nodes if resizable (valid and not freehand), and refresh hover and HUD.

Consequences: a click (no drag) on a hovered window captures that window or control in quick mode. A click with no
hover does nothing. A drag smaller than 5 x 5 does nothing, except when the drag started on a hovered entry: hover is
not recomputed during a drag, so the hover rectangle left over from the press is used and that entry is captured.

### 3.3 Right button

Region tool (`RCW:747-751, 981-1016`):
- Press while `Creating` or `PendingHover`: cancel the region being drawn (selection cleared, capture released), and
  swallow the next right release. Release while creating also clears it.
- Otherwise the press does nothing; the action runs on **release**: `RegionCaptureActionRightClick` (3.5) unless
  swallowed.

Annotation tool (`RCW:1538-1548, 1569-1594`): press on the editor (not a modal, not the editor notification host)
is swallowed and remembered; on release `RunAnnotationCaptureAction(RightClick, point)`:
`RemoveShapeCancelCapture` deletes the topmost annotation of the active tool under the pointer, else cancels;
`RemoveShape` only deletes; anything else runs as in 3.5.

### 3.4 Middle, X1, X2

Act on **press**. Region tool (`RCW:753-772`): checked after the right button, using "button is held" flags, in
order middle, X1, X2: run `RegionCaptureActionMiddleClick` / `X1Click` / `X2Click`. Annotation tool
(`RCW:1505-1536`): same actions through `RunAnnotationCaptureAction` (Remove* variants act on annotations). The
middle release in annotation mode is swallowed.

### 3.5 `RegionCaptureAction` values (`Enums.cs:212-223`, `RCW:2164-2210`)

| Value | English name | Effect |
|---|---|---|
| `None` | Do nothing | nothing |
| `CancelCapture` | Cancel capture | cancel (result null) |
| `RemoveShapeCancelCapture` | Remove shape or cancel capture | if the last pointer point is inside the selection: clear it; else if inside an added region: remove the topmost; else cancel |
| `RemoveShape` | Remove shape | as above without cancelling |
| `SwapToolType` | Swap tool type | region tool -> annotation tool (no-op without annotations); annotation -> region tool |
| `CaptureFullscreen` | Capture fullscreen | complete with `(0, 0, w, h)` = the whole screenshot, no window info |
| `CaptureActiveMonitor` | Capture active monitor | complete with the monitor under the last pointer point ∩ image, no window info; nothing if no monitor |
| `CaptureLastRegion` | Capture last region | complete with the last captured region(s) ∩ `ScreenBounds`, no window info; nothing if none yet |
| `CaptureSelection` | Capture selected region | `TryCompleteSelection` (3.7) |

Defaults: right = `RemoveShapeCancelCapture`, middle = `SwapToolType`, X1 = `CaptureFullscreen`,
X2 = `CaptureActiveMonitor`.

"Last region" is process-wide static state (`RegionCaptureIntegration.LastRegionRectangle` = bounds,
`LastRegionRectangles` = each region) set on every completed capture and by the transparent window.

### 3.6 Selection editing after release (quick capture off or multi-region)

- The selection stays with 8 resize nodes (2.7) unless freehand.
- Drag inside: move. Drag a node: resize. Drag outside: start a new selection (the old one is discarded in single
  mode, kept as an added region in multi mode).
- Hover is blocked while a valid selection exists (single mode) or while the pointer is inside any region (multi).
- No keyboard nudging of the selection (arrow keys move the OS cursor, 3.7).
- Complete with Enter, double-click inside, or `CaptureSelection` action.

### 3.7 Keyboard (`RCW:236-353`)

Handled by the window first; unhandled keys fall through to the editor (5.7).

| Key | Condition | Effect |
|---|---|---|
| Tab | input enabled, no modal | toolbar hotkey lookup (Tab is the default Rectangle region hotkey): switch to the rectangle region tool. Without annotations no item has it, so nothing |
| Ctrl+H | input enabled | toggle the toolbar `hidden` class (5.6). Handled before anything else |
| Shift down/up | creating | re-apply square constraint immediately |
| Enter | not a text box, no modal | `TryCompleteSelection`: if no region and region tool active and a hover exists, select the hover; complete if any region exists. Otherwise falls through |
| Space | region tool | complete with the whole screenshot (all monitors, or the one monitor in active monitor mode), no window info |
| `~` (`Key.OemTilde`) | region tool | complete with the active monitor (under the last pointer point) |
| Arrows | region tool | move the OS cursor by 1 px, Shift: 10 px (`SetCursorPos`); the HUD follows through the resulting pointer move |
| Delete | region tool and any region | valid selection: clear it; else remove the last added region |
| Escape (KeyUp, no modifiers) | always (not gated) | annotation tool: first try the editor's staged cancel (close modal, close effects panel, cancel canvas resize/clone/crop, deselect shape); otherwise **cancel capture**. Region tool: cancel capture immediately, even with a selection |
| Ctrl up | creating/pending | reset Ctrl-move state |

Any key down other than Shift/Ctrl/Alt/Win (after the input delay) stops the toolbar following the pointer (5.5).

### 3.8 Mouse wheel (`RCW:1020-1119`)

Over the capture surface, region tool only (handled). Over the toolbar: see 5.4.
- Horizontal-only wheel: ignored. `up = sign(Delta.Y) > 0`.
- `ShowMagnifier == false`: nothing.
- Magnifier hidden by the wheel: wheel up shows it again at the size/zoom it had; wheel down nothing.
- Action = `MagnifierScrollAction` (default `Resize`); holding Ctrl swaps Resize and Zoom.
- **Zoom** (keeps the size): `count = normalize(normalize(count) + (up ? -2 : +2))`. Up = fewer pixels = more zoom.
- **Resize** (keeps cell size): `size = clamp(MagnifierSize, 50, 500)`, `n = normalize(count)`,
  `n2 = n + (up ? 2 : -2)`, `newSize = round(size / n * n2)` (banker's rounding).
  - If `newSize < 50` and `size == 50`: hide the magnifier for this capture only (options untouched).
  - `newSize = clamp(newSize, 50, 500)`; if unchanged: nothing.
  - Else `MagnifierSize = newSize`, `MagnifierPixelCount = clamp(n2, 3, 35)` (then normalised on use), reshaped.
- Changes are written into `RegionCaptureOptions` (persist for builder A, see 6.4).
- HUD refreshed at the last pointer point.

### 3.9 Annotation tool mode (`RCW:706-729`, only with `EnableAnnotations`)

Entered by a tool toolbar click, a tool hotkey, `SwapToolType`, or an editor tool change:
- The region input surface stops taking input; it stays visible (with dim and outlines) only when quick capture is off
  and a region exists. Screen crosshair off, nodes hidden, hover cleared.
- No region item active, the editor tool item shows active, tool options row shown under the toolbar.
- Magnifier panel and size label hidden. Focus to the editor.
- Pointer input goes to the editor (annotation behaviour = image editor spec). Right/middle/X1/X2 as 3.3-3.4.

Back to the region tool (`RCW:675-704`) by a region toolbar item, Tab/NumPad0, `SwapToolType`: if a different shape
is chosen while creating/pending, the selection is cleared. Hover shape = Ellipse for the ellipse tool, else
Rectangle. Input surface on, crosshair cursor, magnifier/info per options, HUD and hover refreshed at the last
pointer point, focus to the input surface.

### 3.10 Region hit tests (`CaptureRegion.cs:54-74`)

Bounds contain the point (Avalonia `Rect.Contains`: `X <= x <= X+W` and `Y <= y <= Y+H`, both edges inclusive), then:
ellipse `((x-cx)/rx)^2 + ((y-cy)/ry)^2 <= 1`; freehand even-odd point-in-polygon (needs >= 3 points);
rectangle true.

### 3.11 Multi-region mode

Only builder A (Capture region) allows it, and only when `MultiRegionMode` is on. Quick capture is then off.
- Each new drag/hover pick adds the current valid selection to the region list first.
- Added regions: outlined, never dimmed, clickable to re-edit (3.2 step 4).
- Hover is outlined even while a selection exists (`ShowHoverWithSelection` when idle), except over a region.
- Delete removes the selection, then the last region. Right click removes the region under the pointer.
- Completion captures all regions (6.2).

### 3.12 Active monitor mode

`ActiveMonitorMode` (default `false`): screenshot and window cover only the monitor under the cursor at start; the
cursor is clipped to that window while it is active (1.5 step 4). Space captures that monitor.

### 3.13 Fixed scale

"Fixed scale" in the source is only the DPI lock of 1.3 (`RegionCaptureFixedScale`). There is no fixed aspect ratio or
fixed size selection feature in 22.5 region capture.

## 4. Window and control detection

### 4.1 When

- Only if `DetectWindows` (default `true`). Built **once**, after the window opened (`RCW:599, 619-651`), on a
  thread-pool thread, with a 5000 ms timeout. Never refreshed while the overlay is open. Until it arrives there is
  no hover. When it arrives the hover is computed at the last pointer point.
- The overlay's own HWND is in the ignore list. Errors are logged and ignored (no hover).

### 4.2 Enumeration (`ShareX.ScreenCaptureLib/Helpers/WindowsRectangleList.cs`)

`EnumWindows` (top-level windows in z-order, topmost first). For each handle `CheckHandle(h, clip = null)`:
1. Timeout reached: return false (stops enumeration; the list so far is used).
2. In the ignore-handle list: skip.
3. `!IsWindowVisible(h)`: skip.
4. Top-level only (`clip == null`):
   - cloaked (`DwmGetWindowAttribute(DWMWA_CLOAKED) != 0`, only when DWM composition is on): skip;
   - class name equals (ordinal ignore case) one of `IgnoreClassNameList` = `["CEF-OSC-WIDGET"]` (NVIDIA overlay): skip;
   - extended style has **both** `WS_EX_TOOLWINDOW` and `WS_EX_NOACTIVATE`: skip.
5. Rectangle: top-level = `CaptureHelpers.GetWindowRectangle(h)`: DWM extended frame bounds
   (`DWMWA_EXTENDED_FRAME_BOUNDS`, excludes the invisible resize border and shadow) when DWM is on and it succeeds,
   else `GetWindowRect`; on pre-Windows 10, a maximized window is shrunk by its border size. Child =
   `GetWindowRect(h) ∩ clip`.
6. Width or height <= 0: skip.
7. If `IncludeChildWindows` (= `DetectControls`, default `true`) and `h` not yet enumerated as a parent: mark it and
   `EnumChildWindows(h)` with `CheckHandle(child, clip = this entry's rectangle)`. (`EnumChildWindows` already visits all
   descendants, so nested controls are visited more than once with different clip rects; duplicates are filtered
   in 4.3.) Children skip step 4.
8. Top-level only: client rectangle = `GetClientRect` moved to screen with `ClientToScreen`. If it is valid and NOT
   within 8 px of the window rectangle on every side (after intersecting with it), add a non-window entry for it.
9. Add this entry (`IsWindow = true` for top-level, false for children).

Resulting raw order per top-level window: its descendants (each descendant's own descendants before it), then its
client-area entry, then the window entry. Windows follow each other in z-order.

### 4.3 Filtering

Walk the raw list in order; a non-window entry (control or client area) is dropped if any already accepted entry's
rectangle fully contains it (`Rectangle.Contains(rect)`). Window entries are always kept.

### 4.4 Hit test (`RCW:1660-1704`)

- Hover is computed only when idle (`None`), the shape is not freehand, and (single mode) there is no valid selection
  or (multi mode) the pointer is not inside a region.
- Point = `ScreenBounds + round(imagePoint)` [screen]. Candidate = the **first** entry in list order with
  `w > 0, h > 0, X <= x < X+W, Y <= y < Y+H`. So the innermost control wins over its parent, the client area wins
  over the window frame, and higher windows win over lower ones.
- Hover rect = candidate rect in [img], intersected with the screenshot. Empty: no hover.
- Hover is recomputed on every idle pointer move and after clear/remove/release/tool switch.

### 4.5 Window info for the result (`RCW:2414-2434`)

- If the selection came from a hovered entry that is a top-level window: that window. The remembered candidate is
  dropped by any later selection change (move, resize, drag past 4 px), so a moved or resized window pick falls
  through to the next rule.
- Else the point `ScreenBounds + (int)lastPointerPoint` (truncation) if it lies inside the captured rectangle, otherwise
  the rectangle centre; the first **window** entry (not control) containing it. None if detection is off or nothing
  matched.
- `WindowInfo` exposes `Text` (`GetWindowText`) and `ProcessName` (from the window's process) used for file naming.

## 5. Toolbar

### 5.1 When shown

Only when `EnableAnnotations` (builder A, unless "Disable annotation in region capture" is on). Builder B callers get
no toolbar at all. The toolbar is the image editor's `AnnotationToolbar` with the region capture host items in front,
editing actions (undo/redo/delete/clear) hidden, file menu not included.

### 5.2 Items (`RegionCaptureToolbar.cs`, `ToolbarCustomizationItemViewModel.cs:57-84`)

Item list = host region items + editor items, filtered to host items and tools except Crop and Cut Out (so File,
Canvas size, Background and Image Effects are removed). Order, visibility, hotkeys, group separators and spacer widths
come from `RegionCaptureOptions.ToolbarItems` (list of `{Id, IsVisible, Hotkey, SecondaryHotkey, BeginGroup,
SpacerWidth, HideSpacerLine}`); empty list = defaults; known ids missing from a saved list are inserted after their
default predecessor with defaults.

Default list (icon key -> Modern SVG `ShareX.Icons/Modern/<key with '/' as '.'>.svg`):

| # | Id | Name (tooltip) | Icon key | Hotkeys | Default visible | Group separator before |
|---|---|---|---|---|---|---|
| 1 | RegionRectangle | Rectangle region | `image-editor/region` | Tab, NumPad0 | yes | no |
| 2 | RegionEllipse | Ellipse region | `image-editor/region-ellipse` | - | **no** | no |
| 3 | RegionFreehand | Freehand region | `image-editor/region-freehand` | - | **no** | no |
| 4 | Select | Select | `image-editor/select` | V | yes | **yes** |
| 5 | Rectangle | Rectangle | `image-editor/rectangle` | R, NumPad1 | yes | no |
| 6 | Ellipse | Ellipse | `image-editor/ellipse` | E, NumPad2 | yes | no |
| 7 | Line | Line | `image-editor/line` | L, NumPad4 | yes | no |
| 8 | Arrow | Arrow | `image-editor/arrow` | A, NumPad5 | yes | no |
| 9 | Freehand | Freehand | `image-editor/freehand` | F, NumPad3 | yes | no |
| 10 | Text | Text | `image-editor/text` | T, NumPad6 | yes | no |
| 11 | SpeechBalloon | Speech Balloon | `image-editor/speech-balloon` | O | yes | no |
| 12 | Step | Step | `image-editor/step` | N, NumPad7 | yes | no |
| 13 | Image | Image | `image-editor/image` | I | yes | no |
| 14 | Clone | Clone | `image-editor/clone` | D | yes | no |
| 15 | Emoji | Emoji | `image-editor/emoji` (1 in 10 editor instances: `image-editor/emoji-sunglasses`) | J | yes | no |
| 16 | Cursor | Cursor | `image-editor/cursor` | K | yes | no |
| 17 | Highlight | Highlight | `image-editor/highlight` | H | yes | no |
| 18 | SmartEraser | Smart Eraser | `image-editor/smart-eraser` | W | yes | no |
| 19 | Blur | Blur | `image-editor/blur` | B, NumPad8 | yes | no |
| 20 | Pixelate | Pixelate | `image-editor/pixelate` | P, NumPad9 | yes | no |
| 21 | Magnify | Magnify | `image-editor/magnify` | M | yes | no |
| 22 | Spotlight | Spotlight | `image-editor/spotlight` | S | yes | no |

- Tooltip = `Name (hotkey1, hotkey2)` (distinct, case-insensitive), or `Name` without hotkeys, e.g.
  "Rectangle region (Tab, NumPad0)".
- **Hidden items keep their hotkeys** (`MainViewModel.ToolbarCustomization.cs:97-110`).
- Hotkey string format: `[Ctrl+][Shift+][Alt+][Win|Meta+]<Avalonia Key name>`, modifiers must match exactly.

What each does:
- Region items: switch to the region tool with that shape (3.9). Rectangle = drag rectangles; Ellipse = drag the
  bounding box, region is the inscribed ellipse, hover picks become ellipses; Freehand = polygon lasso, no hover.
- Tool items: switch to that annotation tool (image editor behaviour). Image opens the insert-image flow, Emoji opens
  the emoji picker.

Active state: in the region tool the current shape's region item is active and no tool is; in the annotation tool
the active tool's item is active and no region item is.

### 5.3 Layout and look (`AnnotationToolbar.axaml`, `ControlStyles.axaml`, `RCW.axaml:14-45, 127-158`)

Structure: outer `Grid.capture-toolbar` (max width = window width [dip]) > scale transform > `AnnotationToolbar` >
main border > one horizontal row: drag handle, then the items. In annotation mode a second "tool options" row appears
below (image editor tool options: colours, width, etc.), centred, joined to the main border (margin top -1, border
1,0,1,1, padding 4,0,4,4, corner radius 0,0,4,4; compact 2,0,2,2 and 0,0,3,3).

| Property [dip] | Normal | Compact (`CompactToolbar`) |
|---|---|---|
| Main border background | `Background.Toolbar` | same |
| Main border | 1, `Border` colour | same |
| Main border corner radius | 0,0,4,4 (square top, round bottom) | 3 on all corners |
| Main border padding | 4 | 2 |
| Row spacing | 4 | 1 |
| Button size | 40 x 40 | 28 x 28 |
| Button padding | 6 | 0 |
| Icon size (square, = FontSize) | 20 | 16 |
| Button corner radius | 4 | 2 |
| Button background (idle) | `Control.Background`, 1 px `Border` border | transparent, no border |
| Button hover | `Control.Background.Hover`, 1 px `Border` | `Control.Background.Hover`, 1 px `Border` |
| Button pressed | `Control.Background` (no press scale) | as hover rules |
| Active button | `Accent` gradient (FillStart to FillEnd, top-left to bottom-right), icon `Accent.Foreground` | same, border transparent |
| Icon colour (idle) | `Text` | `Text` |
| Separator | 1 wide, `Separator` colour, full row height | 1 wide, margin 2,3 |
| Group spacer | `SpacerWidth` (0..96, default 0) split left `w/2`, right `w - w/2` around the line; `HideSpacerLine` makes the line opacity 0 | same |

Drag handle (first in the row): 14 wide, transparent background, cursor SizeAll, tooltip "Drag to move the toolbar,
double-click to reset its position". Grip: 8 squares 2 x 2 at x = 0, 4 and y = 0, 4, 8, 12 (6 x 14 total), centred,
fill `Text.Secondary`, `Text` on hover.

Computed default width (not measured): normal `14 + 4 + 20*40 + 19*4 + (1 + 4) + 2*4 + 2 = 909` [dip], height
`40 + 8 + 2 = 50`; compact `14 + 1 + 20*28 + 19*1 + (1 + 4 + 1) + 4 + 2 = 606`, height `28 + 4 + 2 = 34`. Wider than
the window: the row scrolls horizontally (scrollbar auto).

### 5.4 Size

- `UseCustomToolbarButtonSize` (default `false`), `ToolbarButtonSize` (default 32, clamped 16..96): when on, the
  whole toolbar is scaled by `ToolbarButtonSize / measured button height` (40 or 28), settled after one layout pass.
- The scale is multiplied by the monitor factor `F` of the toolbar's anchor point (re-applied when the change is
  >= 0.001).
- **Ctrl + wheel over the toolbar**: `size = (custom ? ToolbarButtonSize : round(measured height)) ± 4`, clamped
  16..96, then `UseCustomToolbarButtonSize = true` and saved into the options. Plain wheel over the toolbar is not
  handled by region capture.

### 5.5 Position (`RCW:1121-1152, 1255-1379, 1381-1494`)

- Anchor = top centre of the toolbar [dip].
- `ToolbarPosition` (options, [screen] top centre, default empty): if set and inside any monitor, use it.
- Else: the monitor under the cursor; anchor = (monitor centre X, monitor top). The toolbar sits flush against the top
  edge of that monitor (no margin; the "margin below the top edge" comment in `GetGeometryChecks` does not match the
  code).
- Placed at `left = clamp(centerX - width/2, 0, clientWidth - width)`, `top = clamp(top, 0, clientHeight - height)`.
  Re-placed whenever its size or the window client size changes (the anchor stays, so it grows around its centre).
- **Following**: until the first pointer press anywhere or the first non-modifier key (after the input delay), and only
  with no saved position, moving the pointer onto another monitor re-centres the toolbar on that monitor.
- **Drag** the handle (left button): anchor follows the pointer keeping the grab offset; on release (or capture lost)
  the clamped position is saved: `ToolbarPosition = ScreenBounds + round(anchor * RenderScaling)`.
- **Double-click** the handle: `ToolbarPosition = empty`, re-centred on the cursor's monitor.

### 5.6 Hide / show

Ctrl+H toggles class `hidden`: opacity 1 -> 0 and translateY 0 -> -28 [dip], hit testing off. Both properties animate
over 0.2 s (default linear easing), back the same way. Render origin top centre. This is the only animation in region
capture.

### 5.7 Keys that reach the editor

The editor view subscribes to the window's `KeyDown`/`KeyUp`; it only sees keys the region capture window did not
handle (`EditorView.axaml.cs:1347-1509`). Inherited, behaviour inside region capture not verified here:
- Toolbar hotkeys (plain, Shift+, Ctrl+, Ctrl+Shift+ variants as configured): run the item (region item -> region tool,
  tool item -> annotation tool). Works also in the region tool, e.g. pressing R switches to the Rectangle annotation
  tool. Without annotations there are no items, so no hotkeys.
- Delete (selected annotation), Shift+Delete (clear annotations), Ctrl+Z undo, Ctrl+Y / Ctrl+Shift+Z redo, Ctrl+X/C/V,
  Ctrl+D duplicate, Ctrl+Shift+C copy annotation, Ctrl+Shift+F flatten, Ctrl+S, Ctrl+Shift+S, Ctrl+N, Ctrl+O,
  Ctrl+P (pin), Ctrl+Shift+P (print), Ctrl+U (upload), Home/End/PageUp/PageDown (z-order), arrows/Shift+arrows (move the
  selected annotation, annotation mode only), Enter (confirm crop). Ctrl+H is disabled in workspace mode.
- These handlers are attached even when `EnableAnnotations == false`.

## 6. Results

### 6.1 Result type (`AvaloniaRegionCaptureResult.cs`)

`AvaloniaRegionCaptureResult(Image, ScreenRectangle, WindowInfo?, ImageModified, WindowHandle)` or **null when
cancelled**. A startup/close exception faults the task instead. There is **no monitor field**, no list of region
rectangles (only through `LastRegionRectangles`), no cursor position.

| Field | Value |
|---|---|
| `Image` | BGRA `SKBitmap` of the union bounds of all captured regions, screenshot **with annotations flattened** (including the cursor annotation if any) |
| `ScreenRectangle` | union bounds in [screen] |
| `WindowInfo` | 4.5, only for "selection" completions (not fullscreen/monitor/last region) |
| `ImageModified` | editor dirty flag (annotations were added/changed; inserting the cursor does not count) |
| `WindowHandle` | the hovered top-level window's HWND only when exactly one rectangle region was captured, it came from that window's hover, and its rectangle equals the window rectangle exactly (so not if clipped by the screen edge); else 0 |

### 6.2 Completion (`RCW:2305-2391`)

1. For each region with valid bounds: integer rect `left = clamp(floor(L), 0, w-1)`, `top` likewise,
   `right = clamp(ceil(R), left+1, w)`, `bottom` likewise.
2. None: nothing happens (the window stays open).
3. `bounds = union`. Snapshot of `bounds` (screenshot + annotations). Failure: cancel.
4. Any ellipse or freehand region: mask with paths, anti-aliased, blend mode Src per region (overlaps not doubled),
   outside transparent (`RegionCaptureTasks.ApplyRegionMask(paths)`). Freehand path uses even-odd fill.
5. Else more than one region: mask with the union of the rectangles (winding fill, not anti-aliased), outside
   transparent.
6. Single rectangle: no mask (opaque).
7. Last region state = (bounds, each region rect) in [screen].
8. If `WindowHandle != 0`: `DWMWA_TRANSITIONS_FORCEDISABLED = 1` on the overlay so it disappears without a fade (the
   window may be captured again right after).
9. Close; the task completes with the result after the window closed (`OnClosed`).

Cancel: result null, close. Releases: magnifier bitmap, editor workspace (screenshot), view model, cursor bitmap.

### 6.3 Per caller

| Caller (English UI) | Entry | Builder / options | Uses from the result | Notes |
|---|---|---|---|---|
| Capture region (hotkey, menu, tray) | `CaptureRegion` | A, task's saved options | image, `WindowInfo` -> `WindowTitle`/`ProcessName` for naming, `ImageModified` -> drop "Annotate image" after-capture step, `WindowHandle` | With "Capture window with transparency": wait 300 ms, re-capture that window transparent (rounded corners, optional shadow) using the region image for the inside. Full toolbar, annotations, multi-region, cursor annotation, HDR correction |
| Capture last region | `CaptureLastRegion` | A only if no last region yet | as above | Otherwise no overlay: captures `LastRegionRectangle` live, masks multiple rects |
| Capture region (transparent) | `CaptureRegionTransparent` | section 8 | rectangle | waits 50 ms then captures the live screen |
| OCR | `TaskHelpers.OCRImage` | B, `taskSettings.CaptureSettings.RegionCaptureOptions` | image | also the OCR window's "capture again" |
| Pin to screen (from screen), pin window "Capture region" | `PinToScreenFromScreen`, `PinToScreen` | B, **`new RegionCaptureOptions()`** (defaults, user settings ignored) | image + `ScreenRectangle.Location` | the pin opens at the captured location |
| Scan QR code (region) | `ScanQRCodeAsync` | B, a fresh default task settings copy's options | image | |
| Analyze image (AI) | `ShowAnalyzeImageWindow` | B, task options | image as PNG | |
| Image editor "New from screenshot region...", photo editor capture region | `AnnotateImageModern`, `CreatePhotoEditorServices` | B, task options | image | |
| Screen recording (region start) | `ScreenRecordManager` | B, task options | `ScreenRectangle`, `WindowInfo` | image discarded; then intersected with the screen and made even-sized if the encoder needs it |
| Auto capture "Select region" | `AutoCaptureWindow` | B, task options | `ScreenRectangle` | |
| Task settings "Select region..." (custom capture region) | `TaskSettingsPageBuilder` | B, that task's options | `ScreenRectangle` | |
| Scrolling capture window pick | `ScrollingCaptureManager.SelectWindowAsync` | B, `new RegionCaptureOptions { ActiveMonitorMode = user's }` (detection forced on) | `ScreenRectangle`, `WindowInfo` | succeeds only if a window was found |
| Screen color picker | `ToolsIntegration.PickScreenColorAsync` | not region capture | colour, position, Ctrl | section 9 |

Differences in builder B mode: no toolbar, no annotation tool (SwapToolType does nothing, Tab/NumPad0/letter keys do
nothing), no multi-region, no cursor annotation, no HDR correction. Drawing, magnifier, info, detection, mouse and the
other keys are identical. `GetRectangleRegionAsync` disposes the image.

### 6.4 Option persistence

The window writes back into the options object it was given: `MagnifierSize`, `MagnifierPixelCount` (normalisation
on open and wheel), `ToolbarPosition` (drag/double-click), `UseCustomToolbarButtonSize`/`ToolbarButtonSize`
(Ctrl+wheel). Builder A passes the saved settings object, so these persist. Builder B callers pass
`taskSettings.CaptureSettings` (for hotkey tasks that is a copy made by `GetSafeTaskSettings`, so changes are likely
lost) or a fresh `RegionCaptureOptions` (pin, scrolling capture), so they are lost.

## 7. Performance

Once per capture:
- Screenshot capture (GDI BitBlt, optional HDR pass) before the window exists.
- Window/control list (background thread, <= 5 s).
- Screenshot handed to the editor canvas without a copy when opaque (`ShowDirectly`).
- Toolbar items, magnifier shape, cursors (cached globally per kind and scale in percent, `CursorAssetLoader`, min key
  100; scaled with Catmull-Rom).
- App-level warm-up of the whole window once at idle (1.7).

Per pointer move (region tool):
- Clamp, HUD update: magnifier bitmap refill `count^2` pixel reads (225 by default) into a reused `count x count`
  `WriteableBitmap` (recreated only when `count` changes), info text string, panel positioning, pixel grid
  invalidation; cursor scaling check (cursor recreated only when the monitor scale differs).
- Hover hit test: linear scan of the window list until the first hit.
- Selection label text and position.
- Overlay invalidated only when hover/selection actually changed (or the screen crosshair is on).
- Selection maths per state (3.2).

Per frame: nothing on a timer. There is no render loop, no animation timer and no marching-ants tick. Overlay render
cost is a handful of rectangles, or one combined geometry for non-rectangular regions, or the column-split rectangles
in multi-region mode.

Timers/delays: 500 ms keyboard input delay after open; 200 ms toolbar hide transition; 300 ms (window transparency
re-capture) and 50 ms (transparent mode) in callers; 250 ms caller delay when the main window is auto-hidden first.

Toolbar positioning runs on `LayoutUpdated` but only acts when the toolbar size or client size changed by >= 0.01.

## 8. Transparent region window (`RegionCaptureTransparentWindow.cs`)

Used only by "Capture region (transparent)". Live desktop, no screenshot.

Setup:
- Title "ShareX - Region capture (Transparent)", borderless, not resizable, not in taskbar, topmost (release).
- `ScreenBounds` = all monitors or the active monitor (`ActiveMonitorMode`); `ActiveMonitorMode` also clips the cursor.
- Background `ARGB(1, 0, 0, 0)` (alpha 1 so clicks are not passed through), transparency level Transparent.
- `WS_EX_TOOLWINDOW` added before first show (so Chrome does not treat it as occluding and system backdrop tools skip it).
- Same DPI anchor + `WM_DPICHANGED` lock + pixel sizing + `EnsureWindowPosition` as 1.3.
- On open: DWM transitions disabled, cursor = crosshair at the window scaling, `Activate()`, `Focus()`.

Drawing: only the selection rectangle, in physical pixels through the centres of the edge pixels: white solid 1 px
outline, then black dashes `[5, 5]` 1 px on top. No dim, no magnifier, no info, no crosshair, no toolbar, no window
detection.

Input (by `PointerUpdateKind`, so chorded buttons work):
- Pointer to [screen]: `ScreenBounds + floor(pos * scaling + 0.001)`, clamped to the bounds minus 1.
- Left press: start point, selecting, capture. Moves update the rectangle `CaptureHelpers.CreateRectangle(start, p)`
  (inclusive, +1). Shown only when valid.
- Left release: valid (`Width > 5 && Height > 5`, i.e. at least 6 x 6, unlike the main window's 5) -> complete with it;
  else reset.
- Right press while selecting: reset and swallow the next right release. Right release: selecting -> reset; else cancel.
- Escape on **KeyDown**: cancel. No other keys.
- Complete: clear the drawn rectangle, then close at Background dispatcher priority so the cleared frame is rendered
  first. Result = rectangle or null; a rectangle also sets the last region.
- Caller then waits 50 ms and captures that rectangle from the live screen with the task's screenshot settings
  (cursor per "Show cursor").

## 9. Screen color picker (`ShareX.Avalonia/Windows/ScreenColorPickerWindow.axaml(.cs)`)

Not region capture; listed because it is the other full-screen picker.

- Live desktop. Window spans all monitors (`Position` = min top-left, size = union / scaling of the monitor at that
  top-left), topmost, transparent background, crosshair cursor. Windows only (closes with null elsewhere).
- Preview card next to the cursor: offset 18 [dip] right/below, flipped left/up when it would leave the window, clamped.
  Card: padding 8, corner radius 8, `Background.Main`, 1 px `Border`, box shadow `0 8 24 #66000000`, opacity 0 until the
  first update.
- Magnifier (when `ShowMagnifier`, default `true`): fixed 15 x 15 pixels, BitBlt from the screen DC around the cursor
  into a DIB each update, shown 135 x 135 [dip] nearest neighbour in a 136 x 136 box (9 [dip] per pixel). Centre marker:
  11 x 11 white 1 px border with an outer `#CC000000` 1 px shadow ring. No grid, no circle.
- Under it: 28 x 28 colour swatch (radius 4, 1 px border) and the info text (14 SemiBold, max width 240, wraps).
  `InfoText` default `#$HEX`, formatted by `ScreenColorPickerTextFormatter` (same codes and order as 2.10.1).
- Left press: remember colour and position, capture; left release: complete with
  `(colour, position, ControlPressed = Ctrl held at release)`. Right press then release, or Escape (KeyDown): null.
- Caller copies `Format` (default `$HEX`) or `FormatCtrl` (default `$r255, $g255, $b255`) with
  `CodeMenuEntryPixelInfo.Parse` to the clipboard, plays a sound, optional toast "Copied to clipboard: {0}" titled
  "ShareX - Screen color picker".

## 10. Not resolved / out of scope

- **Annotation tools** inside region capture (each tool's drawing and editing, tool options row, emoji picker, image
  insert, undo history, the editor canvas rendering) belong to the image editor spec and are not covered here.
- **Editor shortcuts** in 5.7 are inherited from `EditorView`; whether each does something useful in workspace host
  mode (e.g. Ctrl+S, Ctrl+V, Ctrl+P, and whether they act when `EnableAnnotations` is false) was not traced.
- **HDR tone mapping** (`HDRScreenCapture.cs`, 674 lines: DXGI output capture, constants 80 nit SDR white, 1000 nit
  default peak, knee 0.75) was not transcribed; it belongs to the screenshot capture spec.
- **Toolbar pixel size** in 5.3 is computed from styles, not measured from a running build; Avalonia's default Button
  template (Fluent) could add something not visible in these styles.
- **Avalonia's `Ellipse` stroke placement** (inside the bounds) and the visual weight of the 1 [dip] magnifier rings at
  fractional scaling were taken from Avalonia conventions, not verified in a running build.
- **`DimAllExceptSelection` and `BackgroundDimStrength` ranges** as offered by the settings UI were not checked; the
  overlay clamps the alpha to 0..255 only.
- **`RegionCaptureOptions.ToolbarItems` editing UI** (where users customise the region capture toolbar) was not traced.
- Tool icons are SVGs in `ShareX.Icons/Modern`; their path data was not copied into this spec.
- **Annotation mode wheel and left button** go to the editor canvas; whether the editor zooms or pans in workspace
  host mode was not traced.
- **Focus loss**: `RegionCaptureWindow` has no `Deactivated` handler other than the cursor-clip release in active
  monitor mode, so the overlay stays open when it loses focus (it is topmost in release builds). Not verified at
  runtime.
