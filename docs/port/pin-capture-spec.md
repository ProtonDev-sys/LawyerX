# ShareX 22.5 pin, ruler, background remover and scrolling capture windows: 1:1 port spec

Read from `reference/sharex` (ShareX 22.5, Avalonia). Sizes are in dip (egui points). Paths:

- `PTW` = `ShareX.Tools/Tools/PinToScreen/PinToScreenWindow.axaml(.cs)`
- `PTO` = `ShareX.Tools/Tools/PinToScreen/PinToScreenOptionsWindow.axaml`, `PTOVM` = `PinToScreenOptionsViewModel.cs`
- `PTS` = `ShareX.Tools/Tools/PinToScreen/PinToScreenStartupWindow.axaml(.cs)`, `PTSVM` = `PinToScreenStartupViewModel.cs`
- `PTC` = `ShareX.Tools/Tools/PinToScreen/PinToScreenContracts.cs`, `PTM` = `PinToScreenManager.cs`
- `RW` = `ShareX.Tools/Tools/Ruler/RulerWindow.axaml(.cs)`, `ROC` = `ShareX.Tools/Controls/RulerOverlayControl.cs`, `SPB` = `ShareX.Tools/Tools/Ruler/ScreenPixelBuffer.cs`
- `BRW` = `ShareX.Tools/Tools/BackgroundRemover/BackgroundRemoverWindow.axaml(.cs)`, `BRVM` = `BackgroundRemoverViewModel.cs`, `BRS` = `BackgroundRemovalService.cs`
- `SCW` = `ShareX.ScreenCaptureLib/Presentation/ScrollingCapture/ScrollingCaptureWindow.axaml(.cs)`, `SCRW` = `ScrollingCaptureRegionWindow.axaml(.cs)`, `SCM` = `ShareX.ScreenCaptureLib/ScrollingCaptureManager.cs`, `SCO` = `ScrollingCaptureOptions.cs`
- `TH` = `ShareX/TaskHelpers.cs`
- Screen recording (`ScreenRecordWindow`) and Auto capture (`AutoCaptureWindow`) are in `capture-windows-spec.md` sections 1 and 2; both are already ported (`recbar.rs`, `recording.rs`, `autocapture.rs`).

Shared styles (`ShareX.Avalonia/Theming/ToolStyles.axaml`, `ControlStyles.axaml`):

- `Border.tool-panel`: Background.Panel, 1 px Border, radius 4, padding 12.
- `Border.docked-top-toolbar`: padding 8, border 1,0,1,1, radius 0,0,4,4 (a tool-panel docked to the window top).
- `TextBlock.section-heading`: 15 pt, Text colour. `TextBlock.row-label`: normal weight, Text.Secondary.
- `Button`: height 40, Control.Background, 1 px Border, padding 10,6, radius 4. `Button.compact` in SCW: height 34, padding 10,4.
- `Button.picker-button`: transparent, no border, radius 4 (hover = Control.Hover fill).
- `NumericUpDown`: Control.Background, 1 px Border, padding 8,0, radius 4, 40 high with spinner.
- `ComboBox`: Control.Background, 1 px Border, padding 8,6, radius 4.
- `ToggleSwitch`: Fluent switch, 40 x 20 track, no on/off text.
- Settings stay where ShareX keeps them: `TaskSettings.ToolsSettings.PinToScreenOptions`, `ToolsSettings.BackgroundRemoverOptions`, `CaptureSettings.ScrollingCaptureOptions` (all in `res/sharex-task-defaults.json`).

---

## 1. Pinned image window (`PinToScreenWindow`)

### 1.1 Opening (`PTM:35-59`, `TH:2209-2330`)

- `PinToScreenManager.Pin(imageData, options, copyImage, location?)` makes a new window per image and keeps it in a set
  for Close all. Empty data does nothing.
