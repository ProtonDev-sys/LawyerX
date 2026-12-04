# ShareX 22.5 common dialogs: 1:1 port spec

The small shared windows other windows call: MessageBox, InputBox, OutputBox, ErrorWindow, ImageViewer,
ColorPicker, Print (with its preview), Stats, Display diagnostics, the icon pack prompt, and the update
windows (Downloader, UpdateMessage). Everything comes from the ShareX 22.5 Avalonia source in `reference/sharex`;
paths below are relative to that folder.

| Short | File |
|---|---|
| `MB.axaml` / `MB.cs` | `ShareX.Avalonia/Controls/MessageBox.axaml` / `.axaml.cs` |
| `IBW.axaml` / `IBW.cs` / `IBWI` | `ShareX.HelpersLib/Presentation/InputBox/InputBoxWindow.axaml` / `.axaml.cs` / `InputBoxWindowIntegration.cs` |
| `OBW.axaml` / `OBW.cs` / `OBWI` | `ShareX.HelpersLib/Presentation/OutputBox/OutputBoxWindow.*` / `OutputBoxWindowIntegration.cs` |
| `EW.axaml` / `EW.cs` / `EWI` | `ShareX.HelpersLib/Presentation/Error/ErrorWindow.*` / `ErrorWindowIntegration.cs` |
| `IVW.axaml` / `IVW.cs` / `IVVM` / `IVWI` | `ShareX.HelpersLib/Presentation/ImageViewer/ImageViewerWindow.*`, `ImageViewerViewModel.cs`, `ImageViewerWindowIntegration.cs` |
| `CPW.axaml` / `CPW.cs` / `ACP` / `CPWI` | `ShareX.HelpersLib/Presentation/ColorPicker/ColorPickerWindow.*`, `AdvancedColorPickerControl.cs`, `ColorPickerWindowIntegration.cs` |
| `PW.axaml` / `PW.cs` / `PPW` / `PH` / `PS` | `ShareX.HelpersLib/Presentation/Print/PrintWindow.*`, `PrintPreviewWindow.cs`, `ShareX.HelpersLib/Printer/PrintHelper.cs`, `PrintSettings.cs` |
| `SW.axaml` / `SW.cs` / `SC` / `HS` | `ShareX.HistoryLib/Views/StatsWindow.*`, `StatsCharts.cs`, `ShareX.HistoryLib/Models/HistoryStats.cs` |
| `DDW.axaml` / `DDW.cs` / `DDC` / `MLV` | `ShareX/Presentation/DisplayDiagnostics/DisplayDiagnosticsWindow.*`, `DisplayDiagnosticsCollector.cs`, `MonitorLayoutView.cs` |
| `IPP.axaml` / `IPP.cs` | `ShareX/Presentation/IconPackPrompt/IconPackPromptWindow.*` |
| `CS` / `TS` | `ShareX.Avalonia/Theming/ControlStyles.axaml` / `ToolStyles.axaml` |

English strings are quoted from the `Strings.resx` of the window's project. "ShareX" in titles becomes "LawyerX".

## 0. Shared conventions

### 0.1 Units and controls

Sizes are Avalonia dip (= egui points). From `CS`:

- **Button** (`CS:86-196`): Height 40, padding 10,6, 4 px corners, 1 px `Border`, `Control.Background` fill
  (hover `Control.Background.Hover`), text 13 px Normal. `primary` and `active`: the accent fill with
  `Accent.Foreground` text, `Accent.Border` border; hover `SystemAccentColorLight1`, pressed `Dark1`. Disabled:
  control fill at 35 % opacity.
- **TextBox** (`CS:520-529`): control fill, 1 px border (accent while focused), padding 8,6, 4 px corners,
  MinHeight 40.
- **CheckBox** (`CS:841`): 13 px SemiBold label (most dialogs set Normal).
- **tool-panel** (`TS:3-9`): `Background.Panel`, 1 px border, 4 px corners, padding 12.
- `Button.compact` is redefined per window (see each section).

### 0.2 Modal calls

ShareX's `XIntegration.Show` calls block (a nested dispatcher frame) until the window closes and then return the
answer. LawyerX's event loop cannot block, so each call carries what to do with the answer as data
(`boxes::Then`) and the app acts on it when the window closes (`crates/lawyerx/src/boxes.rs`, `boxwins.rs`).

### 0.3 Window hosting

