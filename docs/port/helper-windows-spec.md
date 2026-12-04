# ShareX 22.5 helper windows: 1:1 port spec

Helper windows and dialogs, specified for the Rust/egui rebuild: the image viewer, the generic dialogs (message box,
input box, output box, error window), the first-run start screen and the icon pack prompt, the Stats window, Display
diagnostics, and the colour picker window. It also covers the colour picker dropdown that the settings windows actually
use. Everything comes from the ShareX 22.5 Avalonia source in `reference/sharex`. Paths below are relative to that
folder.

Short names used in citations:

| Short | File |
|---|---|
| `IVW.axaml` / `IVW.cs` | `ShareX.HelpersLib/Presentation/ImageViewer/ImageViewerWindow.axaml` / `.axaml.cs` |
| `IVM` | `ShareX.HelpersLib/Presentation/ImageViewer/ImageViewerViewModel.cs` |
| `IVI` | `ShareX.HelpersLib/Presentation/ImageViewer/ImageViewerWindowIntegration.cs` |
| `AIP` | `ShareX.HelpersLib/Presentation/AnimatedImagePreview.cs` |
| `MB.axaml` / `MB.cs` | `ShareX.Avalonia/Controls/MessageBox.axaml` / `.axaml.cs` |
| `IBW.axaml` / `IBW.cs` / `IBI` | `ShareX.HelpersLib/Presentation/InputBox/InputBoxWindow.axaml` / `.axaml.cs` / `InputBoxWindowIntegration.cs` |
| `OBW.axaml` / `OBW.cs` / `OBI` | `ShareX.HelpersLib/Presentation/OutputBox/OutputBoxWindow.axaml` / `.axaml.cs` / `OutputBoxWindowIntegration.cs` |
| `EW.axaml` / `EW.cs` / `EWI` | `ShareX.HelpersLib/Presentation/Error/ErrorWindow.axaml` / `.axaml.cs` / `ErrorWindowIntegration.cs` |
| `SSW.axaml` / `SSW.cs` / `SSVM` | `ShareX/Presentation/StartScreen/StartScreenWindow.axaml` / `.axaml.cs` / `StartScreenViewModel.cs` |
| `IPP.axaml` / `IPP.cs` | `ShareX/Presentation/IconPackPrompt/IconPackPromptWindow.axaml` / `.axaml.cs` |
| `SW.axaml` / `SW.cs` | `ShareX.HistoryLib/Views/StatsWindow.axaml` / `.axaml.cs` |
| `SC` | `ShareX.HistoryLib/Views/StatsCharts.cs` (palette, formatting and the chart controls) |
| `HS` | `ShareX.HistoryLib/Models/HistoryStats.cs` |
| `DDW.axaml` / `DDW.cs` / `DDI` | `ShareX/Presentation/DisplayDiagnostics/DisplayDiagnosticsWindow.axaml` / `.axaml.cs` / `DisplayDiagnosticsWindowIntegration.cs` |
| `DDC` | `ShareX/Presentation/DisplayDiagnostics/DisplayDiagnosticsCollector.cs` |
| `MLV` | `ShareX/Presentation/DisplayDiagnostics/MonitorLayoutView.cs` |
| `CPW.axaml` / `CPW.cs` / `CPI` | `ShareX.HelpersLib/Presentation/ColorPicker/ColorPickerWindow.axaml` / `.axaml.cs` / `ColorPickerWindowIntegration.cs` |
| `ACP` | `ShareX.HelpersLib/Presentation/ColorPicker/AdvancedColorPickerControl.cs` |
| `CH` | `ShareX.HelpersLib/Helpers/ColorHelpers.cs` |
| `CPD.axaml` / `CPD.cs` | `ShareX.ImageEditor/Presentation/Controls/ColorPickerDropdown.axaml` / `.axaml.cs` |
| `CPP.axaml` / `CPP.cs` | `ShareX.ImageEditor/Presentation/Controls/ColorPickerPanel.axaml` / `.axaml.cs` |
| `TM` | `ShareX.Avalonia/Theming/ThemeManager.cs` |
| `CS` / `TS` / `ST` | `ShareX.Avalonia/Theming/ControlStyles.axaml` / `ToolStyles.axaml` / `ShareXTheme.axaml` |

English strings are quoted from the `Strings.resx` of the project that owns the key, cited by resource key. The image
viewer, input, output, error and colour picker windows use `ShareX.HelpersLib/Localization/Strings.resx`. The message box
uses `ShareX.Avalonia/Localization/Strings.resx`. The Stats window uses `ShareX.HistoryLib/Localization/Strings.resx`.
The start screen, icon pack prompt, Display diagnostics and menu labels use `ShareX/Localization/Strings.resx`. The colour
picker panel uses `ShareX.ImageEditor/Localization/Strings.resx`.

## 0. Shared conventions

Everything in `docs/port/small-windows-spec.md` section 0 applies here: units ([dip], [px], [ms]), the theme resource
table, the base control styles (SemiBold TextBlock default, Button height 40, TextBox and NumericUpDown min height 40,
and so on), the `TS` classes (`tool-panel`, `docked-top-toolbar`, `section-heading`, `row-label`) and `AppIcons.X` =
`app/<kebab>` drawn by `IconPresenter`. Every icon key named below was checked to exist as
`ShareX.Icons/Modern/app.<kebab>.svg`. This section only adds what is new for these windows.

### 0.1 More theme resources

| Resource | Dark | Light | Source |
|---|---|---|---|
| `ShareX.Brush.Background.Toolbar` | #222222 | #FDFDFD | `ST:31, 141` (dialog headers and footers here) |
| `ShareX.Brush.Control.Border` | #1F1F1F | #DBDBDF | `ST:36, 146` |
| `ShareX.Brush.Status.Success` | #79B58A | #4F8A63 | `ST:24, 134` |
| `ShareX.Brush.Status.Error` | #D07C7C | #B85F66 | `ST:25, 135` |
| `ShareX.Brush.Checkered.Small` | 8x8 tile, #272727 with #2E2E2E 4x4 squares | #FFFFFF with #EBEBEB | `ST:101-119, 211-229` (colour swatches) |

### 0.2 The `primary` button class (`CS:156-191`)

Used by the input box, output box, error window, start screen and icon pack prompt.

- Normal: background `ShareX.Brush.Accent` (gradient), border `Accent.Border`, text and icons `Accent.Foreground`.
- Hover: background `SystemAccentColorLight1`. Pressed: `SystemAccentColorDark1`. ThemeManager points both at the accent
  palette (`TM:471-482`): `FillLight1` is the accent fill moved 10 % toward white, `FillDark1` 10 % toward black, both
  limited so text stays readable (`ShareX.Avalonia/Theming/AccentPalette.cs:90, 93`).
- Disabled: `Control.Background`, opacity 0.35.
- Height stays 40 from the base Button style unless the window sets `Height` itself. A window style that only sets
  `MinHeight` does not change the height.

### 0.3 `Button.compact` differs per window

There is no shared `compact` class. Each window defines its own:

| Window | Setters | Effective height |
|---|---|---|
| Input box, Output box | MinWidth 96, MinHeight 32, Padding 14,5 (`IBW.axaml:18-22`, `OBW.axaml:13-17`) | 40 (base Height wins) |
| Error window | Height 36, MinHeight 36, MinWidth 104, Padding 12,5 (`EW.axaml:24-29`) | 36 |
| Display diagnostics | Height 34, Padding 10,4 (`DDW.axaml:16-19`) | 34 |

### 0.4 Theme per window

Every window here sets `RequestedThemeVariant = ThemeManager.GetCurrentTheme()` when it is built. Later theme changes
also reach it: `ThemeManager.SetTheme(theme, application)` runs on every theme option change (`TM:115-126, 127-145`)
and sets the variant of every open window (`TM:71-87`, loop at `TM:82-86`). The start screen and the icon pack prompt
also subscribe to `ThemeManager.ThemeChanged` and re-apply the variant themselves (`SSW.cs:66, 99-100`,
`IPP.cs:68, 131-132`). `small-windows-spec.md` 0.5 says History and the others do not follow later theme changes;
`TM:82-86` says they do.

### 0.5 Blocking dialogs

The message box, input box, output box, error window and the colour picker's `PickColor` all return to the caller only
after the window closes, but none of them is a true modal except the message box with an owner:

- On the UI thread: create the window, `Show()` it, then run a nested dispatcher loop (`DispatcherFrame` +
  `PushFrame`) until `Closed` fires (`MB.cs:124-134`, `IBI:45-56`, `OBI:41-47`, `EWI:45-52`, `CPI:68-78`).
- From another thread: post the same to the UI thread and block on a `TaskCompletionSource` (`MB.cs:137-150`,
  `IBI:58-62`, `OBI:49-52`, `EWI:54-57`, `CPI:81-86`).

Other windows stay usable while one of these is open. An egui port needs the equivalent: a pending dialog state that
the caller awaits, without blocking rendering.

## 1. Image viewer

Sources: `IVW.axaml`, `IVW.cs`, `IVM`, `IVI`, `AIP`, `ShareX.HelpersLib/Helpers/CaptureHelpers.cs:50-53`,
`ShareX.HelpersLib/Helpers/FileHelpers.cs:42, 155-170`.

### 1.1 When it opens

| Caller | Call | Image list |
|---|---|---|
| History and Image history, "Show image preview" / double-click / Open on an image item | `ShowImages(files, selectedIndex, owner)` (`TaskHelpers.cs:940-941, 957-958`) | up to 201 items of the **filtered** list: from `max(0, i-100)` to `start+201`, keeping only existing image files (`HistoryWindow.axaml.cs:1097-1115`, `ImageHistoryWindow.axaml.cs:983-1000`) |
| Main window thumbnail click, action `OpenImageViewer` | `ShowImage(images, index, this)` | every task thumbnail whose file exists and is an image (`MainWindow.axaml.cs:594-601, 1877-1880`) |
| `UploadInfoManager.ShowImagePreview()` (no caller found in 22.5) | `ShowImage(filePath)` | all images in the file's folder (`UploadInfoManager.cs:342-348`) |
| Tools menu `Image viewer...` (`MainMenuBuilder_ImageViewer`), hotkey `ImageViewer` without a file | `ShowImage()` | opens a file picker first (1.3) |
| Hotkey `ImageViewer` with a file path | `ShowImage(filePath)` | folder (`TaskHelpers.cs:275-283, 1769-1780`) |
| Previews in tools and after-capture windows (image effects, analyze image, clipboard viewer, image converter/resizer/watermark, QR code, remote storage browser, after capture, after upload, before upload, clipboard upload) | `ShowImage(byte[] data, displayName, owner)` or `ShowImage(SKBitmap)` | one encoded image, no navigation (`IVI:69-106`) |

"Image file" means extension `jpg, jpeg, png, gif, bmp, ico, webp`, case-insensitive (`FileHelpers.cs:42, 155-170`).
An `SKBitmap` is copied and encoded to PNG first (`IVI:83-106`). Byte arrays are cloned (`IVI:79`).

Every call makes a new window (`IVI:108-150`). There is no single-instance check. Two mechanisms interact when a second
viewer opens while one is showing:
- Activating the second viewer deactivates the first, which closes itself if it has an image (1.6).
- When a viewer with an owner closes, it posts "activate the owner and refocus its old focus element"
  (`IVI:117-127`). That can deactivate the second viewer, which then closes too.

The net effect (one viewer left, or none) was not tested at runtime; see section 9.

With an owner that is visible, the viewer is shown as an owned window. When it closes, the owner is activated and its
previously focused element refocused, posted at input priority (`IVI:117-130`).

### 1.2 Window (`IVW.axaml:12-19`, `IVW.cs:77-92`)