- Callers: hotkey `PinToScreenFromScreen` (region capture, then pin at the region's top-left: `location`), `PinToScreenFromClipboard`
  (clipboard image, no location; no image: message box "The clipboard does not contain an image." titled "ShareX - Pin to screen"),
  `PinToScreenFromFile` (open dialog, no location), `PinToScreen` (the startup window, section 3, or a file path from the
  command line), the after capture task `PinToScreen` (`TH:1519`, no location), the editor's Pin, History's Pin.
- `PinToScreenCloseAll` closes every pin and plays the Action completed sound.
- Each pin plays the "action completed" notification sound (task setting) once pinned.

### 1.2 Window (`PTW.axaml:1-14`)

Title "Pinned image", no decorations, not in taskbar, not resizable, transparent background, `Topmost` from
`Options.TopMost`, whole-window opacity = `InitialOpacity` (10-100 %). Pin is drawn in **physical pixels**: at 100 % one
image pixel is one screen pixel (`PTW.cs:91-120`, 153-193).

Layout (all sizes rounded to whole physical pixels, `PTW.cs:153-193`):

- shadow margin = `Shadow ? round(10 * scale) : 0` px on every side (transparent; the image border casts a shadow
  `blur 14, offsetY 3, #6E000000` into it).
- border = `Border ? max(1, round(clamp(BorderSize,1,30) * scale)) : 0` px, `BorderColor` (default CornflowerBlue #6495ED).
- image area = image size x `scale%` (rounded, at least 1 px), `Stretch=Fill`; behind it `BackgroundColor` (default White;
  shows through transparent images). Interpolation: `HighQualityScale` ? high quality : nearest neighbour.
- window = image + 2 x (border + shadow).
- Minimised (double-click): image area becomes `MinimizeSize` (default 100 x 100 dip, x scale) and opacity 100 %; the
  image is stretched into it. Wheel, keys +/- and middle click do nothing while minimised.

### 1.3 Placement (`PTW.cs:91-120`)

- With a location (region capture): window top-left = location - (border + shadow), so the image lands exactly where it
  was on screen.
- Without: `Helpers.GetPosition(Placement, PlacementOffset, workingArea, windowSize)` in the working area of the screen
  under the cursor. Placement default BottomRight, offset 10 px:
  TopLeft (off, off), TopCenter (mid, off), TopRight (right-off, off), MiddleLeft (off, midY), MiddleCenter (mid, midY),
  MiddleRight (right-off, midY), BottomLeft (off, bottom-off), BottomCenter (mid, bottom-off), BottomRight (right-off,
  bottom-off); `mid = round(W/2 - w/2)`, `right = W - w`, `bottom = H - h` (HelpersLib `Helpers.cs:480-509`).

### 1.4 Toolbar (`PTW.axaml:24-46`, `PTW.cs:255-258`)

A `tool-panel` with padding 4, centred at the top of the window (inside the shadow margin box: Grid top), visible only
while the pointer is over the window and the window is at least 155 x 55 dip. Arrow cursor over it; pressing on it does
not drag. Horizontal, spacing 2, `picker-button`s 32 high:

| Button | Size | Content | Tooltip | Action |
|---|---|---|---|---|
| Copy | 34 x 32, pad 4 | icon `copy` | Copy image | copy the image to the clipboard |
| Scale | auto x 32, pad 8,4 | text `"{scale}%"` (normal weight) | Reset scale and opacity | ResetImage |
| Options | 34 x 32, pad 4 | icon `settings` | Options | hides the toolbar, opens section 2 as a dialog; Save re-applies |
| Close | 34 x 32, pad 4 | icon `close` | Close | close |

### 1.5 Mouse and keys (`PTW.cs:222-358`)

- Cursor: open hand; closed hand while dragging. Left press: double click toggles minimised; single press starts the OS
  move loop.
- Right button **released**: close. Middle released (not minimised): ResetImage.
- Wheel (not minimised): plain = scale +/- `ScaleStep` (default 10) clamped 20-500 %; Ctrl = opacity +/- `OpacityStep`
  (default 10) clamped 10-100 %. Other modifiers: nothing.
- Keys: arrows move the window 1 px (Shift: 10 px). Ctrl+C copies. `+`/`-` (numpad or OEM) change scale, with Ctrl opacity.
- Scale changes resize around the centre when `KeepCenterLocation` (default true), else keep the top-left.
- ResetImage: scale 100, opacity 100.

### 1.6 Options (`PTC:31-48`)

| Field | Default | Range |
|---|---|---|
| InitialScale | 100 | 20-500 |
| ScaleStep | 10 | 1-100 |
| HighQualityScale | true | |
| InitialOpacity | 100 | 10-100 |
| OpacityStep | 10 | 1-90 |
| Placement | BottomRight | ImageContentAlignment |
| PlacementOffset | 10 | 0-300 |
| TopMost | true | |
| KeepCenterLocation | true | |
| BackgroundColor | White | System.Drawing.Color ("White", "R, G, B", "A, R, G, B") |
| Shadow | true | |
| Border | true | |
| BorderSize | 2 | 1-30 |
| BorderColor | CornflowerBlue | |
| MinimizeSize | "100, 100" | 1-1000 each |

### 1.7 LawyerX differences

- LawyerX's old pin (zoom 10-800 %, hover strip with Edit, native right-click menu with Save/Upload/OCR, Esc and
  double-click to close) is replaced by this behaviour. Right-click closes as ShareX does.
- Windows here have no per-pixel transparency, so the 10 px transparent shadow margin is the system's own window
  shadow (Shadow option on/off); a pin from the screen is placed with only the border as inset.
- No notification sounds (LawyerX plays none yet).

---

## 2. Pin to screen options (`PinToScreenOptionsWindow`)

### 2.1 Window (`PTO.axaml:12-13`)

Title "ShareX - Pin to Screen options", 760 x 560, min 700 x 520, centred on its owner (the pin), modal to it.

### 2.2 Layout (`PTO.axaml:14-116`)

Background.Main, margin 16, rows `*,Auto` spacing 12. Row 0: two equal columns spacing 12, each a StackPanel spacing 12
of `tool-panel`s. Panel content: a Grid of rows spacing 10; row 0 a `section-heading`.

Left column:

1. **Size and opacity**: rows (label column 150, spacing 10, `row-label` then NumericUpDown):
   Initial scale (20-500, "0'%'"), Scale step (1-100, %), Initial opacity (10-100, %), Opacity step (1-90, %),
   then a 30-high row "High quality scaling" (normal weight, vertically centred) with a ToggleSwitch on the right.
2. **Placement**: Default position (ComboBox: Top left, Top center, Top right, Middle left, Center, Middle right,
   Bottom left, Bottom center, Bottom right), Screen edge offset (0-300, "0' px'"), then toggle row
   "Keep center while resizing".

Right column:

3. **Appearance**: toggle rows "Always on top", "Window shadow", "Image border"; then row (150, *, Auto) "Border size"
   (1-30 px) with a 40-wide colour button (20 x 20 swatch, radius 3, 1 px border; tooltip Border color; flyout ColorView),
   disabled while Image border is off; then row "Background color" with only the colour button in the last column.
4. **Minimized preview**: row (150, *, Auto, *, spacing 8) "Preview size", NumericUpDown 1-1000 without spinner, "×",
   NumericUpDown 1-1000 without spinner.

Row 1 (columns `*,Auto,Auto` spacing 8): hint text "Mouse wheel changes scale, Ctrl + mouse wheel changes opacity."
(Text.Secondary, margin top 4), buttons **Save** and **Cancel**.

### 2.3 Behaviour (`PTOVM:74-119`)

Edits a copy. Save writes every field back (casts to int) and closes with true; the pin re-applies (topmost, opacity,
background, border, shadow, interpolation, size). Cancel / window close discards.

LawyerX: the colour flyout uses egui's colour picker (ShareX's Avalonia ColorView has a spectrum and palette tabs).