MessageBox, InputBox, OutputBox, ErrorWindow, ImageViewer, ColorPicker and Print carry their own data and can be
open more than once, so they are one window kind keyed by number (`WinKind::Box(u64)`), not `commands::Dialog`
variants (which are one window each). Stats, Display diagnostics and the icon pack prompt are one window each and
are `Dialog` variants.

## 1. MessageBox (`MB`)

Window (`MB.axaml:1-12`): Width 480 (Min 360, Max 720), `SizeToContent="Height"`, not resizable, not in the taskbar,
`Background.Main`, centred on its owner (the active window) or, without one, on the screen and topmost
(`MB.cs:216-234`). Title = caption.

Layout (`MB.axaml:14-62`), two rows:

1. ScrollViewer, MaxHeight 420, vertical scroll only. Inside, margin 22,22,22,20, columns Auto,* with 16 apart:
   - Icon tile 48 x 48, 8 px corners, `Background.Panel`, top aligned; the icon 24 px. Hidden for `None`.
   - Message: SelectableTextBlock, 14 px, `Text`, wrapping, vertically centred in the row.
2. Footer: Border padding 14,12, `Background.Toolbar`, 1 px top border `Border`. Columns *,Auto 12 apart:
   - CheckBox (only with check box text), margin-left 8, Normal weight.
   - Buttons right aligned, 8 apart: MinWidth 88, Height 36 (default padding 10,6).

Icons (`MB.cs:309-333`): Error `CircleX` #EF4444, Question `Help` accent icon, Warning `Warning` #F59E0B,
Information `Info` accent icon.

Buttons (`MB.cs:352-388`): OK; OK Cancel; Abort Retry Ignore; Yes No Cancel; Yes No; Retry Cancel;
Cancel "Try again" Continue. The default button (`MessageBoxDefaultButton`, clamped to the count) has the `active`
(accent) class, is `IsDefault` and has focus when the window opens. Every label gets an access key on its first
letter or digit (`MB.cs:339-350`), so Alt+letter presses it.

Closing (`MB.cs:390-419`): the cancel result is OK for OK, Cancel for the four sets with Cancel, and none for Yes No
and Abort Retry Ignore. Closing the window (X, Alt+F4, Escape on the `IsCancel` button) answers the cancel result;
with none, the close is refused.

The check box variant (`MB.cs:172-180`) also returns whether it was ticked.

LawyerX: `crates/lawyerx/src/msgbox.rs`. Tab moves the focus between buttons (a 2 px ring once Tab is used),
Enter/Space press the focused one, Escape the cancel one. The window is fitted to its text after its first frame.

Used for (ShareX file:line -> LawyerX):

| ShareX | Message | LawyerX |
|---|---|---|
| `ShareX/TaskHelpers.cs:719` ConfirmFileDelete | "Do you really want to delete this file?", caption "ShareX - File delete confirmation", Yes No, check "Don't remind me again" (clears `ShowFileDeleteConfirmation`) | after capture/upload "Delete file" action (`boxwins.rs delete_file_asking`) |
| `ShareX/TaskHelpers.cs:2299` PinToScreenFromClipboard | "Clipboard does not contain an image.", "ShareX - Pin to screen", OK, Information | Pin from clipboard |
| `ShareX.HelpersLib/Helpers/FileHelpers.cs:676` RenameFile | "Rename file error:" + error, "ShareX - Error", OK, Error | History / Image history rename |
| `ShareX/ScreenRecordManager.cs:215, 401` | the error, "ShareX", OK, Error | a recording that fails |
| `ShareX/CaptureHelpers/CaptureCustomWindow.cs:47` | "Unable to find a window with specified window title.", "ShareX", OK, Information | Capture > custom window |
| `ShareX.HelpersLib/Printer/PrintHelper.cs:122` | "Printer "{0}" does not exist. ...", "Invalid printer name", OK, Information | printing with a missing override printer |
| `ShareX/Presentation/DisplayDiagnostics/DisplayDiagnosticsWindow.axaml.cs:128` | the error, "ShareX - Display diagnostics", OK, Error | saving the diagnostics report fails |

Not used where LawyerX has no such place yet: hotkey registration failures at startup (`HotkeyManager.cs:197-209`;
LawyerX shows failed hotkeys in its windows instead), ShareX's settings backup import / export, uploads, FFmpeg,
Steam and the tools not ported. The installer's messages (`main.rs`, before any window exists) stay native.

## 2. InputBox (`IBW`)