- Title `ShareX - Image viewer` (`ImageViewerWindow_Title`).
- `WindowState=FullScreen`, no decorations, not resizable, not maximizable, Topmost.
- Placed on the screen under the mouse cursor: position = that screen's bounds origin [px], manual startup location
  (`IVW.cs:84-86`, `CaptureHelpers.cs:50-53`). Full screen covers the whole monitor, taskbar included.
- Theme: current app theme (`IVW.cs:87`).
- Taskbar: Avalonia default (shown). Not set in code.

### 1.3 Opening without a file (`IVW.cs:53-57, 94-119`)

The parameterless window opens, then immediately shows a native open-file dialog: title `Open image`
(`ImageViewerWindow_Open_image`), single selection, filter "all images" (`FilePickerFileTypes.ImageAll`). While the
dialog is open, close-on-deactivate is off. If the user cancels or the file does not load, the viewer closes. Otherwise
the viewer loads the file's folder (1.4), then activates and focuses itself.

### 1.4 Loading and the image list (`IVM:104-181, 207-238`)

- **One file path** (`LoadFile`): fails if the file is missing or not an image. The list becomes every image file in the
  same folder, in `Directory.GetFiles` order (not sorted in code), and the index is the case-insensitive match of the
  path. If the folder cannot be read or the file is not found in it, the list is just that file.
- **List + index** (`LoadFiles`): drops missing and non-image entries, and maps the selected index into the filtered
  list. If the selected entry was dropped, the index is the original index clamped to the new list. Empty list = fail.
- **Encoded bytes** (`LoadEncodedImage`): decodes one image. The list is empty, so there is no navigation. The display
  name (if any) stands in for the file name in the status text.
- Loading a new image disposes the previous bitmap and resets zoom (`IVW.cs:83`, `IVM:230-238`).
- **Animated GIF and WebP** (`IVM:240-258`, `AIP:46-48, 74, 111-161`): after the still loads, the file is decoded as an
  animation if it has more than one frame. Frames play at full size, looping forever, each shown for its own delay; a
  delay under 20 ms plays as 100 ms. Each frame replaces the bitmap without resetting zoom. Playback stops when another
  image is shown or the window closes.
- A load failure is logged and ignored. If the first load failed, the window still opens, full screen and empty, with
  close-on-deactivate off (`IVW.cs:59-75` keep the load result in `_closeOnDeactivate`). Only a click or key (1.6, 1.7)
  closes it.

### 1.5 Layout (`IVW.axaml:21-66`)

One Grid, background `Background.Main`, with these layers:

1. **Image area.** Border filling the window, background `ShareX.Brush.Checkered` (30x30 tile), clips its content. The
   image is centered, `Stretch=Uniform`, `StretchDirection=DownOnly`: shrunk to fit the screen when bigger, shown at
   1:1 when smaller. Its render transform origin is the top-left (0,0). Mouse handlers sit on this Border only.
2. **Status pill.** `Border.tool-panel` with padding 10,7, margin 16, top center, visible only while an image is
   loaded. TextBlock Normal weight, 13, `Text.Secondary`. Text, joined by two spaces, `|`, two spaces (`IVM:260-281`):
   - `<index+1> / <count>`, only when the list has more than one image;
   - the file name (or display name), cut to its first 125 characters plus `...` if it is longer than 128;
   - `<width> × <height>` in pixels of the current bitmap (`×` is U+00D7).
   Example: `3 / 12  |  ShareX_abc.png  |  1920 × 1080`.
3. **Previous button.** 72 x 96, margin 20, left edge, vertically centered, not focusable, icon `AppIcons.ChevronLeft`
   at 38. Normal Button look (`Control.Background`, 1 [dip] `Border`, radius 4, hover `Control.Background.Hover`).
   Visible when `CanNavigateLeft`.
4. **Next button.** Same, right edge, `AppIcons.ChevronRight`, visible when `CanNavigateRight`.

Navigation rules (`IVM:98-102, 183-205`): `CanNavigate` = more than one image. `SupportWrap` exists but nothing sets it,
so it is always false: Previous shows when index > 0, Next when index < count-1, and navigating clamps at the ends.

### 1.6 Mouse (`IVW.cs:124-167, 190-196`)

| Input (on the image area) | Action |
|---|---|
| Left or right button **release** | close the viewer |
| Middle button release | reset zoom to 1:1 |
| Wheel up (delta > 0) | previous image, if `CanNavigateLeft` |
| Wheel down | next image, if `CanNavigateRight` |
| Ctrl + wheel | zoom by `1.2 ^ deltaY`, clamped to 0.1 .. 10, anchored at the pointer (the point under the pointer stays put). Ignored when no image is loaded. |
| Click on a nav button | navigate. Buttons swallow the click, so it does not close the viewer. |
| Click on the status pill | nothing (it is not part of the image area) |
| Window deactivated | close, but only once an image has loaded (`_closeOnDeactivate`) |

There is no drag-to-pan. Zoom math, with the current matrix `M` (uniform scale `M11`, offset `M31, M32`) and the
pointer `p` in the image's own coordinates (`IVW.cs:144-150`):
`zoom = clamp(M11 * 1.2^dy, 0.1, 10)`, new offset `x = M31 + p.x * (M11 - zoom)`, `y = M32 + p.y * (M22 - zoom)`.

### 1.7 Keyboard (`IVW.cs:169-188`)

| Key | Action |
|---|---|
| Left | previous image (no-op at the first) |
| Right | next image |
| Escape, Enter, Space | close |

### 1.8 Settings

None. The viewer reads and writes no settings.

## 2. Generic dialogs

### 2.1 Message box (`MB.axaml`, `MB.cs`)

`ShareX.AvaloniaUI.MessageBox.Show(...)` replaces the WinForms message box. 49 call sites.

**API and results** (`MB.cs:41-117`). Overloads take text, caption, buttons, icon, default button, an optional owner,
and one overload adds a checkbox (text plus `out bool checked`). Results: `None, OK, Cancel, Abort, Retry, Ignore, Yes,
No, TryAgain, Continue`. Icon aliases: `Hand` and `Stop` = `Error`, `Exclamation` = `Warning`, `Asterisk` =
`Information`.

**Owner and modality** (`MB.cs:153-182`). The owner is the one passed in, or else the last open window that is visible,
active and not a message box. With a visible owner: modal `ShowDialog(owner)`, centered on the owner. Without one:
centered on screen, Topmost, non-modal `Show()`. Either way the call blocks until closed (0.5).

**Window** (`MB.axaml:4-12`). Width 480, min 360, max 720, height sizes to content, not resizable, not in the taskbar,
background `Background.Main`. Title = the caption as given, empty if null; no `ShareX - ` prefix (`MB.cs:201`). Theme:
current (`MB.cs:199`).

**Layout** (`MB.axaml:14-62`), rows `Auto,Auto`:

- **Body.** ScrollViewer, max height 420, vertical scroll bar auto, no horizontal scroll. Inside, a Grid with margin
  22,22,22,20, columns `Auto,*`, column spacing 16:
  - Icon box: 48 x 48, radius 8, background `Background.Panel`, top aligned. Icon 24, centered. Hidden for `None`.
  - Message: SelectableTextBlock, font `ShareX.FontFamily.Default`, 14, foreground `Text`, wraps, vertically centered.
    Text can be selected and copied. Selection fill `Accent.Start` with `Accent.Foreground` text (`CS:572-575`).
- **Footer.** Border, padding 14,12, background `Background.Toolbar`, 1 [dip] top border `Border`. Grid `*,Auto`,
  spacing 12:
  - Checkbox (left): hidden unless checkbox text is given; margin left 8, Normal weight, foreground `Text`.
  - Buttons (right): horizontal, spacing 8.

**Icons** (`MB.cs:187-188, 246-274`):

| Icon | Key | Colour |
|---|---|---|
| Error | `AppIcons.CircleX` | #EF4444 (fixed) |
| Question | `AppIcons.Help` | `Accent.Icon` |
| Warning | `AppIcons.Warning` | #F59E0B (fixed) |
| Information | `AppIcons.Info` | `Accent.Icon` |

**Buttons** (`MB.cs:212-241, 289-333`). Each button: min width 88, height 36, text from `ShareX.Avalonia` strings. The
default button (index = `min(defaultButton, count-1)`) gets `IsDefault` and class `active` (accent fill) and is focused
when the window opens. The button whose result equals the "cancel result" gets `IsCancel`.

| Set | Buttons, left to right | Cancel result (Escape, X) |
|---|---|---|
| OK | `OK` | OK |
| OKCancel | `OK`, `Cancel` | Cancel |
| AbortRetryIgnore | `Abort`, `Retry`, `Ignore` | none |
| YesNoCancel | `Yes`, `No`, `Cancel` | Cancel |
| YesNo | `Yes`, `No` | none |
| RetryCancel | `Retry`, `Cancel` | Cancel |
| CancelTryContinue | `Cancel`, `Try again`, `Continue` | Cancel |

Keys: `MessageBox_OK`, `_Cancel`, `_Abort`, `_Retry`, `_Ignore`, `_Yes`, `_No`, `_Try_again` = "Try again",
`_Continue`.

**Keyboard.** Enter presses the default button. Escape presses the cancel button, if any. Alt + the first letter or
digit of a button's text presses it (access key; underscores in the text are escaped first, `MB.cs:276-287`). The
checkbox text gets the same access key.

**Closing** (`MB.cs:335-356`). A button sets its result and closes. Closing any other way (X, Alt+F4) uses the cancel
result; for YesNo and AbortRetryIgnore there is none, so the close is refused and the window stays open.

**Settings.** None.

### 2.2 Input box (`IBW.axaml`, `IBW.cs`, `IBI`)

**When.** `InputBoxWindowIntegration.Show(title, inputText, okText, cancelText)`, which returns the text or null. Four
callers: Remote storage browser new folder and rename (`RemoteStorageBrowserWindow.axaml.cs:166, 228`), the custom
uploader `inputbox` function (`CustomUploaderFunctionInputBox.cs:54`) and an account code prompt
(`DestinationSettingsAccounts.cs:138`).

**Window** (`IBW.axaml:4-15`). Width 520, height fixed at 120 (min = max = 120), min width 384, max width 1000.
Resizable (width only, in effect), not maximizable, Topmost, not in the taskbar, centered on screen, background
`Background.Main`. No owner (`IBI:74-76`). Title `ShareX - <title>` (`InputBoxWindow_Title` = `ShareX - {0}`); the
parameterless window uses `Input` (`InputBoxWindow_Default_title`).

**Layout** (`IBW.axaml:26-46`). Grid rows `Auto,Auto`, row spacing 12, margin 16:
- TextBox `InputTextBox`: min height 36 (overrides the base 40), content vertically centered, single line, text =
  `inputText` or empty.
- Buttons, right aligned, spacing 7: `OK` (class `compact primary`, `IsDefault`), `Cancel` (class `compact`,
  `IsCancel`). Captions default to `OK` / `Cancel` (`MyMessageBox_MyMessageBox_OK`, `MyMessageBox_MyMessageBox_Cancel`)
  when `okText` / `cancelText` are empty (`IBW.cs:54-59`). Each button is at least 96 wide and 40 tall, padding 14,5.

16 + 36 + 12 + 40 + 16 = 120, so the content fills the fixed height exactly.

**Behaviour** (`IBW.cs:64-77`). On open: activate, focus the text box, select all its text. OK or Enter: returns the
current text (empty string if empty). Cancel, Escape or closing the window: returns null.

**Settings.** None.

### 2.3 Output box (`OBW.axaml`, `OBW.cs`, `OBI`)