---

## 3. Pin to screen startup window (`PinToScreenStartupWindow`)

### 3.1 Window (`PTS.axaml:12-17`)

Title "ShareX - Pin to Screen", width 560, height to content, not resizable, centred on screen. Escape (key up) closes.

### 3.2 Layout (`PTS.axaml:18-55`)

Background.Main, margin 16:

1. `tool-panel` (margin bottom 12), StackPanel spacing 6: `section-heading` "Choose an image"; text "Pin an image above your
   other windows for quick reference." (normal weight, Text.Secondary).
2. Three equal columns, spacing 10: buttons 88 high, stretched, content a vertical StackPanel spacing 8: icon 24 pt centred
   then the label (semibold button text):
   - `region` "Select region..." → CaptureRegion
   - `clipboard-paste` "From clipboard" → FromClipboard
   - `folder-open` "Select image..." → FromFile
   All disabled while busy.
3. Error text (margin top 12), visible when not empty, normal weight, colour `TaskMode.Cancel.Border`, wraps.

### 3.3 Behaviour (`PTSVM:54-105`, `PTS.cs:47-77`)

- Select region: the window hides, waits 200 ms, runs region capture. Cancelled: error "No region selected." and the window
  shows again. Selected: pins at the region's location.
- From clipboard: no image → "The clipboard does not contain an image."
- Select image: open dialog; none → "No image was selected."
- A load failure → "Unable to load the image. {message}".
- On success: pin with the task's PinToScreenOptions, play the action completed sound, close this window.