Window (`IBW.axaml:1-15`): 520 x 120, MinWidth 384, MaxWidth 1000, Min/MaxHeight 120 (only the width resizes),
cannot maximise, topmost, not in the taskbar, centred on the screen. Title "ShareX - {0}" with the caller's title
(default "Input").

Layout: margin 16, rows 12 apart: the TextBox (MinHeight 36, text vertically centred); then OK (primary,
IsDefault) and Cancel (IsCancel), right aligned, 7 apart. `Button.compact` here: MinWidth 96, MinHeight 32,
padding 14,5 (the base Height 40 still applies: 16 + 36 + 12 + 40 + 16 = 120).

Behaviour (`IBW.cs:47-78`): empty OK/Cancel texts fall back to "OK"/"Cancel". On open the window activates and
the box is focused with all of its text selected. OK returns the text (empty string if empty); Cancel or closing
returns nothing.

Used for: `{inputbox:title|default}` in custom uploaders (`CustomUploaderFunctionInputBox.cs:54`), and the remote
storage browser's new folder / rename (not ported).

LawyerX: `crates/lawyerx/src/inputbox.rs`.

## 3. OutputBox (`OBW`)

Window (`OBW.axaml:1-10`): 900 x 650, Min 520 x 360, centred on the screen. Title "ShareX - {0}" (default "Output").

Layout: margin 12, rows *,Auto 10 apart:
- Read-only TextBox, no wrapping, "Cascadia Mono, Consolas" 12 px, padding 10, scroll bars as needed.
- "Copy all" (left, compact) and "Close" (right, compact primary, IsDefault and IsCancel). Compact as InputBox.

Behaviour (`OBW.cs:41-79`): on open the box is focused with the caret at the start, or at the end with
`scrollToEnd`. Copy all puts the text on the clipboard (if not empty). Enter or Escape close.

Used for: `{outputbox:title|text}` in custom uploaders (`CustomUploaderFunctionOutputBox.cs:59`).

LawyerX: `crates/lawyerx/src/outputbox.rs`.

## 4. ErrorWindow (`EW`)

Window (`EW.axaml:1-14`): title "ShareX - Error", 760 x 560, Min 620 x 440, topmost, centred on the screen.

Layout (`EW.axaml:31-109`):
1. Header band: `Background.Toolbar`, padding 18,12; a 40 px tile (6 px corners, `Background.Panel`) with the
   `Warning` icon (20 px, `Accent.Icon`); 10 px gap; two lines 2 apart: "An error occurred" (19 px SemiBold,
   `Accent.Text`) and "Review the details below or use the available support options." (`Text.Secondary`).
2. Body, margin 18,14,18,18, rows Auto,*,Auto 10 apart:
   - The title in a card: `Background.Panel`, 1 px border, 6 px corners, padding 11,9, 14 px, wrapping.
   - The details: read-only TextBox, "Cascadia Mono, Consolas" 12 px, padding 9,7, no wrapping, scrolling.
   - Buttons, columns Auto,Auto,*,Auto,Auto,Auto 7 apart: "Send bug report", "Open log file" | "Continue"
     (primary, default), "Quit", "OK" (primary, default). `compact`: Height 36, MinWidth 104, padding 12,5.

Behaviour (`EW.cs:51-115`): Send bug report shows when there is a bug report link; Open log file when the log
file exists; Continue and Quit for an unhandled error, OK otherwise. An unhandled error is written to the log
first. On open the details box is focused with the caret at the end. Continue logs "ShareX continue." and closes;
Quit logs "ShareX closing. Reason: Unhandled exception." and shuts the app down; OK closes.

Used for: unhandled exceptions (`ShareX/Infrastructure/ApplicationDiagnostics.cs:110-114`, title = message,
details = exception + app title, log file, GitHub issues link) and a task's "Show errors" (`WorkerTask.cs:291-302`,
"Upload errors", OK only).

LawyerX: `crates/lawyerx/src/errorwin.rs`. LawyerX has no public issue tracker, so the bug report button stays
hidden (as ShareX does without a link).

## 5. ImageViewer (`IVW`, `IVVM`)

Window (`IVW.axaml:1-19`): title "ShareX - Image viewer", `WindowState="FullScreen"`, no decorations, not
resizable, topmost, placed on the active screen (`IVW.cs:66-69`).