**When.** `OutputBoxWindowIntegration.Show(text, title, scrollToEnd)`. Callers: FFmpeg failures, title `FFmpeg error`
(`FFmpegCLIManager_Error_title`), scrolled to the end (`FFmpegCLIManager.cs:100`); the custom uploader `outputbox`
function (`CustomUploaderFunctionOutputBox.cs:59`).

**Window** (`OBW.axaml:4-10`). 900 x 650, min 520 x 360, resizable, centered on screen, background `Background.Main`.
In the taskbar, not Topmost, no owner (`OBI:59-61`). Title `ShareX - <title>` (`OutputBoxWindow_Title`); default title
`Output`.

**Layout** (`OBW.axaml:21-46`). Grid rows `*,Auto`, row spacing 10, margin 12:
- TextBox `OutputTextBox`: read-only, multi-line, no wrap, font `Cascadia Mono, Consolas, monospace` 12, padding 10,
  text at top, both scroll bars auto.
- Bottom row, columns `Auto,*,Auto`: `Copy all` (class `compact`, left; `OutputBoxWindow_Copy_all`) and `Close` (class
  `compact primary`, right; `OutputBoxWindow_Close`, both `IsDefault` and `IsCancel`).

**Behaviour** (`OBW.cs:58-79`). On open: activate, focus the text box, then (posted at Loaded priority) put the caret at
the end when `scrollToEnd`, else at 0. Copy all: copies the whole text to the clipboard if not empty, with no visible
feedback. Close, Escape: close. Enter: see section 9.

**Settings.** None.

### 2.4 Error window (`EW.axaml`, `EW.cs`, `EWI`)

**When.**
- Unhandled exceptions on the UI dispatcher or the app domain (`ShareX/Infrastructure/ApplicationDiagnostics.cs:97-114`):
  title = `exception.Message`, text = `exception.ToString()` + CRLF CRLF + `ApplicationInfo.Title`, log file =
  `AppPaths.LogsFilePath`, bug report link = `Links.GitHubIssues`, unhandled = true. The dispatcher exception is then
  marked handled, so the app keeps running unless the user quits.
- Main window task menu `Show errors...` (`MainWindow_ShowErrors`) on a failed upload (`MainWindow.axaml.cs:1912`,
  `UploadInfoManager.cs:350-356`, `WorkerTask.cs:291-302`): title `Upload errors`
  (`UploadInfoManager_ShowErrors_Upload_errors`), text = the task's error list, same log file and link, unhandled =
  false.

`AppPaths.LogsFilePath` is `<personal folder>/Logs/ShareX-Log-yyyy-MM.txt`, or null when logging is disabled by system
policy (`ShareX/Infrastructure/AppPaths.cs:38, 54-65`). `Links.GitHubIssues` =
`https://github.com/ShareX/ShareX/issues?q=is%3Aissue` (`ShareX.HelpersLib/Links.cs:42-43`).

**Window** (`EW.axaml:6-15`). Title `ShareX - Error` (`ErrorWindow_Title`; the caption passed in goes to the title card,
not the title bar). 760 x 560, min 620 x 440, resizable, Topmost, in the taskbar, centered on screen, background
`Background.Main`. No owner (`EWI:65-67`). For unhandled errors the constructor logs the text as "Unhandled exception"
first (`EW.cs:60-63`).

**Layout** (`EW.axaml:32-110`), rows `Auto,*`:

- **Header.** Border, background `Background.Toolbar`, padding 18,12. Grid `Auto,*`, spacing 10:
  - Icon box 40 x 40, radius 6, background `Background.Panel`; `AppIcons.Warning` at 20 in `Accent.Icon`, centered.
  - Text stack, spacing 2, vertically centered: `An error occurred` (`ErrorWindow_Heading`), 19 SemiBold,
    `Accent.Text`; `Review the details below or use the available support options.` (`ErrorWindow_Description`),
    `Text.Secondary`, 13 SemiBold (base style).
- **Body.** Grid rows `Auto,*,Auto`, row spacing 10, margin 18,14,18,18:
  - Title card: class `panel-card` (background `Background.Panel`, 1 [dip] `Border`, radius 6), padding 11,9. Text =
    the error title, wraps, 14, SemiBold `Text.Secondary` (base style).
  - Details: read-only multi-line TextBox, no wrap, font `Cascadia Mono,Consolas` 12, padding 9,7, top aligned, both
    scroll bars auto.
  - Buttons, columns `Auto,Auto,*,Auto,Auto,Auto`, spacing 7, all class `compact` (height 36, min width 104, padding
    12,5):

| Col | Button | Visible when | Action |
|---|---|---|---|
| 0 | `Send bug report` (`ErrorWindow_Send_bug_report`) | bug report link not empty | open the link in the browser |
| 1 | `Open log file` (`ErrorWindow_Open_log_file`) | log path not empty and the file exists | open the log file |
| 3 | `Continue` (`ErrorWindow_Continue`), `primary`, `IsDefault` | unhandled | log "ShareX continue.", close |
| 4 | `Quit` (`ErrorWindow_Quit`) | unhandled | log "ShareX closing. Reason: Unhandled exception.", close, shut the app down (`AvaloniaBootstrapper.Shutdown`) |
| 5 | `OK` (`ErrorWindow_OK`), `primary`, `IsDefault` | not unhandled | close |

(`EW.cs:70-74, 86-115`)

**Keyboard and focus** (`EW.cs:79-84`). On open: activate, focus the details box and put the caret at the end, so it
scrolls to the last line. Enter presses the visible default button (Continue or OK). No button has `IsCancel`, so
Escape does nothing. Closing with X is the same as Continue, without the log line.

Parameterless window defaults: title card `An unexpected error occurred.` (`ErrorWindow_Unexpected_error`), not
unhandled (`EW.cs:43-46`).

**Settings.** None.

## 3. Start screen (first run)

Sources: `SSW.axaml`, `SSW.cs`, `SSVM`, `ShareX/Program.cs:121-155`, `ShareX/ApplicationConfig.cs:40-42, 60, 84`,
`ShareX.Avalonia/Theming/ApplicationThemeOptions.cs`.

### 3.1 When it shows

`Program.StartApplicationAsync` shows it before anything else (hotkey host, tray, main window) when
`ApplicationConfig.ShowStartScreen` is true (default true) and ShareX was not started with the `-sandbox` command line
flag (`Program.cs:125-130`, `ShareX/Infrastructure/PersonalPathManager.cs:58`). Startup waits until it closes
(`SSW.cs:91-97`). After any close the flag is cleared, so it shows once.

### 3.2 Window (`SSW.axaml:11-18`, `SSW.cs:47-89`)

- Title `Welcome to ShareX` (`StartScreen_Welcome`), no `ShareX - ` prefix.
- Width 700, height sizes to content, not resizable, centered on screen, background `Background.Main`, in the taskbar
  (default), not Topmost.
- On open: if the content is taller than the screen's working area (in [dip], minus the title bar), cap `MaxHeight` to
  that and move the window to the working area's top edge; the middle part then scrolls above a fixed footer. Then
  activate.
- Theme follows live changes, including those made in this window (0.4).

### 3.3 Layout (`SSW.axaml:192-395`)

DockPanel. The footer is docked at the bottom; the rest is a vertical ScrollViewer (no horizontal scroll).

**Footer** (`SSW.axaml:195-207`): Grid `*,Auto`, spacing 16, margin 32,20,32,24.
- Note `You can change these options anytime in Application settings.` (`StartScreen_SettingsNote`), 12 Normal,
  `Text.Secondary`, wraps, vertically centered.
- Button `Get started` (`StartScreen_GetStarted`), class `primary` with this window's overrides: radius 8, min height
  40, padding 24,8, SemiBold (`SSW.axaml:184-189`). `IsDefault`. Closes the window.

**Scrolling part**, StackPanel margin 32,32,32,0, top to bottom:

1. Logo image 72 x 72, centered (`ShareXResources.Logo`, `SSW.cs:52-56`).
2. `Thank you for downloading ShareX` (`StartScreen_ThankYou`): 24 Bold, margin 0,16,0,6, centered, wraps.
3. Section heading (class `section`: 14 SemiBold, margin 2,22,0,10; `SSW.axaml:73-77`) `Theme` (from
   `ApplicationSettingsWindow_ThemeLabel` = `Theme:` with the trailing colon, ASCII or full-width, removed;
   `SSVM:294`).
4. Theme tiles (3.3.1).
5. Heading `Accent color` (`ApplicationSettingsWindow_AccentColorLabel`, colon removed), then the accent row (3.3.2).
6. Heading `Icon pack` (`ApplicationSettingsWindow_IconPackLabel`, colon removed), then the icon pack tiles (3.3.3).
7. Heading `Spacing` (`ApplicationSettingsWindow_Spacing`), then the spacing tiles (3.3.4).
8. General card (3.3.5), margin top 24.

All choice lists use class `choices neutral-selection` (`SSW.axaml:80-110`): no list background, border or padding, no
scroll bars, items with no padding, margin or minimum height, hand cursor, and no hover or selection fill on the item
itself. The tile or swatch inside draws the state. A disabled list has opacity 0.4.

**Tile** (`Border.tile`, `SSW.axaml:112-125`): background `Background.Panel`, 1 [dip] `Border`, radius 10. Hover:
background `Control.Background.Hover`. Selected: border `Accent.Border` 2 [dip] with margin -1 (so the size does not
change).

#### 3.3.1 Theme tiles (`SSW.axaml:222-252`)

One row, three equal columns (UniformGrid), spacing 12. Tile padding 8,8,8,10; inside a stack, spacing 8: a mini
window preview (centered) and the label (13, centered, wraps; SemiBold `Text` from the list item foreground).

| Option | Label | Preview |
|---|---|---|
| System | `Use system setting` (`StartScreen_UseSystemSetting`) | light mini window with the dark mini window drawn over it, clipped to the polygon (140,0) (186,0) (186,84) (98,84) |
| Light | `Light` (`ApplicationSettingsWindow_Light`) | light mini window |
| Dark | `Dark` (`ApplicationSettingsWindow_Dark`) | dark mini window |

Mini window (`SSW.axaml:22-71`), fixed colours so it looks the same in either app theme:
- Frame 186 x 84, radius 6, 1 [dip] border, clips. Light: background #F5F5F7, border #DBDBDF. Dark: #272727, #3A3A3A.
- Columns `28,*`. Sidebar: 1 [dip] right border; light #FDFDFD / #E5E5E8, dark #222222 / #333333. Inside, margin 7,10,
  spacing 6: one 4-high bar in `ShareX.Brush.Accent` (radius 2), then three 4-high grey lines.
- Main part, margin 10,10,10,0, spacing 6: lines 64 x 5, 96 x 5, 48 x 5 (radius 2.5, left aligned), then an accent
  "button" 46 x 13, radius 4, margin top 5.
- Line colour: light #D4D4D8, dark #454545.

#### 3.3.2 Accent row (`SSW.axaml:256-285`)

Grid `Auto,Auto,*`, spacing 8:
- Swatch list, horizontal, spacing 2. Each swatch: Border 34 x 34, radius 17, 2 [dip] border (transparent; hover
  `Control.Border`; selected `Text`), with a 24 x 24 filled circle. Colours, in order (`SSVM:73-76`): #09AAFF (the
  default), #6366F1, #8B5CF6, #EC4899, #EF4444, #F97316, #10B981, #64748B. The selected swatch is the one equal to the
  current accent; a custom accent selects none (`SSVM:207-217`).
- Colour dropdown (section 8), width 64, vertically centered, bound two-way to the accent colour.
- CheckBox `Follow system accent color` (`ApplicationSettingsWindow_FollowSystemAccentColor`), right aligned, text wraps.
- The swatches and the dropdown are disabled while the checkbox is on (`CanEditAccentColor`).