---

## 4. Ruler (`RulerWindow`, hotkey Ruler; title "ShareX - Measure")

### 4.1 Window (`RW.axaml`, `RW.cs:52-82`)

No decorations, not in taskbar, transparent, covering the virtual screen (all monitors). On open, one screenshot of the
whole virtual screen is taken into a pixel buffer (`SPB.Capture`); measurements read that buffer, while the live desktop
shows through the transparent window. It activates and takes focus. Cross cursor.

### 4.2 Input (`RW.cs:66-148`, `ROC:150-300`)

- Hover: a live line measurement at the pointer along the current axis (default Horizontal).
- Left click (moved under 4 px): adds the line measurement at that point.
- Left drag (4 px or more in x or y): a dashed selection rectangle; on release it is snapped to content
  (`FindContentBounds`) and added as a rectangle measurement.
- Right release on a measurement (its shape or label, inflated 6): removes it. Right release elsewhere: closes the window.
- Middle press: toggles the axis.
- Wheel: tolerance +/- 1 (0-100 %), shows "Tolerance: {0}%" next to the pointer for 1.4 s.
- Keys: arrows nudge the last measurement 1 px (Shift 10); H horizontal, V vertical, Space toggles; Delete clears all;
  Ctrl+C copies the last measurement's text; Escape closes.

### 4.3 Measuring (`SPB:61-130`)

- Colour tolerance = round(percent x 255 / 100); colours are close when |dR|+|dG|+|dB| <= tolerance.
- Line: from the point, walk left/right (or up/down) while pixels are close to the point's colour; the run [left, right).
  Shorter than 2 px: no measurement.
- Rectangle: the selection clamped to the screen; if both sides > 1 px, trim columns/rows from the left and top that match
  the top-left pixel and from the right and bottom that match the bottom-right pixel. Nothing left: the selection.
- Nudging a rectangle moves its source selection (clamped, keeping size) and snaps again.

### 4.4 Drawing (`ROC:120-140, 470-650`)

Accent = `ShareX.Color.Accent.Start` (Sx accent). Halo pen: 4 px, alpha 125, black or white (whichever has more contrast with
the accent; black for the default). Accent pen 2 px.

- Line: halo line then accent line between the run's ends (at the sample's y or x), with 10 px end caps across.
- Rectangle: fill accent alpha 28 with the halo outline, accent outline, and a 20 px cross at its centre.
- Drag selection: fill accent alpha 22 with halo outline, 1 px accent dashed (5, 4) outline.
- Label: a capsule (radius = height/2) filled accent, text SemiBold 13 pt in #FFFFFF or #111111 (more contrast),
  padding 10 x 5. Texts: line "{W} px" / "{H} px", rectangle "{W} × {H} px". Kept 6 px inside the window.
  Line label at the middle; if the line is shorter than the label, below it (offset 5 + 8 + h/2; above if no room).
  Rectangle label 10 below the rectangle (above if no room).
- Status capsule: 16 right-down of the pointer, flipped left/up near the edges.