Layout (`IVW.axaml:21-66`), one grid over the whole window on `Background.Main`:
- A Border filling it with `ShareX.Brush.Checkered` (30 px tiles: #272727 with #2E2E2E squares top-left and
  bottom-right; light #FFFFFF / #EBEBEB), clipping. The Image inside: centred, `Stretch="Uniform"`,
  `StretchDirection="DownOnly"` (never enlarged), with a MatrixTransform about its top-left.
- Status pill: `tool-panel`, padding 10,7, margin 16, centred at the top, visible with an image; Normal weight.
- Previous / next buttons: 72 x 96, margin 20, vertically centred at the left / right edge, not focusable, a 38 px
  `ChevronLeft` / `ChevronRight`; visible when stepping that way is possible.

Behaviour:
- Sources (`IVVM.cs:84-166`): a file (its folder's image files, `jpg jpeg png gif bmp ico webp`, found
  case-insensitively; only the file if it is not among them), a list (missing and non-image files left out, the
  selected index kept or clamped), or encoded bytes with a display name. A failed load leaves the window empty.
- Status (`IVVM.cs:233-255`): parts joined by "  |  ": "i / n" when there is more than one image, the file name
  (cut to 125 characters + "..." past 128), "W × H".
- Stepping (`IVVM.cs:168-190`): clamped at the ends (`SupportWrap` is off). A new image resets the zoom.
- Mouse (`IVW.cs:100-158`): left or right button release closes; middle resets the zoom; wheel with Ctrl zooms by
  1.2^notches (0.1 to 10) keeping the point under the pointer; wheel up / down steps back / forward.
- Keys (`IVW.cs:160-188`): Left / Right step; Escape, Enter, Space close.
- Losing the focus closes it once an image is shown (`IVW.cs:190-196`).
- With no file (`ShowImage()`), the window first asks for an image ("Open image"); nothing chosen, it closes.
- Animated GIFs play (`IVVM.cs:208-221`).

Used for (ShareX -> LawyerX):
- History "Show image preview" and preview click, Image history "Open image" / Enter on an image
  (`HW.cs:1097-1115`, `IHW.cs:958-1000`): the selected image with up to 100 items either side.
- Main window image preview click (`MainWindow.axaml.cs:585-601`): the task list's images.
- After capture window preview click (`AfterCaptureWindow.axaml.cs:296-301`).
- Tools > "Image viewer..." and the Image viewer hotkey task (`TaskHelpers.cs:1769-1772`).
- Not yet in LawyerX, wired at merge or later: Before/After upload and Clipboard upload previews, the image tools'
  previews, QR code, image effects, and the main window's `ThumbnailClickAction` ("Default" / "Open image viewer").

LawyerX: `crates/lawyerx/src/imageviewer.rs`. Differences: images are drawn one image pixel per screen pixel
(ShareX draws them at 96 dpi, so they are enlarged and blurred above 100 % scaling); the file is chosen before the
window opens; GIFs show their first frame.

## 6. ColorPicker (`CPW`, `ACP`)

Window (`CPW.axaml:1-12`): title "ShareX - Color picker", Width 790, MinWidth 760, `SizeToContent="Height"`, not
resizable, cannot maximise, centred on the screen. Opened from Tools > "Color picker..." and the Color picker
hotkey task (`TaskHelpers.cs:976-982`, `CPWI.Show`): a new window each time, in the taskbar, not topmost. (The
selection mode with OK / Cancel, `CPWI.PickColor`, serves ShareX's editors; LawyerX's editor has its own colours,
so it is not used.)

Layout, margin 16, rows 12 apart:
1. Columns 370,* 12 apart.
   - Left `tool-panel`: the picker control 342 x 300, centred; 10 below, "Color mode" and a ComboBox (Hue,
     Saturation, Brightness, Red, Green, Blue; 10 apart). Panel height 1 + 12 + 300 + 10 + 40 + 12 + 1 = 376.
   - Right `tool-panel`, rows 9 apart; every label centred above its box (4 apart), boxes 40 high with centred
     text, columns 8 apart: [Color name (read-only) | Hex | Decimal], [Red | Green | Blue | Alpha],
     [Cyan % | Magenta % | Yellow % | Key %], [Hue ° | Saturation % | Brightness %], [Current | Previous | Copy].
     Current / Previous: 40 high on `Checkered.Small` (8 px tiles), 1 px border, 4 px corners. Copy: a 40 px button,
     `Copy` icon, "Copy", 11 px `ChevronDown`, 8 apart; its flyout (below, right aligned): Copy all details, Copy RGB,
     Copy hexadecimal, Copy HSB, Copy CMYK, Copy decimal.
2. Left `tool-panel`, 370 wide: radio buttons "Recent colors" / "Standard colors" (8 apart), 10 below a wrap
   panel of 21 px cells (19 px swatches, 3 px corners, 1 px padding), at most 32. Right, bottom aligned, 8 apart:
   38 px buttons "Pick color from screen..." (`ScreenColorPicker` icon) and "Pick color from clipboard"
   (`ClipboardPaste`).

Picker control (`ACP`): the box is the width minus a 30 px slider and a 12 px gap; both drawn pixel by pixel from
the colour and mode (`ACP.cs:225-256`, its own HSV), framed in #5F5F5F; a ring (r 6, black 3 px under white 1.5 px)
in the box and a bar (slider width + 6, 10 high, black 3 / white 1) on the slider. Press and drag in either picks
(`ACP.cs:88-144`), keeping the alpha.

Behaviour (`CPW.cs`):
- Starts red; on open, a colour on the clipboard (`ColorHelpers.ParseColor`: `#RRGGBB`, `0xRRGGBB`, `RRGGBB`,
  `r, g, b`, `rgb(r g b)`, at most 20 characters) becomes current with red as previous.
- Every field follows the colour (`CPW.cs:114-140`): hex `#RRGGBB`, decimal RGB, HSB and CMYK rounded half to even.
- Typing: Hex (8 digits read as RGBA), Decimal (0..16777215, opaque), R/G/B/A (0..255), C/M/Y/K (0..100, keeps
  alpha), H (0..360) / S / B (0..100, keeps alpha). An emptied box counts as 0.
- Palette colours, Pick from clipboard and the screen colour picker make the old colour the previous one; clicking
  Previous swaps them. The screen pick hides the window, waits 250 ms, and adds the colour to the recent colours.
- Copy texts: all details (`MyColor.ToString`), "r, g, b", "#RRGGBB", "h°, s%, b%" and "c%, m%, y%, k%" with one
  decimal, decimal. Copying adds the colour to the recent colours. Closing (non-selection mode) does too.
- Recent colours: most recent first, no repeats, 32 at most; saved in the application settings (`RecentColors`).
  The radio choice is `ToolsSettings.ColorPickerOptions.RecentColorsSelected` (default task settings).
- Escape closes.

LawyerX: `crates/lawyerx/src/colorpicker.rs`. The screen pick uses LawyerX's screen colour picker; the colour comes
back to the window whatever the task's copy format is, and is not copied.

## 7. Print (`PW`, `PPW`, `PH`, `PS`)

Window (`PW.axaml:1-13`): title "ShareX - Print options", Width 470, `SizeToContent="Height"`, not resizable,
centred on its owner (the main window) or the screen.

Layout (`PW.axaml:35-130`):
1. Header band as ErrorWindow's (section 4): `Printer` icon, "Print options", "Configure image placement and
   scaling." (1 apart).
2. Options panel, margin 18,14,18,12: `Background.Panel`, 1 px border, 6 px corners, padding 14,12; a stack 6
   apart: "Margin:" | NumericUpDown (130 wide, 34 high, 0..1000, centred, with its spinner) | "px" (secondary), 8
   apart, 3 below; then check boxes (Normal weight, margin 0,1): "Auto rotate image", "Auto scale image", "Allow
   image to enlarge" (24 in), "Center image position" (24 in). The last two are enabled only with auto scale.
3. Buttons, margin 18,0,18,18, 7 apart: "Preview..." on the left; "Print" ("Print..." when the Windows print dialog
   is shown; primary, default, disabled in preview-only mode) and "Cancel" (cancel) on the right. `compact`:
   Height 36, MinWidth 92, padding 14,5.

Settings (`PS`, application settings `PrintSettings`): Margin 5, AutoRotateImage true, AutoScaleImage true,
AllowEnlargeImage false, CenterImage false, ShowPrintDialog true, DefaultPrinterOverride "". The window changes the
settings object directly, so changes stay even after Cancel.

Page (`PH.cs:117-160`): page bounds in hundredths of an inch (the default printer's, else 850 x 1100), drawn at 3x
(300 dpi) on white; the area is the page less the margin on each side. Auto rotate turns the image a quarter
clockwise when its orientation differs from the area's. Auto scale fits it in the area (not past 100 % unless
enlarging is allowed), at the area's corner or centred; without it the image is drawn unscaled (one pixel per
hundredth of an inch), clipped to the area. One image is one page.

