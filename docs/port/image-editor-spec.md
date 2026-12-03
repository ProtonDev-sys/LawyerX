# Image editor: behaviour and look spec (ShareX 22.5, Avalonia)

Checklist for a 1:1 Rust/egui port of the ShareX 22.5 image editor ("ShareX - Image Editor"). Everything here is taken
from the ShareX 22.5 source in `reference/sharex`. File references are relative to that folder. Line numbers come from
the files as read; a reference without line numbers means the file was only searched, not read in full.

Short names used below (all under `ShareX.ImageEditor/`):

| Short | File |
|---|---|
| `EW` | `Presentation/Views/EditorWindow.axaml.cs` (`EW.axaml` its XAML) |
| `EV` | `Presentation/Views/EditorView.axaml.cs` (`EV.axaml` its XAML) |
| `EV.CB`, `EV.TH`, `EV.CH`, `EV.II`, `EV.CR`, `EV.AE`, `EV.FX` | `EditorView.CoreBridge.cs`, `.ToolbarHandlers.cs`, `.ClipboardHandler.cs`, `.ImageInsert.cs`, `.CanvasResize.cs`, `.AutoExpand.cs`, `.EffectsHost.cs` |
| `EBT` | `Presentation/Views/EditorBuiltInToolbars.axaml.cs` (`EBT.axaml`) |
| `AT` | `Presentation/Controls/AnnotationToolbar.axaml.cs` (`AT.axaml`) |
| `EIC` | `Presentation/Controllers/EditorInputController.cs` |
| `ESC`, `ESC.TE` | `Presentation/Controllers/EditorSelectionController.cs`, `.TextEditing.cs` |
| `EZC` | `Presentation/Controllers/EditorZoomController.cs` |
| `MVM`, `MVM.TO`, `MVM.TC`, `MVM.N`, `MVM.CS`, `MVM.BS`, `MVM.IS` | `Presentation/ViewModels/MainViewModel.cs`, `.ToolOptions.cs`, `.ToolbarCustomization.cs`, `.Notifications.cs`, `.CanvasState.cs`, `.BackgroundState.cs`, `.ImageState.cs` |
| `TCI` | `Presentation/ViewModels/ToolbarCustomizationItemViewModel.cs` |
| `EC` | `Core/Editor/EditorCore.cs` |
| `EH` | `Core/History/EditorHistory.cs` |
| `IEO` | `Integration/ImageEditorOptions.cs` |
| `IEI` | `Integration/ImageEditorIntegration.cs` |
| `AV/<Type>` | `Presentation/Rendering/AnnotationVisuals/<Type>.Visual.cs` |
| `A/<Type>` | the annotation model class under `Core/Annotations/**/<Type>.cs` |

Related specs: `region-capture-spec.md` (the editor runs inside region capture, section 4 here), `task-settings-spec.md`
4.16 (the "Image editor" settings card) and 5.1 (toolbar customization dialog, which is not repeated here).

## 0. Scope, units and conventions

### 0.1 What the "image editor" is in 22.5

- One Avalonia `UserControl`, `EditorView`, hosted in two places:
  1. `EditorWindow` (a normal top-level window): the image editor proper (this spec).
  2. `RegionCaptureWindow` as a "workspace" (section 4).
- 22.5 also ships `ShareX.PhotoEditor` and `ShareX.PixelEditor`. They are separate products and **not** covered.
- There is **no menu bar and no status bar**. The chrome is a floating top toolbar, an optional tool options row, a
  floating bottom toolbar, two slide-in side panels, popups and modal dialogs, all drawn over the canvas.
- Rendering is "hybrid" (`EC:1520-1551`, `EV.CB:78-94`): the image is drawn by SkiaSharp into one `WriteableBitmap`
  (`SKCanvasControl`); every annotation is a retained Avalonia control on a `Canvas` above it. Export renders that
  visual tree to a bitmap (5.1). A port can draw everything with one renderer, but must reproduce the same pixels.
- `EditorCore`'s own pointer handlers and `CreateAnnotation` (`EC:866-1250`, `EC:1631`) are **never called** (no caller
  in the solution). The live behaviour is `EIC` + `ESC`. Ignore the core handle model (`HandleSize = 10`, etc.).

### 0.2 Units

- **[img]** image pixels. The annotation canvas is exactly `ImageWidth x ImageHeight` [img]. All annotation geometry,
  hit tests, handles and overlays live here. The overlay canvas (handles, crop chrome, text editors) is also in [img]:
  it is scaled by the same zoom (`EV:296-371`, `RenderTransform = ScaleTransform(EffectiveZoom)`), so **handles and
  hover outlines get bigger and smaller with zoom**. It bleeds `OverlayCanvasBleed = 24` [img] past every image edge
  (`EV:57`).
- **[dip]** window device independent pixels. Toolbars, panels, popups, dialogs.
- **Zoom.** `Zoom` 1.0 = "100%" = one image pixel per **physical** screen pixel. The layout scale is
  `EffectiveZoom = Zoom / DpiScale` (`MVM:650`), with `DpiScale` = the window's render scaling, refreshed on every
  layout pass (`EV:255-274`). So at 150% Windows scaling and Zoom 100% the canvas is scaled by 0.667 [dip]/[img].

### 0.3 Theme colours

Same theme as region capture (`region-capture-spec.md` 0.3). Extra resources used by the editor
(`ShareX.Avalonia/Theming/ShareXTheme.axaml:14-209`, `ControlStyles.axaml:292-444`):

| Resource | Dark | Light |
|---|---|---|
| `Background.Main` (window, canvas area) | `#272727` | `#F5F5F7` |
| `Background.Panel` (side panels, popups) | `#242424` | `#FDFDFD` |
| `Background.Popup` (toast, crop button) | `#2E2E2E` | `#FDFDFD` |
| `Background.Menu` (menus, flyouts) | `#2B2B2B` | `#F2F2F2` |
| `Background.Toolbar` | `#222222` | `#FDFDFD` |
| `Accent.Text` (panel titles) | `#0EACFF` | `#0670A8` |
| `Accent.Icon` (active tool icon, toast icon) | `#09AAFF` | `#09AAFF` |
| `Control.Background.Disabled` (slider track in shadow popup) | `#383838` | `#AEAEB2` |
| `TaskMode.Cancel.Background` / `.Border` | `#DC2626` / `#EF4444` | same |
| `TaskMode.Continue.Background` / `.Border` | `#10B981` / `#13DD9A` | same |
| `TaskMode.Foreground` | `#FFFFFF` | same |
| `Overlay.Soft` (effects browser scrim) | `#30000000` | same |
| `Overlay.Modal` (modal scrim) | `#80000000` | same |
| `Checkered` (under the image) | 30x30 tile: `#272727`, with `#2E2E2E` squares at (0,0) and (15,15), 15x15 each | `#FFFFFF` / `#EBEBEB` |
| `Checkered.Small` (colour swatches) | same pattern, 8x8 tile, 4x4 squares | same |

Accent values follow the user's accent colour like everywhere else (region capture spec 0.3).

Shared surface styles (`ControlStyles.axaml`):

| Class | Look |
|---|---|
| `popup-border` | bg `Control.Background`, 1 px `Border`, radius 4, padding 8, shadow `0 4 16 #40000000` |
| `popup-surface` | closed: opacity 0, `translateY(-8) scale(0.98)`, no shadow. Open: opacity 1, identity, shadow `0 14 28 -14 #66000000`. Opacity, transform and shadow animate 0.18 s. Origin 50%,0% (`zoom-upward`: origin 50%,100% and `translateY(+8)` when closed) |
| `floating-panel` | like `popup-surface` but `translateY(-24)`, 0.2 s, open shadow `0 22 40 -22 #66000000` |
| `app-toast` | bg `Background.Popup`, 1 px `Border`, radius 8, padding 14,10, shadow `0 14 28 -16 #70000000` |
| `capsule` (value badges) | padding 6,3, radius 4, bg `Accent` gradient, text `Accent.Foreground` |
| `task-mode-button.danger` / `.success` | bg/border as the TaskMode colours above, fg white; hover and pressed: bg = the Border colour; disabled: opacity 0.35; no press scale |

`ShareX.FontFamily.Default` = "Segoe UI" (fallback Inter), default font size 13.

## 1. The editor window

### 1.1 Who opens it, and with which flags

All ShareX callers go through `TaskHelpers.AnnotateImageModern` (`ShareX/TaskHelpers.cs:1471-1553`) and
`ImageEditorIntegration.ShowEditorDialog` (`IEI:86-162`). The call blocks the calling (STA worker) thread until the
window closes. The options object is always `taskSettings.ToolsSettingsReference.ImageEditorOptions`, edited live.

| ShareX entry (English UI) | Code | Image | `taskMode` | Background panel open | Start screen | Result goes to |
|---|---|---|---|---|---|---|
| Tools > Image editor (no file) | `OpenImageEditor` (`TaskHelpers.cs:1421-1426`) | none | no | no | yes | Continue: `UploadManager.RunImageTask(result, default task settings)` (`:1445-1464`) |
| "Edit with ShareX Image editor", open file in editor | `AnnotateImageFromFile` (`:1428-1442`) | file | no | no | no (image loaded) | same as above |
| After capture task "Open in image editor" | `WorkerTask.DoAfterCaptureJobs` (`ShareX/WorkerTask.cs:591-599`) | capture | **yes** | no | no | the task continues with the result; null stops the task |
| Image beautifier (file) | `OpenImageBeautifier` (`:1656-1684`) | file | no | **yes** | no | `RunImageTask` |
| After capture task "Beautify image" | `BeautifyImage` (`:1686-1703`, `WorkerTask.cs:570-578`) | capture | yes | yes | no | the task |

Flags set on every editor window (`IEI:116-132`): `ShowFileMenu = true`, `ShowTaskButtons = true`,
`ShowBottomToolbar = true`, `UseContinueWorkflow = taskMode`, `ShowStartScreen = !taskMode`, `ImageFilePath` = the
file path if any. Host callbacks (`IEI:164-276`, `TaskHelpers.cs:1476-1528`) set `HasHostCopyHandler`,
`HasHostSaveHandler`, `HasHostSaveAsHandler` and the capture handlers (section 5).

Result when the window closes (`IEI:137-155`, `MVM:60-66`):

| `TaskResult` | Set by | Returned bitmap |
|---|---|---|
| `Continue` | Continue button / Enter (`MVM:184-189`) | `GetSnapshot()` (image + annotations + background, 5.1) |
| `ContinueNoSave` | nothing sets it in 22.5 | (would be the source image without annotations) |
| `Cancel` | Cancel button, Escape, Exit, window X, any close (`MVM:203-225`), auto close after a task action (`MVM:227-234`) | null |
| `None` | never closed through the VM | null |

The capture "Open in image editor" step is removed for captures that do not allow annotation
(`ShareX/CaptureHelpers/CaptureBase.cs:144-147`). If `RunImageTask` (after Continue in a non-task editor) has
"Open in image editor" in its after capture tasks, the editor opens again, in task mode, with the result.

### 1.2 Window

`EW.axaml:10-14`, `EW:52-347`.

| Property | Value |
|---|---|
| Title | `"ShareX - Image Editor"`, then `" - {W}x{H}"` when an image is loaded, then `" - {file name}"` when `ImageFilePath` is set (`MVM:977-992`). W, H = image size in [img] (doubles, printed without decimals for whole numbers) |
| Startup | `WindowStartupLocation = CenterScreen`, `WindowState = Maximized`, design size 1280x720. Then `DesktopServices.PlaceOnMainWindowScreen(window)` (`IEI:157`): the main ShareX window's monitor |
| Min size | none set (Avalonia default 0) |
| Remember window state (`RememberWindowState`, default true) | When on and `AutoSizeWindow` off: size = `WindowWidth x WindowHeight` (defaults 1280 x 720 [dip]) if both > 0; position = `WindowX, WindowY` [physical px] if both set (manual startup location); state = `IsWindowMaximized` (default true) (`EW:113-133`). Saved: normal size and position on every resize while Normal (`EW:205-238`); maximized flag on close |
| Size window to fit image (`AutoSizeWindow`, default false) | After open and when an image arrives, up to 10 retries at background priority (`EW:135-203`): width = max(image width, widest toolbar host) + 24 + (client width - viewport width); height = image height + 2 x tallest toolbar host + 24 + (client height - viewport height), both in [dip] (image size / monitor scaling), at least `MinWidth/MinHeight`. If the outer size is bigger than the monitor work area: maximize. Else normal, centred in the work area |
| Close (X, Alt+F4) | Cancelled and turned into `RequestClose(ignoreModal: true)` (`EW:88-98`): any modal closes first, then the exit confirmation (1.11.4) if `ShowExitConfirmation` (default true) and the image is dirty, else close |
| Load order | The image is loaded after the view is loaded (`EW:240-272`), so the canvas and subscriptions exist |

### 1.3 Layout and z-order

Everything sits in one full-window grid (`EV.axaml:156-410`). Bottom to top:

| Z | Element | Placement | Notes |
|---|---|---|---|
| 0 | Content grid, bg `Background.Main` | fill | 3 columns: left sidebar (Auto), canvas host (*), right sidebar (Auto) |
| 0 | Left sidebar "Background" (`BackgroundSettingsSidebar`) | column 0 | 1.10.1. Content created the first time it opens (`EV:1856-1859`) |
| 0 | Canvas host `EditorCanvasHost` | column 1, **margin 8** [dip] | ScrollViewer with auto scrollbars (both directions), the zoomed canvas centred inside (3.1) |
| 0 | Right sidebar (effect dialog) | column 2 | 1.10.2 |
| 0 | `OverlayHost` canvas | over the canvas host, Z 10 | unscaled [dip] (canvas size tool chrome lives here). It holds `OverlayCanvas`, which is positioned over the image (24 [img] bleed) and scaled by the zoom: handles, outlines, crop chrome and text editors live there in [img] |
| 1 | Built-in toolbars (`BuiltInToolbarsHost`) | fill | top toolbar (1.4), bottom toolbar (1.7). Z 1 inside |
| 25 | `InteractionCaptureLayer` | fill, transparent | only visible during a drag; carries the drag cursor and captures the pointer (1.13) |
| 28 | Notification toast | bottom centre, margin 16,0,16,68 | 1.12 |
| 30 | Image effects browser | top centre, 800 wide, margin 16,125,16,125 | 1.10.3 |
| (above) | Modal overlay | fill | scrim `Overlay.Modal` `#80000000`, content centred. Clicking the scrim cancels any effect preview and closes the modal (`EV.FX:427-436`) |
| 1000 | Easter egg shader overlay | fill | Konami code: a CRT shader over the whole editor (`Presentation/EasterEggs/*`). Not part of exports |

Canvas content, inside the scroll viewer (`EV.axaml:182-264`), all inside one `LayoutTransformControl` scaled by
`EffectiveZoom`, centred both ways:

1. A border with the `Checkered` brush and a 1 px `Border` outline, under everything (it shows through transparent
   pixels and through the area outside the background effects). Not exported.
2. `PreviewFrame`: background = the canvas background (only while the Background panel is open, 1.10.1), padding =
   canvas padding (margin + ratio padding). **This element is what gets exported.**
3. Inside it a border with the background drop shadow and rounded corners, then the "smart padding" border (top-left
   pixel colour, padding), then a clipping viewport, then `CanvasContainer` = `ImageWidth x ImageHeight` [img]
   holding, bottom to top: the image (`SKCanvasControl`), the shared spotlight overlay (2.20), and
   `AnnotationCanvas` with all annotation controls.

### 1.4 Top toolbar

`EBT.axaml:133-161`, `AT.axaml`, `EBT:39-223`. The editor's `AnnotationToolbar` has `ShowEditingActions = false`, so
the undo/redo/delete/delete-all buttons in `AT.axaml:347-374` are **never shown** in the editor (nor in region capture).

Structure: host border (top centre, `HorizontalAlignment Center`, `MaxWidth` = view width) > `AnnotationToolbar` >
main border > [tool options overflow button docked right] + horizontal ScrollViewer (auto) > one row:
drag handle, then the visible toolbar items, then (compact only) the inline tool options. Below it, in normal mode, the
tool options row (1.6).

