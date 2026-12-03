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