Printing (`PH.cs:96-115`, `WindowsPrintDialog.cs`): with ShowPrintDialog, the Windows print dialog (PrintDlgEx: no
selection, no page numbers, no current page); else the override printer, or the default printer when the override
does not exist ("Printer "{0}" does not exist. Continuing with the Windows default printer. You can set the
default printer override in the application settings.", "Invalid printer name", OK, Information).

Preview (`PPW`): title "Preview", 850 x 900, Min 400 x 300; a row (margin 8, 8 apart) of "←", the page number,
"→", "Print", "Close"; under it the page on #696969 with padding 12, fitted. Print closes it once printed.

Used for (`TaskHelpers.cs:735-753`, `ApplicationSettingsViewModel.cs:877-884`): the "Print image" after capture task
(the window, or straight to printing with "Don't show image print settings dialog"); Application settings > Print >
"Image print settings..." (a screenshot of the active screen, preview only).

LawyerX: `crates/lawyerx/src/printwin.rs`, `crates/lx-platform/src/win/print.rs`. The override printer is used only
without the Windows print dialog (ShareX also applies it after the dialog, replacing the printer just chosen). The
page is placed on the whole sheet (ShareX's .NET drawing starts at the printable area's corner). Tests never print.

## 8. Stats (`SW`, `SC`, `HS`)

Window (`SW.axaml:12-18`): title "ShareX - Stats", 1060 x 900, Min 720 x 480, centred on the screen; one at a time
(`HistoryIntegration.cs:53-70`). Opened from the main window's "Stats..." (`MainMenuBuilder.cs:75`). Escape closes.

Page (`SW.axaml:117-343`): a vertical ScrollViewer over a panel with padding 24, `Background.Main`.
- Title row (margin bottom 14), columns 9 apart: `BarChart` icon 22 (`Accent.Icon`), "Stats" 24 SemiBold
  (`Accent.Text`), the subtitle (12, `Text.Secondary`, margin 6,4,0,0, trimmed): "Counting since {date} ·
  {N days}", and on the right Refresh (`Refresh` icon) and Share (`Share` icon, tooltip "Take a picture of these
  stats and run your after capture tasks on it.", enabled with data), 6 apart, default buttons (40, padding 10,6,
  icon and text 8 apart).