#### 3.3.3 Icon pack tiles (`SSW.axaml:289-313`)

One row, two columns, spacing 12. Tile padding 14,12; Grid `*,Auto`, spacing 12: five icons at 20, spacing 12, drawn in
that tile's pack (`icons:IconPackScope.Pack`): `AppIcons.Camera`, `ScreenRecording`, `ImageEditor`, `CloudUpload`,
`History`; label on the right (13). Options: `Modern` (`ApplicationSettingsWindow_IconPackModern`), `Legacy`
(`ApplicationSettingsWindow_IconPackLegacy`). Legacy icon files live in `ShareX.Icons/Legacy/`.

#### 3.3.4 Spacing tiles (`SSW.axaml:317-342`)

One row, two columns, spacing 12. Tile padding 14,12; Grid `*,Auto`, spacing 12, min height 22. Preview: three bars 72,
56 and 64 wide, 4 high, radius 2, left aligned, `Text.Secondary` at opacity 0.6, stacked with spacing 6 (Spacious) or 2
(Compact). Label on the right (13). Options: `Spacious` (`StartScreen_Spacious`), `Compact`
(`ApplicationSettingsWindow_SpacingCompact`).

#### 3.3.5 General card (`SSW.axaml:345-392`)

Border `settings-list`: background `Background.Panel`, 1 [dip] `Border`, radius 10. Two rows, each Grid `Auto,*,Auto`,
min height 56, margin 16,0, spacing 12. Row icon: 22 wide, 18 high, `Accent.Icon`. Row title: 14, wraps.

