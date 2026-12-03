# ShareX 22.5 Task settings window: 1:1 port spec

Sources (read-only, under `reference/sharex`):
`ShareX/Presentation/TaskSettings/TaskSettingsPageBuilder.cs` (all pages), `TaskSettingsWindow.axaml(.cs)` (window, overlays), `TaskSettingsViewModel.cs` (navigation), `TaskSettingsIntegration.cs` (open), `ShareX/TaskSettings.cs` (settings classes and defaults), plus the referenced classes. Every `Strings.Xxx` was resolved to English from the `Strings.resx` of the project named in each line (all used keys exist exactly once in `ShareX/Localization/Strings.resx`). Enum display names come from `GetLocalizedDescription()` = resx key `<EnumTypeName>_<Value>` in `ShareX.HelpersLib/Localization/Strings.resx`, falling back to `[Description]`, then to the raw enum name.

## 0. Conventions used in this document

- Control kinds: `Check` (CheckBox, class `setting`), `Number` (NumericUpDown, width 130, class `form-control`), `Combo` (ComboBox, MinWidth 250, left aligned), `Text` (TextBox, MinWidth 300, stretch), `Button` (class `compact`), `Hint` (small grey wrapped TextBlock, 12 px), `List` (ListBox, class `settings-list`), `Menu-button` (button with icon, text, chevron-down that opens a popup menu).
- `Row "Label:" editor` = a two-column grid, label column 210 px wide, 8 px gap, editor in column 2. A `Row` tooltip, when given, is set on both the label and the editor.
- Every "section card" is a bordered panel (`section-card`: radius 6, 1 px border) with an optional bold title (`section-title`, 15 px comfortable / 14 px compact) followed by its controls (4 px spacing). Cards have NO subtitle or hint line of their own. Hint text only exists as explicit `Hint` lines (listed where they occur) and tooltips.
- "(card disabled when X)" means the whole card is `IsEnabled=false` when the override value X is false. `EnabledCard(override, ...)` is used for that.
- Property paths are relative to the `TaskSettings` being edited (the task's own settings object). `ApplicationSettings.X` means the global application settings (`ApplicationState.Settings`), not a task setting. Paths in a hotkey task = `Hotkey.TaskSettings.<path>`; in the default dialog = `ApplicationState.DefaultTaskSettings.<path>`.
- Defaults come from the field initializers in `ShareX/TaskSettings.cs` (the `TaskSettings` constructor defaults) and the option classes named on each line.
- Icons: given as `AppIcons.X` -> Modern svg `ShareX.Icons/Modern/app.<kebab-name>.svg`; the icon key is `app/<kebab-name>`. Every icon named in this document was verified to exist as a Modern svg.

## 1. Window

- Window title text:
  - Default task settings dialog (`isDefault = true`): `ShareX - Task settings`  (`TaskSettingsWindow_ShareXTaskSettings`).
  - Hotkey task settings (`isDefault = false`): `ShareX - Task settings for {0}` where `{0}` = `TaskSettings.ToString()` = the task's Description if non-empty, else the localized HotkeyType name of `Job` (e.g. `ShareX - Task settings for Capture region`). The title is fixed at creation; it is not updated when Description/Job change.
- Size: Width = density resource `ShareX.Density.Settings.WindowWidth` (950 in normal density, 840 in compact mode), Height 720, MinWidth = that same width, MinHeight 600, `WindowStartupLocation=CenterScreen`. Single instance: if a task-settings window is already open (either kind), `Show` just activates it and ignores the new request. On open the window is `Activate()`d and the nav filter is refreshed. RequestedThemeVariant follows the current theme.
- Layout: two columns: left nav pane 220 px wide (8 px padding, toolbar background, 1 px right border), right = page host (one page visible at a time; each page is a vertical `ScrollViewer`, horizontal scrollbar disabled, page margin 28,24,28,32 comfortable / 18,12,18,16 compact).
- Closing: no OK/Cancel/Apply buttons; settings are edited live. Closing the window invokes the `closed` callback (hotkey: refresh hotkey list + `SaveHotkeysConfigAsync`; default: refresh main menus + `SaveApplicationConfigAsync` unless the app is closing).
- Escape: closes the topmost open overlay editor in this order: toolbar editor, notification buttons editor, watch folder editor, action editor; if none is open, closes the window. Clicking the dimmed backdrop of an overlay (not the dialog itself, left button) cancels that overlay.
- Before a hotkey window opens: `settings.SetDefaultSettings()` is called, which copies the current default task settings into every section that has `UseDefault... = true` (AfterCaptureJob, AfterUploadJob, destinations, General/Image/Capture/Upload settings, ExternalPrograms, Tools, Advanced), so disabled pages show the inherited values. The default dialog does not call it.
- Page title header on every page: icon (accent colored, 22 px / 18 compact) + title text (24 px / 19 compact, SemiBold, accent text color), margin below 14 / 8.
- Platform / feature flags that affect this window (nothing else in the builder is gated by `OperatingSystem`/`#if`):
  - `HelpersOptions.DevMode` (default false): GIF FPS maximum is 60 instead of 30.
  - `ApplicationState.UploadersConfig` FTP account list / custom uploader list: two optional rows on the Task page only appear when the lists are non-empty.
  - Actions page build calls `TaskHelpers.AddDefaultExternalPrograms` which searches the Windows registry for Paint (`mspaint.exe`), Paint.NET (`PaintDotNet.exe`), Adobe Photoshop (`Photoshop.exe`), IrfanView (`i_view32.exe`), XnView (`xnview.exe`) and adds each missing one (by Name) to the task's action list (Windows only; a port should do an equivalent lookup or skip).
  - Windows-specific features exposed as plain controls without gating: taskbar hiding, desktop icon hiding, HDR color corrector, native recorder audio/hardware/HDR, camera devices, window-shadow capture.
  - Screen/monitor list (toast monitor combo), audio/camera device enumeration, region picker, file/folder pickers are runtime platform queries.
  - `SystemOptions.DisableUpload` does NOT filter the lists on this window (the After capture list always includes the two upload entries).

## 2. Hotkey-only vs default-only differences

Window created with `isDefault=false` (hotkey task) vs `isDefault=true` (Task settings from main window):

| Aspect | Hotkey task settings | Default task settings |
|---|---|---|
| Nav item "Task" (page `task`) | present, first, initially selected | absent |
| Initially selected page | `task` | `general-notifications` |
| Override cards ("Override ... ") | shown at top of General, Image, Capture, Upload, Tools, Actions, Advanced pages | not shown (container `IsVisible=false`); all `EnabledCard`s are always enabled (override value forced to `true`, setter is a no-op) |
| Advanced page override card | present | not added at all |
| Selecting nav parent "General" or "Upload" | shows that parent page (override card only) | redirected to its first child ("Notifications" / "File naming"); those two parent pages are never visible. (Image, Capture, Tools parents DO show their own page in both modes) |
| Task page cards (After capture / After upload / Destinations / Uploader accounts / Screenshots folder, Task + Description) | yes | page doesn't exist |
| Watch folders page | identical in both (no override card; per-task settings) | identical |

The "use default settings" mechanism (wording in this build is "Override ..." where checked = use the task's own values, unchecked = inherit the default task settings):

| Override checkbox label | Backing flag (checked means flag false) | Disables (when unchecked) |
|---|---|---|
| `Override general settings` | `UseDefaultGeneralSettings` | Notifications page: cards Sounds, Toast notification, Custom sounds |
| `Override image settings` | `UseDefaultImageSettings` | Image page cards "Image quality" and "Automatic JPEG"; Effects page card "Image effects"; Thumbnail page card "Thumbnail" |
| `Override capture settings` | `UseDefaultCaptureSettings` | Capture page cards Screenshots, Preconfigured region, Preconfigured window; Region capture page 3 cards; Screen recorder page 4 cards; OCR page card |
| `Override upload settings` | `UseDefaultUploadSettings` | File naming page 3 cards; Clipboard upload page card; Uploader filters page card |
| `Override tools settings` | `UseDefaultToolsSettings` | Tools page card "Screen color picker"; Image editor page card "General"; Mouse highlighter page card |
| `Override actions` | `UseDefaultActions` | Actions page card "Actions" |
| `Override advanced settings` | `UseDefaultAdvancedSettings` | all category cards of the Advanced page |
| (Task page) `Override after capture tasks` | `UseDefaultAfterCaptureJob` | the After capture tasks menu-button |
| (Task page) `Override after upload tasks` | `UseDefaultAfterUploadJob` | the After upload tasks menu-button |
| (Task page) `Override destinations` | `UseDefaultDestinations` | the "Destinations..." menu-button |
| (Task page) `Override default FTP account` | `OverrideFTP` (not inverted) | the FTP account combo |
| (Task page) `Override default custom uploader` | `OverrideCustomUploader` (not inverted) | the custom uploader combo |
| (Task page) `Override screenshots folder` | `OverrideScreenshotsFolder` (not inverted) | the folder TextBox and Browse button |

- The override checkbox for the 7 section groups is inside a bordered "override card" (accent border, radius 6, padding 12,8, bottom margin 8) containing just the CheckBox. Initial state of the checkbox = `!UseDefaultXxx`. Toggling on sets `UseDefaultXxx=false` and assigns the task's own settings object (the snapshot taken when the window opened, i.e. the inherited values) to the task; toggling off sets `UseDefaultXxx=true` (the section is re-inherited on save/use). The Task-page flag checks are bound directly.
- `IsUsingDefaultSettings` is true only when all `UseDefault*` are true, all three `Override*` are false and `WatchFolderEnabled` is false.
- Override cards also take part in the nav-pane search: hidden override cards (default mode) are excluded from search text.

## 3. Navigation tree (left pane)

Top of pane: a TextBox with a search icon (`AppIcons.Search` -> `app.search.svg`, 16 px, inside the box on the left, padding left 30), placeholder text `Search settings`, bound live to the filter. Below it a TreeView (no horizontal scroll). Each item: 16 px accent-colored icon in a 20 px slot + title (normal weight, ellipsis). Parents are expanded by default. Selected item: accent fill with accent foreground and an outline; the icon takes the foreground color.

Search/filter behavior (`SettingsNavigation` + `SettingsSearch`): query is split on spaces; every term must be contained (culture-ignore-case) in the text. Each page's searchable text = page title + all text of its currently available cards (Text/Content/Header/Watermark properties of every control inside the card except TextBox text, plus list item strings). Cards that don't match are hidden (`IsVisible=false`); a nav item stays visible if it or a child matches (and a matching child expands the parent). If the selected item gets hidden the first visible leaf (else first visible item) becomes selected. Cards whose availability container is hidden (override cards in default mode; the Image format option panels not currently visible: PNG/JPEG/GIF/BMP/WebP panels, WebP quality/effort rows, Automatic JPEG card) don't contribute text. Dynamic changes (image format, WebP lossless) trigger a filter refresh.

Navigation items, in order (id | title | icon -> svg | child? | availability):

1. `task` | `Task` | `AppIcons.Keyboard` -> `app.keyboard.svg` | parent without children, top level | hotkey task settings only
2. `general` | `General` | `AppIcons.Settings` -> `app.settings.svg` | top-level parent
   - 2.1 `general-notifications` | `Notifications` | `AppIcons.Bell` -> `app.bell.svg` | CHILD of General
3. `image` | `Image` | `AppIcons.Image` -> `app.image.svg` | top-level parent
   - 3.1 `image-effects` | `Effects` | `AppIcons.MagicWand` -> `app.magic-wand.svg` | child
   - 3.2 `image-thumbnail` | `Thumbnail` | `AppIcons.Images` -> `app.images.svg` | child
4. `capture` | `Capture` | `AppIcons.Camera` -> `app.camera.svg` | top-level parent
   - 4.1 `capture-region` | `Region capture` | `AppIcons.Crop` -> `app.crop.svg` | child
   - 4.2 `capture-screen-recorder` | `Screen recorder` | `AppIcons.Video` -> `app.video.svg` | child
   - 4.3 `capture-ocr` | `OCR` | `AppIcons.TextRecognition` -> `app.text-recognition.svg` | child
5. `upload` | `Upload` | `AppIcons.Upload` -> `app.upload.svg` | top-level parent
   - 5.1 `upload-file-naming` | `File naming` | `AppIcons.FileEdit` -> `app.file-edit.svg` | child
   - 5.2 `upload-clipboard` | `Clipboard upload` | `AppIcons.Clipboard` -> `app.clipboard.svg` | child
   - 5.3 `upload-filters` | `Uploader filters` | `AppIcons.Filter` -> `app.filter.svg` | child
6. `tools` | `Tools` | `AppIcons.Wrench` -> `app.wrench.svg` | top-level parent
   - 6.1 `tools-image-editor` | `Image editor` | `AppIcons.Image` -> `app.image.svg` | child
   - 6.2 `tools-mouse-highlighter` | `Mouse highlighter` (`Strings.MouseHighlighter`) | `AppIcons.PointerClick` -> `app.pointer-click.svg` | child
7. `actions` | `Actions` | `AppIcons.Zap` -> `app.zap.svg` | top-level, no children
8. `watch-folders` | `Watch folders` | `AppIcons.FolderSearch` -> `app.folder-search.svg` | top-level, no children
9. `advanced` | `Advanced` | `AppIcons.Sliders` -> `app.sliders.svg` | top-level, no children

Total pages: 20 in hotkey mode (19 in default mode; `task` is the only page that doesn't exist there; `general` and `upload` exist but are unreachable).

Every page's title text and header icon are exactly the nav item's title and icon listed above (no exceptions).

## 4. Pages

### 4.1 `task` Task (hotkey only) — icon `AppIcons.Keyboard`

Card "Task":
- Row "Task:" Menu-button (MinWidth 250, left aligned, icon `TaskHelpers.FindMenuIcon(Job)` + localized task name + chevron-down `AppIcons.ChevronDown` -> `app.chevron-down.svg` 14 px) -> `Job` (HotkeyType; default `None` shown as "None", icon `AppIcons.CircleDashed`). Click opens a popup menu (below, left-aligned): first item `None` (radio, with icon), then one submenu per HotkeyType category in order `Upload`, `Screen capture`, `Screen record`, `Tools`, `Other`, each containing radio items (icon + English name, check mark on current). Full list with icons in Appendix A. Selecting an item sets `Job` and updates the button.
- Row "Description:" Text -> `Description` (default "")

Card "After capture tasks":
- Check "Override after capture tasks" -> `!UseDefaultAfterCaptureJob` (default unchecked)
- Menu-button (MinWidth 300, stretch; icon + comma separated names of the selected tasks (enum order) or "None" + chevron) -> `AfterCaptureJob` (flags `AfterCaptureTasks`; default `Copy image to clipboard, Save image to file`; icon shown = icon of the last-selected task, `AppIcons.ImageUpload` -> `app.image-upload.svg` when none). Disabled unless the override checkbox is checked. Click opens a popup menu (below the button, left aligned) of 23 compact check-items, each with an accent icon (list in Appendix B); each click toggles that flag (menu items are CheckBox toggles initialised from the current value) and refreshes the button text/icon.

Card "After upload tasks":
- Check "Override after upload tasks" -> `!UseDefaultAfterUploadJob` (default unchecked)
- Menu-button (MinWidth 300, stretch) -> `AfterUploadJob` (flags `AfterUploadTasks`; default `Copy URL to clipboard`; empty icon `AppIcons.CloudUpload` -> `app.cloud-upload.svg`; empty text "None"). Disabled unless override checked. Items in Appendix C.

Card "Destinations":
- Check "Override destinations" -> `!UseDefaultDestinations` (default unchecked)
- Menu-button (MinWidth 300, stretch; icon `AppIcons.Destinations` -> `app.destinations.svg`; text `Destinations...`; chevron) -> opens `MainMenuBuilder.BuildDestinationsMenu(settings)` as a popup: 5 submenus (Appendix D) editing `ImageDestination`, `ImageFileDestination`, `TextDestination`, `TextFileDestination`, `FileDestination`, `URLShortenerDestination`, `URLSharingServiceDestination` (defaults: Imgur, Dropbox, Pastebin, Dropbox, Dropbox, bit.ly, Email). Disabled unless override checked.

Card "Uploader accounts" (card always present; contents conditional):
- (only if `UploadersConfig.FTPAccountList.Count > 0`) Check "Override default FTP account" -> `OverrideFTP` (default false)
- (same condition) Row "FTP account:" Combo of the FTP account list (item text = account `ToString()`) -> `FTPIndex` (default 0; displayed index is clamped between 0 and Count-1); combo enabled only when OverrideFTP is checked
- (only if `UploadersConfig.CustomUploadersList.Count > 0`) Check "Override default custom uploader" -> `OverrideCustomUploader` (default false)
- (same condition) Row "Custom uploader:" Combo of custom uploaders -> `CustomUploaderIndex` (default 0, clamped); enabled only when OverrideCustomUploader is checked

Card "Screenshots folder":
- Check "Override screenshots folder" -> `OverrideScreenshotsFolder` (default false)
- Text (grid column 1, stretch) -> `ScreenshotsFolder` (default ""); enabled only when override checked
- Button "Browse..." -> opens a folder picker titled `Choose screenshots folder`; the chosen path is written into the TextBox; enabled only when override checked

### 4.2 `general` General — icon `AppIcons.Settings`

- (hotkey only) Override card: Check "Override general settings" -> `!UseDefaultGeneralSettings`
- Nothing else (title + override card only). In default mode this page is never shown.

### 4.3 `general-notifications` Notifications — icon `AppIcons.Bell`  (child of General)

Card "Sounds" (card disabled when General override off):
- Check "Play sound after capture is made" -> `GeneralSettings.PlaySoundAfterCapture` (default: true)
- Check "Play sound after task is completed" -> `GeneralSettings.PlaySoundAfterUpload` (default: true)
- Check "Play sound after action is completed" -> `GeneralSettings.PlaySoundAfterAction` (default: true)

Card "Toast notification" (card disabled when General override off):
- Check "Show toast notification after task is completed" -> `GeneralSettings.ShowToastNotificationAfterTaskCompleted` (default: true)
- Sub-panel of the following controls, ALL enabled only when the check above is on (4 px spacing):
  - Row "Duration (seconds):" Number -> `GeneralSettings.ToastWindowDuration` (default: 3; range 0..60; increment 0.1; float)
  - Row "Fade duration (seconds):" Number -> `GeneralSettings.ToastWindowFadeDuration` (default: 1; range 0..10; increment 0.1; float)
  - Row "Placement:" Combo -> `GeneralSettings.ToastWindowPlacement` (ImageContentAlignment; default: BottomRight; options in enum value order, shown with their raw enum names because no localized resource exists: `TopLeft`, `TopCenter`, `TopRight`, `MiddleLeft`, `MiddleCenter`, `MiddleRight`, `BottomLeft`, `BottomCenter`, `BottomRight`)
  - Row "Monitor:" Combo -> `GeneralSettings.ToastWindowMonitor` + `GeneralSettings.ToastWindowMonitorDeviceName` (default: ActiveMonitor, ""; options in order: `Active monitor`, `Primary monitor`, then one entry per non-primary screen that has a device name, ordered by trailing digits of the device name padded to 4 (e.g. `\\.\DISPLAY2` -> "2"): text `Monitor {0}: {1} ({2} at {3})` with {0} = monitor number, {1} = display name (else device name), {2} = `WxH`, {3} = `X, Y`, selecting it stores ToastWindowMonitor=SpecificMonitor + device name; if a saved SpecificMonitor device is not connected an extra entry `Monitor {0} (not connected)` is appended and kept selected)
  - Row "Width:" Number -> `GeneralSettings.ToastWindowSize.Width` (default: 400; range 100..2000; increment 1)
  - Row "Height:" Number -> `GeneralSettings.ToastWindowSize.Height` (default: 300; range 50..2000; increment 1)
  - Row "Left click action:" Combo -> `GeneralSettings.ToastWindowLeftClickAction` (default: OpenUrl "Open link"; options: ToastClickAction list below)
  - Row "Right click action:" Combo -> `GeneralSettings.ToastWindowRightClickAction` (default: CloseNotification "Close notification"; same options)
  - Row "Middle click action:" Combo -> `GeneralSettings.ToastWindowMiddleClickAction` (default: AnnotateImage "Edit image"; same options)
    - ToastClickAction options in order: `Close notification`, `Edit image`, `Copy image`, `Copy file`, `Copy file path`, `Copy link`, `Open file`, `Open folder`, `Open link`, `Upload file`, `Pin to screen`, `Delete file locally`
  - Row "Notification button size:" Number -> `GeneralSettings.ToastWindowButtonSize` (default: 40; range 16..128; increment 1)
  - Row "Notification buttons:" Button "Configure..." -> opens the Notification buttons editor overlay (section 5.3) editing `GeneralSettings.ToastWindowButtons` (default: CopyImageToClipboard, AnnotateImage, PinToScreen, Upload)
  - Check "Automatically hide on screen capture" -> `GeneralSettings.ToastWindowAutoHide` (default: true)
  - Check "Disable toast notifications on fullscreen" -> `GeneralSettings.DisableNotificationsOnFullscreen` (default: false)

Card "Custom sounds" (card disabled when General override off). Four identical compound controls, each = a vertical stack (3 px spacing) of a Check and a row [Text stretch + Button "..."]; Text and "..." button enabled only when the check is on; "..." opens a file picker titled `Choose audio file` with one filter `Wave audio` (`*.wav`) and writes the chosen path into the TextBox:
- Check "Use custom capture sound" -> `GeneralSettings.UseCustomCaptureSound` (default: false); Text -> `GeneralSettings.CustomCaptureSoundPath` (default: "")
- Check "Use custom task completed sound" -> `GeneralSettings.UseCustomTaskCompletedSound` (false); Text -> `GeneralSettings.CustomTaskCompletedSoundPath` ("")
- Check "Use custom action completed sound" -> `GeneralSettings.UseCustomActionCompletedSound` (false); Text -> `GeneralSettings.CustomActionCompletedSoundPath` ("")
- Check "Use custom error sound" -> `GeneralSettings.UseCustomErrorSound` (false); Text -> `GeneralSettings.CustomErrorSoundPath` ("")

### 4.4 `image` Image — icon `AppIcons.Image`

- (hotkey only) Override card: Check "Override image settings" -> `!UseDefaultImageSettings`

Card "Image quality" (card disabled when Image override off):
- Row "Image format:" Combo -> `ImageSettings.ImageFormat` (default: PNG; options in order: `PNG`, `JPEG`, `WebP`, `GIF`, `BMP`). Changing it shows only the matching option panel below and refreshes search; the Automatic JPEG card is hidden when JPEG is selected.
- Panel shown when format = PNG:
  - Row "PNG bit depth:" Combo -> `ImageSettings.ImagePNGBitDepth` (default: Default; options: `Default`, `Automatically detect`, `32 bit`, `24 bit`)
  - Row "PNG compression level:" Combo of integers -> `ImageSettings.ImagePNGCompressionLevel` (default: 1; options 0,1,2,...,9; shown value clamped to 0..9; tooltip on label and combo: `0 = no compression, 1 = fastest, 9 = smallest files. All levels are lossless.`)
  - Row "PNG filter:" Combo -> `ImageSettings.ImagePNGFilter` (SKPngEncoderFilterFlags; default: AllFilters; options in order: `Automatic (all filters)`, `No filtering`, `Sub (left pixel)`, `Up (pixel above)`, `Average (left and above)`, `Paeth (prediction)`)
- Panel shown when format = JPEG:
  - Row "JPEG quality:" Number -> `ImageSettings.ImageJPEGQuality` (default: 90; range 0..100; increment 1)
  - Row "JPEG chroma subsampling:" Combo -> `ImageSettings.ImageJPEGSubsampling` (SKJpegEncoderDownsample; default: Downsample420; options: `4:2:0 (smaller files)`, `4:2:2 (balanced)`, `4:4:4 (full color resolution)`; tooltip on label and combo: `4:4:4 preserves more color detail around text and sharp edges, but usually produces larger files.`)
- Row shown when format = GIF: Row "GIF quality:" Combo -> `ImageSettings.ImageGIFQuality` (default: Adaptive; options in order: `Default .NET encoding (Fast encoding but average quality)`, `Octree quantizer 256 colors (Slow encoding but better quality)`, `Octree quantizer 16 colors`, `Palette quantizer grayscale 256 colors`, `Adaptive quantizer 256 colors`)
- Row shown when format = BMP: Row "BMP bit depth:" Combo -> `ImageSettings.ImageBMPBitDepth` (default: Bit24; options: `Automatically detect`, `32 bit`, `24 bit`)
- Panel shown when format = WebP:
  - Check "Lossless" -> `ImageSettings.ImageWebPLossless` (default: true); toggling swaps which of the next two rows is visible and refreshes search
  - Row "WebP quality:" Number -> `ImageSettings.ImageWebPQuality` (default: 90; range 0..100; increment 1); visible only when Lossless is OFF
  - Row "WebP compression effort:" Number -> `ImageSettings.ImageWebPCompressionEffort` (default: 100; range 0..100; increment 1; tooltip on label and number: `Lower values encode faster. Higher values produce smaller files. All values preserve image quality.`); visible only when Lossless is ON
- Row "If file exists:" Combo -> `ImageSettings.FileExistAction` (default: Ask; options: `Ask what to do`, `Overwrite file`, `Append number to the filename`, `Do not save`); always visible, after the format panels

Card "Automatic JPEG" (hidden when image format is JPEG; card disabled when Image override off):
- Check "Use JPEG if image size is bigger than the specified size" -> `ImageSettings.ImageAutoUseJPEG` (default: true)
- Row "Size limit (kB):" Number -> `ImageSettings.ImageAutoUseJPEGSize` (default: 2048; range 0..2147483647; increment 1); enabled only when the check above is on
- Check "Adjust JPEG quality automatically to keep image size near the specified size" -> `ImageSettings.ImageAutoJPEGQuality` (default: false); enabled only when "Use JPEG if image size is bigger..." is on

### 4.5 `image-effects` Effects — icon `AppIcons.MagicWand`  (child of Image; no override card of its own)

Card "Image effects" (card disabled when Image override off):
- Check "Show image effects window after capture" -> `ImageSettings.ShowImageEffectsWindowAfterCapture` (default: false)
- Check "Only apply effects to region capture" -> `ImageSettings.ImageEffectOnlyRegionCapture` (default: false)
- Check "Use random image effect" -> `ImageSettings.UseRandomImageEffect` (default: false)
- Button "Image effects configuration..." -> `TaskHelpers.OpenImageEffectsSingleton(taskSettings)`: opens the image effects preset window (singleton) editing `ImageSettings.ImageEffectPresets` (default: one default preset) and `ImageSettings.SelectedImageEffectPreset` (default 0)
- Hint "You can enable or disable image effects from After capture tasks → Add image effects."

### 4.6 `image-thumbnail` Thumbnail — icon `AppIcons.Images`  (child of Image)

Card "Thumbnail" (card disabled when Image override off):
- Row "Width:" Number -> `ImageSettings.ThumbnailWidth` (default: 200; range 0..10000; increment 1)
- Row "Height:" Number -> `ImageSettings.ThumbnailHeight` (default: 0; range 0..10000; increment 1)
- Row "Thumbnail name:" Text -> `ImageSettings.ThumbnailName` (default: "-thumbnail")
- Row "Preview:" Hint-style text (live, read-only) = `ImageName` + current thumbnail name + `.jpg` (e.g. `ImageName-thumbnail.jpg`), updates as the name is typed
- Check "Create thumbnail only if image is bigger than thumbnail size" -> `ImageSettings.ThumbnailCheckSize` (default: false)

### 4.7 `capture` Capture — icon `AppIcons.Camera`

- (hotkey only) Override card: Check "Override capture settings" -> `!UseDefaultCaptureSettings`

Card "Screenshots" (card disabled when Capture override off):
- Check "Show cursor in screenshots" -> `CaptureSettings.ShowCursor` (default: true)
- Row "Screenshot delay (seconds):" Number -> `CaptureSettings.ScreenshotDelay` (decimal; default: 0; range 0..60; increment 0.1)
- Check "Capture window with transparency" -> `CaptureSettings.CaptureTransparent` (default: false)
- Check "Capture window with shadow" -> `CaptureSettings.CaptureShadow` (default: true); enabled only when "Capture window with transparency" is on
- Row "Shadow offset:" Number -> `CaptureSettings.CaptureShadowOffset` (default: 100; range 0..1000; increment 1); enabled only when "Capture window with transparency" is on
- Check "Capture client area for window captures" -> `CaptureSettings.CaptureClientArea` (default: false)
- Check "Hide taskbar when it intersects a captured window" -> `CaptureSettings.CaptureAutoHideTaskbar` (default: false)
- Check "Automatically hide desktop icons" -> `CaptureSettings.CaptureAutoHideDesktopIcons` (default: false)
- Check "HDR screenshot color corrector" -> `CaptureSettings.HDRScreenshotColorCorrection` (default: false)

Card "Preconfigured region" (card disabled when Capture override off):
- 2x4 grid (columns Auto,130,Auto,130; 8 px column gap, 4 px row gap): label "X:" + Number -> `CaptureSettings.CaptureCustomRegion.X` (default 0; range -100000..100000; increment 1); label "Y:" + Number -> `CaptureCustomRegion.Y` (default 0; -100000..100000); next row label "Width:" + Number -> `CaptureCustomRegion.Width` (default 0; 0..100000); label "Height:" + Number -> `CaptureCustomRegion.Height` (default 0; 0..100000). (`CaptureCustomRegion` = System.Drawing.Rectangle, default 0,0,0,0.)
- Button "Select region..." -> `RegionCaptureTasks.GetRectangleRegionAsync(CaptureSettings.RegionCaptureOptions)`: shows the full-screen region-capture overlay; if the user selects a rectangle its X, Y, Width, Height are written into the four numbers (cancel leaves them)

Card "Preconfigured window" (card disabled when Capture override off):
- Row "Window title:" Text -> `CaptureSettings.CaptureCustomWindow` (default: "")

### 4.8 `capture-region` Region capture — icon `AppIcons.Crop`  (child of Capture)

All options are `CaptureSettings.RegionCaptureOptions.*`. All 3 cards disabled when Capture override off.

Card "Selection":
- Check "Quick capture" -> `RegionCaptureOptions.QuickCapture` (default: true); DISABLED while "Multi region mode" is on (multi region always overrides quick capture)
- Check "Multi region mode" -> `RegionCaptureOptions.MultiRegionMode` (default: false)
- Check "Detect window regions" -> `RegionCaptureOptions.DetectWindows` (default: true)
- Check "Also detect controls inside windows" -> `RegionCaptureOptions.DetectControls` (default: true); enabled only when "Detect window regions" is on
- Check "Restrict capture and cursor to the active monitor" -> `RegionCaptureOptions.ActiveMonitorMode` (default: false)
- Row "Background dim strength (%):" Number -> `RegionCaptureOptions.BackgroundDimStrength` (default: 20; range 0..100; increment 1)
- Check "Dim hovered windows and controls" -> `RegionCaptureOptions.DimAllExceptSelection` (default: false)
- Check "Compact region capture toolbar" -> `RegionCaptureOptions.CompactToolbar` (default: false)
- Check "Use custom toolbar button size" -> `RegionCaptureOptions.UseCustomToolbarButtonSize` (default: false)
- Row "Toolbar button size (pixels):" Number -> `RegionCaptureOptions.ToolbarButtonSize` (default: 32; range 16..96; increment 1); enabled only when "Use custom toolbar button size" is on
- Button "Customize toolbar..." -> opens the Toolbar customization overlay (section 5.1) for the region capture toolbar, editing `RegionCaptureOptions.ToolbarItems` (default: empty list = default layout; the "reset" button restores `RegionCaptureToolbar.CreateItems()`)

Card "Mouse actions":
- Row "Right click:" Combo -> `RegionCaptureOptions.RegionCaptureActionRightClick` (default: RemoveShapeCancelCapture; options: RegionCaptureAction list below)
- Row "Middle click:" Combo -> `RegionCaptureOptions.RegionCaptureActionMiddleClick` (default: SwapToolType)
- Row "Mouse 4 click:" Combo -> `RegionCaptureOptions.RegionCaptureActionX1Click` (default: CaptureFullscreen)
- Row "Mouse 5 click:" Combo -> `RegionCaptureOptions.RegionCaptureActionX2Click` (default: CaptureActiveMonitor)
  - RegionCaptureAction options in order: `Do nothing`, `Cancel capture`, `Remove shape or cancel capture`, `Remove shape`, `Swap tool type`, `Capture fullscreen`, `Capture active monitor`, `Capture last region`, `Capture selected region`
- Row "Mouse wheel:" Combo -> `RegionCaptureOptions.MagnifierScrollAction` (default: Resize; options: `Resize magnifier`, `Zoom magnifier`; tooltip on label and combo: `What scrolling does to the magnifier. Hold Ctrl while scrolling to do the other one.`)

Card "Information and magnifier":
- Check "Show position and size info" -> `RegionCaptureOptions.ShowInfo` (default: true)
- Check "Use custom info text" -> `RegionCaptureOptions.UseCustomInfoText` (default: false)
- Text (pixel-info code text box, see Appendix E.2; newlines typed are stored as `$n`) -> `RegionCaptureOptions.CustomInfoText` (default: "X: $x, Y: $y$nR: $r, G: $g, B: $b$nHex: $hex"); enabled only when "Use custom info text" is on
- Check "Show magnifier near cursor" -> `RegionCaptureOptions.ShowMagnifier` (default: true)
- Check "Use square magnifier" -> `RegionCaptureOptions.UseSquareMagnifier` (default: false); enabled only when "Show magnifier near cursor" is on
- Row "Magnifier size:" Number -> `RegionCaptureOptions.MagnifierSize` (default: 150; range 50..500; increment 1); enabled only when magnifier is on
- Row "Magnifier pixel count:" Number -> `RegionCaptureOptions.MagnifierPixelCount` (default: 15; range 3..35; increment 1; code comment: must be odd); enabled only when magnifier is on
- Check "Show center crosshair" -> `RegionCaptureOptions.ShowCenterCrosshair` (default: true)
- Check "Show screen-wide crosshair" -> `RegionCaptureOptions.ShowScreenCrosshair` (default: false)

### 4.9 `capture-screen-recorder` Screen recorder — icon `AppIcons.Video`  (child of Capture)

All options are `CaptureSettings.*`. All 4 cards disabled when Capture override off. "native" = the `Use built-in screen recorder` check.

Card "Built-in screen recorder":
- Check "Use built-in screen recorder" -> `CaptureSettings.ScreenRecordUseNative` (default: true)
- Check "Record system audio" -> `CaptureSettings.ScreenRecordSystemAudio` (default: true); enabled only when native is on
- Row "System audio device:" (row enabled only when native on) Combo -> `CaptureSettings.ScreenRecordSystemAudioDeviceId` (default: ""; combo itself enabled only when "Record system audio" is on; items: first `Default output device` (id ""), then output devices sorted by name case-insensitive; if the saved id isn't present an extra item `Unavailable output device` is appended with that id; list is refreshed each time the dropdown opens)
- Check "Record microphone" -> `CaptureSettings.ScreenRecordMicrophone` (default: false); enabled only when native on
- Row "Microphone:" (row enabled only when native on) Combo -> `CaptureSettings.ScreenRecordMicrophoneDeviceId` (default: ""; combo itself enabled only when "Record microphone" is on; items: first `Default microphone`, then microphones sorted by name; missing saved id -> `Unavailable microphone`; refreshed on dropdown open)
- Check "Require hardware video encoding" -> `CaptureSettings.ScreenRecordRequireHardwareEncoder` (default: true); enabled only when native on
- Row "Video bitrate (kbps):" Number (width 160) -> `CaptureSettings.ScreenRecordVideoBitrate` (default: 10000; range 100..200000; increment 100); enabled only when native on
- Check "HDR tone mapping" -> `CaptureSettings.ScreenRecordHDRToneMapping` (default: false); enabled only when native on
  (Not shown in UI but stored: `ScreenRecordSystemAudioGain` 1, `ScreenRecordMicrophoneGain` 1.)

Card "Camera overlay" (whole content additionally disabled when native is off):
- Check "Show camera overlay" -> `CaptureSettings.ScreenRecordCamera` (default: false)
- Row "Camera:" Combo -> `CaptureSettings.ScreenRecordCameraDeviceId` (default: ""; items: first `First available camera` (id "") — shown as `No cameras detected` when the device list is empty — then cameras sorted by name; missing saved id -> `Camera unavailable`; refreshed on dropdown open); enabled only when "Show camera overlay" on
- Row "Capture resolution:" Combo -> `CaptureSettings.ScreenRecordCameraResolution` (default: Size1280x720; options: `640 × 480`, `1280 × 720`, `1920 × 1080`); enabled only when camera on
- Row "Camera FPS:" Number -> `CaptureSettings.ScreenRecordCameraFPS` (default: 30; range 1..60; increment 1); enabled only when camera on
- Row "Shape:" Combo -> `CaptureSettings.ScreenRecordCameraShape` (default: Rectangle; options: `Rectangle`, `Circle`); enabled only when camera on
- Row "Placement:" Combo -> `CaptureSettings.ScreenRecordCameraPosition` (default: BottomRight; options: `Top left`, `Top right`, `Bottom left`, `Bottom right`); enabled only when camera on
- Row "Width (% of recording):" Number -> `CaptureSettings.ScreenRecordCameraWidthPercent` (default: 20; range 5..50; increment 1); enabled only when camera on
- Row "Margin (pixels):" Number -> `CaptureSettings.ScreenRecordCameraMargin` (default: 20; range 0..1000; increment 1); enabled only when camera on

Card "Recording":
- Check "Show recorder bar before recording" (`ScreenRecorderBar_ShowBeforeRecording`) -> `CaptureSettings.ScreenRecordShowBar` (default: true)
- Row "Screen recording FPS:" Number -> `CaptureSettings.ScreenRecordFPS` (default: 30; range 1..120; increment 1)
- Row "GIF FPS:" Number -> `CaptureSettings.GIFFPS` (default: 15; range 1..30, or 1..60 when `HelpersOptions.DevMode`; increment 1)
- Check "Show cursor in recording" -> `CaptureSettings.ScreenRecordShowCursor` (default: true)
- Check "Automatically start mouse highlighter" -> `CaptureSettings.ScreenRecordMouseHighlighter` (default: false)
- Button "Mouse highlighter options..." -> navigates this window to page `tools-mouse-highlighter` (selects that nav item)
- Check "Show recording timer" -> `CaptureSettings.ScreenRecordShowTimer` (default: true)
- Check "Show recording toolbar button labels" -> `CaptureSettings.ScreenRecordShowButtonLabels` (default: false)
- Check "Use start delay" -> `CaptureSettings.ScreenRecordStartDelayEnabled` (default: false)
- Row "Start delay (seconds):" Number -> `CaptureSettings.ScreenRecordStartDelay` (float; default: 3; range 0..3600; increment 0.1); enabled only when "Use start delay" on
- Check "Use fixed duration" -> `CaptureSettings.ScreenRecordFixedDuration` (default: false)
- Row "Duration (seconds):" Number -> `CaptureSettings.ScreenRecordDuration` (float; default: 3; range 0..86400; increment 0.1); enabled only when "Use fixed duration" on

Card "Encoding and capture":
- Check "Record losslessly first, then apply encoding options" -> `CaptureSettings.ScreenRecordTwoPassEncoding` (default: false); DISABLED while native is on; while disabled it shows tooltip `Only used by the FFmpeg recorder. Turn off the built-in screen recorder to change this.` (tooltip also shown on disabled control)
- Check "Ask for confirmation when aborting" -> `CaptureSettings.ScreenRecordAskConfirmationOnAbort` (default: false)
- Button "Screen recording options..." -> modal `FFmpegOptionsWindow` (FFmpeg encoder options dialog; separate window, out of scope of this spec except its inputs): options object `{IsRecording=true, FFmpeg=CaptureSettings.FFmpegOptions, FPS=ScreenRecordFPS, Duration=ScreenRecordFixedDuration ? ScreenRecordDuration : 0, OutputPath="output.mp4", CaptureArea=primary screen bounds, DrawCursor=ScreenRecordShowCursor}`; on close `CaptureSettings.FFmpegOptions = window.Options.FFmpeg`. DISABLED while native is on, same tooltip as above.

### 4.10 `capture-ocr` OCR — icon `AppIcons.TextRecognition`  (child of Capture)

Card "Optical character recognition" (card disabled when Capture override off). Options are `CaptureSettings.OCROptions.*`:
- Check "Process OCR silently" -> `OCROptions.Silent` (default: false)
- Check "Automatically copy results to clipboard" -> `OCROptions.AutoCopy` (default: false); DISABLED while "Process OCR silently" is on
- Check "Close OCR window after opening service link" -> `OCROptions.CloseWindowAfterOpeningServiceLink` (default: false)
(Not shown: SingleLine false, SeparateParagraphs true, ServiceLinks, SelectedServiceLink 0, WindowState, ResultPanelWidth 0.)

### 4.11 `upload` Upload — icon `AppIcons.Upload`

- (hotkey only) Override card: Check "Override upload settings" -> `!UseDefaultUploadSettings`
- Nothing else. In default mode this page is never shown.

### 4.12 `upload-file-naming` File naming — icon `AppIcons.FileEdit`  (child of Upload)

All 3 cards disabled when Upload override off.

Card "Name patterns":
- Row "Capture or clipboard upload:" Text (name-pattern code text box; context menu opens on focus/click, see Appendix E.1, entries `%n`, `%t`, `%pn` are removed from this menu) -> `UploadSettings.NameFormatPattern` (default: "%ra{10}")
- Row "Preview:" read-only text = `NameParser(FileName)` result for that pattern with image 1920x1080, `AutoIncrementNumber = ApplicationSettings.NameParserAutoIncrementNumber`, `MaxNameLength = AdvancedSettings.NamePatternMaxLength`, `MaxTitleLength = AdvancedSettings.NamePatternMaxTitleLength`, custom time zone when enabled, preview mode; live updated
- Row "Window capture:" Text (name-pattern code text box; only `%n` removed from menu) -> `UploadSettings.NameFormatPatternActiveWindow` (default: "%pn_%ra{10}")
- Row "Preview:" read-only text = the active-window pattern parsed with window text = this window's title and process name `ShareX`; live updated
- Check "Use name pattern for file uploads" -> `UploadSettings.FileUploadUseNamePattern` (default: false)
- Check "Replace URL-problematic characters with underscores" -> `UploadSettings.FileUploadReplaceProblematicCharacters` (default: false)
- Row "Auto increment number:" Number -> `ApplicationSettings.NameParserAutoIncrementNumber` (GLOBAL app setting, not per task; range 0..2147483647; increment 1; changes refresh both previews)

Card "Time zone":
- Check "Use custom time zone" -> `UploadSettings.UseCustomTimeZone` (default: false)
- Row "Time zone:" Combo -> `UploadSettings.CustomTimeZone` (TimeZoneInfo; default: UTC; options: all system time zones (`TimeZoneInfo.GetSystemTimeZones()`), text = `DisplayName`); enabled only when "Use custom time zone" on; changes refresh previews

Card "URL replacement":
- Check "Replace result URL using a regular expression" -> `UploadSettings.URLRegexReplace` (default: false)
- Row "Pattern:" Text -> `UploadSettings.URLRegexReplacePattern` (default: "^https?://(.+)$"); enabled only when the check is on
- Row "Replacement:" Text -> `UploadSettings.URLRegexReplaceReplacement` (default: "https://$1"); enabled only when the check is on

### 4.13 `upload-clipboard` Clipboard upload — icon `AppIcons.Clipboard`  (child of Upload)

Card "Clipboard content" (card disabled when Upload override off):
- Check "If clipboard contains a file URL, download and upload it" -> `UploadSettings.ClipboardUploadURLContents` (default: false)
- Check "If clipboard contains a URL, use URL shortener" -> `UploadSettings.ClipboardUploadShortenURL` (default: false)
- Check "If clipboard contains a URL, share it using URL sharing service" -> `UploadSettings.ClipboardUploadShareURL` (default: false)
- Check "If clipboard contains a folder path, index and upload it" -> `UploadSettings.ClipboardUploadAutoIndexFolder` (default: false)

### 4.14 `upload-filters` Uploader filters — icon `AppIcons.Filter`  (child of Upload)

Card "Filters" (card disabled when Upload override off). Bound to `UploadSettings.UploaderFilters` (default: empty list; each `UploaderFilter {Uploader: string service identifier, Extensions: List<string>}`):
- List (MinHeight 180, single selection; one row per filter with the single text column `{Uploader} — {extensions joined with ", "}`, where Uploader is the raw service identifier = the enum member name, e.g. `Imgur`, `Dropbox`). Selecting a row loads its uploader and extensions into the two controls below.
- Row "Uploader:" Combo of all generic uploader services (image + text + file uploader services, i.e. `UploaderFactory.AllGenericUploaderServices`) ordered by `ServiceName`, text = localized service name; initial selection = first service (Appendix F lists them); disabled with no items if none exist
- Row "Extensions:" Text (default "")
- Hint "Separate extensions with commas, for example: png, jpg, jpeg"
- Button row: Button "Add" (appends a filter built from the combo + extensions, selects it), Button "Update" (replaces the selected filter; no-op when nothing selected), Button "Remove" (removes the selected filter). Extensions are parsed: split on `,`, trimmed, empties dropped.

### 4.15 `tools` Tools — icon `AppIcons.Wrench`

- (hotkey only) Override card: Check "Override tools settings" -> `!UseDefaultToolsSettings`

Card "Screen color picker" (card disabled when Tools override off). Options `ToolsSettings.ScreenColorPickerOptions.*`:
- Row "Format:" Text (pixel-info code text box, Appendix E.2, flat menu) -> `ScreenColorPickerOptions.Format` (default: "$HEX")
- Row "Format (Ctrl + click):" Text (pixel-info code text box) -> `ScreenColorPickerOptions.FormatCtrl` (default: "$r255, $g255, $b255")
- Row "Info text:" Text (pixel-info code text box) -> `ScreenColorPickerOptions.InfoText` (default: "#$HEX")
- Check "Show magnifier" -> `ScreenColorPickerOptions.ShowMagnifier` (default: true)

### 4.16 `tools-image-editor` Image editor — icon `AppIcons.Image`  (child of Tools; no override card of its own)

Card "General" (card disabled when Tools override off). Options `ToolsSettings.ImageEditorOptions.*`:
- Check "Remember window state" -> `RememberWindowState` (default: true)
- Check "Size window to fit image" -> `AutoSizeWindow` (default: false)
- Check "Show exit confirmation" -> `ShowExitConfirmation` (default: true)
- Check "Zoom to fit on open" -> `ZoomToFitOnOpen` (default: false)
- Check "Quick crop" -> `QuickCrop` (default: true)
- Check "Right-click deletes the shape under the cursor" -> `RightClickDeletesShape` (default: false)
- Check "Auto close editor on task" -> `AutoCloseEditorOnTask` (default: false)
- Check "Auto copy image to clipboard" -> `AutoCopyImageToClipboard` (default: false)
- Check "Show insert image dialog" -> `ShowInsertImageDialog` (default: true)
- Check "Auto-expand canvas when text or shapes go beyond the edge" -> `AutoExpandCanvas` (default: true)
- Row "Fill color for added canvas area:" ColorPickerDropdown (image-editor color picker control, MinWidth 130, left aligned) -> `CanvasFillColor` / `CanvasFillColorHex` (default: "#00000000" = transparent; stored as `#AARRGGBB`)
- Check "Show notifications" -> `ShowNotifications` (default: true)
- Check "Compact image editor toolbar" -> `CompactToolbar` (default: false)
- Button "Customize toolbar..." -> opens the Toolbar customization overlay (section 5.1) for the image editor toolbar, editing `ImageEditorOptions.ToolbarItems` (default: empty = default layout; reset restores `ToolbarCustomizationItemViewModel.CreateDefaultItems()`)
(Not shown: colors, thickness, fonts, background settings, recent files etc. which live in the same options object.)

### 4.17 `tools-mouse-highlighter` Mouse highlighter — icon `AppIcons.PointerClick`  (child of Tools; no override card of its own)

Card "Mouse highlighter" (card disabled when Tools override off) containing one embedded control (`MouseHighlighterSettingsControl`, 12 px spacing, rows are 2 columns `*,180` with 12 px gap — different from the 210 px task rows). Options `ToolsSettings.MouseHighlighterOptions.*`; every change validates the options (clamping to the ranges below) and calls `MouseHighlighterManager.RefreshOptions` live. Controls in order:
- Row "Highlight mode:" Combo (stretch) -> `Mode` (default: Ripple; options in order: `Circle highlight`, `Ripple`). Switching shows/hides the Circle and Ripple panels and the three crosshair checks (crosshair checks only visible in Ripple mode).
- Check+color row "Primary button color:" (CheckBox label on left, swatch button 28x20 on right in a 180 px column; button opens a flyout with a color view with alpha) -> `HighlightPrimaryClicks` (default: true) + `PrimaryColor` (default: ARGB 166,54,169,225); swatch button enabled only when the check is on
- Check "Show crosshairs on primary button release" -> `ShowPrimaryReleaseCrosshairs` (default: false); enabled only when `HighlightPrimaryClicks` on; visible only in Ripple mode
- Check+color row "Secondary button color:" -> `HighlightSecondaryClicks` (default: true) + `SecondaryColor` (default: ARGB 166,89,184,106)
- Check "Show crosshairs on secondary button release" -> `ShowSecondaryReleaseCrosshairs` (default: false); enabled only when secondary on; Ripple mode only
- Check+color row "Middle button color:" -> `HighlightMiddleClicks` (default: true) + `MiddleColor` (default: ARGB 166,242,193,78)
- Check "Show crosshairs on middle button release" -> `ShowMiddleReleaseCrosshairs` (default: false); enabled only when middle on; Ripple mode only
- Circle panel (visible only when mode = Circle):
  - Row "Always highlight color:" color swatch button (flyout color view with alpha) -> `AlwaysColor` (default: transparent 0,0,0,0)
  - Hint-like gray text "Use a transparent color to disable the persistent highlight."
  - Row "Radius (px):" Number -> `Radius` (default: 20; range 5..500; increment 1; format "0")
  - Row "Fade delay (ms):" Number -> `FadeDelay` (default: 500; range 0..10000; increment 10)
  - Row "Fade duration (ms):" Number -> `FadeDuration` (default: 250; range 0..10000; increment 10)
- Ripple panel (visible only when mode = Ripple):
  - Row "Ripple size (px):" Number -> `RippleSize` (default: 60; range 10..300; increment 1)
  - Row "Ripple intensity:" Number (format "0.00") -> `RippleIntensity` (double; default: 0.7; range 0.15..1.35; increment 0.05)
  - Row "Ripple duration (ms):" Number -> `RippleDuration` (default: 500; range 60..2000; increment 10)
  - Check "Follow cursor while a button is held" -> `FollowCursorWhileHeld` (default: true)
- Check "Automatically activate when ShareX starts" -> `AutoActivate` (default: false)
(Panel order inside the control: mode row, primary row, primary crosshair, secondary row, secondary crosshair, middle row, middle crosshair, circle panel, ripple panel, auto-activate check.)

### 4.18 `actions` Actions — icon `AppIcons.Zap`

- (hotkey only) Override card: Check "Override actions" -> `!UseDefaultActions`

Card "Actions" (card disabled when Actions override off). Bound to `ExternalPrograms` (default: empty list; on page build, missing well-known programs are auto-added, see section 1; each entry `ExternalProgram {IsActive, Name, Path, Args, OutputExtension, Extensions, HiddenWindow, DeleteInputFile}`):
- List (MinHeight 230, single selection, compact rows, 6 px gap) with row layout [CheckBox (tooltip `Enable action`) -> `IsActive`] [`Name`] [`— {Path}` in secondary color, ellipsis]. Clicking a row (or its checkbox) selects it.
- Button row: Button "Add..." (opens Action editor overlay empty; saved new action is appended and selected), Button "Edit..." (opens editor for the selected action; no-op when nothing selected), Button "Duplicate" (adds a copy of the selected action and selects it), Button "Remove" (removes selected)
- Hint "You can enable or disable actions from After capture tasks → Perform actions."

### 4.19 `watch-folders` Watch folders — icon `AppIcons.FolderSearch`  (NO override card; per-task settings, enabled always)

Card "Watch folders" (plain card, always enabled). On page build every existing folder is registered with `WatchFolderManager.AddWatchFolder(folder, taskSettings)`:
- Check "Watch folders and upload newly created files" -> `WatchFolderEnabled` (default: false); toggling updates the watcher state of every folder
- List (MinHeight 230; one row per `WatchFolderList` entry, text = `{FolderPath} — {Filter} — Include subfolders: {Yes|No}`; string format `TaskSettingsWindow_WatchFolderSummary`)
- Button row: Button "Add..." (opens Watch folder editor empty; on save the folder is registered with the manager, appended to `WatchFolderList` if not already there, row appended and selected), Button "Edit..." (opens editor for selected; on save the row text is refreshed and the watcher state updated), Button "Remove" (unregisters from the manager, removes from list and row)
- `WatchFolderList` default: empty. Each `WatchFolderSettings {FolderPath = null, Filter = null, IncludeSubdirectories = false, MoveFilesToScreenshotsFolder = false}`.

### 4.20 `advanced` Advanced — icon `AppIcons.Sliders`

- (hotkey only) Override card: Check "Override advanced settings" -> `!UseDefaultAdvancedSettings` (not added at all in default mode)

Categories are generated by reflection from the public read/write properties of `TaskSettingsAdvanced` (declaration order, `[Browsable(false)]` skipped), grouped by `[Category]` in first-appearance order; one card per category (all cards disabled when Advanced override off). Editors by type: bool -> Check with the setting title as its text (no colon); int -> Number (range -2147483648..2147483647, increment 1) in a Row; string -> Text in a Row; `List<string>` -> Text holding values joined by `", "` (parsed on edit: split on `,`, trimmed, empty dropped) in a Row. Row labels are `<title>:`. Property `[Description]` attributes are NOT displayed anywhere in this window (no tooltips) but are given below for reference. Defaults come from `[DefaultValue]` applied in the constructor.

Card "General" (category `General` -> title `General`):
- Check "Process images during file upload" -> `AdvancedSettings.ProcessImagesDuringFileUpload` (default: false) [desc: Allow after capture tasks for image files by loading them as bitmap when files are handled during file upload, clipboard file upload, drag && drop file upload, watch folder and other image file tasks.]
- Check "Process images during clipboard upload" -> `ProcessImagesDuringClipboardUpload` (default: false) [desc: Use after capture tasks for clipboard image uploads.]
- Check "Process images during extension upload" -> `ProcessImagesDuringExtensionUpload` (default: false) [desc: Use after capture tasks for browser extension image uploads.]
- Check "Use after capture tasks during file upload" -> `UseAfterCaptureTasksDuringFileUpload` (default: true) [desc: Allows file related after capture tasks ("Perform actions", "Copy file to clipboard" etc.) to be used when doing file upload.]
- Check "Save text tasks as files" -> `TextTaskSaveAsFile` (default: true) [desc: Save text as file for tasks such as clipboard text upload, drag and drop text upload, index folder etc.]
- Check "Automatically clear clipboard" -> `AutoClearClipboard` (default: false) [desc: If task contains upload job then this setting will clear clipboard when task start.]

Card "Capture" (category `Capture` -> title `Capture`):
- Check "Disable region capture annotations" -> `RegionCaptureDisableAnnotation` (default: false) [desc: Disable annotation support in region capture.]

Card "Upload" (category `Upload` -> title `Upload`):
- Row "Image extensions:" Text (comma separated list) -> `ImageExtensions` (default: jpg, jpeg, png, gif, bmp, ico, webp) [desc: Files with these file extensions will be uploaded using image uploader.]
- Row "Text extensions:" Text (comma separated list) -> `TextExtensions` (default: txt, log, nfo, c, cpp, cc, cxx, h, hpp, hxx, cs, vb, html, htm, xhtml, xht, xml, css, js, php, bat, java, lua, py, pl, cfg, ini, dart, go, gohtml) [desc: Files with these file extensions will be uploaded using text uploader.]
- Check "Copy URL before upload" -> `EarlyCopyURL` (default: false) [desc: Copy URL before start upload. Only works for FTP, FTPS, SFTP, Amazon S3, Google Cloud Storage and Azure Storage.]

Card "Upload text" (category `Upload text` -> title `Upload text`):
- Row "Text file extension:" Text -> `TextFileExtension` (default: "txt") [desc: File extension when saving text to the local hard disk.]
- Row "Text format:" Text -> `TextFormat` (default: "text") [desc: Text format e.g. csharp, cpp, etc.]
- Row "Custom text:" Text, multi-line (AcceptsReturn, wrap, MinHeight 80) -> `TextCustom` (default: "") [desc: Custom text input. Use %input for text input. Example you can create web page with your text in it.]
- Check "HTML encode custom text input" -> `TextCustomEncodeInput` (default: true) [desc: HTML encode custom text input.]

Card "After upload" (category `After upload` -> title `After upload`):
- Check "Force HTTPS for result URLs" -> `ResultForceHTTPS` (default: false) [desc: If result URL starts with "http://" then replace it with "https://".]
- Row "Clipboard content format:" Text with name-pattern code menu plus an extra first submenu `Upload result` (items listed in Appendix E.3) -> `ClipboardContentFormat` (default: "$result") [desc: Clipboard content format after uploading. Supported variables: $result, $url, $shorturl, $thumbnailurl, $deletionurl, $filepath, $filename, $filenamenoext, $folderpath, $foldername, $uploadtime and other variables such as %y-%mo-%d etc.]
- Row "Notification content format:" Text with the same code menu -> `BalloonTipContentFormat` (default: "$result") [desc: Balloon tip content format after uploading. Supported variables: (same list)]
- Row "Open URL format:" Text with the same code menu -> `OpenURLFormat` (default: "$result") [desc: After upload task "Open URL" format. Supported variables: (same list)]
- Row "Automatic URL shortening length:" Number -> `AutoShortenURLLength` (default: 0) [desc: Automatically shorten URL if the URL is longer than the specified number of characters. 0 means automatic URL shortening is not active.]
- Check "Automatically close after-upload window" -> `AutoCloseAfterUploadForm` (default: false) [desc: After upload form will be automatically closed after 60 seconds.]

Card "Name pattern" (category `Name pattern` -> title `Name pattern`):
- Row "Maximum name pattern length:" Number -> `NamePatternMaxLength` (default: 100) [desc: Maximum name pattern length for file name.]
- Row "Maximum name pattern title length:" Number -> `NamePatternMaxTitleLength` (default: 50) [desc: Maximum name pattern title (%t) length for file name.]

## 5. Overlay dialogs (shown inside the Task settings window, z-index 100, dimmed backdrop `ShareX.Brush.Overlay.Modal`, centered; backdrop click or Escape cancels)

### 5.1 Toolbar customization overlay

Opened by "Customize toolbar..." on Region capture and Image editor. `ShowToolbarEditor` creates a `ToolbarCustomizationDialogView` (shared component from `ShareX.ImageEditor`, also used inside the image editor) as the content of the overlay (`ToolbarEditor` ContentControl centered in the dimmed overlay; no additional window chrome). The dialog is its own border: width 720 (follows the host's available width), max height 640, radius 4, 1 px border, drop shadow `0 4 10 0 #40000000`. Callbacks: OK -> `saved(items.Select(item.ToOptions()))` then the overlay is hidden; Cancel, Escape or backdrop click -> overlay hidden without saving. A fresh view model is created on every open from clones of the source items.

Data sources:
- Image editor: `ToolbarCustomizationItemViewModel.CreateFromOptions(ImageEditorOptions.ToolbarItems)`; empty/null saved list = default items; saved items missing from options are re-inserted after their default predecessor. Reset = `ToolbarCustomizationItemViewModel.CreateDefaultItems()`. Saves into `ToolsSettings.ImageEditorOptions.ToolbarItems`.
- Region capture: `RegionCaptureToolbar.CreateItems(RegionCaptureOptions.ToolbarItems)`. Reset = `RegionCaptureToolbar.CreateItems()` (defaults). Saves into `CaptureSettings.RegionCaptureOptions.ToolbarItems`.
- Saved item option fields (`ImageEditorToolbarItemOptions`): Id, IsVisible, Hotkey, SecondaryHotkey, BeginGroup, SpacerWidth, HideSpacerLine.

Items offered (item Id | English name | default primary / secondary hotkey | visibility editable | starts a group by default). Hotkey-editable = yes for all unless noted. Icons come from `ImageEditorIcons`/`EditorIcons` (editor icon keys `ToolSelect`, `ToolRectangle`, ... `FileMenu`, `PanelBackground`, `PanelEffects`, `ToolCanvasSize`), not from `AppIcons`.

Image editor toolbar (25 items, in this order):
1. `File` | `File` | none / none | NOT removable (always on the toolbar; shown with a small chevron-down) | no
2. `Select` | `Select` | V / - | yes | begins group
3. `Rectangle` | `Rectangle` | R / NumPad1
4. `Ellipse` | `Ellipse` | E / NumPad2
5. `Line` | `Line` | L / NumPad4
6. `Arrow` | `Arrow` | A / NumPad5
7. `Freehand` | `Freehand` | F / NumPad3
8. `Text` | `Text` | T / NumPad6
9. `SpeechBalloon` | `Speech Balloon` | O / -
10. `Step` | `Step` | N / NumPad7
11. `Image` | `Image` | I / -
12. `Clone` | `Clone` | D / -
13. `Emoji` | `Emoji` | J / -
14. `Cursor` | `Cursor` | K / -
15. `Highlight` | `Highlight` | H / -
16. `SmartEraser` | `Smart Eraser` | W / -
17. `Blur` | `Blur` | B / NumPad8
18. `Pixelate` | `Pixelate` | P / NumPad9
19. `Magnify` | `Magnify` | M / -
20. `Spotlight` | `Spotlight` | S / -
21. `Crop` | `Crop` | C / - | begins group
22. `CutOut` | `Cut Out` | U / -
23. `CanvasSize` | `Canvas size` | X / -
24. `Background` | `Background` | none / -
25. `ImageEffects` | `Image Effects` | none / -
(25 definitions in total; all except `File` can be hidden. All are visible by default.)

Region capture toolbar (22 items): host items first, then the editor tools without Crop and CutOut, and without File, CanvasSize, Background and ImageEffects (those are filtered out):
1. `RegionRectangle` | `Rectangle region` | Tab / NumPad0 | visible by default
2. `RegionEllipse` | `Ellipse region` | none | HIDDEN by default
3. `RegionFreehand` | `Freehand region` | none | HIDDEN by default
4. then the tools Select, Rectangle, Ellipse, Line, Arrow, Freehand, Text, Speech Balloon, Step, Image, Clone, Emoji, Cursor, Highlight, Smart Eraser, Blur, Pixelate, Magnify, Spotlight (19 tools, hotkeys/groups as in the table above; `Select` begins a group).

Dialog layout (top to bottom):
- Header bar (toolbar background, 1 px bottom border, padding 14,8): left text `Customize Toolbar` (15 px); right Button `Reset toolbar to default` (height 32, padding 10,0) -> `ResetCommand`: replaces items with the defaults, selects the first visible item, revalidates.
- Scrollable body (margin 14, spacing 10):
  - Caption text: `Drag items onto the toolbar to show them, or off it to hide them. Drag a spacer between items to split them into groups.`
  - Toolbar drop area (MinHeight 50, padding 4, toolbar background): a mock of the toolbar as a single horizontal row of slot buttons (1 px spacing, scaled down uniformly with a Viewbox if wider than the dialog). Each slot button shows the item icon (20 px; the `File` item also shows a 10 px chevron-down) or, for a spacer, a vertical line (or a dashed line when the spacer has no line) of its width plus a grip; tooltip = item name or `Spacer. Drag its right edge to change its width.`; selected slot highlighted. Click selects an item (shows the item panel) or selects a spacer (shows the spacer panel). Drag items/spacers within the area to reorder, onto it to show, off it (onto the palette) to hide; drag the right edge of a spacer to resize it; the drop position is shown by a 3 px accent insertion bar and a 40x40 ghost follows the pointer. Keyboard on a focused slot: Delete removes it from the toolbar (items that cannot be removed, i.e. `File`, ignore it), Ctrl+Left/Ctrl+Right moves the focused item, Shift+Left/Shift+Right changes the focused spacer's width by 4; Escape cancels a drag/resize in progress.
  - Caption `Available items`
  - Palette drop area (MinHeight 82, padding 4, main background): wrap panel of 4 px spaced tiles: first a `Spacer` tile (solid line) and a `Blank spacer` tile (dashed, no line) which are dragged onto the toolbar to create spacers, then one tile per hidden item (icon over a 12 px two-line centered name, tooltip = name; double-click appends the item to the end of the toolbar). When no item is hidden a caption `Every item is on the toolbar.` appears. Dropping a toolbar item here hides it.
- Item panel (only when an item is selected; 1 px top border, padding 14,10): left: item icon (20 px) + item name (ellipsis); right: caption `Primary` + read-only centered TextBox (width 100) showing the primary hotkey, caption `Secondary` + read-only TextBox (width 100) showing the secondary hotkey; both enabled only when the item's hotkey is editable; tooltip on both `Click and press a shortcut. Backspace or Delete clears it.`. Focus the box and press a key combination to set it (stored as formatted text such as `R`, `Ctrl+R`, `Ctrl+Shift+R`); Backspace/Delete clears; pure modifier presses are ignored.
- Spacer panel (only when a spacer is selected; same chrome): left: spacer glyph (line or dashed) + `Spacer` or `Blank spacer`; right: caption `Spacer width` + NumericUpDown (width 116, min 0, max 96, increment 4, format `0`, clipped to range, tooltip `Spacer width`) bound to the spacer width (the width is stored on the item after the spacer; neighboring spacers merge into the widest, with a line if either has one; a trailing spacer with no item after it is dropped).
- Footer (toolbar background, 1 px top border, padding 10): left: validation message (hidden when empty; red `TaskMode.Cancel.Border` color; wrapped) showing either `Invalid hotkey for {0}. Use formats like R, Ctrl+R, or Ctrl+Shift+R.` or `{0} and {1} use the same hotkey ({2}).`; right: Button `OK` (padding 20,0; disabled while a validation message is shown; normalizes hotkeys then saves) and Button `Cancel` (padding 20,0).

### 5.2 Action editor overlay (from Actions page Add.../Edit...)

Panel: width 640, max height 590, padding 16, radius 8, 1 px border. Rows: header, scrollable body, footer (12 px spacing).
- Header: icon `AppIcons.Zap` (21 px accent); title text `Add action` (new) or `Edit action` (existing), 19 px SemiBold; subtitle Hint `Run an external program as part of a capture workflow.`; right-aligned icon-button `AppIcons.Close` -> `app.close.svg` (16 px) tooltip `Close` = cancel.
- Label "Name" + TextBox -> `ExternalProgram.Name` (default: "")
- Label "File path" + [TextBox + 32x32 icon button `AppIcons.Folder` -> `app.folder.svg` (15 px, tooltip `Browse...`) opening a file picker titled `Choose program`, all files] -> `Path` (default: "")
- Label "Arguments" + TextBox -> `Args` (default for a new action: `"$input"` (with quotes)) with a right-click context menu: `$input — File path`, `$output — File path with output file name extension` (inserts the token replacing the selection); Hint `Right-click to insert an input or output file token.`
- Label "Output file name extension (empty uses the same file name)" + TextBox -> `OutputExtension` (default: "")
- Label "Extension filter (example: jpg png mp4)" + TextBox -> `Extensions` (default: "")
- Horizontal (18 px gap): Check "Hidden window" -> `HiddenWindow` (default: false); Check "Delete input file" -> `DeleteInputFile` (default: false), enabled only when the output extension TextBox is non-empty
- Error TextBlock (hidden by default, `TaskMode.Cancel.Border` color, wrapped): shows `Name can't be empty.` (focus + select Name box) or `File path can't be empty.` (focus + select File path box) on Save; hidden again after picking a file
- Footer right-aligned: Button "Save" (MinWidth 84; validates name then path, applies to the action, new actions get `IsActive=true`, closes, calls back), Button "Cancel" (MinWidth 84)
- On open: focus + select-all in Name box.

### 5.3 Notification buttons editor overlay (from Notifications "Configure...")

Panel: width 600, height 520, padding 16, radius 8.
- Header: icon `AppIcons.Bell` (21 px accent); title `Notification buttons`; subtitle Hint `Choose the actions shown at the bottom of after-capture notifications.`
- Toolbar row (6 px gap): Button [icon `AppIcons.Plus` + `Add...`] (opens a popup of all ToastClickAction values not already in the list, each with its default icon; disabled when all 12 are already used), Button [icon `AppIcons.Trash` + `Remove`] (enabled when a row is selected), icon-button `AppIcons.ChevronUp` tooltip `Move up` (32x32; enabled when selected index > 0), icon-button `AppIcons.ChevronDown` tooltip `Move down` (32x32; enabled when selected row is not last)
- List (single selection, settings-list + action-list styling): row = accent icon (16 px, 26 px column) + action name (localized ToastClickAction names listed in 4.3). Empty state centered Hint `No buttons configured. The notification toolbar will be hidden.`
- Default icons per action: CloseNotification `AppIcons.Close`, AnnotateImage `AppIcons.Annotate`, CopyImageToClipboard `AppIcons.Copy`, CopyFile `AppIcons.Files`, CopyFilePath `AppIcons.Clipboard`, CopyUrl `AppIcons.Link`, OpenFile `AppIcons.ExternalLink`, OpenFolder `AppIcons.FolderOpen`, OpenUrl `AppIcons.ExternalLink`, Upload `AppIcons.Upload`, PinToScreen `AppIcons.Pin`, DeleteFile `AppIcons.Trash`.
- Footer right-aligned: Button "Save" (MinWidth 84, height 36; saves clones of the list to `GeneralSettings.ToastWindowButtons`), Button "Cancel" (MinWidth 84, height 36)
- Data: `NotificationActionButton {Action, Label=null, Icon=null, DismissNotification=true}`; on open, duplicates and undefined actions are dropped (each action can appear once); buttons are cloned; the first row is selected.

### 5.4 Watch folder editor overlay (from Watch folders Add.../Edit...)

Panel: width 600, max height 480, padding 16, radius 8.
- Header: icon `AppIcons.FolderSearch` (21 px accent); title `Add watch folder` (new) or `Edit watch folder`; subtitle Hint `Upload files when they are created in this folder.`
- Label "Folder path" + [TextBox + 32x32 icon button `AppIcons.Folder` (tooltip `Browse...`) opening a folder picker titled `Choose watch folder`] -> `WatchFolderSettings.FolderPath`
- Label "Filter" + TextBox -> `Filter`; Hint `Example: *.png`
- Check "Include subdirectories" -> `IncludeSubdirectories` (default false)
- Check "Move file to screenshots folder" -> `MoveFilesToScreenshotsFolder` (default false)
- Footer right-aligned: Button "Save" (MinWidth 84; no validation), Button "Cancel" (MinWidth 84)
- On open: focus + select-all in the Folder path box.

## 6. Shared control behaviors

- Name-pattern / code text boxes (`CodeMenuText`): a TextBox with an attached context menu (placement right-edge aligned, top) that opens automatically on gaining focus and on pointer release (only one such menu open at a time; opening another closes the previous one). Menu items: header `"{prefix}{code} - {description}"`; clicking inserts `"{prefix}{code}"` at the selection start (selection is not removed), moves the caret after it, refocuses the box. With categories (name-pattern boxes) items are grouped in submenus by category; entries without a category are root items. Without categories (pixel-info boxes) the menu is flat. See Appendix E for the entries.
- Number boxes: NumericUpDown with spin buttons, min/max/increment as given, `Value` committed to the setting on change (null counts as 0).
- All Check/Text/Number controls write to the settings object immediately; there is no apply step. (Exception: overlay editors apply on Save.)
- ComboBox for enums shows the localized English names in enum declaration order unless a list is given explicitly.
- Disabled controls remain visible; disabled cards remain visible (dimmed) rather than hidden.

## 7. Counts and what this spec does not expand

- Pages: 20 nav pages (19 in default-settings mode; the `task` page is hotkey-only). 9 top-level nav items in hotkey mode (8 in default mode), 11 child items.
- Controls: counted by LEAF control (Check, Number, Combo, Text, Button, List, Menu-button, Hint text lines; containers such as cards, panels and rows are not counted; multi-control lines such as the X/Y/Width/Height grid, the check-plus-color rows and the custom sound rows are counted per control): about 237 on the 20 pages (including the 7 override checkboxes) plus about 33 in the four overlay dialogs (Toolbar customization 8, Action editor 11, Notification buttons 7, Watch folder 7), about 270 in total. Popup-menu entries listed in the appendices are not included in that number.
- Not expanded (out of the task settings window itself, or runtime-dependent):
  - `FFmpegOptionsWindow` (opened by "Screen recording options...") and its `ScreenRecordingOptions`/`FFmpegOptions` contents.
  - The image effects preset window (opened by "Image effects configuration...").
  - `ColorPickerDropdown` internals (Image editor "Fill color for added canvas area:") and the Avalonia `ColorView` flyout of the mouse highlighter color buttons.
  - Exact .NET culture sort order of the Uploader filters service combo (Appendix F is case-insensitive alphabetical).
  - Item text of the FTP-account and custom-uploader combos on the Task page (comes from `FTPAccount.ToString()` / custom uploader `ToString()` in `UploadersConfig`, runtime data).
  - The runtime lists of monitors, audio devices, cameras and time zones (shown as runtime queries).
  - Exact NumericUpDown number formatting for the page builder's `Number` (no `FormatString` set; default control formatting), compact-density resource values beyond those quoted.

## Appendix A. Task menu (HotkeyType) — `Task:` menu-button popup on the Task page

Popup menu (below the button): first the radio item `None` with icon `AppIcons.CircleDashed` -> `app.circle-dashed.svg`; then one submenu per category (only categories with a non-blank localized name, in order of first appearance), each holding radio items (accent icon 16 px + English name; check mark on the current one). Icon via `TaskHelpers.FindMenuIcon`. Order inside a category = enum declaration order (note `Animated GIF trimmer` is declared last but belongs to the Tools category, so it is the last Tools item).

- `None` ("None") — `AppIcons.CircleDashed` -> `app.circle-dashed.svg`
- Category `Upload` (9 items)
  - `FileUpload` "Upload file" — `AppIcons.FileUpload` -> `app.file-upload.svg`
  - `FolderUpload` "Upload folder" — `AppIcons.FolderUpload` -> `app.folder-upload.svg`
  - `ClipboardUpload` "Upload from clipboard" — `AppIcons.UploadClipboard` -> `app.upload-clipboard.svg`
  - `ClipboardUploadWithContentViewer` "Upload from clipboard with content viewer" — `AppIcons.ClipboardViewer` -> `app.clipboard-viewer.svg`
  - `UploadText` "Upload text" — `AppIcons.FileText` -> `app.file-text.svg`
  - `UploadURL` "Upload from URL" — `AppIcons.Link` -> `app.link.svg`
  - `DragDropUpload` "Drag and drop upload" — `AppIcons.DragDropUpload` -> `app.drag-drop-upload.svg`
  - `ShortenURL` "Shorten URL" — `AppIcons.ShortLink` -> `app.short-link.svg`
  - `StopUploads` "Stop all active uploads" — `AppIcons.CircleStop` -> `app.circle-stop.svg`
- Category `Screen capture` (12 items)
  - `PrintScreen` "Capture entire screen" — `AppIcons.Fullscreen` -> `app.fullscreen.svg`
  - `ActiveWindow` "Capture active window" — `AppIcons.Window` -> `app.window.svg`
  - `CustomWindow` "Capture pre configured window" — `AppIcons.Window` -> `app.window.svg`
  - `ActiveMonitor` "Capture active monitor" — `AppIcons.Monitor` -> `app.monitor.svg`
  - `RectangleRegion` "Capture region" — `AppIcons.Region` -> `app.region.svg`
  - `RectangleTransparent` "Capture region (Transparent)" — `AppIcons.RegionTransparent` -> `app.region-transparent.svg`
  - `CustomRegion` "Capture pre configured region" — `AppIcons.Crop` -> `app.crop.svg`
  - `LastRegion` "Capture last region" — `AppIcons.LastRegion` -> `app.last-region.svg`
  - `ScrollingCapture` "Start/Stop scrolling capture" — `AppIcons.ScrollingCapture` -> `app.scrolling-capture.svg`
  - `AutoCapture` "Auto capture" — `AppIcons.AutoCapture` -> `app.auto-capture.svg`
  - `StartAutoCapture` "Start auto capture using last region" — `AppIcons.CirclePlay` -> `app.circle-play.svg`
  - `StopAutoCapture` "Stop auto capture" — `AppIcons.TimerOff` -> `app.timer-off.svg`
- Category `Screen record` (11 items)
  - `ScreenRecorder` "Start/Stop screen recording" — `AppIcons.ScreenRecording` -> `app.screen-recording.svg`
  - `ScreenRecorderActiveWindow` "Start/Stop screen recording using active window region" — `AppIcons.Window` -> `app.window.svg`
  - `ScreenRecorderCustomRegion` "Start/Stop screen recording using pre configured region" — `AppIcons.Crop` -> `app.crop.svg`
  - `StartScreenRecorder` "Start/Stop screen recording using last region" — `AppIcons.CirclePlay` -> `app.circle-play.svg`
  - `ScreenRecorderGIF` "Start/Stop screen recording (GIF)" — `AppIcons.Film` -> `app.film.svg`
  - `ScreenRecorderGIFActiveWindow` "Start/Stop screen recording (GIF) using active window region" — `AppIcons.Film` -> `app.film.svg`
  - `ScreenRecorderGIFCustomRegion` "Start/Stop screen recording (GIF) using pre configured region" — `AppIcons.Crop` -> `app.crop.svg`
  - `StartScreenRecorderGIF` "Start/Stop screen recording (GIF) using last region" — `AppIcons.CirclePlay` -> `app.circle-play.svg`
  - `StopScreenRecording` "Stop screen recording" — `AppIcons.CircleStop` -> `app.circle-stop.svg`
  - `PauseScreenRecording` "Pause screen recording" — `AppIcons.CirclePause` -> `app.circle-pause.svg`
  - `AbortScreenRecording` "Abort screen recording" — `AppIcons.CircleX` -> `app.circle-x.svg`
- Category `Tools` (45 items)
  - `ColorPicker` "Color picker" — `AppIcons.Palette` -> `app.palette.svg`
  - `ScreenColorPicker` "Screen color picker" — `AppIcons.ScreenColorPicker` -> `app.screen-color-picker.svg`
  - `Ruler` "Measure" — `AppIcons.Measure` -> `app.measure.svg`
  - `ClassicRuler` "Ruler" — `AppIcons.Ruler` -> `app.ruler.svg`
  - `MouseHighlighter` "Toggle mouse highlighter" — `AppIcons.MouseHighlighter` -> `app.mouse-highlighter.svg`
  - `PinToScreen` "Pin to screen" — `AppIcons.Pin` -> `app.pin.svg`
  - `PinToScreenFromScreen` "Pin to screen (From screen)" — `AppIcons.PictureInPicture` -> `app.picture-in-picture.svg`
  - `PinToScreenFromClipboard` "Pin to screen (From clipboard)" — `AppIcons.Clipboard` -> `app.clipboard.svg`
  - `PinToScreenFromFile` "Pin to screen (From file)" — `AppIcons.FileImage` -> `app.file-image.svg`
  - `PinToScreenCloseAll` "Pin to screen (Close all)" — `AppIcons.Unpin` -> `app.unpin.svg`
  - `ImageEditor` "Image editor" — `AppIcons.ImageEditor` -> `app.image-editor.svg`
  - `PhotoEditor` "Photo editor" — `AppIcons.Layers` -> `app.layers.svg`
  - `PixelEditor` "Pixel editor" — `AppIcons.PixelEditor` -> `app.pixel-editor.svg`
  - `ImageBeautifier` "Image beautifier" — `AppIcons.ImageBeautifier` -> `app.image-beautifier.svg`
  - `ImageEffects` "Image effects" — `AppIcons.MagicWand` -> `app.magic-wand.svg`
  - `ImageViewer` "Image viewer" — `AppIcons.Eye` -> `app.eye.svg`
  - `BackgroundRemover` "Background remover" — `AppIcons.BackgroundRemover` -> `app.background-remover.svg`
  - `ImageComparer` "Image comparer" — `AppIcons.ImageComparer` -> `app.image-comparer.svg`
  - `IconConverter` "Icon converter" — `AppIcons.IconConverter` -> `app.icon-converter.svg`
  - `ImageCombiner` "Image combiner" — `AppIcons.Combine` -> `app.combine.svg`
  - `ImageSplitter` "Image splitter" — `AppIcons.Split` -> `app.split.svg`
  - `ImageResizer` "Image resizer" — `AppIcons.Resize` -> `app.resize.svg`
  - `ImageConverter` "Image converter" — `AppIcons.ImageConverter` -> `app.image-converter.svg`
  - `ImageWatermark` "Image watermark" — `AppIcons.Stamp` -> `app.stamp.svg`
  - `ImageThumbnailer` "Image thumbnailer" — `AppIcons.ImageThumbnailer` -> `app.image-thumbnailer.svg`
  - `VideoConverter` "Video converter" — `AppIcons.VideoConverter` -> `app.video-converter.svg`
  - `VideoTrimmer` "Video trimmer" — `AppIcons.Scissors` -> `app.scissors.svg`
  - `VideoThumbnailer` "Video thumbnailer" — `AppIcons.Clapperboard` -> `app.clapperboard.svg`
  - `AnalyzeImage` "Analyze image" — `AppIcons.Robot` -> `app.robot.svg`
  - `OCR` "OCR" — `AppIcons.TextRecognition` -> `app.text-recognition.svg`
  - `QRCode` "QR code" — `AppIcons.QrCode` -> `app.qr-code.svg`
  - `QRCodeDecodeFromScreen` "QR code (Scan screen)" — `AppIcons.ScanEye` -> `app.scan-eye.svg`
  - `QRCodeScanRegion` "QR code (Scan region)" — `AppIcons.QrScan` -> `app.qr-scan.svg`
  - `HashCheck` "Hash checker" — `AppIcons.Hash` -> `app.hash.svg`
  - `Metadata` "Metadata" — `AppIcons.Tag` -> `app.tag.svg`
  - `StripMetadata` "Strip metadata" — `AppIcons.FileDelete` -> `app.file-delete.svg`
  - `IndexFolder` "Directory indexer" — `AppIcons.FolderTree` -> `app.folder-tree.svg`
  - `ClipboardViewer` "Clipboard viewer" — `AppIcons.ClipboardViewer` -> `app.clipboard-viewer.svg`
  - `BorderlessWindow` "Borderless window" — `AppIcons.BorderlessWindow` -> `app.borderless-window.svg`
  - `ActiveWindowBorderless` "Make active window borderless" — `AppIcons.BorderlessWindow` -> `app.borderless-window.svg`
  - `ActiveWindowTopMost` "Make active window top most" — `AppIcons.Pin` -> `app.pin.svg`
  - `InspectWindow` "Inspect window" — `AppIcons.InspectWindow` -> `app.inspect-window.svg`
  - `NetworkMonitor` "Network monitor" — `AppIcons.Activity` -> `app.activity.svg`
  - `MonitorTest` "Monitor test" — `AppIcons.MonitorTest` -> `app.monitor-test.svg`
  - `AnimatedGifTrimmer` "Animated GIF trimmer" — `AppIcons.ScissorsFrame` -> `app.scissors-frame.svg`
- Category `Other` (8 items)
  - `DisableHotkeys` "Disable/Enable hotkeys" — `AppIcons.KeyboardOff` -> `app.keyboard-off.svg`
  - `OpenMainWindow` "Open main window" — `AppIcons.Window` -> `app.window.svg`
  - `OpenScreenshotsFolder` "Open screenshots folder" — `AppIcons.ScreenshotsFolder` -> `app.screenshots-folder.svg`
  - `OpenHistory` "Open history window" — `AppIcons.History` -> `app.history.svg`
  - `OpenImageHistory` "Open image history window" — `AppIcons.ImageHistory` -> `app.image-history.svg`
  - `ToggleActionsToolbar` "Toggle actions toolbar" — `AppIcons.Toolbar` -> `app.toolbar.svg`
  - `ToggleTrayMenu` "Toggle tray menu" — `AppIcons.Menu` -> `app.menu.svg`
  - `ExitShareX` "Exit ShareX" — `AppIcons.Exit` -> `app.exit.svg`

## Appendix B. After capture tasks flag list (`AfterCaptureTasks`, enum order, `None` excluded; checkbox menu items)

- `ShowQuickTaskMenu` "Show quick task menu" — `AppIcons.Menu` -> `app.menu.svg`
- `ShowAfterCaptureWindow` "Show "After capture" window" — `AppIcons.Window` -> `app.window.svg`
- `BeautifyImage` "Beautify image" — `AppIcons.ImageBeautifier` -> `app.image-beautifier.svg`
- `AddImageEffects` "Add image effects" — `AppIcons.MagicWand` -> `app.magic-wand.svg`
- `AnnotateImage` "Open in image editor" — `AppIcons.ImageEditor` -> `app.image-editor.svg`
- `OpenInPhotoEditor` "Open in photo editor" — `AppIcons.Layers` -> `app.layers.svg`
- `CopyImageToClipboard` "Copy image to clipboard" — `AppIcons.ClipboardImage` -> `app.clipboard-image.svg`
- `PinToScreen` "Pin to screen" — `AppIcons.Pin` -> `app.pin.svg`
- `SendImageToPrinter` "Print image" — `AppIcons.Printer` -> `app.printer.svg`
- `SaveImageToFile` "Save image to file" — `AppIcons.Save` -> `app.save.svg`
- `SaveImageToFileWithDialog` "Save image to file as..." — `AppIcons.SaveAs` -> `app.save-as.svg`
- `SaveThumbnailImageToFile` "Save thumbnail image to file" — `AppIcons.ImageDownload` -> `app.image-download.svg`
- `PerformActions` "Perform actions" — `AppIcons.Terminal` -> `app.terminal.svg`
- `CopyFileToClipboard` "Copy file to clipboard" — `AppIcons.ClipboardCopy` -> `app.clipboard-copy.svg`
- `CopyFilePathToClipboard` "Copy file path to clipboard" — `AppIcons.ClipboardList` -> `app.clipboard-list.svg`
- `CopyFolderPathToClipboard` "Copy folder path to clipboard" — `AppIcons.FolderBookmark` -> `app.folder-bookmark.svg`
- `ShowInExplorer` "Show file in explorer" — `AppIcons.FolderOpen` -> `app.folder-open.svg`
- `AnalyzeImage` "Analyze image" — `AppIcons.Robot` -> `app.robot.svg`
- `ScanQRCode` "Scan QR code" — `AppIcons.QrCode` -> `app.qr-code.svg`
- `DoOCR` "Recognize text (OCR)" — `AppIcons.TextRecognition` -> `app.text-recognition.svg`
- `ShowBeforeUploadWindow` "Show "Before upload" window" — `AppIcons.Window` -> `app.window.svg`
- `UploadImageToHost` "Upload image to host" — `AppIcons.CloudUpload` -> `app.cloud-upload.svg`
- `DeleteFile` "Delete file locally" — `AppIcons.Trash` -> `app.trash.svg`

Button text when no flag set: `None` (no `AfterCaptureTasks_None` resource; falls back to the enum name). Default value: `CopyImageToClipboard | SaveImageToFile` shown as `Copy image to clipboard, Save image to file`.

## Appendix C. After upload tasks flag list (`AfterUploadTasks`, enum order, `None` excluded)

- `ShowAfterUploadWindow` "Show "After upload" window" — `AppIcons.Window` -> `app.window.svg`
- `UseURLShortener` "Shorten URL" — `AppIcons.ShortLink` -> `app.short-link.svg`
- `ShareURL` "Share URL" — `AppIcons.Share` -> `app.share.svg`
- `CopyURLToClipboard` "Copy URL to clipboard" — `AppIcons.ClipboardLink` -> `app.clipboard-link.svg`
- `OpenURL` "Open URL" — `AppIcons.ExternalLink` -> `app.external-link.svg`
- `ShowQRCode` "Show QR code window" — `AppIcons.QrCode` -> `app.qr-code.svg`

Button text when no flag set: `None`. Default: `CopyURLToClipboard` shown as `Copy URL to clipboard`.

## Appendix D. Destinations popup (`MainMenuBuilder.BuildDestinationsMenu(taskSettings)`)

The menu is built by `CreateDestinationMenuItem` in the page builder from `MainMenuEntry` data and uses ONLY these entry properties: `Header`, `IsChecked`, `ToggleType` (Radio -> radio menu item), `Icon`, `CreateChildren` and `ExecuteAsync`. Everything is evaluated once when the popup is opened (children are created eagerly, `Header` is a plain string built from the current selection at that moment, e.g. `Image uploader: Imgur`). Menu items use the compact style; each has an accent icon only if the entry has one (the five parents do, the radio items do not). The main-menu-only properties (`StaysOpenOnClick`, `BoldWhenChecked`, `AccentText`) are NOT applied in this window: the popup uses default menu behavior (it closes after a click and the checked item is shown by the radio mark only). Clicking an item runs its action (an `Action`-based `MainMenuEntry` populates `ExecuteAsync`, so every radio item does set the value). The check state is not refreshed in an open menu; reopening shows the new state. Parent entries have children but no action; the `File uploader` radio item in the image/text submenu has both children and an action (clicking it selects `FileUploader`; its child submenu then sets both the file destination and `FileUploader`). Display names come from the HelpersLib resources/`[Description]` (so the URL sharing list shows `Google Lens` and `Bing visual search`).

- Submenu `Image uploader: {0}` — `AppIcons.Image` -> `app.image.svg` — radio items for ImageDestination (default Imgur); `File uploader` item has a nested submenu of FileDestination (edits `ImageFileDestination`, default Dropbox; selecting from it also sets `ImageDestination=FileUploader`):
  - "Imgur", "ImageShack", "Flickr", "Photobucket", "Chevereto", "vgy.me", "Custom image uploader", "File uploader"
- Submenu `Text uploader: {0}` — `AppIcons.FileText` -> `app.file-text.svg` — radio items for TextDestination (default Pastebin); `File uploader` item has a nested submenu of FileDestination (edits `TextFileDestination`, default Dropbox; also sets `TextDestination=FileUploader`):
  - "Pastebin", "Paste2", "Slexy", "Paste.ee", "GitHub Gist", "uPaste", "Hastebin", "OneTimeSecret", "Pastie", "PrivateBin", "Custom text uploader", "File uploader"
- Submenu `File uploader: {0}` — `AppIcons.FileUpload` -> `app.file-upload.svg` — radio items for FileDestination (default Dropbox):
  - "Dropbox", "FTP", "OneDrive", "Google Drive", "puush", "Box", "MEGA", "Amazon S3", "Google Cloud Storage", "Azure Storage", "Backblaze B2", "ownCloud / Nextcloud", "Immich", "MediaFire", "Pushbullet", "SendSpace", "Hostr", "Lambda", "img.fish", "Pomf", "Uguu", "Seafile", "Streamable", "s-ul", "LobFile", "transfer.sh", "Plik", "YouTube", "Shared folder", "Email", "Custom file uploader"
- Submenu `URL shortener: {0}` — `AppIcons.ShortLink` -> `app.short-link.svg` — radio items for `URLShortenerDestination` (default BITLY / bit.ly):
  - "bit.ly", "is.gd", "v.gd", "tinyurl.com", "turl.ca", "yourls.org", "qr.net", "vurl.com", "2.gp", "Polr", "Firebase Dynamic Links", "Kutt", "Zero Width Shortener", "Custom URL shortener"
- Submenu `URL sharing service: {0}` — `AppIcons.Share` -> `app.share.svg` — radio items for `URLSharingServiceDestination` (default Email):
  - "Email", "Facebook", "Reddit", "Pinterest", "Tumblr", "LinkedIn", "StumbleUpon", "Delicious", "VK", "Pushbullet", "Google Lens", "Bing visual search", "Custom URL sharing service"

## Appendix E. Code-menu entries for name-pattern / pixel-info / action text boxes

### E.1 Name pattern entries (`CodeMenuEntryFilename`, prefix `%`; header text `%code - description`; grouped into submenus by category in first-appearance order, uncategorized last at the root)

- Submenu `Window`
  - `%t` - Title of window
  - `%pn` - Process name of window
- Submenu `Date and time`
  - `%y` - Year
  - `%yy` - Year (2 digits)
  - `%mo` - Month
  - `%mon` - Month name (Local language)
  - `%mon2` - Month name (English)
  - `%w` - Week name (Local language)
  - `%w2` - Week name (English)
  - `%wy` - Week of year
  - `%d` - Day
  - `%h` - Hour
  - `%mi` - Minute
  - `%s` - Second
  - `%ms` - Millisecond
  - `%pm` - AM/PM
  - `%unix` - Unix timestamp
- Submenu `Incremental`
  - `%i` - Auto increment number (0 pad left using {n})
  - `%ia` - Auto increment alphanumeric case-insensitive (0 pad left using {n})
  - `%iAa` - Auto increment alphanumeric case-sensitive (0 pad left using {n})
  - `%ib` - Auto increment by base {n} using alphanumeric (1 < n < 63)
  - `%ix` - Auto increment hexadecimal (0 pad left using {n})
- Submenu `Random`
  - `%rn` - Random number 0 to 9 (Repeat using {n})
  - `%ra` - Random alphanumeric char (Repeat using {n})
  - `%rna` - Random non ambiguous alphanumeric char (Repeat using {n})
  - `%rx` - Random hexadecimal char (Repeat using {n})
  - `%guid` - Random GUID
  - `%radjective` - Random adjective
  - `%ranimal` - Random animal
  - `%remoji` - Random emoji (Repeat using {n})
  - `%rf` - Random line from a file (Use {filepath} to determine the file)
- Submenu `Image`
  - `%width` - Image width
  - `%height` - Image height
- Submenu `Computer`
  - `%un` - User name
  - `%uln` - User login name
  - `%cn` - Computer name
- Root items
  - `%n` - New line

Per-text-box exclusions: capture/clipboard pattern removes `%n`, `%t`, `%pn` (so no `Window` submenu there); active-window pattern removes `%n`; the three After-upload format boxes keep everything and add a first submenu `Upload result` (E.3).

### E.2 Pixel info entries (`CodeMenuEntryPixelInfo`, prefix `$`; flat menu; header `$code - description`)

- `$r` - Red color (0-255)
- `$g` - Green color (0-255)
- `$b` - Blue color (0-255)
- `$r255` - Red color (0-255)
- `$g255` - Green color (0-255)
- `$b255` - Blue color (0-255)
- `$r1` - Red color (0-1). Specify decimal precision with {n}, defaults to 3.
- `$g1` - Green color (0-1). Specify decimal precision with {n}, defaults to 3.
- `$b1` - Blue color (0-1). Specify decimal precision with {n}, defaults to 3.
- `$hex` - Hex color value (Lowercase)
- `$rhex` - Red hex color value (00-ff)
- `$ghex` - Green hex color value (00-ff)
- `$bhex` - Blue hex color value (00-ff)
- `$HEX` - Hex color value (Uppercase)
- `$rHEX` - Red hex color value (00-FF)
- `$gHEX` - Green hex color value (00-FF)
- `$bHEX` - Blue hex color value (00-FF)
- `$c100` - Cyan color (0-100)
- `$m100` - Magenta color (0-100)
- `$y100` - Yellow color (0-100)
- `$k100` - Key color (0-100)
- `$name` - Color name
- `$x` - X position
- `$y` - Y position
- `$n` - New line

### E.3 Upload result submenu (After upload format boxes), header = the token itself

Submenu title `Upload result` (`ApplicationSettingsWindow_UploadResult`): `$result`, `$url`, `$shorturl`, `$thumbnailurl`, `$deletionurl`, `$filepath`, `$filename`, `$filenamenoext`, `$thumbnailfilename`, `$thumbnailfilenamenoext`, `$folderpath`, `$foldername`, `$uploadtime`.

### E.4 Action arguments entries (`CodeMenuEntryActions`, prefix `$`; menu on the Arguments box of the action editor, header `token — description`)

- `$input` — File path
- `$output` — File path with output file name extension

## Appendix F. Uploader filter combo: `UploaderFactory.AllGenericUploaderServices` ordered by `ServiceName`

Services (identifier = enum member name used in `UploaderFilter.Uploader`; display name = `ServiceName` from the UploadersLib resources, falling back to `[Description]`). Sorted with the default string ordering of `ServiceName`:

- "Amazon S3" (`AmazonS3`, FileDestination)
- "Azure Storage" (`AzureStorage`, FileDestination)
- "Backblaze B2" (`BackblazeB2`, FileDestination)
- "Box" (`Box`, FileDestination)
- "Chevereto" (`Chevereto`, ImageDestination)
- "Custom file uploader" (`CustomFileUploader`, FileDestination)
- "Custom image uploader" (`CustomImageUploader`, ImageDestination)
- "Custom text uploader" (`CustomTextUploader`, TextDestination)
- "Dropbox" (`Dropbox`, FileDestination)
- "Email" (`Email`, FileDestination)
- "Flickr" (`Flickr`, ImageDestination)
- "FTP" (`FTP`, FileDestination)
- "GitHub Gist" (`Gist`, TextDestination)
- "Google Cloud Storage" (`GoogleCloudStorage`, FileDestination)
- "Google Drive" (`GoogleDrive`, FileDestination)
- "Hastebin" (`Hastebin`, TextDestination)
- "Hostr" (`Localhostr`, FileDestination)
- "ImageShack" (`ImageShack`, ImageDestination)
- "img.fish" (`ImgFish`, FileDestination)
- "Imgur" (`Imgur`, ImageDestination)
- "Immich" (`Immich`, FileDestination)
- "Lambda" (`Lambda`, FileDestination)
- "LobFile" (`Lithiio`, FileDestination)
- "MediaFire" (`MediaFire`, FileDestination)
- "MEGA" (`Mega`, FileDestination)
- "OneDrive" (`OneDrive`, FileDestination)
- "OneTimeSecret" (`OneTimeSecret`, TextDestination)
- "ownCloud / Nextcloud" (`OwnCloud`, FileDestination)
- "Paste.ee" (`Paste_ee`, TextDestination)
- "Paste2" (`Paste2`, TextDestination)
- "Pastebin" (`Pastebin`, TextDestination)
- "Pastie" (`Pastie`, TextDestination)
- "Photobucket" (`Photobucket`, ImageDestination)
- "Plik" (`Plik`, FileDestination)
- "Pomf" (`Pomf`, FileDestination)
- "PrivateBin" (`PrivateBin`, TextDestination)
- "Pushbullet" (`Pushbullet`, FileDestination)
- "puush" (`Puush`, FileDestination)
- "s-ul" (`Sul`, FileDestination)
- "Seafile" (`Seafile`, FileDestination)
- "SendSpace" (`SendSpace`, FileDestination)
- "Shared folder" (`SharedFolder`, FileDestination)
- "Slexy" (`Slexy`, TextDestination)
- "Streamable" (`Streamable`, FileDestination)
- "transfer.sh" (`Transfersh`, FileDestination)
- "Uguu" (`Uguu`, FileDestination)
- "uPaste" (`Upaste`, TextDestination)
- "vgy.me" (`Vgyme`, ImageDestination)
- "YouTube" (`YouTube`, FileDestination)

Total 49 services. (Ordering is a culture-sensitive string sort in .NET; this list is case-insensitive alphabetical and may differ for punctuation such as `img.fish`, `s-ul`, `vgy.me`.)