- Without data, one card (padding 24) with "Calculating statistics..." or "Nothing to count yet. Captures and
  uploads show up here once they are saved to history.", centred.
- Cards (`Background.Panel`, 1 px border, 6 px corners, padding 12), 8 apart:
  1. Total: "Total" (15 SemiBold, 3 below), the count (32 SemiBold), the rate ("about {0} a day", or "a week" under
     one a day); 32 to the right, vertically centred: the split bar (10 high: images, recordings, other, each at
     least 4 px, 2 apart, 3 px corners) and 12 below the legend (10 px swatch, name, count SemiBold, share in hint
     style; 7 apart, 22 between kinds).
  2. Four highlight cards, 8 apart: Today (count; "Images 12 · Recordings 2" or "nothing yet"), Past 7 days
     (count; "▲ 12%" green / "▼ 12%" red SemiBold hint + "vs previous 7 days", or "none in the 7 days before" /
     "none the 7 days before either"), Streak ("N days"; "your longest yet" or "longest {n} to {date}"), Busiest
     day (count and "Thu, Dec 3, 2026", or "—" and "nothing yet"). Values 26 SemiBold.
  3. Every day: header (margin bottom 10) "Every day" + "{active} of {N days} active"; "Less" [5 swatches] "More"
     (11 px, 6 apart, 10 px squares 3 apart); a span combo (Past year, All years, then each year, newest first;
     only when the history goes back past this year; MinWidth 140, MinHeight 32). The calendar
     (`SC StatsCalendar`): weeks as columns from the locale's first day of the week, rows Sun..Sat rotated to it,
     every other weekday named (10 px, muted), month names above (when 3 columns from the last), cell step 11..20
     px with 3 px gaps, 3 px corners; the past year shows as many weeks as fit (up to 53); years use 54 columns
     and get their own row headed by the year (All years). Levels: 0 empty, then the quartiles of the busy days
     shown. Days before the history began are outlined. Hover rings the day and tells its tally.
  4. Time of day: "Time of day" + "busiest 11:00–12:00"; filter buttons All / Images / Recordings (32 high, padding
     12,4, the chosen one `active`). The chart (230 high): a round scale (step 1/2/5/10 x 10^n of half the
     maximum), grid lines and values (10 px), 24 columns, bars with a 22 % gap and 4 px top corners, the peak
     hour in the peak colour, hours every 3 under them, and the four quarters (Night, Morning, Afternoon,
     Evening) with their share. Hover highlights the column and tells its tally.
  5. Day of the week (+ "busiest on Thursday") | Top apps captured; 6. Destinations | File types. Rows 26 high: the
     label (44 or 150 wide, SemiBold for the peak), a meter (10 high, 3 px corners), the share (12, right, at
     least 44 wide); "No data yet" when empty. Lists show the top 6, the rest folded into "Other".