Sizes [dip] (`AT.axaml:22-175`, `ControlStyles.axaml` `toolbar-button`; see also region capture spec 5.3):

| Property | Normal | Compact (`CompactToolbar`) |
|---|---|---|
| Main border bg / outline | `Background.Toolbar` / 1 px `Border` | same |
| Main border corner radius | 0,0,4,4 while docked at the top (y offset 0); 4 when dragged down (`EBT:185-209`) | 0,0,3,3 / 3 |
| Main border padding | 4 | 2 |
| Row spacing | 4 | 1 |
| Button | 40 x 40, padding 6, icon 20, radius 4, idle bg `Control.Background` + 1 px `Border` | 28 x 28, padding 0, icon 16, radius 2, idle transparent, no border |
| Button hover | `Control.Background.Hover` + 1 px `Border` | same |
| Active button | `Accent` gradient, icon `Accent.Foreground` | same, border transparent |
| File button | MinWidth 54, icon 24, chevron 10 (`Text.Secondary`) right aligned | MinWidth 40, padding 4,0, icon 16 |
| Group separator | 1 px wide `Separator`, full height; extra `SpacerWidth` split `w/2` left, `w - w/2` right; `HideSpacerLine` = opacity 0 (`TCI:221`) | margin 2,3 |
| Drag handle | 14 wide, transparent, cursor SizeAll, grip of 8 squares 2x2 at x 0,4 and y 0,4,8,12 (6 x 14), centred, fill `Text.Secondary`, `Text` on hover. Tooltip "Drag to move the toolbar, double-click to reset its position" | same |

Chevrons (`EditorStyles.axaml:31-43`) rotate 0 -> 180 degrees over 0.16 s while their popup/flyout is open.

**Items.** Order, visibility, hotkeys, groups and spacers come from `ImageEditorOptions.ToolbarItems` merged with the
25 defaults (`TCI:59-83`, `TCI:319-356`); the list and the customization dialog are specified in
`task-settings-spec.md` 5.1. Merge rules: saved items in saved order; a known item missing from the saved list is
inserted after its default predecessor with defaults; a saved `Hotkey`/`SecondaryHotkey` of null means "default", an
empty string means none; unknown ids are dropped. The editor only writes the list back when the saved list was empty
(`MVM.TC:66-73`), so for example a 22.5 config saved before `CanvasSize` existed (like the installed one) shows
Canvas size after Cut Out but never saves it.

| Id | Tooltip name | Icon key (Modern SVG `ShareX.Icons/Modern/<key>.svg`, `/` -> `.`) | Default hotkeys | Group before | Click |
|---|---|---|---|---|---|
| File | File | `app/file` | none (not editable, not hideable) | no | opens the File menu (1.5) |
| Select | Select | `image-editor/select` | V | **yes** | tool |
| Rectangle | Rectangle | `image-editor/rectangle` | R, NumPad1 | | tool |
| Ellipse | Ellipse | `image-editor/ellipse` | E, NumPad2 | | tool |
| Line | Line | `image-editor/line` | L, NumPad4 | | tool |
| Arrow | Arrow | `image-editor/arrow` | A, NumPad5 | | tool |
| Freehand | Freehand | `image-editor/freehand` | F, NumPad3 | | tool |
| Text | Text | `image-editor/text` | T, NumPad6 | | tool |
| SpeechBalloon | Speech Balloon | `image-editor/speech-balloon` | O | | tool |
| Step | Step | `image-editor/step` | N, NumPad7 | | tool |
| Image | Image | `image-editor/image` | I | | opens a file picker, does not change the tool (2.13) |
| Clone | Clone | `image-editor/clone` | D | | tool |
| Emoji | Emoji | `image-editor/emoji`; in 1 of 10 editor instances `image-editor/emoji-sunglasses` (`MVM.TC:41`) | J | | opens the emoji picker, does not change the tool (2.14) |
| Cursor | Cursor | `image-editor/cursor` | K | | tool |
| Highlight | Highlight | `image-editor/highlight` | H | | tool |
| SmartEraser | Smart Eraser | `image-editor/smart-eraser` | W | | tool |
| Blur | Blur | `image-editor/blur` | B, NumPad8 | | tool |
| Pixelate | Pixelate | `image-editor/pixelate` | P, NumPad9 | | tool |
| Magnify | Magnify | `image-editor/magnify` | M | | tool |
| Spotlight | Spotlight | `image-editor/spotlight` | S | | tool |
| Crop | Crop | `image-editor/crop` | C | **yes** | tool |
| CutOut | Cut Out | `image-editor/cut-out` | U | | tool |
| CanvasSize | Canvas size | `app/expand` | X | | toggles the canvas size tool (3.8); active while it is open |
| Background | Background | `app/wallpaper` | none | | toggles the left Background panel; active while open |
| ImageEffects | Image Effects | `app/sparkles` | none | | toggles the effects browser; active while the effects panel is open. **Right click**: favourite effects menu (1.10.3) |

- Tooltip = `Name (hotkey1, hotkey2)` with distinct hotkeys (case-insensitive), or `Name`; Image Effects adds a second
  line: `"{0}\nFavorite image effects (Right click)"` (`TCI:251-262`).
- Active state (`MVM.TC:203-219`): a tool item is active when it is the active tool; Background / Image Effects /
  Canvas size as described. Image and Emoji never become the active tool (`MVM:1137-1171`).
- Selecting Crop or Cut Out closes the Background panel (`MVM:1165-1168`). Re-selecting the active Crop/Cut Out does
  not cancel the pending crop, it only focuses the canvas (`MVM:1156-1161`). Selecting any tool deselects, cancels a
  pending crop, clone and canvas resize (`EV:654-667`, `MVM:1163`).

**Drag** (`EBT:110-223`): left press on the handle captures the pointer. The offset is added to where the toolbar is
drawn now; the drawn offset is clamped so the whole toolbar stays inside the view
(`x in [min(0,-left), max(0, viewW - left - toolbarW)]`, same for y). On release, if the offset changed, the clamped
offset is saved to `TopToolbarOffsetX/Y` [dip]. Double-click (`ClickCount >= 2`) resets to 0,0 and saves. Offsets are
re-applied (re-clamped) whenever the view or toolbar size changes; non-finite saved values become 0.

**Hide** (Ctrl+H or the context menu, `MVM:197-201`): both toolbar hosts get class `hidden`: opacity 0 and
`translateY(-28)` (top) / `translateY(+28)` (bottom), 0.2 s, origin top centre / bottom centre, hit testing off
(`EditorStyles.axaml:98-125`, `EBT.axaml:135-173`).

### 1.5 File menu

Flyout of the File button (`AT.axaml:269-330`), placement `BottomEdgeAlignedLeft`, vertical offset 4, menu background
`Background.Menu`. Also opened by the File item's hotkey (none by default) via `OpenFileMenu`.

| Item | Gesture shown | Icon | Visible when | Action |
|---|---|---|---|---|
| New... | Ctrl+N | `app/file-add` | always | New image dialog (1.11.2) |
| Open... | Ctrl+O | `app/folder-open` | always | file picker "Open image", all image types; loads the file as a new image (history and annotations cleared), adds to recent files, notification "Image opened.\nFile path: {path}" (`EV:1922-1957`) |
| Open recent > | | `app/history` | recent list not empty | one item per path (newest first, max `MaxRecentImageFiles` = 10), header = the full path, max width 300 [dip], ellipsis at the start. Missing file: removed from the list; status shown on the start screen (`EV:2219-2254`) |
| New from screenshot (region)... | | `app/region` | host gave a region capture handler (ShareX: always) | 5.8 |
| New from screenshot (full screen) | | `app/fullscreen` | host gave a full screen handler (ShareX: always) | 5.8 |
| (separator) | | | | |
| Save | Ctrl+S | `app/save` | always; disabled without image | 5.2 |
| Save as... | Ctrl+Shift+S | `app/save-as` | always; disabled without image | 5.3 |
| (separator) | | | | |
| Exit | Escape | `app/exit` | always | `RequestClose` (exit confirmation if dirty) |

The recent list is `ImageEditorOptions.RecentImageFiles`; `AddRecentImageFile` moves the path to the top and trims to
`MaxRecentImageFiles` (`IEO:222-233`). Paths are added on Open, Open recent and file drops/pastes that become the base
image, never on save.

### 1.6 Tool options row

Shown when the active tool (or, with the Select tool, the selected shape) has at least one option
(`ShowToolOptionsSeparator`, `MVM.TO:1171`). Normal mode: a second row under the main toolbar, centred, joined to it:
margin top -1, bg `Background.Toolbar`, outline 1 px `Border` on left/right/bottom only, padding 4,0,4,4, radius
0,0,4,4 (compact 2,0,2,2 and 0,0,3,3), horizontal scroll when too wide (`AT.axaml:391-404`).

Compact mode (`InlineToolOptions = CompactToolbar`, `EBT:79-94`, `AT:200-269`): the same panel is moved to the end
of the main row after a separator. If `mainRowWidth + optionsWidth + 12 > available` it moves into a popup instead
(it needs 8 [dip] spare room to move back, to avoid flicker); then a button with the active tool icon (accent) and a
chevron sits at the right end of the main row and toggles the popup (below the toolbar, offset 4, bg
`Background.Toolbar`, radius 3, padding 2). The leading "active tool" indicator is hidden in both compact placements.

Controls, left to right (`AT.axaml:405-660`). Each is shown only when its `Show...` rule is true (table below).

| # | Control | Tooltip | Look and values |
|---|---|---|---|
| 1 | Active tool indicator | tool name | 40x40 (compact 28), icon 24 (16) in `Accent.Icon`. Shows the selected shape's tool with Select |
| 2 | Effect strength | "Effect strength" | number label (format `F0`, 12 px, 24 wide) + slider 120 wide, step 1, snapping; min 1; max Blur 200, Pixelate 200, Magnify 10, Spotlight 100 (`MVM.TO:506-519`) |
| 3 | Border color | "Border color" | colour dropdown (1.6.1) with a "hole" (checker in the middle, 5 px ring of colour) |
| 4 | Fill color | "Fill color" | colour dropdown, solid swatch |
| 5 | Text color | "Text color" | colour dropdown with a bold "A" (14 px) over the swatch |
| 6 | Thickness | "Thickness" | dot preview (diameter = value) + chevron; popup grid of 5 columns: 2, 4, 6, 8, 10, 12, 14, 16, 18, 20; 32x32 buttons with a dot of that diameter, tooltip `"{n} px"` (`WidthPickerDropdown.axaml`, `.cs:129`). No 0, no custom value |
| 7 | Border style | "Border style" | MinWidth 92, MaxWidth 168. Solid, Dash, Dot, Dash Dot, Dash Dot Dot, each with a 36x14 line preview |
| 8 | Corner radius | "Corner radius" | popup grid 5 columns of 36x36: 0, 2, 4, 6, 8, 10, 15, 20, 25, 30 (`CornerRadiusPickerDropdown.axaml.cs:126`) |
| 9 | Font family | "Font family" | MinWidth 180, MaxWidth 240; popup 260 wide with a search box "Search fonts..." and a list (max height 360, rows 32); "No matching fonts". List = installed system fonts that load, distinct, sorted (`MVM.TO:1357-1379`) |
| 10 | Horizontal alignment | "Horizontal alignment" | icon button; Left, Center, Right with icons `app/align-left/center/right` |
| 11 | Arrow style | "Arrow style" | MinWidth 80, MaxWidth 160. Classic, Double, Modern, Basic, Line with 36x14 previews |
| 12 | Cursor type | "Cursor type" | MinWidth 90, MaxWidth 180, preview 24x24. 28 types in this order: App starting, Arrow, Cross, Default, Hand, Help, H split, I-beam, No, No move 2D, No move horiz, No move vert, Pan east, Pan NE, Pan north, Pan NW, Pan SE, Pan south, Pan SW, Pan west, Size all, Size NESW, Size NS, Size NWSE, Size WE, Up arrow, V split, Wait cursor (`MVM.TO:1415-1448`) |
| 13 | Font size | "Font size" | popup: text box (70x32, focused and selected on open) + list 10, 13, 16, 20, 24, 30, 48, 72, 96, 144, 216, 288. Typed value: accepts "36", "36.5", "36 pt"; clamped 1..1000, rounded to 0.1; Enter applies, invalid text is reset; Escape (on key up) closes (`FontSizePickerDropdown.axaml.cs:165-263`) |
| 14 | Bold | "Toggle bold" | toggle button, icon `app/bold`, active = on |
| 15 | Italic | "Toggle italic" | toggle, `app/italic` |
| 16 | Step type | "Step type" | MinWidth 90: "1, 2, 3 ...", "A, B, C ...", "a, b, c ...", "I, II, III ...", "i, ii, iii ..." |
| 17 | Starting number | "Starting number" | 1..10 (`MVM.TO:46`) |
| 18 | Blur amount indicator | "Blur amount" | 40x40 icon `image-editor/blur` in `Text.Secondary` |
| 19 | Spotlight blur | "Blur amount" | slider 0..200, step 1 |
| 20 | Ellipse shape | "Toggle ellipse shape" | toggle, icon `image-editor/ellipse` |
| 21 | Rounded corners | "Rounded corners" | toggle, icon `image-effect/rounded-corner` |
| 22 | Freehand arrow | "Freehand arrow" | toggle, icon `image-editor/arrow` |
| 23 | Tail | "Toggle tail" | toggle, icon `app/message-check` |
| 24 | Auto size | "Auto size to text" | toggle, icon `app/shrink` |
| 25 | Shadow | "Toggle shadow\nShadow options (Right click)" | toggle, icon `app/theme`; right press opens the shadow popup (1.6.2) |

Dropdown buttons share this look: content = preview + flexible space + 10 px chevron; MinWidths from
`EditorStyles.axaml:8-28` (colour 60, corner radius 60, font size 70, number 60, step type 90, alignment 58, width 60);
compact: height 28, MinWidth 0, padding 4,0, radius 2. Popups use `popup-border popup-surface`, placement Bottom,
offset 4, light dismiss.