LawyerX's old ruler (a region overlay purpose) stays in the overlay code; the Ruler hotkey and menu item open this window.

LawyerX difference: no per-pixel transparency, so each monitor gets its own window showing the screenshot the
measurements come from (ShareX shows the live desktop through a transparent window but measures the same screenshot).
Labels are kept inside their monitor's window.

---

## 5. Background remover (`BackgroundRemoverWindow`, hotkey BackgroundRemover)

### 5.1 What ShareX uses (`BRS`)

ONNX Runtime (`Microsoft.ML.OnnxRuntime` + DirectML) running a **user-supplied `.onnx` model** from ShareX's `Models`
folder (no model ships; the Help button opens https://getsharex.com/docs/background-remover). The pipeline:

1. Input shape from the model's first input: NCHW or NHWC with 3 channels; fixed sizes used, else 1024 x 1024.
2. Image resized (Catmull-Rom) to that size; RGB un-premultiplied, normalised with mean (0.485, 0.456, 0.406) and std
   (0.229, 0.224, 0.225).
3. First output tensor = mask (last two dims, or NHWC with 1 channel). If any value < 0, sigmoid first. Min-max normalised
   to 0..1, to alpha.
4. Mask resized to the image size, applied as alpha (DstIn).
5. Device: Auto (DirectML on the adapter with most dedicated memory, else CPU "CPU (GPU unavailable)"), GPU, CPU. The
   session is cached per model file + size + mtime + device.

**LawyerX natively:** Windows ML (`Windows.AI.MachineLearning`, inbox in Windows 10 1809+) runs the same `.onnx` files
with DirectX (GPU) or CPU devices, no extra DLLs. LawyerX uses it with ShareX's exact pre/post-processing. Models with
operators newer than the inbox Windows ML supports fail to load; the window then says so in its notification.

### 5.2 Window (`BRW.axaml:1-18`)

Title "ShareX - Background Remover", 1080 x 720, min 760 x 520, centred on screen. Accepts a dropped image file (not while
processing). Wait cursor while processing.

### 5.3 Layout (`BRW.axaml:62-225`)

Background.Main, margin 16, rows `Auto,*,Auto` spacing 12. `remover-panel` = Background.Panel, 1 px Border, radius 4.

1. Panel, padding 12, rows spacing 8:
   - Row: "Image" | path (normal, ellipsis, Text.Secondary; "No image selected" when none) | **Browse...**
   - Row: "Models" | [ComboBox of models "name (size)" stretching, tooltip "Background removal model"; square buttons
     (width = height) Refresh (`refresh`, "Refresh models"), Open folder (`folder-open`, "Open models folder"), Help (`help`,
     "Open guide page"; accent fill and a 1.2 s 0.4-1-0.4 opacity pulse while there are no models); "Device" (margin 8,0);
     device ComboBox (min 88: Auto, GPU, CPU, tooltip "Processing device")] | **Remove background**.
   Spacing 12 between label/content/button, 4 inside the model group. Icons 17 pt. Combos and the model buttons are
   disabled while processing.
2. Panel (clips): "Select an image to preview it here" (16 pt, normal) when no image; else an image comparison slider
   with margin 12: source on the left, result on the right, a draggable vertical divider. After processing the divider
   starts at 0 (all result).
3. Right-aligned, spacing 8: **Save** (`save` icon) and **Save as...** (`save-as`), icon + text spacing 8.
4. Notification toast (`popup-surface zoom-upward app-toast`): centred at the bottom, margin 16,16,16,68, max width 640,
   Background.Popup, 1 px border, radius 8, padding 14,10, icon 18 + wrapped text spacing 10. Click dismisses.

### 5.4 Behaviour (`BRVM`, `BRW.cs`)

- Models: `*.onnx` in the models folder (created if missing), sorted by name; size as B/KB/MB/GB ("{0:0.#}"). The saved
  `SelectedModelFileName` is reselected, else the first.
- Remove background (needs an image and a model): reloads the file, runs off the UI thread, shows the result and
  "Background removed in {0} ms." with the eraser icon. Errors are logged.
- Save: PNG/WebP source paths are overwritten; anything else goes to Save as. Save as: dialog "Save image as", suggested
  "{name}-output.png", PNG or WebP. Saved: "Image saved: {path}".
- Save and Save as are enabled only after processing, not while processing or saving.
- Options (`ToolsSettings.BackgroundRemoverOptions`): SelectedModelFileName, SelectedDevice (Auto/GPU/CPU), written on change.

LawyerX: the models folder is `%APPDATA%\LawyerX\Models` (ShareX's `PersonalFolder\Models`). Saving is PNG only (no WebP
encoder here): Save as offers PNG, and Save on a .webp source goes to Save as. Errors (a model Windows ML cannot load, a
failed run) show in the notification as well as the log; ShareX only logs them. Verified on this PC with rembg's
u2netp.onnx (320 x 320) and birefnet-general-lite.onnx (1024 x 1024) on Automatic (GPU), GPU and CPU; the first GPU
run of a model is slow while Windows ML prepares it (seconds for u2netp, a minute or more for BiRefNet).

---

## 6. Scrolling capture (`ScrollingCaptureWindow`, hotkey ScrollingCapture)

### 6.1 Opening (`ScrollingCaptureWindowIntegration.cs:39-73`, `TH:885-893`)

One window at a time. The hotkey opens it (it starts minimised and immediately runs window selection); pressed again while
open, it is Start/Stop (stop while capturing, else select again). Uploads go through the task's after capture steps;
Action completed sound when a capture ends.

### 6.2 Window (`SCW.axaml:1-12`)

Title "ShareX - Scrolling capture", 900 x 650, min 620 x 440, centred on screen.

### 6.3 Layout (`SCW.axaml:30-131`)

Background.Main, margin 12,0,12,12, rows `Auto,*,Auto` spacing 8.

1. Docked top toolbar (tool-panel docked-top-toolbar, padding 8, spacing 6): compact buttons (34 high, padding 10,4, icon +
   text spacing 7): `scan-line` **Capture...**, `upload` **Upload / Save** (disabled without a result), `copy` **Copy**
   (disabled without a result), `settings` **Options...**; at the right a 34 x 34 `help` button (tooltip "Scrolling screenshot
   help", opens https://getsharex.com/docs/scrolling-screenshot).
2. tool-panel padding 1: the result in a scroll viewer (both bars auto), image unscaled and centred; left drag pans (size-all
   cursor). Without a result: centred icon `scrolling-capture` 48 pt and "Select a scrollable window to begin" (Text.Secondary).
3. Status row (Auto,*,Auto spacing 8): status icon 17 pt, status text, result size "{W}x{H}" (all Text.Secondary).

Status: Ready (`circle-dashed`, Text.Secondary); Capturing... (`loading`, DodgerBlue); Capture failed (`circle-x`, IndianRed);
Capture partially successful (`warning`, Goldenrod); Capture successful (`circle-check`, MediumSeaGreen); Window selection
cancelled; Stopping capture...; an exception's message.

### 6.4 Options overlay (`SCW.axaml:133-222`, `SCW.cs:296-345`)

Modal overlay (Overlay.Modal) over the window with a tool-panel 500 wide, max 620 high, padding 18, rows spacing 14:

1. `settings` icon 20 (Accent.Icon) + `section-heading` "Scrolling capture options" (spacing 10).
2. Grid (170, *, Auto), rows spacing 9, columns 8: "Start delay:" 100-5000 step 100 "ms"; "Scroll delay:" 100-5000 step 100
   "ms"; "Scroll method:" ComboBox (Mouse wheel, Down arrow, Page down, Scroll message) spanning two columns;
   "Scroll amount:" 1-6 "times" (hidden for Page down).
3. Check boxes spacing 8: Automatically scroll to top; Auto ignore bottom edge; Show scrolling capture region;
   Automatically upload / save.
4. Right-aligned **Cancel** and **OK** (OK writes the options).

`ScrollingCaptureOptions` (`SCO`): StartDelay 300, AutoScrollTop false, ScrollDelay 300, ScrollMethod MouseWheel,
ScrollAmount 2, AutoIgnoreBottomEdge true, AutoUpload false, ShowRegion true.

### 6.5 Capture (`SCW.cs:110-245`, `SCM:84-215`)

1. Select: the window minimises, waits 250 ms, runs region capture with window detection (only the active-monitor option
   from the task's region options). The chosen rectangle and the window under it are kept. Cancel: "Window selection
   cancelled", restore.
2. Capture: controls disabled, preview cleared, "Capturing...". With ShowRegion, a click-through topmost frame window
   (section 7) around the rectangle. The selected window is activated; wait StartDelay. AutoScrollTop: Home key and
   WM_VSCROLL SB_TOP, then wait ScrollDelay.
3. Loop until stopped: grab the rectangle (no cursor); if identical to the previous grab, stop. Scroll (wheel -120 x amount;
   Down x amount; Page Down; or WM_VSCROLL SB_LINEDOWN x amount). Stitch (below). Wait the rest of ScrollDelay.
4. Activating the scrolling capture window (or Capture again) stops; closing while capturing stops then closes.
5. End: frame closed, status set, sound, preview loaded (scroll to top), "{W}x{H}", window restored and activated.
   AutoUpload: Upload / Save runs.

Stitching (`SCM:226-374`): the first grab is the result (Successful). Later grabs: width must match and height not exceed,
else Failed. Ignore the sides: `max(50, w/20)` capped to `w/3`. Bottom ignore = `max(50, h/10)`, plus (AutoIgnoreBottomEdge)
the number of identical bottom rows, at least the best so far, capped at `h/3`. Search the current grab bottom-up for the
longest run of rows matching the result's rows above the ignored bottom (up to h/2). No match: reuse the best previous
match (PartiallySuccessful). Append the rows below the match after cutting the ignored bottom off the result.

### 6.6 Upload / Save, Copy

Upload / Save: the result goes through the task's after capture tasks (`UploadManager.RunImageTask`). Copy: to the clipboard.

### 6.7 LawyerX

- Stitching is ShareX's CombineImages (`lx_core::scrollstitch`), so Auto ignore bottom edge and the three statuses match.
  Every option is honoured: start delay, scroll to top (Home + WM_VSCROLL SB_TOP), scroll delay, the four scroll
  methods and the amount, the region frame (the recording frame's 1 px sides in Lime), automatic upload / save.
- The window to scroll is the one the region capture snapped to, else the top-level window at the area's centre.
- A result stops at 16,384 px high (the largest texture Direct3D 11 guarantees, so it can still be shown and edited).
- The old LawyerX scrolling capture (pointer moved to the area, adaptive wheel steps, stop by moving the mouse) is
  replaced by this.
- Not yet like ShareX: no completion sound (LawyerX plays no sounds yet); stitching runs on the interface thread
  (ShareX uses a worker); the region frame is drawn on the monitor holding the area's centre only; on first open
  the window shows for a moment before it minimises.

---

## 7. Scrolling capture region (`ScrollingCaptureRegionWindow`)

`SCRW.axaml`, `SCRW.cs`: a window exactly the rectangle + 1 px on each side, no decorations, not in taskbar, not activated,
topmost, click-through (WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW), with a window region that keeps only the 1 px frame. Drawn
as `RecordingRegionBorder` with a Lime accent: a 1 px dashed (5, 5) #DC141414 line, then a 1 px Lime dashed line offset 5.
Shown during the capture loop when ShowRegion is on, closed when it ends.

---

## 8. Hotkey tasks

| HotkeyType | LawyerX |
|---|---|
| PinToScreen | Pin to screen startup window (section 3) |
| PinToScreenFromScreen | region capture, pin at the region |
| PinToScreenFromClipboard | pin the clipboard image; message box when there is none |
| PinToScreenFromFile | open dialog, pin |
| PinToScreenCloseAll | close all pins |
| Ruler | Ruler window (section 4) |
| BackgroundRemover | Background remover window (section 5) |
| ScrollingCapture | Scrolling capture window (section 6) |
| ScreenRecorder*, AutoCapture | already ported (capture-windows-spec.md) |