- Palette (`SC StatsPalette`): the accent border colour, then the first two of five candidate hues at least 45°
  from it; peaks mixed 45 % toward white (dark) or 35 % toward black (light); the ramp from #313131 / #EBEBEF.

Counting (`HS`): every history item by local date and hour; recordings are video files and GIFs, images are
image files, the rest other files; past 7 days counts the 7 x 24 h before now, previous 7 days the 7 before
that; the streak counts back from today (or yesterday when today has nothing).

Share (`SW.cs:89-124`): the whole page drawn as it looks, without the title's buttons, run by the default after
capture tasks as a capture from "LawyerX".

LawyerX: `crates/lawyerx/src/stats.rs` (counting and text), `crates/lawyerx/src/statswin.rs`. LawyerX's history
does not record which uploader a file went to, so Destinations shows "No data yet". Dates use English formats.

## 9. Display diagnostics (`DDW`, `DDC`, `MLV`)

Window (`DDW.axaml:1-13`): title "ShareX - Display diagnostics", 900 x 740, Min 640 x 540, centred on the screen;
one at a time (`DisplayDiagnosticsWindowIntegration.cs`). Opened from the main window's Debug > "Display
diagnostics..." (`MainMenuBuilder.cs:570`). Escape closes. The report is read when it opens and on Refresh.

Layout, margin 12,0,12,12, rows 8 apart:
1. Toolbar (`tool-panel docked-top-toolbar`: padding 8, no top border, bottom corners 4): "Copy to clipboard"
   (`ClipboardCopy`), "Save as .txt..." (`SaveAs`), and "Refresh" (`Refresh`) on the right; `compact` 34 high,
   padding 10,4, icon and text 7 apart, 6 between.
2. `tool-panel`, padding 16,14, rows 10 apart: the `Monitor` icon (20, `Accent.Icon`) beside "Display layout"
   (`section-heading` 15) over "Include this report when you report a problem with scaling, multiple monitors or
   captures in the wrong place." (secondary, wrapping); the layout view (200 high); the legend, centred, 18 apart,
   12 px secondary text: "Primary monitor" (16 x 11, 2 px accent border), "Taskbar or app bar" (16 x 11 with a 3 px
   strip at 30 % text), "Mouse cursor" (8 px accent dot).
3. The report: `tool-panel` padding 1 around a read-only, unwrapped "Cascadia Mono, Consolas" 12 px box, padding 9.
4. Status: `CircleCheck` (success) and the text (secondary, trimmed), fading in over 0.15 s, gone after 4 s:
   "Copied the report to the clipboard." / "Saved the report to {path}".

Layout view (`MLV`): the monitors scaled to fit with 8 px padding, each shrunk by 1.5 px (3 px gaps), corners
min(6, a quarter of the shorter side), filled with `Control.Background.Hover`; the parts outside the working area
(taskbars, app bars) shaded with the text colour at 30 %, at least 4 px; the border 2 px accent for the primary, 1 px
text at 28 % otherwise; the number (SemiBold, 28 % of the shorter side, 11..30) with "W × H  ·  S%" (11 px) under it
when it fits; the cursor an accent dot (r 4) ringed in the panel colour.