Which controls show (with Select: decided by the selected shape's tool; a dash = hidden). From `MVM.TO:869-1069`:

| Tool | Str | Border | Fill | Text | Thick | Style | Radius | Font | Align | Arrow | Cursor | Size | Bold | Italic | StepType | Start | SpotBlur | Ellipse | Round | FArrow | Tail | Auto | Shadow |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Rectangle | - | x | x | - | x | x | x | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | x |
| Ellipse | - | x | x | - | x | x | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | x |
| Line | - | x | - | - | x | x | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | x |
| Arrow | - | x | - | - | x | - | - | - | - | x | - | - | - | - | - | - | - | - | x | - | - | - | x |
| Freehand | - | x | - | - | x | x | - | - | - | - | - | - | - | - | - | - | - | - | - | x | - | - | x |
| Text | - | x | - | x | x | - | - | x | x | - | - | x | x | x | - | - | - | - | - | - | - | - | x |
| Speech Balloon | - | x | x | x | x | - | x | x | x | - | - | x | x | x | - | - | - | - | - | - | x | x | x |
| Step | - | x | x | x | x | - | - | - | - | - | - | x | x | - | x* | x* | - | - | - | - | x | - | x |
| Highlight | - | - | x | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - |
| Blur, Pixelate | x | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - |
| Magnify | x | x | - | - | x | x | - | - | - | - | - | - | - | - | - | - | - | x | - | - | - | - | - |
| Spotlight | x | - | - | - | - | - | - | - | - | - | - | - | - | - | - | - | x | x | - | - | - | - | - |
| Cursor | - | - | - | - | - | - | - | - | - | - | x | - | - | - | - | - | - | - | - | - | - | - | - |
| Select (nothing selected), Clone, Smart Eraser, Crop, Cut Out, Image, Emoji | row hidden | | | | | | | | | | | | | | | | | | | | | | |

`*` Step type and Starting number only while the Step **tool** is active, not for a selected step with Select.

#### 1.6.1 Colour dropdown and panel

`ColorPickerDropdown.axaml`, `ColorPickerPanel.axaml(.cs)`. Button: 24x24 swatch (radius 4) over `Checkered.Small`,
margin right 6, chevron. Popup: `popup-border popup-surface`, bg `Background.Panel`, radius 8, padding 4, containing:

- Avalonia `ColorView` with alpha, colour preview, palette tab selected (`SelectedIndex = 1`). Three palette entries
  are replaced: index `count-13` -> `#EBEBEB`, `count-7` -> `#141414`, last -> transparent (`.cs:174-193`).
- A row (margin 4, centred, spacing 12): "Pick color from screen" button 40x32 with icon `app/screen-color-picker` 16
  (closes the popup and runs the screen colour picker, region capture spec section 9), then 5 recent colour slots
  (28x28, radius 4, 1 px `Border`, hover 2 px `Text.Secondary`; empty slots at opacity 0.6). Tooltip = `#RRGGBB`, or
  `#AARRGGBB` when not opaque.
- Recent colours (`Integration/EditorRecentColors.cs`): newest first, max 32, shared with ShareX's colour picker and
  saved in `ApplicationConfig.RecentColors` (`ShareX/Infrastructure/ApplicationSettingsRuntime.cs:77`). A colour is
  added only when the popup **closes** with a colour different from the one it opened with, or after a screen pick.

#### 1.6.2 Shadow popup

`AT.axaml:568-660`. Placement below the shadow button, offset 4, light dismiss. Border `popup-border popup-surface`, bg
`Background.Panel`, radius 8, padding 10, 1 px `Border`, MinWidth 240. Content (spacing 8):

| Row | Control | Range | Badge format |
|---|---|---|---|
| Title "Shadow" | 16 px SemiBold, `Accent.Text` | | |
| "Color" | colour dropdown (right aligned), tooltip "Shadow color"; grid columns 90,* | | |
| "Blur" | slider, track `Control.Background.Disabled` | 0..200 | `"{0:F0} px"` capsule |
| "Opacity" | slider | 0..1, tick 0.01 | `"{0:P0}"` |
| "Offset X" | slider | -200..200 | `"{0:F0} px"` |
| "Offset Y" | slider | -200..200 | `"{0:F0} px"` |

The shadow settings are one global set (`Shadow`, `ShadowColorHex`, `ShadowBlurRadius`, `ShadowOpacity`,
`ShadowOffsetX/Y`), not per tool. Changing them updates the selected shape at once (`EV.TH:844-867`).

### 1.7 Bottom toolbar

`EBT.axaml:25-129, 163-284`. Host border: bottom centre, bg `Background.Toolbar`, 1 px `Border`, `MaxWidth` = view
width, radius 4,4,0,0 (compact 3,3,0,0), padding 4 (compact 2). One horizontal row, spacing 4 (compact 1). Tooltips
open above (placement Top, vertical offset -5). Hidden by Ctrl+H together with the top toolbar.

| # | Element | Normal size [dip] | Compact | Visible | Enabled | Tooltip | Icon |
|---|---|---|---|---|---|---|---|
| 1 | Zoom dropdown | height 40, MinWidth 80; zoom icon 20 (`app/zoom-in`, `Text.Secondary`, margin right 6), value `"{0:P0}"` 12 px SemiBold, chevron (margin 8,0,4,0) | height 28, MinWidth 0, padding 6,0,2,0, radius 2, icon 16 margin 4 | always | | "Zoom (Ctrl + Wheel)" | |
| 2 | Separator | 1 x 38, margin 4,0 | 1 x 22, margin 2,0 | `ShowBottomToolbar` | | | |
| 3 | Task buttons group | 90 x 40, margin 4,0,10,0, bottom aligned, does not clip | 62 x 28, margin 2,0,4,0 | `ShowTaskButtons` | | | |
| 3a | Cancel | 55 x 40, right aligned in the group, padding 27,0,10,0 (the icon sits right of the overlapping Continue circle), radius 0,4,4,0, red task style, z 0 | 40 x 28, padding 18,0,6,0, radius 0,3,3,0 | | always | "Cancel (Esc)" | `app/close`, 20 (16) |
| 3b | Continue | circle 56 x 56, radius 28, left aligned, bottom aligned with margin 0,0,0,-8 in the 40-high group, so it sticks out 8 below and 8 above the group; green task style, z 20 above Cancel; icon margin 4,0,0,0 | 32 x 32, radius 16, margin 0,0,0,-2, padding 0, icon margin 2,0,0,0 | | always | task mode: "Continue (Enter)", else "Run after capture tasks (Enter)" (`MVM:174`) | `app/play` |
| 4 | Copy | width 40, padding 0, icon 20 | 28 x 28, radius 2, icon 16 | `ShowBottomToolbar` | command `CanCopy` | "Copy image to clipboard (Ctrl+C)" | `app/clipboard` |
| 5 | Save | same | same | same | `CanSave` | "Save image (Ctrl+S)" | `app/save` |
| 6 | Save as | same | same | same | `CanSaveAs` | "Save image as... (Ctrl+Shift+S)" | `app/save-as` |
| 7 | Pin | same | same | same | image loaded and `CanPinToScreen` | "Pin image to screen (Ctrl+P)" | `app/pin` |
| 8 | Print | same | same | same | image loaded and `CanPrint` | "Print image... (Ctrl+Shift+P)" | `app/printer` |
| 9 | Upload | same | same | same | image loaded and `CanUpload` | "Upload image (Ctrl+U)" | `app/cloud-upload` |

Zoom dropdown popup: one column of 32-high items (MinWidth 60) 25%, 50%, 75%, 100%, 125%, 150%, 200%, 300%, 400%
(`ZoomPickerDropdown.axaml.cs:124`), a 1 px separator (margin 4,4), then "Zoom to Fit" (3.1).

### 1.8 Canvas context menu

`EV.axaml:64-153`, opened by `OpenContextMenu` (`EV:2434-2441`) at the pointer. Menu: 1 px `Border`, radius 6, padding
6,2, cursor Arrow. Disabled items follow their command's CanExecute (1.14).

| Item | Gesture shown | Icon | Action |
|---|---|---|---|
| Undo | Ctrl+Z | `app/undo` | 3.6 |
| Redo | Ctrl+Y | `app/redo` | 3.6 |
| (sep) | | | |
| Delete | Delete | `app/trash` | delete selected (3.3) |
| Delete all | Shift+Delete | `app/clear-all` | clear all annotations (3.3) |
| Flatten | Ctrl+Shift+F | `app/layers` | 3.10 |
| (sep) | | | |
| Cut | Ctrl+X | `app/scissors` | cut selected annotation (3.5) |
| Copy | Ctrl+Shift+C | `app/clipboard` | copy selected **annotation** (Ctrl+C copies the image) |
| Paste | Ctrl+V | `app/clipboard-paste` | 3.5 |
| Duplicate | Ctrl+D | `app/duplicate` | 3.5 |
| (sep) | | | |
| Bring to front | Home | `app/bring-to-front` | 3.4 |
| Bring forward | PageUp | `app/bring-forward` | |
| Send backward | PageDown | `app/send-backward` | |
| Send to back | End | `app/send-to-back` | |
| (sep) | | | |
| Hide toolbars / Show toolbars | Ctrl+H | `app/chevrons-up-down` | toggles toolbars (1.4) |

Right button press on the canvas (`EIC:144-219`), in this order:
1. While drawing: cancel the shape being drawn (also when the right button goes down during a left drag, which
   Avalonia reports as a move, `EIC:642-650`).
2. Crop tool with a pending crop: cancel the crop.
3. `RightClickDeletesShape` (default false): the topmost shape **of the active tool** (any shape with Select) under
   the pointer is selected and deleted (undoable); nothing under it: open the menu.
4. Otherwise: the shape under the pointer (any tool) becomes selected and the menu opens on it; empty space: the menu
   opens on the canvas.

### 1.9 Keyboard

Handlers sit on the **window** (`EV:507-530`), so they work whatever has focus, except: keys are ignored while a
`TextBox` has focus or is the source, and KeyDown shortcuts are ignored while a modal is open (`EV:1347-1356`).
Toolbar hotkeys are matched first in each modifier group, so a user hotkey can shadow a built-in one; hidden toolbar
items keep their hotkeys (`MVM.TC:97-110`). Hotkey format and matching: `task-settings-spec.md` 5.1 and region
capture spec 5.2.

KeyDown (`EV:1347-1509`):

| Keys | Condition | Action |
|---|---|---|
| Delete | | delete selected annotation |
| Shift+Delete | annotations exist | delete all annotations |
| Ctrl+Shift+(key) | toolbar hotkey with Ctrl+Shift | run that item |
| Ctrl+Shift+Z | | redo |
| Ctrl+Shift+C | a shape is selected | copy annotation |
| Ctrl+Shift+F | | flatten (does nothing without annotations) |
| Ctrl+Shift+P | can print | print |
| Ctrl+Shift+S | | save as |
| Ctrl+(key) | toolbar hotkey with Ctrl | run that item |
| Ctrl+Z / Ctrl+Y | | undo / redo |
| Ctrl+H | not in workspace mode | hide/show toolbars |
| Ctrl+X | | cut annotation |
| Ctrl+C | can copy | copy image (5.4) |
| Ctrl+V | | paste (3.5) |
| Ctrl+D | | duplicate selected |
| Ctrl+S | | save |
| Ctrl+N / Ctrl+O | | new / open |
| Ctrl+P | can pin | pin to screen |
| Ctrl+U | can upload | upload |
| Arrow keys / Shift+arrow keys | a shape is selected | move it 1 / 10 [img] (not undoable) |
| Shift+(key) | toolbar hotkey with Shift | run that item |
| (key) | toolbar hotkey without modifiers | run that item |
| Home / End / PageUp / PageDown | | bring to front / send to back / bring forward / send backward |
| Enter | | confirm the canvas size tool, else confirm a pending crop, else (task buttons shown) Continue |
| Ctrl (down or up) | not drawing | refresh hover and handles (Ctrl hides same-tool selection, 2.0.3) |

KeyUp (`EV:1511-1572`), Escape with no modifiers, in order: close an open modal; close the effects panel (cancels
its preview); (text box focused: stop here); cancel the canvas size tool, a clone drag or a pending crop; deselect;
otherwise close the editor (`Cancel` in task mode, `Exit` otherwise; both are `RequestClose`).

Text editors (`Presentation/Helpers/AnnotationTextEditorHelper.cs:35-103`): Enter or Escape **commits** the text (on
key up, ignored while an IME is composing); Shift+Enter or Ctrl+Enter inserts a new line at the caret (replacing a
selection). There is no "cancel text edit" key.

### 1.10 Side panels and the effects browser

#### 1.10.1 Background panel (left sidebar, "beautify")

Sidebar border `editor-sidebar left` (`EditorStyles.axaml:45-96`): closed width 0, opacity 0, `translateX(-18)`; open
width 282, opacity 1, `translateX(0)`, right border 1 px; width and transform animate 0.22 s, opacity 0.18 s. Bg
`Background.Panel`. Content `BackgroundSettingsPanel` (`Views/BackgroundSettingsPanel.axaml`): a 250-wide stack,
margin 16; panel title 20 px `Accent.Text`, padding bottom 16.

| Control | Binding | Range | Default (options) | Saved to |
|---|---|---|---|---|
| Title "Background" | | | | |
| "Margin" slider + `"{0:F0} px"` badge | `BackgroundMargin` | 0..200 | 80 | `BackgroundMargin` |
| "Padding" slider | `BackgroundPadding` | 0..200 | 40 | `BackgroundPadding` |
| "Smart padding" toggle | `BackgroundSmartPadding` | | true | `BackgroundSmartPadding`. Disabled when no uniform border was detected |
| "Rounded Corner" slider | `BackgroundRoundedCorner` | 0..50 | 20 | `BackgroundRoundedCorner` |
| "Shadow Radius" slider | `BackgroundShadowRadius` | 0..100 | 30 | `BackgroundShadowRadius` |
| "Ratio" buttons (3x3) | `SelectedOutputRatio` | Auto, 1:1, 4:3 / 3:2, 16:9, 5:3 / 9:16, 3:4, 2:3 | Auto | **not saved** |
| "Background" dropdown | mode | Gradient, Color, Transparent, Image, Wallpaper (Wallpaper only if a desktop wallpaper service exists) | Transparent | `BackgroundType` (enum name) |
| Gradient: preview with two colour buttons ("Edit gradient color 1/2"), then 60 preset swatches 46 wide (tooltip = name) | | | `#FFDD2476` -> `#FFFF512F` | `BackgroundGradientColor1Hex/2Hex` |
| Color: swatch + "Edit background color" | | | `#FF222222` | `BackgroundColorHex` |
| Image: "Browse background image..." button, then "Background image" + the path | | | "" | `BackgroundImagePath` |

What it does (`MVM:680-681`, `MVM.CS:91-361`, `MVM.BS:207-292`). **All of this applies only while the panel is
open** (`AreBackgroundEffectsActive = IsSettingsPanelOpen && !previewing an effect`); closing the panel removes it
from the view and from exports.
- Canvas padding = margin on all sides, plus (ratio set) extra on two sides so that
  `(viewportW + 2*margin + 2*extraX) / (viewportH + 2*margin + 2*extraY) = ratio`.
- Canvas background: gradient (linear, top-left to bottom-right), solid colour, transparent, image or wallpaper
  (image `UniformToFill`; wallpaper uses the Windows wallpaper layout: Fill = UniformToFill, Fit = Uniform, ...).
- Drop shadow under the image: blur = Shadow Radius, offset 0,10, colour = the global annotation shadow colour with
  alpha scaled by 80/128 (default `#80000000` -> `#50000000`) (`Presentation/Helpers/ShadowEffectHelper.cs:69-95`).
- Rounded corners on the image (clip) = Rounded Corner.
- Padding ring around the image with the colour of the image's top-left pixel, width = Padding (always, smart or not).
- Smart padding (on and detected): find the bounding box of pixels that differ from the top-left pixel by more than 30
  in any channel (R, G, B or A); crop the shown image to it (insets); the cut-off border is replaced by the padding ring.
  When nothing is detected the toggle switches itself off (`MVM.CS:268-284`).
- Gradient presets, in order (start -> end): Sunset Glow `#FF7E5F`->`#FEB47B`, Ocean Breeze `#2193B0`->`#6DD5ED`,
  Skyline `#00C6FF`->`#0072FF`, Peach Bloom `#ED4264`->`#FFEDBC`, Mint Fresh `#11998E`->`#38EF7D`, Royal Blue
  `#396AFC`->`#2948FF`, Warm Flame `#FF9A9E`->`#FAD0C4`, Coral Candy `#FF9966`->`#FF5E62`, Mango `#FFE259`->`#FFA751`,
  Violet Dream `#4776E6`->`#8E54E9`, Ruby Fire `#DD2476`->`#FF512F`, Aqua Marine `#1A2980`->`#26D0CE`, Instagram
  `#833AB4`->`#FD1D1D`, Aurora Green `#00F260`->`#0575E6`, Citrus Pop `#F7971E`->`#FFD200`, Arctic Sky
  `#74EBD5`->`#9FACE6`, Cherry Rush `#EB3349`->`#F45C43`, Lavender Sky `#E0C3FC`->`#8EC5FC`, Midnight City
  `#232526`->`#414345`, Deep Space `#000428`->`#004E92`, Lagoon `#43C6AC`->`#191654`, Rose Gold `#EECDA3`->`#EF629F`,
  Emerald Water `#348F50`->`#56B4D3`, Lemon Lime `#56AB2F`->`#A8E063`, Pink Haze `#EC008C`->`#FC6767`, Slate
  `#BDC3C7`->`#2C3E50`, Carbon Steel `#485563`->`#29323C`, Purple Bliss `#8E2DE2`->`#4A00E0`, Ember
  `#CB2D3E`->`#EF473A`, Soft Lilac `#C471F5`->`#FA71CD`, Blue Hour `#355C7D`->`#6C5B7B`, Golden Hour
  `#F3904F`->`#FFD194`, Watermelon `#FF5F6D`->`#FFC371`, Sea Foam `#4CB8C4`->`#3CD3AD`, Twilight Plum
  `#41295A`->`#2F0743`, Candy Grape `#B24592`->`#F15F79`, Fresh Mint `#76B852`->`#8DC26F`, Polar Night
  `#283048`->`#859398`, Tropical Sun `#F6D365`->`#FDA085`, Blue Raspberry `#00B4DB`->`#0083B0`, Rosewater
  `#E55D87`->`#5FC3E4`, Copper Glow `#B79891`->`#94716B`, Aurora Violet `#654EA3`->`#EAAFC8`, Apple Mint
  `#5A3F37`->`#2C7744`, Sunrise Peach `#F857A6`->`#FF5858`, Iceberg `#C9FFBF`->`#FFAFBD`, Nightfall
  `#141E30`->`#243B55`, Electric Cyan `#0575E6`->`#00F260`, Velvet Rose `#DA4453`->`#89216B`, Desert Sand
  `#BA8B02`->`#181818`, Cosmic Fusion `#FF00CC`->`#333399`, Deep Ocean `#360033`->`#0B8793`, Northern Lights
  `#43E97B`->`#38F9D7`, Neon Glow `#4FACFE`->`#00F2FE`, Burning Orange `#FF416C`->`#FF4B2B`, Mystic Purple
  `#9D50BB`->`#6E48AA`, Golden Sunset `#F12711`->`#F5AF19`, Midnight Dark `#2C3E50`->`#3498DB`, Cool Sky
  `#2980B9`->`#6DD5FA`, Purple Love `#CC2B5E`->`#753A88` (`MVM.CS:389-448`). Picking a preset switches to Gradient.

#### 1.10.2 Effect dialog (right sidebar)

Same sidebar style on the right (left border 1 px, `translateX(+18)` when closed), visible while an effect dialog is
open (`IsRightEffectsSidebarVisible`). Inside: a vertical ScrollViewer, a 250-wide stack, margin 16, holding the
dialog. Dialogs are generated from each effect's parameter schema (`Views/Dialogs/SchemaDrivenEffectDialog.axaml`):
live preview while editing, Apply, Cancel. Not specified here (the effect list is its own spec).

#### 1.10.3 Image effects browser

`EV.axaml:358-385`, `Controls/EffectBrowserPanel.axaml(.cs)`. Opened by the Image Effects item (toggle) when an image
is loaded. A click-away scrim `Overlay.Soft` (fades 0.18 s; click closes) and a `floating-panel` 800 wide, top centre,
margin 16,125,16,125, bg `Background.Panel`, 1 px `Border`, radius 8. The search box gets focus on open.

- Search box (margin 16,16,16,0, radius 4), placeholder `"Search image effects... ({count})"`.
- Category sections (margin 16,8,16,16), each with a header `"{Name} ({count})"` and a wrap panel of buttons (icon 16
  + name 13 px, tooltip = description, fade-in 0.12 s): **Recent** (max 10, hint "Right-click an effect item to remove
  it from Recent."), **Favorites** (hint "Right-click an effect item to add or remove it from Favorites."), then
  Manipulations, Adjustments, Filters, Drawings (`Core/ImageEffects/ImageEffectCategory.cs`). While searching, the
  category with the best match moves up (Recent and Favorites stay on top).
- Right click on an item: in Recent removes it; elsewhere toggles favourite. Saved to `RecentEffects` and
  `FavoriteEffects` (default favourites: resize_image, resize_canvas, crop_image, auto_crop_image,
  rotate_90_clockwise, rotate_90_counter_clockwise, rotate_180, flip_horizontal, flip_vertical, `IEO:37-48`).
- Click (`EV.FX:167-260`): built-in image operations (rotate/flip run at once; crop, resize image, resize canvas,
  auto crop and rotate by angle open a schema dialog in the right sidebar, with width/height pre-filled from the image);
  "apply immediately" effects run at once with notification `"Applied {name}."`; others open their dialog.
- Right click on the Image Effects toolbar item opens a context menu of the favourites (placement below, 1 px
  `Border`, radius 6, padding 6,2), nothing if there are none (`EV.TH:126-152`).
- Image operations keep annotations and transform them (rotate/flip/resize/crop: `EC:536-636`); other effects change
  only the image under the annotations. All are undoable (canvas memento).

### 1.11 Modal dialogs

All modals are content of the modal overlay (scrim `#80000000`), centred, one at a time (`IsModalOpen`). They share a
header bar (toolbar background, padding 14,8, title 15 px) and a footer (padding 10) with buttons padded 20,0.

1. **Start screen** (`Views/StartScreenDialogView.axaml`, `EV:1966-2025`): shown on load when there is no image and
   `ShowStartScreen`. 750 wide. Title "Start Screen", a close button 32x32. Left column of 42-high buttons (padding
   12,10, icon 18): "Create new image...", "Open image file...", "Load image from clipboard", "Load image from URL..."
   (shows an inline URL box pre-filled from an http/https URL on the clipboard, button "Load", invalid input: "Please
   enter a valid HTTP or HTTPS URL."), "New from screenshot (region)...", "New from screenshot (full screen)",
   "Exit". Right column "Recent files" (rows 36 high, 12 px) or "No recent image files yet.". Status lines for
   failures: "Failed to load image from clipboard.\nClipboard does not contain an image.", "Failed to download image:
   {0}", "The URL does not point to a valid image.", "The file no longer exists.\n{0}", "Failed to load image file.\n{0}".
   URL download: `HttpClient`, 30 s timeout, `User-Agent: ShareX` (`EV:2179-2217`).
2. **New image** (`NewImageDialogView.axaml`, `NewImageDialogViewModel.cs`): 340 wide, title "New Image".
   "Width:" / "Height:" numeric boxes 1..10000, default 800 x 600, "pixels"; "Background:" radio "Transparent"
   (default) or "Solid color" with a 72x40 colour dropdown (default white). OK creates a BGRA premultiplied bitmap
   filled with the colour, loads it as a new image (history reset, not dirty), notification
   "New image created.\nSize: {w}x{h}" (`EV:1861-1920`).
3. **Insert image** (`InsertImageDialogView.axaml`, `EV.II:129-269`): when an image arrives by paste, drop or the
   Image tool and an image is already loaded and `ShowInsertImageDialog` (default true). 380 wide, title "Insert
   image", text "Choose how to place the incoming image on the current canvas." and "Incoming image: {0} x {1}px".
   Three 58-high choices: "Insert image in the center" ("Keeps the current canvas size."), "Insert image below"
   ("Expands the canvas downward before adding the image."), "Insert image on right side" ("Expands the canvas to the
   right before adding the image."). Placed on the monitor the cursor is on. Details in 2.13.
4. **Exit confirmation** (`ConfirmationDialogView.axaml`, `MVM:246-275`): 400 wide, title "Exit Confirmation",
   message "There are unsaved changes.\n\nWould you like to save the changes before closing the image editor?"
   (padding 25), buttons "Yes" (save, then close), "No" (close), "Cancel" (stay). Yes runs Save (5.2); the window
   closes even if saving failed. `TaskResult` stays `Cancel`, so a task-mode run still gets null.
5. **Emoji picker** (`EmojiPickerDialogView.axaml`): 760 x 640 (limited to the monitor), placed on the cursor's
   monitor. Search box `"Search emojis... ({0})"`, category lists `"{0} • {1} emojis"`, search results
   `"Search results • {0} matches"`, 48x48 tiles, "No emojis match this search." / "Try a different keyword.",
   loading "Loading emojis..." with a 180x4 progress bar. Catalog: `Assets/emoji-catalog.json`. Picking inserts
   (2.14); Cancel closes.
6. **Toolbar customization**: `task-settings-spec.md` 5.1. The editor has a command for it
   (`OpenToolbarCustomizationDialog`, `MVM.TC:75-94`) but nothing in 22.5 calls it, so inside the editor it cannot be
   opened; it is reached from Task settings > Image editor.

### 1.12 Notifications

`EV.axaml:316-344`, `MVM.N`. A toast (`app-toast popup-surface zoom-upward`), bottom centre, 68 above the bottom,
max width = view width, cursor Hand: icon 18 in `Accent.Icon`, 10 px gap, wrapping text in `Text`. Shown
only when `ShowNotifications` (default true). Visible 2.4 s, then fades (0.22 s); hovering keeps it open; clicking
dismisses it. A new toast replaces the old one. In workspace mode it is centred on the cursor's monitor.

Messages (icon key in brackets): "Image copied to clipboard." [clipboard], "Image saved to file.\nFile path: {0}"
[save / save-as], "Image printed." [printer], "Image pinned to screen." [pin], "Image is uploading." [cloud-upload],
"Image opened.\nFile path: {0}" [folder-open], "New image created.\nSize: {0}x{1}" [file-add],
"Image cropped.\nSize: {0}x{1}" [image-editor/crop], "Image cut out.\nSize: {0}x{1}" [image-editor/cut-out],
"Image inserted." [image-editor/image], "Image auto-cropped.", "Image resized.", "Canvas resized." [wallpaper],
"Image rotated 90 degrees clockwise." / "... counterclockwise." / "Image rotated 180 degrees." /
"Image rotated by {0} degrees." [rotate-right / rotate-left], "Image flipped horizontally." / "... vertically."
[sparkles], "Image effect applied." or the effect's own status [sparkles]. The six task action messages (copy, save,
save as, print, pin, upload) are skipped when `AutoCloseEditorOnTask` is on (`MVM.N:91-99`).

### 1.13 Cursors

`EV:736-941`, `ShareX.Avalonia/Input/CursorAssetLoader.cs`. Custom cursors are `.cur` assets scaled for the window's
render scaling: `Crosshair.cur` (fallback system Cross), `openhand.cur` (fallback Hand), `closedhand.cur` (fallback
SizeAll).

| Situation | Cursor |
|---|---|
| Select tool, over empty canvas | Arrow |
| Any other tool (including Crop and Cut Out) | Crosshair. No image loaded: Arrow on the surface |
| Hovering a shape the active tool can pick up | Arrow (on that shape) |
| Over a selection handle | open hand; closed hand while dragging any handle or shape |
| Drawing with a crosshair tool (all except Select, Image, Text) | crosshair, kept by the interaction capture layer while dragging |
| Middle-button panning | closed hand |
| Crop handles | top-left/bottom-right corners: TopLeftCorner; other corners: TopRightCorner; top/bottom bars: SizeNorthSouth; left/right bars: SizeWestEast; moving the crop: closed hand |
| Canvas size frame | same corner/edge cursors (3.8) |
| Crop button, notification | Hand |

### 1.14 Enabled / disabled rules

| Command | Can run when |
|---|---|
| Undo / Redo | core history has an undo / redo entry |
| Delete, Cut, Copy annotation, Duplicate, z-order (menu) | a shape is selected (`HasSelectedAnnotation`) |
| Delete all, Flatten | `HasAnnotations` (core list or canvas has children) |
| Paste | `CanPaste`: an internal copied shape exists, or the system clipboard has files or a bitmap (checked on load at idle priority and on every window activation, `EV.CH:257-321`). In workspace mode always true |
| Copy / Save / Save as | an image is loaded (the view always attaches its own handler, so a handler always exists) |
| Print / Pin / Upload | an image is loaded and the host attached a handler (ShareX always does) |
| Zoom in/out/reset/fit, Image Effects | an image is loaded |
| New from screenshot items | the host gave a capture handler |

Keyboard shortcuts call `Execute` directly (CommunityToolkit `RelayCommand` does not re-check `CanExecute`), but the
handlers themselves do nothing when there is nothing to act on.

## 2. Annotation tools

### 2.0 Rules shared by all tools

#### 2.0.1 Annotation data

Base fields (`A/Annotation.cs:52-239`): `Id` (Guid), `ToolType`, `StrokeColor` (hex, base default `#ef4444`),
`StrokeWidth` (float, default 4), `FillColor` (default `#00000000`), `ShadowEnabled`, `ShadowColor` (`#80000000`),
`ShadowBlurRadius` 4, `ShadowOpacity` 1, `ShadowOffsetX/Y` 3, `StartPoint`, `EndPoint` [img], `RotationAngle`
(degrees, clockwise, about the bounds centre). Bounds = the rectangle spanned by start and end (`:156-163`). Colours
written by the UI are `#AARRGGBB`. Model defaults are overwritten by the tool options when a shape is created, so only
the option defaults (2.22) matter for a port.

#### 2.0.2 Drawing a new shape

`EIC:129-1035`.

**Press (left button)**, in order:
1. Middle button: start panning (3.1). Right button: 1.8.
2. A pending crop: 2.20.
3. The selection controller gets the press first (2.0.3): a handle, or a shape the active tool may pick up. If it took
   the press, stop.
4. Clear the selection (tools Select, Image and Emoji only clear the hover outline).
5. Start point = pointer [img] (fractional). Crop, Cut Out, Smart Eraser and Clone clamp it into the image.
6. Capture the pointer. All tools except Select, Image and Text use the crosshair interaction layer (1.13).
7. Create the shape at zero size at the start point with the current tool options (per tool below), add its control on
   top of the annotation canvas. A Highlight control is inserted under the first non-effect control instead
   (`EIC:578-596`), so new highlights draw under arrows/text (this changes only the drawing order, not the core list,
   until the next full rebuild, 3.4).

**Move** (`EIC:606-864`):
- **Ctrl** moves the shape being drawn instead of resizing it, by the pointer delta (start point moves with it). It
  only starts when Ctrl was pressed after the button went down, or after Ctrl was released and pressed again
  (`EIC:663-675`, `:1078-1087`). Releasing Ctrl goes back to resizing from the moved start. Applies to rectangle,
  ellipse, effects, smart eraser, speech balloon, spotlight, freehand, line and arrow (not crop, cut out, clone, step,
  cursor, text).
- **Shift**: box tools use a square of side `max(|dx|, |dy|)` growing from the start point toward the pointer; lines
  and arrows snap the end to the nearest 45 degrees keeping the length (`EIC:1857-1870`); freehand draws a straight
  segment (2.6); crop uses a square.
- Otherwise the box is `min/abs` of start and pointer.

**Release** (`EIC:866-1035`):
- Crop, Cut Out and Clone finish their own way (2.20, 2.21, 2.15).
- Size check for all tools except Step, Freehand, Text and Cursor: if `|release.X - start.X| < 5` **and**
  `|release.Y - start.Y| < 5` [img] the shape is thrown away (no undo entry). Smart eraser uses its clamped size. So a
  2 x 300 line is kept; a click is not.
- Effects get their final pixels. The shape becomes hit-testable and is **selected** (all except freehand), it is added
  to the core list (one undo entry, 3.6) and an auto-expand check is queued (3.9).
- Right button during a drag cancels it (`EIC:1092-1116`); a step gives its number back.

#### 2.0.3 Picking up existing shapes

`ESC:154-334`, `ESC:1531-1568`.
- A press on a selection handle always starts that handle's drag (any tool).
- **Select tool**: a press on any shape selects it and starts moving it. Empty space clears the selection. There is
  **no rubber band and no multi-select** in 22.5.
- **Drawing tools** (all except Select, Spotlight, Freehand): a press on a shape **made by the same tool** selects and
  moves it instead of drawing. Shapes of other tools are ignored (you draw over them). Holding **Ctrl** makes even
  same-tool shapes ignored (and hides their hover and handles), so you can draw on top of them.
- **Spotlight tool**: only spotlights can be picked up. **Freehand tool**: nothing is picked up; it always draws.
- **Double-click** a pickable shape: Text -> edit text (2.7); Speech balloon -> edit text (2.8); Emoji -> emoji picker
  to replace it (keeps bounds); Image (not emoji, not cursor) -> file picker to replace it, new image at its natural
  size, centred on the old centre (`EV.II:61-96`).
- Selecting a shape loads its values into the tool options row (`EV:373-505`), which also writes them into the saved
  tool defaults (2.22). Images, effects, spotlight and smart eraser do not load stroke/shadow values.

Hit test (`ESC:1570-1663`): canvas children from top to bottom, first match wins. Two checks must both pass:
1. a rough check against the shape's bounds as they are (no inflation) for box shapes; lines/arrows: path bounds
   inflated by 10; freehand: point bounds inflated by 5; balloon and step: interaction bounds (body + tail) inflated by
   5. Rotated shapes skip the rough check.
2. the shape's own test. It is called through the base type, so the tolerance is the base default **10** [img]
   (`A/Annotation.cs:151`), not the overrides' 5. Spotlights are tested separately with tolerance 5
   (`ESC:1583-1587`).

Resulting hit area:

| Shape | Hit when |
|---|---|
| Rectangle, text, image, emoji, cursor, smart eraser, rectangular effects | inside the bounds (rotated: inside the rotated bounds inflated by 10). The inside counts even with a transparent fill |
| Ellipse | inside the bounds and `(dx/(rx+10))^2 + (dy/(ry+10))^2 <= 1` (rotated: the ellipse test only) |
| Ellipse magnify | inside the bounds and inside the ellipse of the bounds inflated by 10 |
| Spotlight | inside the bounds inflated by 5 (ellipse: inside the ellipse of those bounds) |
| Line, arrow | distance to the path <= 10 (curved: 24 straight pieces, `CurvedSegmentHelper.cs:141-200`) |
| Freehand | distance to a segment between recorded points <= 10, and within the point bounds inflated by 5 |
| Step | within the interaction bounds + 5, and within `radius + 10` of the centre or inside/within 10 of the tail triangle |
| Speech balloon | within the interaction bounds + 5, and inside the body inflated by 10 or inside/within 10 of the tail triangle |

A press is also accepted when Avalonia's own hit test of the shape's control (its fill or stroke geometry) hits it and
the control belongs to the active tool (or Select is active) (`ESC:205-231`, `:256-279`). Text controls are not hit
testable, so text uses the table above only.

#### 2.0.4 Selection handles

`ESC:1078-1401`, `Controls/SelectionResizeNode.cs:59-168`. Node: 15 x 15 [img] white circle (corner radius 10), shadow
offset 0,0 blur 8 colour `#64000000`, z 2, centred on its point, cursor open hand. Because the overlay is zoomed,
nodes are 15 image pixels, not 15 screen pixels.

| Shape | Handles |
|---|---|
| Rectangle, ellipse, blur, pixelate, highlight, magnify, smart eraser, text, image (incl. clones), emoji | 8 nodes (corners and edge centres) + rotate node |
| Speech balloon | 8 + rotate + tail node (2.8) |
| Spotlight | 8 nodes, no rotation |
| Line, arrow | start, end, and a centre node for bending (not for the Modern arrow) |
| Step | only the tail node (when the tail option is on); size comes from the font size |
| Freehand, cursor | none (outline only; move by dragging) |

- Rotate node: 30 [img] above the top-centre (rotated with the shape), joined to the top-centre by a dashed line: one
  black and one white 1 px line, dash 3,3, the white one offset by 3 (`ESC:1233-1307`). Angle = `atan2(dx, -dy)`
  in degrees from the bounds centre to the pointer (0 = straight up); Shift snaps to 45 degrees (`ESC:1343-1385`).
- Resize, not rotated (`ESC:688-718`, `SelectionResizeNode.Resize`): the dragged edges follow the pointer delta;
  minimum size 1 [img]; a left/top edge cannot pass the opposite edge. **Shift on a corner** keeps the proportions
  with the opposite corner fixed: images use the bitmap's own aspect, other shapes the aspect when Shift was pressed
  (`ESC:732-770`).
- Resize, rotated: in the shape's own axes with the opposite edge fixed; minimum 1 (text 10) (`ESC:864-917`).
- Speech balloon minimum 20 x 20; spotlight minimum 10 x 10; emoji always square, minimum 16 (`ESC:772-862`).
- Handle and shape drags are **not undo steps**; on release effects are refreshed and an auto-expand check is queued.

#### 2.0.5 Hover and selection outline

`ESC:1484-1529, 1729-1916`. A static (not animated) dashed outline: a black and a white 1 [img] line, dash 3,3, white
offset 3. Shown on the shape under the pointer when the active tool may pick it up, and kept on the selected shape.
- Box shapes: bounds inflated by 2 on every side, rotated with the shape.
- Ellipse outline for ellipses, ellipse magnify, ellipse spotlight and steps whose tail is not visible.
- Polyline through the points for lines and arrows (24 samples when bent) and freehand (every point).
- Never shown while the Crop, Cut Out or Freehand tool is active, or while Ctrl is held with a drawing tool.

#### 2.0.6 Shared rendering rules

- **Stroke placement**: rectangles and ellipses draw their stroke inside their bounds (Avalonia shapes deflate the
  geometry by half the stroke). Lines, arrows, freehand, balloon and step outlines are centred on the path.
- **Border style** (`Presentation/Helpers/BorderStyleDashHelper.cs:34-49`): Solid = no dashes, round caps;
  Dash `{3,1}`, Dot `{1,1}`, Dash Dot `{3,1,1,1}`, Dash Dot Dot `{3,1,1,1,1,1}`, flat caps. Dash lengths are in units of
  the stroke width (Avalonia convention; not verified, see 7.1).
- **Shadow** (`ShadowEffectHelper.cs:57-67`): a drop shadow of the whole control (fill, stroke, text): offset X/Y,
  blur radius, colour, opacity clamped 0..1. Only on tools whose options show Shadow (rectangle, ellipse, line, arrow,
  freehand, text, speech balloon, step). One global on/off (`Shadow`, default off) and one global setting set.
- **Rotation**: clockwise about the bounds centre (speech balloon: the body centre).
- Shapes are anti-aliased (Avalonia default).

#### 2.0.7 Changing options of the selected shape

`EV.TH:154-988`. With a shape selected, changing a tool option applies it to that shape at once: border/fill/text
colour, thickness, corner radius, font size, family, alignment, bold, italic, border style, arrow style, rounded
corners, freehand arrow, cursor type, effect strength, spotlight blur, ellipse, tail, auto size, shadow on/off and
shadow settings. These changes are **not undoable and do not mark the image dirty**. Special cases: changing the step
type changes **every** step on the canvas (`EV.TH:633-670`); a speech balloon's open text editor follows font and colour
changes.

### 2.1 Select

No drawing. Picks up any shape (2.0.3). Options row hidden unless a shape is selected; then it shows the selected
shape's options. Cursor Arrow. Remembered tools exclude Select (2.22).

### 2.2 Rectangle

- Create: drag a box; Shift square; Ctrl move. Options: border colour, fill colour, thickness, border style, corner
  radius, shadow (`EIC:376-380`).
- Render (`AV/RectangleAnnotation:39-75`): stroke = border colour, width = thickness, inside the bounds; fill = fill
  colour (`#00000000` -> no fill); corner radius `RadiusX = RadiusY = max(0, CornerRadius)` on the deflated rectangle;
  dash per border style. The geometry is deflated by half the thickness on each side, so with a transparent border
  colour the fill still stops half a stroke width inside the bounds.
- Handles: 8 + rotate. Defaults: border `#FFF23C3C`, fill transparent, thickness 4, radius 4, solid.

### 2.3 Ellipse

Same as rectangle without corner radius (`AV/EllipseAnnotation:39-71`): the ellipse inscribed in the box, stroke
inside, fill, dash. Hit test 2.0.3. Handles 8 + rotate.

### 2.4 Line

- Create: press = start, end follows the pointer; Shift snaps to 45 degrees; Ctrl moves it. Options: border colour,
  thickness, border style, shadow.
- Render (`AV/LineAnnotation:38-92`): one path, stroke = colour, width = thickness, round join, cap round (solid) or
  flat (dashed), dashes per style, no fill.
- **Bending** (`A/Shapes/CurvedSegmentHelper.cs`): dragging the centre node turns it into a quadratic curve that
  passes through the node: control point `C = 2*anchor - (start + end)/2`. A curve whose anchor is within 0.5 [img]
  of the midpoint counts as straight (and its anchor follows the midpoint when an end moves). Moving the shape moves
  the anchor too.
- Handles: start, end (Shift snaps the dragged end to 45 degrees around the other end), centre.

### 2.5 Arrow

- Create like the line. Options: border colour, thickness, arrow style, rounded corners, shadow (no border style; the
  shaft is always solid).
- One path; **stroke and fill both = the border colour**, stroke width = thickness. Rounded corners on: round cap and
  join; off: flat cap, miter join (`AV/ArrowAnnotation:391-405`).
- Head size `hs = thickness x k`, with k = 2.0 (Classic, Double), 3.0 (Modern), 1.75 (Basic, Line)
  (`A/Shapes/ArrowAnnotation.cs:39-83`). `u` = unit direction at the tip (end - start, or the curve's end tangent
  `end - C`), `p = (-u.y, u.x)`.

| Style | Geometry (`ArrowAnnotation.cs:98-295`, `AV/ArrowAnnotation:89-389`) |
|---|---|
| Classic | Shaft: open line start -> end (to the tip, under the head). Head: filled figure tip -> `L = B + p*hs` -> quadratic curve with control `tip - 2*hs*u` -> `R = B - p*hs` -> close, where `B = tip - 3*hs*u`. So the head is `3*hs` long, `2*hs` wide, with a concave back |
| Double | Classic head at both ends (start head uses the reversed start tangent) |
| Basic | Shaft line + filled triangle tip, `B +- p*hs`, `B = tip - 3*hs*u` |
| Line | Shaft line + open "V": `B + p*hs` -> tip -> `B - p*hs` (stroked only) |
| Modern | One closed filled polygon: start, `S+`, `W+`, tip, `W-`, `S-`, with `B = tip - 2.5*hs*u`, `W+- = B +- p*(1.5*hs*tan(pi/5.14))`, `S+- = B +- p*(0.375*hs)`. The tail end is a point, so the shaft tapers. **Modern cannot be bent**: choosing it resets the curve |

  For thickness 4: Classic head 24 long, 16 wide; Modern head 30 long, wing half-width about 12.6, shaft half-width 4.5
  at the head. Zero length: a filled circle of radius 2 at the start.
- Curved arrows: the shaft is the quadratic curve, heads use the tangents. Handles: start, end, centre (not Modern).

### 2.6 Freehand

- Create (`EIC:525-552`, `:677-685`, `:1047-1076`): every pointer move adds the point (no thinning, no minimum size;
  a click makes a one-point stroke that draws nothing but is still added as an annotation). **Shift** draws one
  straight segment from the last point to the pointer (implemented by doubling the corner points); releasing Shift
  continues freehand. Ctrl moves the whole stroke. Not selected after drawing. The Freehand tool never picks up
  shapes, so use Select to move strokes.
- Options: border colour, thickness, border style, freehand arrow, shadow.
- Render (`AV/FreehandAnnotation:63-131`): 2 points: a line. More: line to the midpoint of p0-p1, then for each inner
  point `Pi` a quadratic curve with control `Pi` to the midpoint of `Pi`-`Pi+1`, then a line to the last point. Round
  join, cap per border style, dashes per style.
- Freehand arrow: a Classic head (`hs = 2 x thickness`) at the last point, aimed from the point about one head length
  (`3*hs`) back along the stroke (so mouse jitter at the end does not swing it), filled with the stroke colour.
- Handles: none. Outline: polyline through all points.

### 2.7 Text

Create (`EIC:1673-1827`, `Presentation/Rendering/AnnotationVisuals/TextAnnotation.TextEditing.cs:37-79`):
1. Press puts a text box with its **top-left at the press point**: transparent background, 1 px white border, padding 4,
   font = the text options, text colour = text colour, alignment per option, no wrapping, centred vertically. A text
   colour with alpha 0 is replaced by the saved text colour default.
2. Typing: Shift/Ctrl+Enter new line; Enter or Escape commits (1.9). Clicking elsewhere commits too.
3. While typing, the canvas grows live to the right/bottom when the box passes the image edge (3.9).
4. Commit with empty or whitespace text: discarded. Otherwise the annotation size = the text's natural size
   (`OutlinedTextControl.cs:63-92`): `textWidth + 16 + 2*stroke` by `textHeight + 16 + 2*stroke`, the box is replaced
   by the rendered text control, the text is selected, and one undo entry is made.

Edit: double-click (with Select or Text): the text control is hidden and a text box (gray 1 px border, wrapping,
min width 20, rotated like the text) is placed exactly over its bounds; the caret goes to the end. On commit the text
changes, the **bounds stay** (the text wraps inside them) (`ESC.TE:206-259`).

Render (`Controls/OutlinedTextControl.cs:94-170`), inside the annotation bounds, clipped to them:
- Typeface = family, bold or normal weight, italic or normal. Inner padding `8 + thickness` on each side; wrapping
  width = bounds width - 2 x padding; horizontal alignment per option; vertical: centred, but at least `padding` from
  the top and kept `padding` above the bottom.
- The text is turned into outline geometry. First the **outline**: stroked with the border colour, pen width =
  thickness, round join (skipped when thickness is 0 or the colour is transparent). Then the **fill** with the text
  colour on top (skipped if transparent). So half of the outline width shows outside the glyphs.
- Minimum bounds 10 x 10 (`A/Text/TextAnnotation.cs:87-102`). Resize by handles changes the wrap box, not the font.
  Rotate node. Resizing the whole image scales the font by the vertical factor (`:104-108`).
- Defaults: border `#FFF23C3C`, text `#FFFAFAFA`, thickness 8, size 48, "Segoe UI", centre, bold on, italic off.

### 2.8 Speech balloon

Create (`EIC:464-479`, `:828-841`): drag the body box (Shift square, Ctrl move). If the fill colour string is exactly
`#00000000` or `Transparent` it becomes black when the border colour is light (`0.299R + 0.587G + 0.114B > 0.5`),
else white. On release (both sides under 5 = discarded) it is selected, which **opens the text editor at once**
(`ESC:140-151`). If the body is smaller than 50 x 30 and auto size is off it is grown to at least 200 x 100 from its
top-left first (`ESC.TE:64-96`).

Body render (`Controls/SpeechBalloonControl.cs:59-203`): the body is at least 20 x 20; a rounded rectangle with radius
`clamp(CornerRadius, 0, floor(min(w,h)/2))`; the tail triangle is unioned with it; the union is **filled** with the
fill colour, then **stroked** with the border colour at the thickness (centred).

Tail (`A/Text/SpeechBalloonAnnotation.cs:130-276`):
- Tail tip default: `(body centre X, body bottom + 30)`. Drawn only when the tail option is on and the tip is outside
  the body.
- Base width `w = min(0.3 * (bodyW + bodyH)/2, min(bodyW, bodyH))`. From the body centre, two points `+- w/2` along the
  perpendicular of (tip - centre); each base point is where the line from that point to the tip leaves the body
  rectangle. Triangle = base1, tip, base2.
- Tail node: at the tip (rotated with the body). Dragging it "places" the tail (a press without movement does not).
  A placed tail stays fixed on the canvas when the body is moved, resized or rotated; an unplaced tail follows the
  default position (`:342-416`).

Text (`SpeechBalloonControl.cs:96-127`): padding 12 on every side, wraps at `bodyW - 24`, alignment per option,
vertically centred (at least 12 from the top, at most so the last line ends 12 above the bottom), colour = text colour,
typeface per options.

Text editor (`ESC.TE:42-133`, `AV/SpeechBalloonAnnotation.TextEditing:35-133`): a text box over the body (rotated with
it), no border, no rounding, padding 12, wrapping, same font. Background = the fill colour, or `#AA000000` / `#AAFFFFFF`
(dark when the text colour's red is above 127) when the fill alpha is under 20. If the fill is more than 10% opaque and
text and fill brightness differ by less than 0.3, the editor text is shown black or white for contrast. Commit on focus
loss (Enter/Escape move the focus away): sets the text (not an undo step), queues auto-expand.

Auto size (option, default off; `AV/SpeechBalloonAnnotation.TextFit:37-106`): on every text change the body becomes
`ceil(textWidthIncludingTrailingSpaces + 24 + thickness + 1)` by `ceil(textHeight + 24 + thickness)` (empty text: no
width, one line of height), keeping the top-left corner (rotated balloons keep the rotated corner). The tail is pinned
first so it keeps pointing at the same spot. Turning the option on for a selected balloon fits it at once.

Handles: 8 (minimum 20 x 20) + rotate + tail. Defaults: border transparent, fill `#FFF23C3C`, text `#FFFAFAFA`,
thickness 4, size 48, "Segoe UI", centre, bold, not italic, tail on, auto size off, corner radius = the shared
`CornerRadius` option (4).

### 2.9 Step

Create (`EIC:480-506`, `:853-860`): the press puts a numbered circle **centred on the pointer**; dragging before
release moves it; the counter goes up on press (and back down if cancelled). Selected on release (no size check).

- Number = the current counter. The counter = `max(highest step number on the canvas + 1, StartingNumber)`, recomputed
  after every history change (`MVM:769-783`); the Starting number picker (1..10) sets it at once. Starting number is
  **not saved**. Deleting a step renumbers every higher step down by one (`EC:1392-1428`); duplicates and pastes keep
  their number.
- Label text by step type (`A/StepType.cs:59-122`): Numeric `1, 2, 3`; Uppercase letter `A..Z, AA, AB...` (bijective
  base 26); Lowercase letter likewise; Uppercase Roman (standard subtractive, no upper limit: 4000 = MMMM); Lowercase
  Roman. Numbers <= 0 print as digits.
- Radius (`A/Text/NumberAnnotation.cs:92-109`): `max(max(12, 0.7*fontSize), max(textW, textH)/2 + max(6, 0.35*fontSize))`
  where `textW` and `textH = descent - ascent` are measured with the **Skia default typeface** at `0.6*fontSize`
  (emboldened if bold).
- Render (`Controls/StepControl.cs:56-119`): circle (union with the tail triangle) filled with the fill colour, then
  stroked with the border colour at the thickness; label centred, font = Avalonia's default family at
  `0.6*fontSize`, bold or normal, text colour.
- Tail (`NumberAnnotation.cs:166-212`): hidden until the tail node has been dragged once. Then a triangle from the tip
  to the two points where the tangents from the tip touch the circle (only when the tip is outside the circle). The
  tail node sits at the bounds' bottom-right corner until set.
- Handles: the tail node only (when tail is on). Not rotatable, not resizable (change the font size).
- Defaults: border transparent, fill `#FFF23C3C`, text `#FFFAFAFA`, thickness 4, font size 30, bold, Numeric, tail on.

### 2.10 Highlight

- Create: drag a box (Ctrl move, Shift square). Option: fill colour only (default `#FFFFFF00`).
- Pixels (`A/Effects/HighlightAnnotation.cs:125-190`), per pixel and per colour channel of the **image under it (without
  annotations)**: `h = highlight channel`, `a = highlight alpha`; `out = c - ((c - min(c, h)) * a + 127) / 255`
  (integer); `a = 255` gives `min(c, h)` (a "darken" blend: yellow keeps red and green and removes blue). Alpha is
  kept. The bytes are the bitmap's premultiplied values.
- Shown as a rectangle filled with that bitmap drawn 1:1 on the image pixel grid (2.24). Rotatable (the rotated box
  shows the rotated result). Before the first pixels arrive the fill is the colour at alpha `0x55 * A / 255`.
- Hit test: inside the box. Handles 8 + rotate.

### 2.11 Blur

- Create: drag a box. Option: strength 1..200, default 30 (`BlurStrength`).
- Pixels (`A/Effects/BlurAnnotation.cs:43-101`): the whole image (without annotations) is extended by
  `ceil(3 * strength)` px on each side by repeating edge pixels, blurred with a Skia Gaussian blur of
  **sigma = strength** [img] in both directions, and cropped back; the box shows that result 1:1 on the pixel grid
  (box rounded out to whole pixels: floor left/top, ceil right/bottom). Areas outside the image are transparent.
  Annotations below the blur are **not** blurred.
- While drawing the fill is `#200000FF` until the first pixels arrive.
- Handles 8 + rotate.

### 2.12 Pixelate

- Option: strength 1..200, default 20 (`PixelateStrength`) = cell size `n = (int)strength` px.
- Pixels (`A/Effects/PixelateAnnotation.cs:43-60`): the whole image (without annotations) is resized to
  `(W div n, H div n)` (at least 1 x 1) with bilinear filtering and no mipmaps (a sample, not a cell average), then
  back to `W x H` with nearest neighbour. So cells start at the image's top-left (0,0), are about `n` px (a bit wider
  when W or H is not a multiple of n), and the grid does not move with the box. The box shows that result 1:1.
- Handles 8 + rotate.

### 2.13 Image

- The toolbar item, its hotkey and paste/drop do not make Image the active tool; they open a file picker
  ("Select image", all image types) (`MVM:1142-1147`, `EV.II:45-59`).
- If no image is loaded, the picked image becomes the base image. Otherwise, with `ShowInsertImageDialog` on (and not in
  workspace mode), the Insert image dialog (1.11.3) decides; with it off: centre.
  - Centre: centred on the centre of the **monitor the cursor is on**, translated into canvas coordinates and clamped
    into the image; without a cursor position: the centre of the visible canvas area (`EV.II:231-269`, `:300-358`).
  - Below: canvas grows by `img.H` at the bottom and by `max(0, img.W - canvas.W)` at the right (transparent), image at
    (0, old height).
  - Right side: canvas grows by `img.W` at the right and `max(0, img.H - canvas.H)` at the bottom, image at (old width, 0).
- The image is an annotation at its natural size; it is selected, the tool switches to **Select**, notification
  "Image inserted.". Render: the bitmap stretched to the bounds (dragging a side stretches it), rotated about its centre.
- Handles: 8 + rotate; Shift on a corner keeps the image's aspect. Double-click replaces it (2.0.3).

### 2.14 Emoji

- The item opens the emoji picker (1.11.5); the tool does not change. Picking inserts a 160 x 160 [img] emoji centred
  on the centre of the cursor's monitor (clamped into the image), else the image centre; tool switches to Select and
  it is selected (`EV:1741-1780`).
- Render (`Presentation/Emoji/WindowsEmojiBitmapRenderer.cs:96-310`): the glyph is drawn white-on-transparent with
  Direct2D/DirectWrite, font "Segoe UI Emoji", colour fonts on, on a square canvas of `max(64, ceil(2 x size))` px with
  font size `max(24, 1.32 x size)`, centred; then trimmed to its non-transparent pixels and fitted (aspect kept,
  Catmull-Rom) into a `size x size` square with 14 px padding. Fallback (no Direct2D): Skia with the same font at
  0.68 x the canvas size, centred on the glyph's measured bounds.
  `size = ceil(max(bounds w, h))`.
- While resizing a lower-cost size is used (`<= 64`: exact; `<= 128`: step 4; `<= 256`: step 8; else step 12; minimum
  64), rendered in the background (at most 2 at once); the exact size is rendered on release.
- Handles: 8 + rotate, always square, minimum 16. Double-click picks a replacement emoji.

### 2.15 Clone

- Drag a box (clamped into the image). Overlay while dragging: fill `rgba(0,120,215,40)`, 1 px `DodgerBlue` dashed
  5,3 (`EIC:363-375`).
- On release, if both sides are at least 5: the image pixels (without annotations) of the box, rounded out (floor
  left/top, ceil right/bottom), become an image annotation at the same spot (tool type Clone), selected; the tool stays
  Clone so it can be dragged right away (`EV.II:271-298`). Smaller: nothing. Escape cancels a clone drag.
- Behaves like an image annotation afterwards (8 handles + rotate).

### 2.16 Cursor

- Press places a cursor picture with its **top-left at the pointer**; dragging before release moves it. No size check.
  Option: cursor type (default Default).
- Picture (`Presentation/Rendering/WindowsCursorBitmapRenderer.cs:40-188`): for H split, V split, No move 2D/horiz/vert
  and the eight Pan cursors a bundled `.cur` (`Assets/Cursors/*.cur`); for the others the Windows system cursor
  (`LoadCursor` ids 32650 AppStarting, 32512 Arrow/Default, 32515 Cross, 32649 Hand, 32651 Help, 32513 IBeam, 32648 No,
  32646 SizeAll, 32643 SizeNESW, 32645 SizeNS, 32642 SizeNWSE, 32644 SizeWE, 32516 UpArrow, 32514 Wait) drawn into a
  bitmap of the cursor's own size (32 x 32 if unknown). Cached per type.
- Handles: none, no rotation. Changing the type of a selected cursor swaps the picture.

### 2.17 Smart eraser

- Drag a box (clamped into the image). The sampled colour = the image pixel (without annotations) at the rounded start
  point, as opaque `#RRGGBB` (outside the image: pixel 0,0) (`EC:1266-1282`).
- Fill (`A/Shapes/SmartEraserAnnotation.cs:67-125`), from the image pixels inside the box (floor left/top,
  `ceil - 1` right/bottom, clamped):
  1. if the left and right edge columns are identical pixel for pixel: the left column stretched horizontally;
  2. else if the top and bottom rows are identical: the top row stretched vertically;
  3. else: solid sampled colour.
  Stretching is nearest neighbour. No stroke, no shadow. Updated on every move while drawing, **not** after later
  resizes or moves.
- Handles: 8 + rotate (it is a rectangle). Smart eraser does not take part in canvas auto-expand.

### 2.18 Magnify

- Drag a box. Options: strength 1..10 (zoom factor, default 2), border colour (default transparent), thickness (4),
  border style, ellipse (default off).
- Pixels (`A/Effects/MagnifyAnnotation.cs:67-175`), from the image without annotations: `zoom = max(1, strength)`.
  Box `R` = bounds truncated to ints, `V = R ∩ image`. The source rectangle (size `V/zoom`, truncated) is centred on V's
  centre and drawn into V with Mitchell cubic sampling. Rotated boxes magnify along their own axes. The bitmap is
  stretched over the bounds (not pixel aligned).
- Ellipse: the control is clipped to the inscribed ellipse; a visible border then becomes a rounded rectangle with radii
  `(w - stroke)/2, (h - stroke)/2`. Border: stroke colour, width (0 when the colour's alpha is 0), dash per style, drawn
  inside the bounds (`AnnotationVisualHelpers.cs:55-81`).
- Handles 8 + rotate.

### 2.19 Spotlight

- Drag a box (Ctrl move, Shift square). Options: strength 1..100 (darkness, default 30), blur amount 0..200 (default
  0), ellipse (default off). Darkness alpha = `(byte)clamp(strength / 100 * 255, 0, 255)` (truncation; 30 -> 76)
  (`EIC:429-447`).
- **All spotlights share one overlay** (`Controls/SpotlightOverlayControl.cs:37-98`), drawn above the image and
  **below all annotations**, covering the whole image:
  1. if the largest blur of all spotlights > 0: the whole image blurred (as 2.11, sigma = that blur);
  2. black at the **largest** darkness of all spotlights over everything;
  3. each spotlight's rectangle or ellipse cleared (anti-aliased) so the original image shows through.
- Each spotlight's own control is an invisible, non-hit-testable full-image shell. Picked up with Select or Spotlight
  via its hit test; 8 handles, no rotation; outline per its shape.
- Selecting a spotlight shows strength `round(alpha / 255 * 100)`.

### 2.20 Crop

`EIC:221-283, 751-768, 909-936, 1187-1581`, `Rendering/CropAdorner.cs`, `AV/CropAnnotation.Interaction.cs`.

- Drag a box (clamped into the image; Shift square). Overlay: 2 [img] white stroke, dash 4,2, transparent fill. While
  dragging and while pending, the area outside the box (inside the image) is darkened by four rectangles
  `rgba(0,0,0,140)`; rule-of-thirds guides (1 px, white alpha 210, dash 3,3) appear when the box is at least 24 x 24;
  and a size label `"X: {x} Y: {y} W: {w} H: {h}"` (rounded like the crop) in 12 px SemiBold, padding 7,4, radius 5,
  1 px `Border`, bg `Background.Main`, placed 6 above the top-left corner (or 6 inside it when there is no room). The
  label is counter-scaled so it keeps its screen size at any zoom.
- Release with both sides >= 5:
  - `QuickCrop` on (default): crop at once.
  - Off: pending crop with handles: 4 corner brackets (two 24-long arms, 5 thick, white, round caps, pointing inward, in
    a 40 x 40 hit area) and 4 edge bars (30 x 5, radius 2.5, in a 40 x 28 or 28 x 40 hit area), z 7000; and a
    **"Crop"** button 80 x 40 (padding 16,6, bg `Background.Popup`, hover `Control.Background.Hover`, cursor Hand)
    centred 10 below the box, or above it (also above the label) when it would leave the image.
  - Pending: drag a handle to resize (minimum 16, clamped to the image), drag inside to move (kept inside the image),
    double-click inside, Enter or the button to confirm; a press outside cancels it and starts a new crop; right click,
    Escape, or switching tools cancels.
  - Smaller than 5: cancelled.
- Crop result (`EC:1679-1749`, `MVM.IS:151-163`): `x, y, w, h` rounded; clamped to the image; a full-image crop does
  nothing. Annotations lying completely outside (strictly) are removed, the others shifted by `(-x, -y)`; effects are
  recomputed. One undo step (canvas memento). Notification "Image cropped.\nSize: {w}x{h}".

### 2.21 Cut out

`EIC:333-352, 687-749, 937-941, 1583-1616`, `EC:747-794`, `A/Shapes/CutOutAnnotation.cs:68-124`.
- Press inside the image (clamped). Overlay: fill `rgba(0,0,0,150)`, 1 px white, dash 5,3. While both deltas are
  under 15 [img] a 30 x 30 square is shown centred on the start point.
- Past 15 on either axis the direction is fixed by the larger delta and can still change while dragging: more
  horizontal movement -> a **vertical strip** (full image height between the start X and pointer X, removes columns);
  more vertical -> a **horizontal strip** (full width, removes rows).
- Release: strip `[round(left), round(left + width))` (or top/height) is removed and the two parts are joined. No
  minimum size beyond a known direction and a width > 0; a strip covering the whole image does nothing.
- Annotations completely inside the strip are removed; those after it move back by the strip size; those crossing it
  are squeezed (points inside the strip go to its start). One undo step. Notification "Image cut out.\nSize: {w}x{h}".

### 2.22 Where tool options are stored

All options live in `ImageEditorOptions` (`IEO:53-237`), which is `TaskSettings.ToolsSettings.ImageEditorOptions`
(saved in `ApplicationConfig.json` under `DefaultTaskSettings.ToolsSettings.ImageEditorOptions`, or in a hotkey's own
task settings when its Tools override is on). There is **no `AnnotationOptions`** type in 22.5. Values are written live
when an option changes (`MVM.TO:81-866`) and read when a tool is chosen (`MVM.TO:1245-1355`). Colours are stored as
`#AARRGGBB`; `Colors.Transparent` serialises as `#00FFFFFF` (as in the installed config).

| Option field(s) | Default | Used by |
|---|---|---|
| `BorderColorHex` | `#FFF23C3C` | Rectangle, Ellipse, Line, Arrow, Freehand (and any tool not listed below) |
| `FillColorHex` | `#00FFFFFF` | Rectangle, Ellipse |
| `Thickness` | 4 | Rectangle, Ellipse, Line, Arrow, Freehand |
| `CornerRadius` | 4 | Rectangle **and** Speech balloon (shared) |
| `BorderStyle` | Solid | Rectangle, Ellipse, Line, Freehand |
| `ArrowStyle`, `ArrowRoundedCorners` | Classic, true | Arrow |
| `FreehandArrow` | false | Freehand |
| `CursorType` | Default | Cursor |
| `Shadow`, `ShadowColorHex`, `ShadowBlurRadius`, `ShadowOpacity`, `ShadowOffsetX/Y` | false, `#80000000`, 4, 1, 3, 3 | all shadow tools (global) |
| `TextBorderColorHex`, `TextTextColorHex`, `TextThickness`, `TextFontSize`, `TextFontFamily`, `TextHorizontalAlignment`, `TextBold`, `TextItalic` | `#FFF23C3C`, `#FFFAFAFA`, 8, 48, "Segoe UI", Center, true, false | Text (`TextItalic` is also loaded for Step, which hides it) |
| `SpeechBalloonBorderColorHex`, `...FillColorHex`, `...TextColorHex`, `...Thickness`, `...FontSize`, `...FontFamily`, `...TextHorizontalAlignment`, `...TextBold`, `...TextItalic`, `...Tail`, `...AutoSize` | `#00FFFFFF`, `#FFF23C3C`, `#FFFAFAFA`, 4, 48, "Segoe UI", Center, true, false, true, false | Speech balloon |
| `StepBorderColorHex`, `StepFillColorHex`, `StepTextColorHex`, `StepThickness`, `StepFontSize`, `StepTextBold`, `StepType`, `StepTail` | `#00FFFFFF`, `#FFF23C3C`, `#FFFAFAFA`, 4, 30, true, Numeric, true | Step |
| `HighlightFillColorHex` | `#FFFFFF00` | Highlight |
| `BlurStrength`, `PixelateStrength` | 30, 20 | Blur, Pixelate |
| `MagnifierStrength`, `MagnifierEllipse`, `MagnifierBorderColorHex`, `MagnifierThickness`, `MagnifierBorderStyle` | 2, false, `#00FFFFFF`, 4, Solid | Magnify |
| `SpotlightStrength`, `SpotlightBlur`, `SpotlightEllipse` | 30, 0, false | Spotlight (`SpotlightBlur` is read and written by reflection, `MVM.TO:598-630`) |
| `LastUsedAnnotationTool` | Rectangle | the tool on open: written whenever one of Rectangle, Ellipse, Line, Arrow, Freehand, Text, Speech balloon, Step, Cursor, Highlight, Smart eraser, Blur, Pixelate, Magnify, Spotlight becomes active; anything else falls back to Rectangle (`MVM.TO:1200-1243`) |
| (not saved) | Starting number 1 | Step |

Write-back quirks (as coded):
- Selecting a shape copies its values into the toolbar, and the toolbar's change handlers save them as defaults: for
  example selecting a highlight with Select writes its colour into the generic `FillColorHex`, and selecting a balloon
  writes its fill there too (`EV:373-505` -> `MVM.TO:225-243`). With a drawing tool active, clicking a same-tool shape
  makes its style the new default for that tool.
- With Select and a shape selected, the border colour is **not** saved (`MVM.TO:93-104`, a TODO) but thickness is.
- A thickness change for a selected Smart eraser is not saved.

### 2.23 Effect pixels: when they are computed

`EV.CB:298-445`, `AnnotationEffectVisualUpdater.cs:37-125`, `BaseEffectAnnotation.cs:108-204`.
- For Blur, Pixelate, Highlight and Magnify the view keeps **one** processed copy of the whole image (key: effect type +
  strength, plus colour for Highlight; Magnify: type only) and cuts the shape's region out of it on every move. A
  different key, a new source image, or the end of a drawing drops the cache.
- The region is drawn 1:1 on the image pixel grid: the bitmap covers `floor(left), floor(top), ceil(right),
  ceil(bottom)` and the brush is shifted onto that grid (`TileMode FlipXY` so edge filtering does not wrap). Rotated
  effects (and Magnify) are stretched over the shape instead.
- The source is always the plain image (`EditorCore.SourceImage`), never the annotations, so stacked effects do not
  combine.

## 3. Canvas behaviour

### 3.1 Zoom and pan

`EZC`, `MVM:621-650, 1112-1122, 1259-1283`, `EV:1185-1218`.

| Item | Behaviour |
|---|---|
| Range | `Zoom` 0.25..4.0 (clamped). 1.0 = one image pixel per physical screen pixel (0.2) |
| Ctrl + wheel (anywhere over the editor, tunnelling so the scroll viewer does not scroll) | one step through the preset list 25, 50, 75, 100, 125, 150, 200, 300, 400% per wheel event (sign of the delta only), starting from the nearest preset. Events less than 150 ms after the last change are swallowed. The image point under the pointer stays under the pointer (offset applied after layout, clamped to the scroll range) |
| Plain wheel | the scroll viewer scrolls (Avalonia default) |
| Zoom dropdown | sets the zoom; the viewport centre stays fixed |
| "Zoom to Fit" | fit = `min((viewportW - 24) / frameW, (viewportH - 24) / frameH) * DpiScale`, clamped 0.25..4, then scrolled to the centre. `frame` = the export frame (includes background padding) |
| Zoom to fit on open (`ZoomToFitOnOpen`, default false) | when a host loads a new image: fit, but never above 100% (small images stay at 100%); up to 4 retries until the layout is ready |
| New image via `UpdatePreview` | `Zoom = 1.0` (`MVM.IS:142-143`) |
| Middle button drag | pans: offset = start offset - pointer delta, clamped. Works with every tool and in the canvas size tool. Closed-hand cursor |
| Layout | the zoomed canvas is centred when smaller than the viewport; scrollbars appear when larger. The scroll position resets to 0,0 when the image changes, except for auto-expand and the canvas size tool, which keep the view steady |

The zoom in / zoom out commands (`+-0.1`, rounded to 0.01) and reset zoom exist but have no key, button or menu item.

### 3.2 Selection and moving

- One selected shape at most. Selected by clicking it (2.0.3), by drawing it, by inserting/pasting/duplicating it.
  Cleared by Escape, a tool change, clicking empty space with Select, or starting a new drawing.
- Drag the body to move (closed hand). Line/arrow bends and balloon/step tails move with it (placed balloon tails stay).
  Arrow keys move by 1, Shift+arrow by 10 [img].
- Moves are live; effects re-render their region from the cache on every move.

### 3.3 Delete and delete all

- Delete (`EV:1636-1664`): removes the selected shape (one undo step), frees its bitmap, refreshes the spotlight
  overlay. Deleting a step renumbers higher steps (2.9).
- Delete all (`EV:1666-1683`, `EC:799-820`): removes every annotation (one undo step), resets the step counter to the
  starting number.

### 3.4 Z-order

The core list order is the draw order (first = bottom). Bring to front / send to back move the selected shape to the
end / start; forward / backward swap with the next / previous one; each is one undo step (`EC:1333-1387`). The canvas
controls are then re-sorted to the core order (`EV.CB:481-517`). Undo, redo, crop, cut out and auto-expand with a
left/top shift rebuild every control from the core list (`EV.CB:447-479`), which also undoes the "highlights go under
shapes" insertion order of 2.0.2.

### 3.5 Copy, cut, paste, duplicate, drag and drop

`EV.CH:51-388`, `EV:1785-1850`.
- **Copy annotation** (Ctrl+Shift+C, menu Copy): a deep copy of the selected shape (images copy their bitmap; effect
  pixels are dropped and recomputed) goes to an internal clipboard that is **process-wide** (shared by all editor
  windows and region capture). Then the **system clipboard is cleared**, so a later paste uses the shape.
- **Cut** (Ctrl+X): the same, then delete (undoable).
- **Paste** (Ctrl+V), first match wins:
  1. system clipboard has files: the first `.png .jpg .jpeg .bmp .gif .webp .ico` that decodes is inserted as an image
     (2.13);
  2. system clipboard has a bitmap: inserted as an image;
  3. internal shape: a new copy offset by +20,+20 [img] **from the copied position** (repeated pastes land on the same
     spot), added (undoable) and selected.
- **Duplicate** (Ctrl+D, menu): a copy of the selected shape at +20,+20, added and selected.
- The +20 offset moves start, end, freehand points and the balloon tail; it does **not** move a line/arrow bend anchor
  or a step tail. Copies keep the source's `Id`.
- **Drag and drop**: image files with the extensions above. With no image loaded the first file becomes the image;
  otherwise each file is inserted through the insert dialog in turn.

### 3.6 Undo and redo

`EH:36-202`, `EC:1381-1514`.
- An undo entry ("memento") is a deep copy of the annotation list plus the selected shape's id; "canvas" mementos also
  hold a full copy of the image.
- Entries are made **before**: adding a shape (draw, paste, duplicate, insert image/emoji/clone), deleting or cutting,
  a z-order change, delete all, and every image change (crop, cut out, canvas size, auto-expand, image effects and
  operations, flatten, insert image below/right).
- **Not** undo steps: moving, resizing, rotating, nudging, bending, tail drags, text edits, auto size fits, and option
  changes on a selected shape. They are kept in whatever the next entry captures.
- Undo pops an entry, pushes the current state onto the redo stack (with the image when the popped entry had one),
  restores annotations, image and selection, and rebuilds all controls. Redo is the mirror. Any new entry clears redo.
- Limits: 50 entries, at most 5 with an image; when trimming, the newest unbroken run that fits is kept.
- While the Crop tool is active annotation-only entries are not made (`EH:143-155`), except for delete all.
- Loading or creating an image clears the history.
- Dirty flag (`IsDirty`, drives the exit confirmation): set by every history change after loading and by replacing an
  emoji or image; cleared by loading and by a successful Save / Save as. Moves and option changes alone do not set it.
- Auto copy (`AutoCopyImageToClipboard`, default false; not in region capture): after the first load and after every
  history change the exported image is copied to the clipboard (coalesced at background priority, `EV:1220-1255`).

### 3.7 Canvas, background and image layer

- The canvas is exactly the image size [img]. Outside the image: `Background.Main`. Under the image: the `Checkered`
  tile (30 [img] squares scaled with the zoom). Transparent image pixels show it.
- The image layer draws the bitmap at its pixel size; scaling to the zoom is done by the layout transform with
  Avalonia's default bitmap interpolation.

### 3.8 Canvas size tool

`EV.CR:43-1000`. Item "Canvas size" (X). A frame with handles around the image: drag outward to add space, inward to
cut away.

- Open: commits a text being typed, cancels clone/crop, deselects, then on the next idle turn shows the frame
  (= image bounds). If the image is larger than 70% of the viewport in either direction, the zoom drops to
  `max(0.25, floor(zoom * fit / effectiveZoom * 100) / 100)` and comes back when the tool closes. Room of 30% of the
  viewport is added around the image inside the scroll viewer so the frame can be dragged past the image.
- Chrome, in screen [dip] (it lives on the unzoomed overlay host), z 9000+:
  - added areas filled with the fill colour (`CanvasFillColorHex`, default transparent; transparent shows the
    `Checkered` brush); areas that will be cut darkened `rgba(0,0,0,140)`;
  - frame: 2 px accent line over a 4 px halo (black or white by contrast with the accent, region capture spec 0.3),
    the halo inflated by 1 so it shows on both sides;
  - 8 handles 12 x 12, border 2 accent, radius 2, fill white (or the halo colour when white has too little contrast
    with the accent); invisible 20-wide strips along the edges carry the resize cursors;
  - a panel: size `"{w} × {h}"` (MinWidth 96, SemiBold), a colour dropdown (tooltip "Fill color for the added area",
    saves `CanvasFillColorHex` at once), "Apply" (crop-button style, padding 14,5), "Cancel" (padding 14,5); panel
    padding 10,6, radius 6, 1 px `Border`, bg `Background.Toolbar`; placed 14 below the frame's centre, else 14 above,
    else at the bottom of the view, kept 8 from the edges.
- Input: press within 10 [dip] of an edge or corner drags it; positions round to whole [img]; size 1..30000 per side;
  dragging near the viewport edge (16 [dip]) auto-scrolls by half the overshoot per move. Right click cancels.
  Double-click away from the frame applies. Enter applies, Escape cancels, the toolbar item again applies. Middle
  drag pans. Clicks on the panel and its popups work normally.
- Apply: added left/top/right/bottom = new bounds - old; all zero: just closes. Otherwise one canvas change (undoable)
  filled with the fill colour; annotations shift by the added left/top; negative values cut. The new top-left stays
  where it was on screen.
- Closes by itself when the image changes from somewhere else (undo, new image).

### 3.9 Automatic canvas expansion

`EV.AE:40-229`, `EC:310-534`. Option "Auto-expand canvas when text or shapes go beyond the edge"
(`AutoExpandCanvas`, default true); off in region capture.
- After drawing, moving, resizing, rotating, text commit or balloon edit, a check is queued; several in one UI turn
  make one expansion. Not for effects, spotlight, crop, cut out or smart eraser.
- Bounds checked: the shape bounds (rotated corners for rotated shapes, plus the balloon tail tip), grown by half the
  stroke width. Each side that is crossed by more than 0.5 [img] grows by `ceil(overshoot + 16)`, at most 20000 per
  side, filled with `CanvasFillColorHex` (default transparent). Growth to the left/top shifts all annotations and the
  scroll position so nothing jumps. One undo step; the selection is restored.
- While a **new** text is being typed the canvas grows live (not in history) to the right by `overshoot + 150` and to
  the bottom by `overshoot + 16`; on commit that growth is dropped and replaced by the exact fit above (one undo step),
  or simply dropped when the text is discarded.

### 3.10 Flatten

`EV:2412-2432`, `EC:610-618`. Needs annotations. The export snapshot (5.1) becomes the new image and every annotation
is removed; one undo step. Because the snapshot includes the Background panel effects when that panel is open, flattening
with the panel open bakes the background in, and the panel then draws its background again around it.

### 3.11 Image effects and operations

Entry points only (the effect catalogue is out of scope): the Image Effects item and its favourites menu (1.10.3), the
effect dialog sidebar (1.10.2). Built-in operations keep and transform annotations: rotate 90/180 and custom angle (also
rotate each annotation's `RotationAngle`), flip (mirror points, `angle = 360 - angle`), resize image (scale points and
stroke widths by `min(scaleX, scaleY)`, text font by `scaleY`), resize canvas and auto crop (shift), crop (2.20).
Other effects only replace the image. Every effect or operation is one undo step (`EC:214-284`).

### 3.12 Loading images

- From the host: `EditorWindow.LoadImage(bitmap | path | stream)` -> `UpdatePreview`: annotations cleared, zoom 100%,
  not dirty (`EW:274-340`, `MVM.IS:102-149`).
- Open, Open recent, New, clipboard, URL and screenshot loads (`EV:2256-2293`): annotation controls cleared, history
  reset, `ImageFilePath` = the file path or null, not dirty; file paths go to the recent list.
- An image pasted or dropped while no image is loaded becomes the image.

## 4. Running inside region capture

`ShareX.ScreenCaptureLib/Presentation/RegionCapture/RegionCaptureWindow.axaml.cs` (`RCW`), see also
`region-capture-spec.md` 3.9, 5 and 6.2. Only builder A captures (Capture region and friends) have annotations.

### 4.1 What changes

| Item | Editor window | Region capture workspace |
|---|---|---|
| Host | `EditorWindow` with built-in toolbars | `EditorView` without built-in toolbars (`UseBuiltInToolbars` false); RC's own `AnnotationToolbar` attached with `AttachHostAnnotationToolbar` (`RCW:380-433`) |
| VM flags (`RCW:387-396`) | 1.1 | `ShowFileMenu`, `ShowTaskButtons`, `ShowBottomToolbar`, `ShowToolbars`, `ShowStartScreen`, `UseContinueWorkflow`, `AllowAutoExpandCanvas` all false |
| Toolbar items | `ImageEditorOptions.ToolbarItems` (25) | `RegionCaptureToolbar.CreateItems(RegionCaptureOptions.ToolbarItems)`: Rectangle/Ellipse/Freehand region items first, then the tools **without** File, Crop, Cut Out, Canvas size, Background, Image Effects. Set with `SetHostToolbarItems`, which never writes `ImageEditorOptions.ToolbarItems` |
| Compact look | `ImageEditorOptions.CompactToolbar` | `RegionCaptureOptions.CompactToolbar`, main radius 3 on all corners |
| Tool options row | always when the tool has options | hidden while the region tool is active, shown in annotation mode (`ShowToolOptions`) |
| Active toolbar item | the active tool | region tool: the region shape's item, no tool item (`SetHostToolbarToolsActive(false)`) |
| Canvas | margin 8, auto scrollbars | margin 0, scrollbars hidden (`EV:955-969`) |
| Image | copy in `EditorCore` and a canvas copy | the screenshot bitmap shown directly when opaque, no copy (`EV:977-1015`, `SKCanvasControl.ShowDirectly`); zoom 1, not dirty |
| Captured mouse cursor | | inserted as a plain image annotation at the cursor position, not dirty, not selected, no notification (`EV:1730-1739`, `RCW:555-560`) |
| Tool options storage | task's `ImageEditorOptions` | the same object (builder A passes `ToolsSettingsReference.ImageEditorOptions`), so tool options are shared with the editor and saved |
| Auto-expand, start screen, insert image dialog, auto copy | as configured | off (inserts go to the centre) |
| Paste availability | probes the clipboard | always "can paste" (no clipboard decode at open, `EV.CH:270-276`) |
| Ctrl+H | hides toolbars | ignored (RC has its own Ctrl+H) |
| Notifications | bottom centre of the view | centred on the cursor's monitor |
| Escape | staged (1.9) | RC calls `CancelActiveInteractionOrSelection` (`EV:1055-1084`): close modal, close effects panel, cancel canvas resize / clone / crop, deselect; only when nothing was cancelled does RC cancel the capture |
| Right click "remove shape" actions | | `DeleteWorkspaceAnnotationAt(point)` deletes the topmost shape **of the active tool** under the point (`EV:1032-1050`) |
| Magnifier pixels | | `GetWorkspacePixel` reads the plain screenshot, not annotations (`EV:1018-1029`) |

Editor shortcuts that still run in the workspace because they are window key handlers (`EV:1347-1509`; region capture
only passes on keys it did not handle): tool hotkeys, Delete, Shift+Delete, undo/redo, Ctrl+X/Shift+C/V/D, z-order keys,
arrow nudges, Ctrl+Shift+F. Others do something unexpected, as coded: Ctrl+C copies the **whole** screenshot with
annotations through the editor's own clipboard path (there is no host copy handler); Ctrl+Shift+S opens the editor's
own "Save image as" picker for the whole screenshot; Ctrl+N opens the New image dialog and Ctrl+O the Open picker, both
of which would replace the workspace image; Ctrl+S does nothing (no file path, no host handler); Ctrl+P, Ctrl+U and
Ctrl+Shift+P do nothing (no handlers). Enter only confirms a canvas resize or crop, neither of which exists there.

### 4.2 How annotations get into the capture

`EV.CB:201-289`, `RCW:2336-2349`. Region capture asks for `GetSnapshot(rect)` with the union of the selected regions:
1. Clip `rect` to the image and round out: `left = clamp(floor)`, `top = clamp(floor)`, `right = clamp(ceil, left+1, W)`,
   `bottom` likewise.
2. No annotations (note: the captured cursor counts as one): copy those pixels straight from the screenshot.
3. Otherwise: lay the export frame out at full size, hide the overlay (handles, text editors, crop chrome), and render
   only that rectangle of the frame through a visual brush into a bitmap of `width x height` at 96 DPI. This is the
   same composition as the editor export (5.1): image, spotlight overlay, then annotations in order.
4. Region capture then masks ellipse/freehand/multi regions (region capture spec 6.2). `ImageModified` = the editor's
   dirty flag.

## 5. Outputs

### 5.1 The exported image (snapshot)

`EV.CB:120-195`. Every output (Continue, Copy, Save, Save as, Pin, Print, Upload, Flatten, auto copy) uses the same
snapshot:
- What: the `PreviewFrame` element: the image, the spotlight overlay, all annotation controls, and **the Background
  panel effects only while that panel is open** (margin, ratio padding, background fill, image drop shadow, rounded
  corners, smart padding ring, cropped smart-padding viewport).
- Size: `round(viewportW + paddingL + paddingR + marginL + marginR)` by the same in height (midpoint away from zero),
  where viewport = image size minus smart-padding insets (0 when off); with the panel closed this is the image size.
- How: the overlay is hidden, the frame is measured and arranged at that size without zoom, rendered at 96 DPI
  (1 [dip] = 1 px), converted to a Skia bitmap, then the zoomed layout is restored.
- Not included: the checker, selection handles and outlines, crop/canvas-size chrome, the toolbars.

### 5.2 Save (Ctrl+S, File > Save, bottom Save)

`MVM:1323-1329`, `IEI:187-209`, `TaskHelpers.cs:1483-1496`, `ShareX.HelpersLib/Helpers/SkiaImageHelpers.Files.cs:57-99`.
- Both handlers run in subscription order (ShareX's first, subscribed before the window shows; the editor's own on
  load); the editor's own handler does nothing when ShareX is the host.
- ShareX: if the editor has no file path (captures, new images): screenshots folder + a file name from the task's name
  pattern with the task's image format extension; else **overwrite the current file**. The format comes from the
  extension: `.png`, `.jpg .jpeg .jpe .jfif`, `.webp`, `.gif`, `.bmp`, anything else PNG. Missing folders are created;
  errors are shown in a message box. The saved path becomes the editor's file path (title updates, later saves
  overwrite it) and the image is no longer dirty. The path is returned even when writing failed
  (`TaskHelpers.cs:1494-1495`), so a failed save still clears the dirty flag and shows the "saved" toast.
- Then the notification "Image saved to file.\nFile path: {path}" (skipped with auto close) and the auto close rule (5.9).
- Save does **not** run after capture tasks and does not close the editor.
- Editor's own handler (no host): writes to the current file path, if any, as PNG, JPEG quality 95 or WebP quality 100
  by extension; the file is opened without truncation (`File.OpenWrite`, `EV:2388-2405`).

### 5.3 Save as (Ctrl+Shift+S, File > Save as..., bottom Save as)

ShareX (`TaskHelpers.cs:1497-1510`, `SkiaImageHelpers.Files.cs:101-114`): the suggested path is the current file, or a
new name-pattern name in the screenshots folder. A save dialog with filter `PNG (*.png)`, `JPEG (*.jpg, *.jpeg,
*.jpe, *.jfif)`, `WebP (*.webp)`, `GIF (*.gif)`, `BMP (*.bmp)`, default extension png, the filter preselected from the
suggested extension, file name = the suggested name, start folder = the last save folder if it still exists, else the
suggested folder. On success the last save folder is remembered, the path becomes the editor's file path, not dirty,
notification. Editor's own handler (no host): Avalonia picker "Save image as", suggested "image.png" or the file name,
types PNG, JPEG, WebP.

### 5.4 Copy image (Ctrl+C, bottom Copy)

ShareX: `ClipboardHelpers.CopyImage` with a copy of the snapshot, on the UI thread (ShareX's clipboard settings apply).
Notification "Image copied to clipboard.", auto close rule. Editor's own path (no host): PNG-encoded bitmap through the
Avalonia clipboard.

### 5.5 Upload (Ctrl+U, bottom Upload)

`UploadManager.UploadImage(copy, taskSettings)` (`ShareX/UploadManager.cs:389-406`): when the task settings are a
per-task copy (they always are for tasks and for the default editor), its after capture job is replaced by **only**
"Upload image to host", then `RunImageTask` starts a new task with the edited image (upload, then the after upload
tasks). The task settings object is shared with the editor, so in task mode the running task's remaining after capture
steps also see the changed flags. Notification "Image is uploading.", auto close rule.

### 5.6 Pin to screen (Ctrl+P, bottom Pin)

`TaskHelpers.PinToScreen(copy, taskSettings)` (`TaskHelpers.cs:2247-2269`): a pin window with the task's
`PinToScreenOptions`, at its default place; plays the "action completed" sound. Notification "Image pinned to screen.",
auto close rule.

### 5.7 Print (Ctrl+Shift+P, bottom Print)

`TaskHelpers.PrintImage` (`TaskHelpers.cs:736-753`): with "Don't show print settings dialog" on, prints at once with the
saved print settings; otherwise opens ShareX's print window. The notification "Image printed." is shown as soon as
that call returns, whether or not anything was printed. Auto close rule.

### 5.8 New from screenshot

`EV:2136-2177`, `TaskHelpers.cs:1526-1527`. The editor window hides, waits 250 ms, runs the capture, then shows and
activates again. Region = `RegionCaptureTasks.GetRegionImageAsync(task RegionCaptureOptions)` (region capture builder B:
no toolbar, no annotations); full screen = the task's screenshot settings. A result replaces the image (history reset);
a cancelled capture leaves everything as it was. A second request while one runs is ignored.

### 5.9 Continue, Cancel, auto close and the after capture tasks

| Situation | Continue / Enter | Cancel / Escape / X / Exit |
|---|---|---|
| Task mode (after capture "Open in image editor", `WorkerTask.cs:563-629`) | The snapshot replaces the task image; the task continues with its remaining after capture steps in `WorkerTask` order: Open in photo editor, Copy image, Pin, Print, then the file and upload steps. (Beautify and Add image effects already ran before the editor.) | Returns null: `DoAfterCaptureJobs` returns false and the task stops (nothing saved or uploaded) |
| Task mode "Beautify image" | same, the snapshot includes the background (panel opened at start) | task stops |
| Not task mode (opened from Tools, a file, the beautifier) | "Run after capture tasks": `RunImageTask(snapshot, default task settings)` (`UploadManager.cs:337-386`): the quick task menu and the after capture window first if those are enabled, then a new task with the default after capture tasks. Nothing removes "Open in image editor", so with that task on the editor opens again in task mode | nothing more happens |

- Exit confirmation (1.11.4) appears on Cancel/Escape/X/Exit when dirty and `ShowExitConfirmation`. "Yes" saves (5.2)
  and still returns null in task mode.
- **Auto close** (`AutoCloseEditorOnTask`, default false, `MVM:227-234`): after Copy, Save, Save as, Print, Pin or Upload
  the editor closes with result **Cancel**. In task mode that stops the running task after the action.

## 6. Performance notes

- **Image layer**: one BGRA premultiplied `WriteableBitmap` of the image size, redrawn in full (`canvas.Clear` +
  `DrawBitmap`) only when the core asks for it; requests are merged so at most one redraw happens per render pass
  (`EV.CB:78-108`). In region capture an opaque screenshot is shown directly with no copy (`SKCanvasControl.cs:63-195`).
- **Annotations are retained controls**: drawing or dragging updates only the edited control (geometry rebuilt per
  pointer move). Undo/redo, crop, cut out, step deletion renumbering and auto-expand with a left/top shift rebuild every
  control from the model (`EV.CB:447-479`).
- **Effect cache** (2.23): one processed full-image bitmap per (source image, effect type, strength[, colour]); creating
  it is the expensive step (a full-image Gaussian blur for Blur). Moves only cut a region out of it. Dropped at the end
  of a drawing, when the key changes, or when the image changes.
- **Spotlight overlay**: one shared Skia layer for all spotlights, redrawn on any spotlight change; the blurred
  full-image copy is cached by (source image, blur amount) (`SpotlightOverlayControl.cs:100-122`).
- **Emoji**: rendered bitmaps cached by (sequence, size), 256 entries, cleared when full; picker previews weakly cached;
  while resizing a stepped size is rendered off the UI thread, at most 2 at a time, the exact size on release.
- **Cursor pictures**: cached per type (and preview size).
- **History**: canvas mementos hold full image copies, so at most 5 are kept (50 entries total).
- **Overlay layout**: handle/outline positions are recomputed once per render pass at most (posted, coalesced,
  `EV:281-371`); text bounds are watched so handles follow text size changes.
- **Snapshots are full renders**: every Copy/Save/Pin/Print/Upload/Continue and every auto copy renders the whole visual
  tree to a bitmap at 96 DPI. Auto copy runs after every history change.
- **Clipboard probe**: "can paste" decodes the clipboard bitmap once at idle priority after load and on every window
  activation (`EV.CH:257-321`); skipped in region capture because ShareX has just put a capture there.
- **Lazy parts**: the Background panel, the effects browser and the toolbars are created on first use; the font list is
  built once per process.
- Annotation controls set `UseLayoutRounding = false` on handles and freehand paths so they do not jitter by half pixels.

## 7. Not resolved, and things to copy on purpose

### 7.1 Not resolved

- **Shadow blur conversion**: how Avalonia's `DropShadowEffect.BlurRadius` maps to a Skia sigma (and whether opacity
  multiplies the colour alpha) was not checked in the Avalonia source; measure it from a running 22.5 build.
- **Text metrics**: `FormattedText` line height, `BuildGeometry` outlines and wrapping come from Avalonia's text stack
  (HarfBuzz shaping, Skia fonts). The step label also mixes two typefaces (Skia default for the radius, Avalonia default
  for drawing). A port with another text engine will not match glyph positions exactly.
- **Default pen joins/caps** for the speech balloon, step outline and rectangle/ellipse strokes are Avalonia's defaults
  (believed flat cap, miter join); not verified.
- **Bitmap interpolation** of the zoomed image layer and of stretched effect/image brushes is Avalonia's default
  (`BitmapInterpolationMode.Unspecified`); not verified (smart eraser fills are explicitly nearest neighbour).
- **Dash scaling**: that `StrokeDashArray` values are multiples of the stroke width (2.0.6) is the Avalonia/WPF
  convention; the Avalonia source is not in the tree, so it was not verified.
- **Wheel without Ctrl**: whether Shift+wheel scrolls horizontally is Avalonia `ScrollViewer` default behaviour.
- **Zoom after Open/New/clipboard loads**: these call `UpdatePreviewImageOnly`, which was not read; whether they reset
  the zoom to 100% or apply "zoom to fit on open" was not traced.
- **Canvas size tool room**: the exact room calculation (`EV.CR:374-441`) was only partly read.
- **Emoji picker internals** (category list, search ranking, preview loading) and the effect dialogs were not specified.
- **Ctrl+wheel in region capture**: whether region capture lets the editor zoom (region capture spec 10) is still open;
  the editor itself would zoom on Ctrl+wheel anywhere in its view.
- **Toolbar pixel widths** were not computed from a running build (Fluent button templates may add size).
- The annotation classes carry JSON type discriminators (`A/Annotation.cs:34-51`), but nothing in 22.5 saves annotations
  to a file; there is no project format.

### 7.2 Quirks a 1:1 port should keep (or decide on)

- Background effects show and export only while the Background panel is open (5.1).
- Moves, resizes, rotations, text edits and option changes are not undo steps (3.6).
- `Colors.Transparent` is saved as `#00FFFFFF`; the "transparent fill" checks for rectangles/ellipses compare with
  `#00000000` only (they still draw nothing, because alpha is 0), and the speech balloon "smart" fill only triggers for
  exactly `#00000000` or `Transparent`, so with colours picked in the UI (transparent = `#00FFFFFF`) it practically
  never triggers.
- Small-shape discard needs both sides under 5 (2.0.2).
- Escape commits text instead of cancelling (1.9).
- Selecting a shape writes its style into the saved defaults (2.22).
- All spotlights share the largest darkness and blur (2.19).
- Pixelate cells are anchored at the image origin, not at the box (2.12); effects never include annotations (2.23).
- Changing the step type changes every step (2.0.7).
- Upload mutates the shared task settings; auto close cancels a task-mode run (5.5, 5.9).
- Copying an annotation clears the system clipboard (3.5).
- Paste/duplicate keep the same `Id` and do not move bend anchors or step tails (3.5).
- Highlights are inserted under existing shapes only until the next full rebuild (2.0.2, 3.4).
- A failed ShareX save still reports success and clears the dirty flag (5.2).
- The editor's own save fallback does not truncate the file (5.2); ShareX always uses its own handler, so only a
  host-less port is affected.
- Hit tests use tolerance 10 (base default) while the overrides declare 5 (2.0.3).