| Row | Icon | Title | Control |
|---|---|---|---|
| Language | `AppIcons.Language` | `Language` (`ApplicationSettingsWindow_LanguageLabel`, colon removed) | ComboBox, width 200, min height 34. Items: a 16 x 16 slot with the flag (16 x 12, radius 2, 1 [dip] #26000000 outline) or, for Automatic, `AppIcons.Language` at 16; then the language name; spacing 8. One item per `SupportedLanguage` value, in enum order, named by its localized description (`SSVM:282-289`): Automatic, Arabic, Czech, Danish, Dutch, English, French, German, Hebrew, Hindi, Hungarian, Indonesian, Italian, Japanese, Korean, MexicanSpanish, Persian, Polish, Portuguese, PortugueseBrazil, Romanian, Russian, SimplifiedChinese, Spanish, Swedish, Thai, TraditionalChinese, Turkish, Ukrainian, Vietnamese (`ShareX/Enums.cs:51-`; display names were not looked up). |
| (divider) | | | 1 [dip] line in `Border` |
| Startup | `AppIcons.Rocket` | `Run ShareX when Windows starts` (`ApplicationSettingsForm_cbStartWithWindows_Text`), or a policy text below | ToggleSwitch, no On/Off labels |

Startup state (`SSVM:219-280`), read from `StartupManager.State`:

| State | Toggle | Title text |
|---|---|---|
| Enabled | on, enabled | `Run ShareX when Windows starts` |
| Disabled | off, enabled | same |
| DisabledByUser | off, disabled | `Startup has been disabled in Task Manager` |
| DisabledByPolicy | off, disabled | `Startup has been disabled by your organization` |
| EnabledByPolicy | on, disabled | `Startup has been enabled by your organization` |
| reading throws | off, disabled | default text |

Toggling writes `StartupManager.State = Enabled / Disabled` (errors logged) and re-reads the state.

### 3.4 What each choice writes, and when

Every choice writes the setting at once, and ThemeManager applies theme, accent and icon pack changes live to all
windows, this one included (`ApplicationThemeOptions` raises `PropertyChanged`, `TM:115-125`). Nothing waits for
`Get started`.

| Choice | Writes (`ApplicationConfig`, JSON) | Notes |
|---|---|---|
| Theme System | `ThemeOptions.UseSystemTheme = true` | `Theme` unchanged (`SSVM:118-121`) |
| Theme Light / Dark | `ThemeOptions.Theme = "Light"` / `"Dark"`, `UseSystemTheme = false` | any value other than "Light" (case-insensitive) is shown as Dark (`SSVM:291-292`) |
| Accent swatch or dropdown | `ThemeOptions.AccentColorHex = "#AARRGGBB"` | `AccentColor` is derived and not serialized (`ApplicationThemeOptions.cs:58-73`) |
| Follow system accent | `ThemeOptions.UseSystemAccentColor` | |
| Icon pack | `ThemeOptions.IconPack = "Modern"` / `"Legacy"` (enum as string) | |
| Spacing | first `ResetSpacing()` (sets `SidebarSpacing`, `MenuSpacing`, `ToolMenuSpacing`, `SettingsSpacing` to null), then `ThemeOptions.CompactMode` | `SSVM:177-190` |
| Language | `Language` (enum name, e.g. `"Automatic"`) | also calls `LanguageHelper.ChangeLanguage`, sets the UI culture (installed UI culture for Automatic) and re-reads every text in this window (`SSVM:83-102, 296-313`) |
| Start with Windows | OS startup registration, not JSON | |

Defaults (`ApplicationThemeOptions.cs:35-44`, `ApplicationConfig.cs:41-42, 60`): `Theme "Dark"`, `UseSystemTheme false`,
`AccentColorHex "#09AAFF"`, `UseSystemAccentColor false`, `IconPack "Modern"`, `CompactMode false`,
`AlwaysExpandScrollBars false`, the four spacing fields null, `Language "Automatic"`, `ShowStartScreen true`,
`ShowIconPackPrompt true`.

### 3.5 Closing (`SSW.cs:102-112`)

`Get started`, Enter (default button) or the window's X: unsubscribe from theme changes, set `ShowStartScreen = false`
and `ShowIconPackPrompt = false` (the start screen already asked about icons), and save the config (async, not awaited).
Escape does nothing (no cancel button).

## 4. Icon pack prompt

Sources: `IPP.axaml`, `IPP.cs`, `Program.cs:153`.

### 4.1 When it shows (`IPP.cs:73-103`)

Called once at startup, after the main window is set up. It shows when `ShowIconPackPrompt` is true (default true), the
app is not in sandbox mode, and the main window exists. If the main window is visible, the prompt opens at once, owned
by it. If ShareX started silently, the prompt waits for the main window's first `Opened` and checks the flag again.

Because closing the start screen clears the flag, a fresh install never sees this prompt. It is meant for users who
updated from a version without the Legacy pack (comment `IPP.cs:37-40`). Whether such configs lack the field (and so
get the default true) was not checked; see section 9.

### 4.2 Window (`IPP.axaml:6-14`)

Title `Choose your icons` (`IconPackPrompt_Title`). Width 620, height sizes to content, not resizable, in the taskbar,
centered on the owner, background `Background.Main`. Owned but not modal (`Show(owner)`). Activates on open.

### 4.3 Layout (`IPP.axaml:72-161`)

Rows `Auto,Auto,Auto`.

- **Header.** Border, background `Background.Toolbar`, padding 18,14. Grid `Auto,*`, spacing 12. Icon box 40 x 40,
  radius 8, background `Background.Panel`, with `AppIcons.Theme` at 20 in `Accent.Icon`. Text stack, spacing 2:
  `Choose your icons` 19 SemiBold `Text`; `ShareX has new icons. Pick the look you prefer.` (`IconPackPrompt_Subtitle`),
  Normal, wraps, `Text.Secondary`.
- **Cards.** Grid `*,*`, spacing 12, margin 18,16,18,0. Two buttons, class `pack-card`: auto height, background
  `Background.Panel`, 2 [dip] `Border`, radius 10, padding 12, stretched, content top aligned. The selected card gets
  class `selected`: border `Accent.Border` and a visible check icon. (See section 9 about the base Button presenter
  styles.) Card content, stack spacing 10:
  - Preview: Border, background `Background.Main`, radius 8, padding 10,12, a 4-column grid of eight icons at 22,
    margin 0,6, centered, colour `Text`, drawn in that card's pack: `AppIcons.Region`, `ScreenRecording`, `ImageUpload`,
    `ImageEditor`, `Clipboard`, `History`, `ScreenColorPicker`, `Settings` (`IPP.cs:44-54, 105-111`).
  - Title row `*,Auto`: `Modern` / `Legacy` (15 SemiBold) and `AppIcons.CircleCheck` at 18 in `Accent.Icon`, shown only
    when selected.
  - Description, 12 Normal, wraps, `Text.Secondary`: `Clean line icons that follow your theme colors.`
    (`IconPackPrompt_ModernDescription`) / `Colorful, detailed icons in a classic style.`
    (`IconPackPrompt_LegacyDescription`).
- **Footer.** Grid `*,Auto`, spacing 16, margin 18,16,18,18. Note `You can change this anytime in Application settings.`
  (`IconPackPrompt_ChangeLater`), 11 Normal, wraps, `Text.Secondary`. Button `Continue` (`AfterCaptureWindow_Continue`),
  class `primary` with overrides radius 8, min height 38, padding 20,6, SemiBold; `IsDefault`.

### 4.4 Behaviour

- Clicking a card sets `ThemeOptions.IconPack` at once; ThemeManager switches the icon pack in every window, the main
  window behind included (`IPP.cs:113-127`, `TM:154`). The selected card follows the setting.
- `Continue`, Enter or X close. On close: `ShowIconPackPrompt = false`, save the config (async) (`IPP.cs:134-139`).
  Escape does nothing.
- Settings: `ShowIconPackPrompt` and `ThemeOptions.IconPack` (3.4).

## 5. Stats window

Sources: `SW.axaml`, `SW.cs`, `SC`, `HS`, `ShareX.HistoryLib/Integration/HistoryIntegration.cs:53-68`,
`ShareX/TaskHelpers.cs:962-966`. This is the separate window from the main menu. The History window's own `Stats`
button opens a plain text dialog instead (`small-windows-spec.md` 1.10.1).

### 5.1 Opening and window

- Opened by main menu `Stats...` (`MainMenuBuilder_Stats`, icon `AppIcons.BarChart`; `MainMenuBuilder.cs:75`,
  `MainWindowIntegration.cs:172-173`).
- Single instance: a second open activates the existing window (`HistoryIntegration.cs:56-66`).
- Title `ShareX - Stats` (`StatsWindow_Title`). 1060 x 900, min 720 x 480, resizable, centered on screen
  (`SW.axaml:13-18`). In the taskbar, not Topmost. Theme: current (`SW.cs:62`).
- Escape closes (`SW.cs:407-414`).
- ShareX passes a share callback: the image goes to `UploadManager.RunImageTask` with process name `ShareX` and the
  default task settings, so the after capture tasks run on it (`TaskHelpers.cs:962-966`).

### 5.2 Loading (`SW.cs:74-188`)

- On open, and on Refresh: read **all** history items from the SQLite history, then on a worker thread compute
  `HistoryStats.Calculate(items, now, firstDayOfWeek)`. The first day of the week comes from the current culture.
- While loading, Refresh is disabled and a second refresh is ignored. On the first load the status card shows
  `Calculating statistics...` (`HistoryWindow_CalculatingStatistics`). A later refresh keeps the old content on screen
  until the new numbers arrive.
- On an error: hide the content, disable Share, show the exception message in the status card.
- No items (total 0 or no first day): status card shows `Nothing to count yet. Captures and uploads show up here once they
  are saved to history.` (`StatsWindow_NoHistory`), Share disabled, content hidden.
- No timers and no automatic refresh.

### 5.3 What is counted (`HS:115-296`)

Items with `DateTime == DateTime.MinValue` are skipped. Each item has a kind (`HS:175-192`):
- **Recording** if the file name (or path when the name is empty) is a video file or ends in `.gif` (GIF recordings are
  saved as images).
- **Image** if `Type` is `Image` (case-insensitive) or the extension is an image extension.
- **Other** otherwise.

Per item: total tally, a tally for its hour (0-23), for its weekday, and for its date. Past 7 days counts items with
`now-7d < time <= now`; previous 7 days `now-14d < time <= now-7d`. Apps = `Tags["ProcessName"]`, Destinations =
`Host`, File types = the extension in upper case, skipped when empty, longer than 6, or not all letters and digits.
Names are trimmed and grouped case-insensitively; blank names are skipped.

Top lists: sorted by count descending, then name (ordinal, case-insensitive). With more than 7 entries, the first 6 are
kept and the rest fold into one unnamed entry shown as `Other` (`StatsWindow_Other`) (`HS:279-296`).

Highlights (`HS:217-254`): Today = today's tally. Streak = days in a row with items, ending today, or yesterday when
today has none yet. Longest streak and the day it ended. Busiest day = the first day with the highest count.
`DaysCounted` = days from the first day to today, inclusive.

### 5.4 Layout (`SW.axaml:137-343`)

Root Grid, background `Background.Main`. Vertical ScrollViewer (no horizontal). Inside, `SnapshotPanel`: Border,
background `Background.Main`, padding 24, holding a StackPanel. Window styles (`SW.axaml:20-114`):

| Class | Look |
|---|---|
| `section-card` | background `Background.Panel`, 1 [dip] `Border`, radius 6, padding 12 |
| `section-title` | 15 SemiBold `Text`, margin bottom 3 (0 inside a `section-header` grid), top aligned |
| `section-header` grid | column spacing 10, margin bottom 10 |
| `hint` | 12 Normal `Text.Secondary`, trimmed with ellipsis, vertically centered |
| `stat-value` | 26 SemiBold `Text` |
| `legend-text` | Normal `Text`, vertically centered |
| `change-up` / `change-down` | foreground `Status.Success` / `Status.Error` |
| `filter-button` | height 32, padding 12,4 |
| ComboBox `form-control` | min width 140, min height 32, padding 8,4 |
| `row-label` (overrides `TS`) | Normal `Text` (not Secondary), ellipsis, vertically centered; `.peak` SemiBold |
| `row-value` | 12 Normal `Text.Secondary`, right aligned |
| `stats-row` | height 26, padding 4,0, radius 4, transparent; hover `Control.Background.Hover` |

Notes (`hint` TextBlocks set by `SetNote`) also get their text as a tooltip, since they may be cut off (`SW.cs:371-375`).

Top to bottom:

1. **Title row.** Grid `Auto,Auto,*,Auto`, spacing 9, margin bottom 14. `AppIcons.BarChart` at 22 in `Accent.Icon`;
   `Stats` (`StatsWindow_Stats`) 24 SemiBold `Accent.Text`; subtitle (`hint`, margin 6,4,0,0)
   `Counting since <date> · <N days>` (`StatsWindow_CountingSince`); actions, spacing 6:
   - `Refresh` button: `AppIcons.Refresh` + `Refresh` (`StatsWindow_Refresh`), spacing 8.
   - `Share` button: `AppIcons.Share` + `Share` (`StatsWindow_Share`), tooltip `Take a picture of these stats and run your
     after capture tasks on it.` (`StatsWindow_ShareToolTip`). Visible only when a share callback is given; enabled only
     when there is data.
2. **Status card** (`section-card`, padding 24): centered `hint` text, wraps, no trimming. Visible while loading, when
   empty, or on error.
3. **Content** (StackPanel, spacing 8, hidden until there is data):
   1. **Total card.** Grid `Auto,*`, spacing 32. Left: `Total` (`StatsWindow_Total`), the total in `stat-value` at 32,
      rate `hint`. Right (spacing 12, vertically centered): split bar (5.6), then a wrap row (item spacing 22, line
      spacing 4) of three legend entries, each spacing 7: swatch (5.6), name (`Images`, `Recordings`, `Other files`),
      count (SemiBold), share (`hint`).
   2. **Highlights.** Four equal cards, spacing 8: `Today`, `Past 7 days`, `Streak`, `Busiest day`
      (`StatsWindow_Today`, `_Past7Days`, `_Streak`, `_BusiestDay`); each has a `stat-value` and a note.
   3. **Every day card.** Header grid `*,Auto,Auto`: title `Every day` + note; legend (spacing 6) `Less` (11) ramp
      swatch `More` (11); span ComboBox. Then the calendar (5.6).
   4. **Time of day card.** Header grid `*,Auto`: title `Time of day` + note; filter buttons (spacing 6) `All`,
      `Images`, `Recordings`. Then the hour chart, height 230 (5.6).
   5. **Breakdown row 1.** Two equal cards, spacing 8: `Day of the week` (title + note, then 7 rows) and
      `Top apps captured` (rows, or `No data yet`).
   6. **Breakdown row 2.** `Destinations` and `File types`, same layout.

### 5.5 Values and texts (`SW.cs:162-405`, `SC:158-261`)

Formatting (`SC:158-261`):
- `Number` = `N0` in the current culture (thousands separators).
- `Share(v, total)` = percent with one optional decimal (`0.#`) when the share is between 0 and 10, or between 99 and
  100; else no decimals; `0%` when total is 0.
- `Days(n)` = `{0} day` for 1, else `{0} days`.
- Dates use the UI language, with the regional format when region and language match (`SC:179-187`). `Date` = the long
  date pattern with `MMMM` shortened to `MMM` and the weekday removed (for example `18 Jun 2026`). `DateWithDay` keeps a
  short weekday (`Thu, Jun 18, 2026`). `LongDateWithDay` = the long date with the full weekday.
- `Hour(h)` = `HH:00`; `HourSpan(h)` = `HH:00–HH:00` (en dash, U+2013).
- `Compact(v)`: `1.2M`, `3.4k`, or the integer.

| Field | Text |
|---|---|
| Rate | per day >= 1: `about {0} a day` (`StatsWindow_AboutADay`); else `about {0} a week` with per day x 7. Number formatted `N0` when >= 10, else `0.#` (`SW.cs:377-387`) |
| Today value / note | today's total; note `Images 12 · Recordings 2 · Other files 1` (only non-zero kinds, joined by ` · `), or `nothing yet` (`StatsWindow_NothingYet`) |
| Past 7 days value | count |
| Past 7 days change | previous 7 days = 0: hidden, note `none the 7 days before either` when past 7 is also 0, else `none in the 7 days before`. Otherwise `▲ 12%` (Success colour) when change >= 0 or `▼ 5%` (Error colour), change = (past - previous) x 100 / previous rounded to an integer, note `vs previous 7 days` (`SW.cs:230-252`) |
| Streak value / note | `Days(streak)`; note empty only when the longest streak is 0, `your longest yet` when streak >= longest, else `longest {0} to {1}` with the longest count and its end date (`SW.cs:212-216`) |
| Busiest day value / note | its count and `DateWithDay`; or `—` and `nothing yet` |
| Calendar note | `{0} of {1} active` = active days in the shown range of `Days(range)` (`StatsWindow_ActiveDays`) |
| Time of day note | `busiest {0}` with the peak `HourSpan`, empty when no data (`StatsWindow_BusiestTime`) |
| Day of the week note | `busiest on {0}` with the full day name (`StatsWindow_BusiestOn`) |

**Span ComboBox** (`SW.cs:254-313`): `Past year` always; when the history started before this calendar year, also
`All years`, then each year from this one down to the first. Hidden when there is only `Past year`. The selection is kept
by value across refreshes; default Past year.

**Hour filter** (`SW.cs:315-335`): one of All / Images / Recordings, default All. The selected button has class `active`
(accent fill). Not saved.

**Breakdown rows** (`SW.axaml:116-135`, `SW.cs:337-369`). Row template: `stats-row` Border with a tooltip; Grid
`Auto,*,Auto`, spacing 10: label (fixed width), meter (5.6), value (`row-value`, min width 44).
- Day of the week: 7 rows starting at the culture's first day; label = abbreviated day name, width 44; meter fraction =
  count / max; value = share of all items; tooltip = full day name then the tally lines (below); the busiest day is the
  peak row (SemiBold label, peak meter colour).
- Apps, Destinations, File types: label width 150, value = share of that list's total, tooltip
  `<name>: <count> (<share>)`; the empty text `No data yet` shows when the list is empty.

Tally tooltip (`SC:234-260`): the title, then `nothing yet`, or `Total: N` (`StatsWindow_TotalCount`) followed by one
line per non-zero kind, `Images: N`, `Recordings: N`, `Other files: N`.

### 5.6 Charts (`SC`)

All charts are custom drawn, recoloured when the theme or accent changes, and show a tooltip for the mark under the
pointer. The tooltip opens as soon as the hovered mark changes and closes on exit (`SC:266-354`). Chart text uses the
inherited font. "Muted" = `Text` at 62 % opacity (`SC:283-290`).

**Palette** (`SC:50-156`). Accent = the accent palette's `Border` colour for the window's theme (fallback
`ShareX.Color.Accent.Border`, then #3E83F2).
- Series colours: Images = accent. Recordings and Other = the first two of these candidates whose hue is at least 45°
  from the accent's (only checked when the accent has saturation and value > 0.2; if fewer than two qualify, the first
  two). Dark: #D95926, #199E70, #9085E9, #D55181, #C98500. Light: #EB6834, #1BAF7A, #6250D6, #E87BA4, #EDA100.
- Peak colour of a series: dark theme = mixed 45 % toward white; light theme = 35 % toward black.
- Calendar ramp, 5 levels: empty (#313131 dark, #EBEBEF light), empty mixed toward the accent by 0.38 / 0.30, by
  0.66 / 0.60 (dark / light), the accent, the accent's peak colour.
- Mix = per-channel linear blend, rounded.

**Split bar** (`SC:356-445`): height 10. Segments for non-zero kinds in the order Images, Recordings, Other; gap 2; each
segment at least `min(4, available / count)` wide, the rest shared by count; radius 3. Hovered segment uses its peak
colour; tooltip `Images: 12 (60%)`. Hit test is by x only, widened by the gap. With no items: one bar in ramp level 0.

**Swatch** (`SC:447-497`): a 10 x 10 square, radius 2, in the series colour. The ramp swatch is 5 squares with gap 3
(62 x 10).

**Meter** (`SC:499-542`): height 10. Track in ramp level 0, radius 3. Fill width `max(height / 2, width x fraction)`
(none at 0), radius 3, Images colour, or Images peak colour on the peak row.

**Calendar** (`SC:544-834`), a square per day, a column per week, rows by weekday from the culture's first day:
- Constants: gap 3, step 11..20, month row 18 high, 14 between runs, 54 weeks per year.
- Left gutter 32 (40 for All years). `room = width - left + 3`.
- Past year: one run. `weeks = clamp(floor(room / 11), 1, 53)`, `step = min(20, room / weeks)`. It starts at the week
  start `weeks-1` weeks before today's week and ends today.
- One year or All years: `step = clamp(room / 54, 6, 20)`; one run per year (newest first for All years, each labelled
  with the year, 11 SemiBold `Text`), from 1 Jan to `min(31 Dec, today)`.
- Height = runs x (18 + 7 x step - 3) + (runs - 1) x 14. Measured width = available width (760 when unbounded).
- Cell = `step - 3` square, radius 3, at column `dayIndex / 7`, row `dayIndex % 7`.
- Weekday labels on rows 0, 2, 4, 6 (abbreviated names, 10 muted, x = 0, centered on the row).
- Month labels (abbreviated, 10 muted) at the column of the 1st of each month in range, skipped when closer than 3 steps
  to the previous label.
- Level per day: 0 for no items; otherwise compared with the 25th, 50th and 75th percentile of the non-zero days in the
  shown runs (`sorted[(n-1)/4]`, `[(n-1)/2]`, `[(n-1)*3/4]`): <= first = 1, <= second = 2, <= third = 3, else 4.
- Days before the first history day: outline only, 1 [dip] in ramp level 0.
- Hovered day: 1.5 [dip] outline in `Text`, inflated 1, radius 4. Tooltip = `LongDateWithDay` then the tally lines, or
  `Before your history began` (`StatsWindow_BeforeHistory`).

**Hour chart** (`SC:836-1004`), height 230:
- Plot top 8; 20 for hour labels and 34 for day parts at the bottom. Plot left = width of the top scale label + 12.
- Scale: rough = max / 2; step = 1, 2, 5 or 10 x a power of ten (at least 1); top = ceil(max / step) x step; (1, 1) when
  max is 0.
- Grid lines at each step, 1 [dip] `Separator`, snapped to half pixels; labels `Compact(value)`, 10 muted, right
  aligned 8 left of the plot.
- 24 slots. Bar width = slot - max(2, slot x 0.22); height at least 2; rounded top corners radius 4, square base. Colour:
  Recordings filter = Recordings series, otherwise Images series (also for All); the peak hour uses the peak colour.
- Hovered hour: slot background `Control.Background.Hover`, radius 3. Tooltip = `HourSpan` then the hour's full tally
  lines (all kinds, whatever the filter).
- Hour labels every 3 hours, 10 muted, centered under the slot, 4 below the plot.
- Day parts: four quarters, `Night`, `Morning`, `Afternoon`, `Evening` (hours 0-5, 6-11, 12-17, 18-23). Each has a
  2 [dip] `Separator` line inset 2 at each end, 26 below the plot, then the name (11 muted) and its share (11 SemiBold
  `Text`), 4 apart, centered, 6 below the line.
- Hit test: inside the plot horizontally and above `plotBottom + 20`.

### 5.7 Share (`SW.cs:82-122`)

Renders `SnapshotPanel` (the whole page, including what is scrolled out of view) to a bitmap at the window's render
scaling, with the title's action buttons made transparent for the render. The bitmap goes to the share callback (5.1).
Errors are logged and nothing is shared.

### 5.8 Settings

None. The span and hour filter are not saved.

## 6. Display diagnostics

Sources: `DDW.axaml`, `DDW.cs`, `DDI`, `DDC`, `MLV`, `ShareX/Presentation/DisplayDiagnostics/DisplayDiagnosticsNative.cs`.

### 6.1 Opening and window

- Main menu `Debug` > `Display diagnostics...` (`MainMenuBuilder_DisplayDiagnostics`, icon `AppIcons.Monitor`;
  `MainMenuBuilder.cs:570`, `MainWindowIntegration.cs:178-179`).
- Single instance: a second open shows (if hidden) and activates the existing window (`DDI:36-55`).
- Title `ShareX - Display diagnostics` (`DisplayDiagnosticsWindow_Title`). 900 x 740, min 640 x 540, resizable,
  centered on screen (`DDW.axaml:8-13`). In the taskbar, not Topmost. Theme: current.
- The report is collected on open and on Refresh (`DDW.cs:64, 69-92`). Escape closes (`DDW.cs:158-165`).

### 6.2 Layout (`DDW.axaml:28-148`)

Root Grid `Background.Main`. Inner Grid margin 12,0,12,12, rows `Auto,Auto,*,Auto`, row spacing 8.

1. **Toolbar.** `Border.tool-panel.docked-top-toolbar`, Grid `Auto,Auto,*,Auto`, spacing 6. Buttons, class `compact`
   (height 34, padding 10,4), each an icon + text with spacing 7:
   - `AppIcons.ClipboardCopy` + `Copy to clipboard` (`DisplayDiagnosticsWindow_CopyToClipboard`)
   - `AppIcons.SaveAs` + `Save as .txt...` (`DisplayDiagnosticsWindow_SaveAs`)
   - (column 3, right) `AppIcons.Refresh` + `Refresh` (`DisplayDiagnosticsWindow_Refresh`)
2. **Layout panel.** `Border.tool-panel`, padding 16,14. Rows spacing 10:
   - Heading row, Grid `Auto,*`, spacing 10: `AppIcons.Monitor` at 20, `Accent.Icon`, top aligned, margin top 1. Stack
     spacing 2: `Display layout` (`section-heading`, 15); `Include this report when you report a problem with scaling,
     multiple monitors or captures in the wrong place.` (`DisplayDiagnosticsWindow_Description`), Normal, wraps,
     `Text.Secondary`.
   - Monitor map, height 200 (6.3).
   - Legend, centered wrap row, item spacing 18, line spacing 4; each item spacing 7, text class `legend` (12 Normal
     `Text.Secondary`):
     - 16 x 11 box, radius 2, 2 [dip] `ShareX.Brush.Accent` border, `Control.Background.Hover` fill: `Primary monitor`.
     - 16 x 11 box, `Control.Background.Hover` fill with a 3-high strip of `Text` at 30 % along the bottom and a 1 [dip]
       `Text` outline at 28 %: `Taskbar or app bar` (`DisplayDiagnosticsWindow_ReservedArea`).
     - 8 x 8 circle in `ShareX.Brush.Accent`: `Mouse cursor`.
3. **Report.** `Border.tool-panel` with padding 1, holding a read-only TextBox: multi-line, no wrap, `Cascadia Mono,
   Consolas, monospace` 12, no border, padding 9, top aligned, both scroll bars auto. Caret at 0 after each refresh.
4. **Status row.** Grid `Auto,*`, spacing 7, opacity 0, fading over 150 ms. `AppIcons.CircleCheck` in `Status.Success`;
   text Normal, `Text.Secondary`, ellipsis.

### 6.3 Monitor map (`MLV:44-199`)

- Padding 8. Scale = fit the union of all monitor bounds [px] into the control, centered, same scale on both axes.
- Each monitor: its rectangle deflated by 1.5 (3 [dip] gaps between monitors), radius `min(6, min(w, h) / 4)`, fill
  `Control.Background.Hover`.
- Reserved areas (bounds minus working area, per edge), clipped to the monitor shape, filled `Text` at 30 %, each at
  least 4 [dip] thick.
- Outline: primary 2 [dip] in `ShareX.Brush.Accent`; others 1 [dip] in `Text` at 28 %.
- Labels, centered: monitor number (SemiBold, size `clamp(min(w, h) x 0.28, 11, 30)`, `Text`), and below it, 2 apart,
  `<w> × <h>  ·  <scale>%` (11 Normal `Text.Secondary`). The number is drawn only if it fits; the caption only if
  `caption width + 12 <= w` and both lines plus 8 fit the height.
- Cursor: a circle of radius 4 in `ShareX.Brush.Accent` with a 2 [dip] `Background.Panel` ring, if the cursor is inside
  the union.
- Redraws on theme change. Nothing is clickable.

### 6.4 Actions (`DDW.cs:94-156`)

| Action | Result |
|---|---|
| Copy to clipboard | copies the report text; status `Copied the report to the clipboard.` (`DisplayDiagnosticsWindow_Copied`) |
| Save as .txt... | save dialog titled `Save display diagnostics` (`DisplayDiagnosticsWindow_SaveDialogTitle`), suggested name `ShareX-display-diagnostics-yyyy-MM-dd-HHmmss.txt`, default extension `txt`, one filter `Text file` (`*.txt`). Writes the text; status `Saved the report to {0}` with the path. On error: message box (owner this window, caption = window title, OK, Error icon) with the exception message |
| Refresh | recollects the report and redraws the map |

Status messages: shown at opacity 1 and hidden again by a 4 s timer, restarted by each new message (`DDW.cs:47-62,
150-156`). If collecting throws, the report is `Display diagnostics failed:` + newline + the exception.

### 6.5 Report text (`DDC`)

Plain text in English on purpose, whatever the UI language (`DDC:61-64`). Format helpers (`DDC:849-890`): a section is
its title on its own line; a line is two spaces, then `label:` padded to 30 characters, then the value; rectangles are
`X=.. Y=.. W=.. H=..`; DPI as `96` or `96 x 120`; `Yes` / `No`. The text ends with exactly one newline.

On Windows (`DDC:98-159`), in order:

1. `ShareX display diagnostics`, a line of 26 `=`, `Generated` (`yyyy-MM-dd HH:mm:ss zzz`).
2. `Findings`: `  - <finding>` per finding, or `  - Nothing unusual detected.` (inserted here after the rest is
   collected).
3. `ShareX`: version, build, elevated, .NET, Avalonia, process architecture, language.
4. `Windows`: edition (Windows 10 renamed to 11 for build >= 22000), version, build.UBR, OS architecture.
5. `DPI awareness`: thread awareness, system DPI, compatibility layers (user, all users).
6. `Virtual screen`: GDI, combined monitor bounds, combined Avalonia screens, ShareX capture bounds, monitor counts,
   same display format.
7. `Monitor N` / `Monitor N (primary)` per monitor, numbered from `\\.\DISPLAYn` (fallback 100+): name, device,
   connection, adapter, bounds, working area and insets, display mode, scale, effective / angular / raw DPI, Windows
   scale factor, logical size, Avalonia scaling and bounds, refresh rate, HDR.
8. `Arrangement`: which monitor is left of / right of / above / below which, edge offsets, overlaps, gaps.
9. `Taskbars and app bars`: main taskbar edge and bounds, secondary taskbars, other app bars found from work-area insets.
10. `Graphics adapters`: device name, description, driver version and date.
11. `Cursor`: logical and physical position, monitor.
12. `This window`: bounds, DPI, render scaling, monitor.
13. `Recent capture windows`: entries from `WindowGeometryLog` (written by region capture, the transparent region
    selection and the screen recording frame), newest first, or `  None yet. Start a region capture, close it, then press
    Refresh to add its measurements.`
14. `Capture settings`: show cursor, capture transparent, HDR colour correction, restrict to active monitor, detect
    windows and controls, magnifier, screen recorder, toast monitor.

Findings are added by rules spread through `DDC:246-755` (mixed scaling, desktop bound mismatches, DPI awareness not
per-monitor v2, DPI compatibility override, rotated monitors, virtualized coordinates, unaligned mixed-scale monitors,
gaps, side or top taskbar, unknown app bars, cursor logical/physical mismatch, capture window geometry mismatches).
Mixed scaling is always the first finding. Exact wording is in the source.

Other platforms (`DDC:784-823`): header, ShareX section, `Operating system` (description, `XDG_SESSION_TYPE`,
`XDG_CURRENT_DESKTOP`), then per Avalonia screen name, bounds, working area and scale. No findings section.

A port has to rebuild the native queries (`DisplayDiagnosticsNative.cs`) for its own platform. The section and line
format above is what bug reports will show.

### 6.6 Settings

Reads `DefaultTaskSettings.CaptureSettings` and `GeneralSettings.ToastWindowMonitor*` for the report only. Writes
nothing.

## 7. Colour picker window

Sources: `CPW.axaml`, `CPW.cs`, `CPI`, `ACP`, `CH`, `ShareX.HelpersLib/Colors/HSB.cs`, `CMYK.cs`, `MyColor.cs`,
`ShareX.HelpersLib/ColorPickerOptions.cs`, `ShareX.HelpersLib/HelpersOptions.cs:33, 41`.

### 7.1 Who opens it

**The settings colour buttons do not use this window.** They use the image editor's `ColorPickerDropdown` (section 8):
Application settings accent colour (`ApplicationSettingsWindow.axaml:354-358`), the start screen accent
(`SSW.axaml:274-278`) and the task settings canvas fill colour (`TaskSettingsPageBuilder.cs:1978-1995`). A search for
`ColorPickerWindow` outside its own folder finds one caller, `TaskHelpers.cs:979`.

So in ShareX 22.5 this window opens only as a tool:
- Tools menu `Color picker...` (`MainMenuBuilder_ColorPicker`, icon `AppIcons.Palette`; `MainMenuBuilder.cs:263`).
- Hotkey `ColorPicker` (`TaskHelpers.cs:195-197`).

Both call `ShowColorPickerDialog(taskSettings)`, which passes the task's tools settings: the default task settings'
tools when the task uses default tools settings (`TaskHelpers.cs:976-981`, `TaskSettings.cs:122-134`). Every call opens
a new window; it is not single instance (`CPI:39-55`).

The window also has a **selection mode** (OK and Cancel, returns a colour) through
`ColorPickerWindowIntegration.PickColor(currentColor, out selected, ...)` (`CPI:57-113`). Nothing in ShareX 22.5 calls
it. It is specified below because it is part of the window and is the natural fit for a "pick a colour" dialog.

| | Tool mode | Selection mode |
|---|---|---|
| Start colour | Red (255, 0, 0) (`CPW.cs:58-65`) | the caller's colour |
| Previous swatch at start | empty | the caller's colour |
| Topmost | no | yes |
| In taskbar | yes | no |
| OK / Cancel buttons | hidden | shown |
| Result | none | `SelectedColor` on OK, null otherwise; `PickColor` returns false and the original colour |
| Added to recent colours | on close, the current colour | on OK |

(`CPW.cs:83-106, 408-415`, `CPI:89-90`). `PickColor` first releases mouse capture (`NativeMethods.ReleaseCapture`) and
blocks as described in 0.5.

### 7.2 Window (`CPW.axaml:7-12`, `CPW.cs:91-99`)

Title `ShareX - Color picker` (`ColorPickerWindow_Title`). Width 790 (min width 760 is moot), height sizes to content,
not resizable, not maximizable, centered on screen. Theme: current. No owner in either mode (`CPI:48, 103-106`). On
open it activates itself (`CPW.cs:116-119`) and focuses no particular control.

### 7.3 Layout (`CPW.axaml:13-171`)

Root Grid `Background.Main`. Inner Grid margin 16, rows `Auto,Auto`, row spacing 12.

**Row 0**: Grid, columns `370,*`, spacing 12.

*Left panel* (`Border.tool-panel`, padding 12; inner width 344). Rows spacing 10:
1. Picker control (7.6), 342 x 300, centered.
2. Grid `Auto,*`, spacing 10: label `Color mode` (`ColorPickerWindow_Color_mode`, Normal, `Text.Secondary`, vertically
   centered) and ComboBox `PickerModeComboBox`: `Hue`, `Saturation`, `Brightness`, `Red`, `Green`, `Blue`
   (`ColorPickerWindow_Hue`, `_Saturation`, `_Brightness`, `_Red`, `_Green`, `_Blue`). Starts at Hue every time; not
   saved.

*Right panel* (`Border.tool-panel`, padding 12; inner width 350). Inside it, every TextBlock is centered, TextBox text
is centered and NumericUpDown content is centered (`CPW.axaml:38-53`). Grid with 5 rows, row spacing 9. Each field is
a StackPanel, spacing 4: a label (Normal, `Text.Secondary`, centered) above the control. NumericUpDowns have no spinner
buttons (`ShowButtonSpinner=False`), min height 40, padding 8,0 (`CS:732-825`). The rows, top to bottom (by `Grid.Row`):

| Row | Columns (spacing 8) | Fields |
|---|---|---|
| 0 | `*,*,*` | `Color name` (TextBox, read-only, not a tab stop); `Hex` (TextBox); `Decimal` (NumericUpDown 0..16777215, format `0`) |
| 1 | `*,*,*,*` | `Red`, `Green`, `Blue`, `Alpha` (NumericUpDown 0..255 each) |
| 2 | `*,*,*,*` | `Cyan %`, `Magenta %`, `Yellow %`, `Key %` (0..100 each) |
| 3 | `*,*,*` | `Hue °` (0..360), `Saturation %` (0..100), `Brightness %` (0..100) |
| 4 | `*,*,*` | `Current` preview; `Previous` preview; Copy button |

Label keys: `ColorPickerWindow_Color_name`, `_Hex`, `_Decimal`, `_Red`, `_Green`, `_Blue`, `_Alpha`, `_Cyan_percent`,
`_Magenta_percent`, `_Yellow_percent`, `_Key_percent`, `_Hue_degrees` (`Hue °`), `_Saturation_percent`,
`_Brightness_percent`, `_Current`, `_Previous`.

The XAML declares the HSB row before the CMYK row (`CPW.axaml:84-95`), so Tab goes Hex, Decimal, R, G, B, A, H, S, B,
then C, M, Y, K, although CMYK is drawn above HSB (Avalonia's default tab order follows declaration order).

Row 4 details (`CPW.axaml:97-128`):
- Current: Border, height 40, background `Checkered.Small`, 1 [dip] `Border`, radius 4, clips; inside, a Border filled
  with the current colour (radius 4). Alpha shows against the checkerboard.
- Previous: same frame; the inner fill shows the previous colour and is hidden until there is one. Left-press on it
  swaps current and previous (7.5).
- Copy button: height 40, stretched, bottom aligned. Content, spacing 8: `AppIcons.Copy`, `Copy`
  (`ColorPickerWindow_Copy`), `AppIcons.ChevronDown` at 11. Click opens a menu flyout below, right edges aligned
  (`BottomEdgeAlignedRight`), styled like the context menu (`CS:1321-1330`: items 13, padding 12,8, margin 6,2,
  radius 4, `Text`, hover accent fill):

| Item | Key | Copies (`CPW.cs:378-399`) |
|---|---|---|
| `Copy all details` | `ColorPickerWindow_Copy_all_details` | the 5-line block below |
| `Copy RGB` | `_Copy_RGB` | `255, 0, 0` |
| `Copy hexadecimal` | `_Copy_hexadecimal` | `#FF0000` (RGB, upper case) |
| `Copy HSB` | `_Copy_HSB` | `0.0°, 100.0%, 100.0%` |
| `Copy CMYK` | `_Copy_CMYK` | `0.0%, 100.0%, 100.0%, 0.0%` |
| `Copy decimal` | `_Copy_decimal` | `16711680` (RGB as one integer) |

Numbers with decimals use the current culture, so a decimal comma is possible. `Copy all details` is
`MyColor.ToString()` (`MyColor.cs:89-102`), for red:
```
RGBA (Red, Green, Blue, Alpha) = 255, 0, 0, 255
HSB (Hue, Saturation, Brightness) = 0.0°, 100.0%, 100.0%
CMYK (Cyan, Magenta, Yellow, Key) = 0.0%, 100.0%, 100.0%, 0.0%
Hex (RGB, RGBA, ARGB) = #FF0000, #FF0000FF, #FFFF0000
Decimal (RGB, RGBA, ARGB) = 16711680, -16776961, -65536
```
The RGBA and ARGB decimals are signed 32-bit (`CH:88-100`). Every copy also adds the current colour to the recent
colours and, if the recent palette is showing, rebuilds it (`CPW.cs:371-376`).

**Row 1** (`CPW.axaml:134-169`):

*Palette panel*: `Border.tool-panel`, width 370, left aligned. Rows spacing 10:
1. Two radio buttons, horizontal, spacing 8, one group: `Recent colors` (`ColorPickerWindow_Recent_colors`) and
   `Standard colors` (`ColorPickerWindow_Standard_colors`). Fluent radio look with accent hover (`CS:880-893`).
2. WrapPanel, items 21 x 21. The inner width is 344, so 16 swatches per row.

*Buttons* (same row, right and bottom aligned, horizontal, spacing 8):
- Pick from screen: width 38, padding 8,4, icon `AppIcons.ScreenColorPicker`, tooltip `Pick color from screen...`
  (`ColorPickerWindow_Pick_from_screen`).
- Pick from clipboard: width 38, padding 8,4, icon `AppIcons.ClipboardPaste`, tooltip `Pick color from clipboard`
  (`ColorPickerWindow_Pick_from_clipboard`).
- `OK` (`ColorPickerWindow_OK`), width 96, `IsDefault`, selection mode only.
- `Cancel` (`ColorPickerWindow_Cancel`), width 96, `IsCancel`, selection mode only.

### 7.4 Palette (`CPW.cs:311-358`)

- The checked radio comes from `ColorPickerOptions.RecentColorsSelected` (default true). Clicking a radio writes that
  option and rebuilds the swatches.
- Recent: `HelpersOptions.RecentColors`, newest first. Standard: the 32 colours of `ColorHelpers.StandardColors`
  (`CH:36-70`), in two rows of 16:
  - row 1: 000000, 404040, FF0000, FF6A00, FFD800, B6FF00, 4CFF00, 00FF21, 00FF90, 00FFFF, 0094FF, 0026FF, 4800FF,
    B200FF, FF00DC, FF006E
  - row 2: FFFFFF, 808080, 7F0000, 7F3300, 7F6A00, 5B7F00, 267F00, 007F0E, 007F46, 007F7F, 004A7F, 00137F, 21007F,
    57007F, 7F006E, 7F0037
- At most 32 swatches. Each is a Button 21 x 21, padding 1, border thickness 0, transparent background, holding a
  19 x 19 Border, radius 3, filled with the colour (alpha shows against what is behind; there is no checkerboard).
- Clicking a swatch: previous = current, then current = the swatch colour.

Recent colours (`CPW.cs:360-369`): remove any equal colour, insert at the front, trim to 32
(`HelpersOptions.RecentColorsMax`). "Equal" is `System.Drawing.Color` equality, which also compares whether the colour
is a named colour, so `Red` and `FromArgb(255, 0, 0)` can both be in the list. The list object is shared with the image
editor's recent colours (`ShareX/Infrastructure/ApplicationSettingsRuntime.cs:75-77`) and saved as
`ApplicationConfig.RecentColors` (`ApplicationConfig.cs:313`).

### 7.5 Behaviour (`CPW.cs:116-406`)

**Setting a colour** (`SetColor`, `CPW.cs:139-165`) updates every field from the RGBA colour, with an "updating" flag so
the field change handlers do nothing meanwhile:
- R, G, B, A = the bytes.
- H, S, B = `ColorToHSB` (`CH:102-145`) as degrees and percents, each rounded with `Math.Round` (banker's rounding).
- C, M, Y, K = `ColorToCMYK` (`CH:147-164`; black is 0,0,0,100), rounded the same way.
- Hex = `#` + `RRGGBB` upper case (alpha not shown).
- Decimal = `R<<16 | G<<8 | B`.
- Color name = the closest of the 140 named .NET colours (`KnownColor.AliceBlue` .. `YellowGreen`) by
  `|dR| + |dG| + |dB|` (alpha ignored; ties keep the earlier one, starting from Black), split into words at capitals with
  later words lower-cased, for example `Dark slate gray` (`CH:418-464`, `Helpers.cs:226-260`).
- Current preview = the colour; Previous preview = the previous colour, visible once there is one.
- The picker control gets the colour, unless the change came from the picker.

**Field edits** (ignored while updating or before the window is built):

| Field | New colour |
|---|---|
| R, G, B, A | `FromArgb(A, R, G, B)` |
| H, S, B | `HSBToColor(H/360, S/100, B/100, A)` (`CH:252-296`), keeping alpha |
| C, M, Y, K | `CMYKToColor` (`CH:302-318`), keeping alpha |
| Hex | trimmed text; if it is 8 characters long after removing leading `#` characters (a `#` is optional), read as `RRGGBBAA`; otherwise as `RRGGBB` with alpha 255 (`#` or `0x` prefix allowed). `0x` plus 8 digits is rejected (`CPW.cs:199-213`, `CH:170-218`). Anything else (wrong length, bad digits) is ignored with no error shown. Checked on every keystroke, and a valid value rewrites the box to `#RRGGBB` |
| Decimal | `DecimalToColor` RGB, alpha 255 |

So Hex (6 digits) and Decimal edits reset alpha to 255. After an HSB or CMYK edit the fields are recomputed from the
new RGB value, so a typed value can move by one.

**Clipboard** (`CPW.cs:116-135, 282-299`). When the window opens (both modes) and when the clipboard button is clicked,
the clipboard text is parsed with `ColorHelpers.ParseColor` (`CH:342-372`): trimmed, at most 20 characters, either
`#RRGGBB` / `0xRRGGBB` / `RRGGBB` (case-insensitive) or `r g b` / `r, g, b` / `rgb(r, g, b)` with values 0-255. A match
sets previous = current and current = the parsed colour (alpha 255). So in selection mode a colour on the clipboard
replaces the caller's colour as soon as the window opens.

**Previous swatch** (`CPW.cs:301-309`): left-press swaps current and previous. Ignored while there is no previous colour.

**Pick from screen** (`CPW.cs:221-280`):
- Normal path: minimize the window, wait 250 ms, open the screen colour picker overlay (`ScreenColorPickerWindow` with
  the task's `ScreenColorPickerOptions`), wait for it, restore the window state and activate.
- Selection mode with a caller-supplied picker function: hide the window, wait 250 ms, call it, then show and activate.
- If a colour came back: previous = current, current = the picked colour (with its alpha), add it to the recent colours,
  rebuild the palette. Errors are logged.

**Keyboard**: Escape closes (in selection mode that is Cancel) (`CPW.cs:401-406`). Enter presses OK in selection mode.
There are no other shortcuts.

**Close**: tool mode adds the current colour to the recent colours (`CPW.cs:100-106`).

### 7.6 Picker control (`ACP`)

A custom control: a square-ish colour box on the left and a vertical slider on the right.

- Size: min 300 x 260; 342 x 300 here. Slider 30 wide, 12 gap, box = the rest (300 x 300 here) (`ACP:41-42, 77-89,
  182-186`).
- Both are bitmaps computed pixel by pixel, always opaque (alpha is not shown). They are rebuilt on every colour change,
  mode change and resize (`ACP:217-273`). Pixel `(x, y)` uses `nx = x / (w-1)`, `ny = y / (h-1)`.
- Each has a 1 [dip] outline in RGB (95, 95, 95).
- Box marker: circle of radius 6 at the colour's position, drawn as a 3 [dip] black ring then a 1.5 [dip] white ring.
- Slider marker: rectangle from `slider.x - 3` to `slider.right + 3`, 10 high, centered on the value; 3 [dip] black
  outline then 1 [dip] white (`ACP:112-123`).

| Mode | Box x (left to right) | Box y (top = 1, bottom = 0) | Slider (top = 1) | Slider gradient |
|---|---|---|---|---|
| Hue | saturation | brightness | hue | full hue circle at S=V=1 |
| Saturation | hue | brightness | saturation | current H and V |
| Brightness | hue | saturation | brightness | current H and S |
| Red | blue | green | red | current G and B |
| Green | blue | red | green | current R and B |
| Blue | red | green | blue | current R and G |

The box gradient holds the slider's channel at its current value (`ACP:249-273`).

Mouse (`ACP:126-180`): a left press inside the box or the slider captures the pointer and sets the colour; moves while
captured update it; the release updates once more and releases. The press decides box or slider for the whole drag.
Positions are clamped to 0..1, so dragging outside the control keeps working. Alpha is kept. Each update raises
`ColorChanged`, which runs `SetColor` without pushing back into the control.

The HSV modes use the control's own `FromHsv` (`ACP:275-296`, standard sector formula, channels rounded with
`round(v x 255)`), not `ColorHelpers.HSBToColor`. The hue and saturation of the current colour are read back from RGB on
every move, so dragging to zero saturation or brightness loses the hue (it falls back to 0, red). This matches the
source; keep it or fix it knowingly.

### 7.7 Settings

| Field | JSON path | Default | Read / write |
|---|---|---|---|
| Palette choice | `DefaultTaskSettings.ToolsSettings.ColorPickerOptions.RecentColorsSelected` (or the task's own `ToolsSettings` when `UseDefaultToolsSettings` is false) | true | read at open, written on radio click |
| Screen picker | `...ToolsSettings.ScreenColorPickerOptions`: `Format` `"$HEX"`, `FormatCtrl` `"$r255, $g255, $b255"`, `InfoText` `"#$HEX"`, `ShowMagnifier` true (`ShareX.Avalonia/Windows/ScreenColorPickerOptions.cs:28-37`) | | passed to the overlay only |
| Recent colours | `RecentColors` (root of `ApplicationConfig`), list of colours, newest first, max 32 | empty | read and written (7.4) |

Settings are saved with the rest of the config; the window does not save on its own.

## 8. Colour picker dropdown (the settings colour buttons)

Sources: `CPD.axaml`, `CPD.cs`, `CPP.axaml`, `CPP.cs`, `ShareX.ImageEditor/Integration/EditorRecentColors.cs`.

Used for Application settings accent colour (min width 130, left aligned), the start screen accent (width 64), the task
settings canvas fill colour (min width 130), and inside the image editor.

Other colour fields do not use it. They use Avalonia's own controls directly: `ColorPicker` in the image converter,
image resizer and image watermark tools (`ImageConverterWindow.axaml:145`, `ImageResizerWindow.axaml:152`,
`ImageWatermarkWindow.axaml:102, 170`), and `ColorView` in Monitor test, Pin to screen options (in a button flyout),
the mouse highlighter settings and the image effects gradient panel (`MonitorTestWindow.axaml:136, 182, 196`,
`PinToScreenOptionsWindow.axaml:82, 89`, `MouseHighlighterSettingsControl.cs:137, 152`,
`GradientOptionsPanel.axaml.cs:85`). Those belong to the specs of their windows.

### 8.1 Button (`CPD.axaml:13-70`)

A normal Button (base look, height 40), content stretched, Grid `Auto,*,Auto`:
- Preview 24 x 24, margin right 6: `Checkered.Small` (radius 4, clipped) under a fill of the colour (radius 4). Two
  editor-only extras: a "border hole" (inner checkerboard, margin 5, radius 2) and an `A` label (14 Bold, dark grey
  #4E4E4E on light colours, #DEE0E1 on dark ones; a colour counts as light when alpha < 128 or
  `0.299R + 0.587G + 0.114B > 128`) (`CPD.cs:136-153`).
- Spacer.
- Chevron `EditorIcons.ChevronDown` at 10, `Text.Secondary`, class `open` while the popup is open.

Click toggles the popup (`CPD.cs:155-162`).

### 8.2 Popup (`CPD.axaml:72-88`, `CPP`)

- Placed below the button, 4 [dip] lower; light dismiss (a click outside closes it).
- Border: background `Background.Panel`, radius 8, padding 4, 1 [dip] `Border`.
- Content, top to bottom:
  1. Avalonia's built-in `ColorView` (Fluent, from `Avalonia.Controls.ColorPicker`) with the alpha slider and the
     colour preview on, `SelectedIndex = 1`, bound two-way to the colour. After load three palette entries are
     replaced: `count-13` = #EBEBEB, `count-7` = #141414, the last = Transparent (`CPP.cs:174-193`).
  2. A centered row, margin 4, spacing 12:
     - Screen picker button 40 x 32, padding 0, icon `EditorIcons.ScreenColorPicker` at 16, tooltip `Pick color from
       screen` (`ColorPickerPanel_Pickcolorfromscreen`). It closes the popup, opens the screen colour picker overlay
       (default options) owned by the host window, then sets the colour and adds it to the recent colours
       (`CPP.cs:195-228`).
     - Five recent colour slots, spacing 6: buttons 28 x 28, padding 0, hand cursor, checkerboard plus a fill with
       radius 4 and a 1 [dip] `Border` outline (2 [dip] `Text.Secondary` on hover); tooltip `#RRGGBB`, or `#AARRGGBB`
       when alpha < 255; click sets the colour. Unused slots: 28 x 28 outline, radius 4, opacity 0.6
       (`CPP.axaml:9-35`, `CPP.cs:124-172`).

### 8.3 Behaviour

- The colour is written to the bound setting on every change in the ColorView, while dragging too. For the accent this
  re-themes the app live.
- Recent colours: refreshed when the popup opens. When it closes with a colour different from the one it opened with,
  that colour goes to the front of the shared recent list (dedupe by ARGB value, max 32) (`CPP.cs:104-122`,
  `EditorRecentColors.cs:34-52`). This is the same list as `ApplicationConfig.RecentColors` (7.4).
- No keyboard handling of its own beyond what the Fluent controls do.

## 9. Not resolved

- **Framework looks, not checked at runtime:**
  - Whether the base SemiBold `TextBlock` style reaches `SelectableTextBlock` (message box text).
  - Whether `FontWeight=SemiBold` on `Button.primary` (start screen, icon pack prompt) survives `CS:99-102`, which sets
    every TextBlock inside a Button to Normal. String content becomes a TextBlock, so it is probably Normal.
  - Whether Button-level `Background`, `BorderBrush` and `BorderThickness` on `pack-card` and on the colour palette
    swatches beat the `/template/ ContentPresenter` setters in `CS:106-126`. If they do not, cards and swatches get
    `Control.Background`, a 1 [dip] border and the hover fill. `pack-card.selected` sets the presenter's BorderBrush
    explicitly, which suggests the presenter setters win.
  - Output box: what Enter does while the read-only multi-line text box has focus (Close is the default button).
  - When NumericUpDown commits a typed value (each keystroke or on Enter / focus loss), and where the caret goes when the
    Hex box is rewritten while typing.
  - Fluent defaults used as is: RadioButton, ComboBox dropdown, ToggleSwitch, ToolTip, MenuFlyout placement, Avalonia's
    `ColorView` (which tab `SelectedIndex = 1` is, and its full layout), the `popup-border popup-surface` classes from the
    image editor styles.
- **Image viewer:** file order inside a folder is `Directory.GetFiles` order, not sorted in code. Whether Avalonia
  `FullScreen` covers the taskbar the same way on every platform. What is left open after a second viewer opens over a
  first one (1.1): close-on-deactivate and the owner re-activation on close both fire, and the result was not tested.
  This keeps the item from `small-windows-spec.md` section 7 open.
- **Start screen and icon pack prompt:** whether configs from versions before 22.5 already contain `ShowStartScreen` and
  `ShowIconPackPrompt`. If they lack them, upgraders get the start screen (default true), which clears the icon pack
  flag, and never see the icon pack prompt. Not checked.
- **Not read:** `StartupManager`, `LanguageFlags`, `ShareXResources.Logo`, `DisplayDiagnosticsNative.cs` and
  `DisplayConfigHelper` beyond the awareness names, `WindowGeometryLog` beyond who writes it, `ScreenColorPickerWindow`
  (the screen colour overlay both pickers open), `AccentPalette` beyond `FillLight1` and `FillDark1`.
- **JSON form of `RecentColors`:** `System.Drawing.Color` through Newtonsoft with no custom converter in `SettingsBase`,
  so probably the type-converter string (`"Red"`, `"255, 128, 0"`, `"128, 255, 0, 0"`). Not verified.
- **Message box:** the checkbox overload has no owner parameter, so it always uses the "last active window" owner
  lookup.
- **Theme following:** `TM:82-86` re-themes every open window when the theme changes, which disagrees with
  `small-windows-spec.md` 0.5. Not tested at runtime.