Report (`DDC`): "ShareX display diagnostics", 26 "=", "Generated", then Findings (or "Nothing unusual detected."),
then sections: the app, Windows (edition, Windows 11 from build 22000, version, build.UBR), DPI awareness (thread and
process, system DPI, compatibility layers for the exe in HKCU and HKLM), Virtual screen (GDI, monitors combined,
UI screens combined, capture bounds, counts, same display format), each Monitor N (name, device, adapter, bounds,
working area and insets, display mode, scale, effective/angular/raw DPI, Windows scale factor, size in logical
pixels, the UI toolkit's view), Arrangement (left of / right of / above / below with edge offsets, overlaps, gaps),
Taskbars and app bars (main, secondary, other insets), Graphics adapters (with driver version and date), Cursor
(position, physical position, monitor), This window, Recent capture windows, Capture settings. Labels are padded to
30 characters after two spaces. Findings cover: not per-monitor v2, a DPI compatibility override, disagreeing
desktop bounds, a different screen count, a desktop left of / above the primary, virtualised modes, rotation, the UI
scale or position differing from Windows', mixed scaling (first), unaligned mixed-scale neighbours, overlaps, gaps,
a non-bottom taskbar, unexplained app bars, a logical / physical cursor mismatch.

Save (`DDW.cs:116-144`): "Save display diagnostics", file name "ShareX-display-diagnostics-yyyy-MM-dd-HHmmss.txt",
"Text file (*.txt)"; an error is shown in a message box (Error).

LawyerX: `crates/lawyerx/src/displaydiag.rs`, `crates/lx-platform/src/win/display.rs`. Where ShareX reports
Avalonia's view LawyerX reports its own (its monitor list, scaling, refresh rate and HDR). Not reported: the display
configuration's friendly name and connection type (the monitor's device name is used), and recent capture windows
(LawyerX does not record them: "Not recorded by LawyerX.").

## 10. Icon pack prompt (`IPP`)

Window (`IPP.axaml:1-14`): title "Choose your icons", Width 620, `SizeToContent="Height"`, not resizable, in the
taskbar, centred on its owner (the main window).

Layout (`IPP.axaml:76-161`):
1. Header: `Background.Toolbar`, padding 18,14; a 40 px tile (8 px corners, `Background.Panel`) with the `Theme`
   icon (20, `Accent.Icon`); 12 apart, "Choose your icons" (19 SemiBold, `Text`) over "ShareX has new icons. Pick the
   look you prefer." (secondary, wrapping), 2 apart.
2. Two cards, margin 18,16,18,0, 12 apart (`Button.pack-card`: `Background.Panel`, 2 px border, `Accent.Border` when
   selected, 10 px corners, padding 12; the hover fill on hover). Each: a preview (`Background.Main`, 8 px corners,
   padding 10,12) of eight icons in four columns (22 px, margin 0,6, `Text`) drawn in that card's pack (Region,
   Screen recording, Image upload, Image editor, Clipboard, History, Screen color picker, Settings); 10 below, the
   pack's name (15 SemiBold) with a `CircleCheck` (18, `Accent.Icon`) on the right when selected; 10 below, its line
   (12, secondary, wrapping): Modern "Clean line icons that follow your theme colors.", Legacy "Colorful, detailed
   icons in a classic style."
3. Margin 18,16,18,18: "You can change this anytime in Application settings." (11, secondary, wrapping) and
   "Continue" (primary, default; 8 px corners, MinHeight 38, padding 20,6, SemiBold).

Behaviour (`IPP.cs`): clicking a card sets `ThemeOptions.IconPack` at once (every window changes); Continue closes;
on close `ShowIconPackPrompt` is cleared and the settings saved. Shown once with the main window while
`ShowIconPackPrompt` is set (when ShareX starts hidden, the first time the main window opens).

Icon packs (`ShareX.Icons/README.md`, `LegacyIcons.cs`): every icon has the same key in both packs; Legacy icons are
full colour and some have a "-white" version used on dark backgrounds (a light foreground); the title bar buttons
(and the photo / pixel editors) always use Modern.

LawyerX: `crates/lawyerx/src/iconpack.rs`; both packs are embedded (`res/modern`, `res/legacy`) and
`crates/lawyerx/src/icons.rs` draws the chosen one. Application settings > Theme > "Icon pack" is now live. The
subtitle reads "LawyerX has new icons. Pick the look you prefer."

## 11. Downloader and UpdateMessage (not ported)

`DownloaderWindow` (560 x 310, "File downloader": download a file with progress and speed, verify an installer's
signature, Install) and `UpdateMessageWindow` (400 wide, "ShareX update is available": current and latest version,
View changelog, Yes / No) are only opened by ShareX's update checker (`UpdateChecker.cs:97`,
`GitHubUpdateManager.cs:83-88`, About's and the tray's "Check for updates", `TaskHelpers.cs:2830-2849`) and by the
FFmpeg download (`FFmpegDownloader.cs`, `FFmpegGitHubDownloader.cs`). LawyerX has no auto-updater and never
downloads FFmpeg (it uses one already on the PC), so nothing would open these windows; they are not ported, and
nothing in LawyerX points to them (no "Check for updates" entries are shown).
