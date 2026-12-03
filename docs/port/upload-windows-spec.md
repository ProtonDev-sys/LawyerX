# ShareX 22.5 upload windows: 1:1 port spec

Fourteen windows that ask before, during and after an upload, written from the ShareX 22.5 Avalonia source in
`reference/sharex` for the Rust/egui rebuild. Paths are relative to that folder. Units, theme colours and base
control styles are the ones in `small-windows-spec.md` section 0; only what differs is repeated here.

Short names used in citations:

| Short | File |
|---|---|
| `CUS.axaml` / `CUS.cs` | `ShareX/Presentation/CustomUploaderSettings/CustomUploaderSettingsWindow.axaml` / `.axaml.cs` |
| `CUVM` / `CUM` / `KVE` | `.../CustomUploaderSettingsViewModel.cs` / `CustomUploaderSettingsModels.cs` / `CustomUploaderKeyValueEditor.axaml` |
| `CUI` | `ShareX.UploadersLib/CustomUploader/CustomUploaderItem.cs` |
| `DS.axaml` / `DS.cs` / `DSVM` / `DSPB` | `ShareX.UploadersLib/Presentation/DestinationSettings/DestinationSettingsWindow.axaml` / `.axaml.cs` / `DestinationSettingsViewModel.cs` / `DestinationSettingsPageBuilder.cs` |
| `TU.axaml` / `TU.cs` | `ShareX.UploadersLib/Presentation/TextUpload/TextUploadWindow.axaml` / `.axaml.cs` |
| `RW.axaml` / `RW.cs` | `ShareX.UploadersLib/Presentation/Response/ResponseWindow.axaml` / `.axaml.cs` |
| `PS.axaml` / `PS.cs` / `PSI` | `ShareX.UploadersLib/Presentation/ParserSelect/ParserSelectWindow.axaml` / `.axaml.cs` / `ParserSelectWindowIntegration.cs` |
| `SU.axaml` / `SU.cs` | `ShareX/Presentation/ShortenURL/ShortenURLWindow.axaml` / `.axaml.cs` |
| `UU.axaml` / `UU.cs` | `ShareX/Presentation/URLUpload/URLUploadWindow.axaml` / `.axaml.cs` |
| `CB.axaml` / `CB.cs` / `CBI` | `ShareX/Presentation/ClipboardUpload/ClipboardUploadWindow.axaml` / `.axaml.cs` / `...Integration.cs` |
| `DD.axaml` / `DD.cs` / `DDI` | `ShareX/Presentation/DragDropUpload/DragDropUploadWindow.axaml` / `.axaml.cs` / `...Integration.cs` |
| `BU.axaml` / `BU.cs` / `BUI` | `ShareX/Presentation/BeforeUpload/BeforeUploadWindow.axaml` / `.axaml.cs` / `...Integration.cs` |
| `AU.axaml` / `AU.cs` | `ShareX/Presentation/AfterUpload/AfterUploadWindow.axaml` / `.axaml.cs` |
| `MU.axaml` / `MU.cs` / `MUI` | `ShareX/Presentation/UploadConfirmation/MultiUploadConfirmationWindow.axaml` / `.axaml.cs` / `...Integration.cs` |
| `LF.axaml` / `LF.cs` | `ShareX/Presentation/UploadConfirmation/LargeFileUploadWarningWindow.axaml` / `.axaml.cs` |
| `FE.axaml` / `FE.cs` / `FEI` | `ShareX/Presentation/FileExist/FileExistWindow.axaml` / `.axaml.cs` / `...Integration.cs` |
| `UM` / `WT` / `TH` / `TM` | `ShareX/UploadManager.cs` / `WorkerTask.cs` / `TaskHelpers.cs` / `TaskManager.cs` |
| `AC` / `TS` | `ShareX/ApplicationConfig.cs` / `ShareX/TaskSettings.cs` |
| `CS` | `ShareX.Avalonia/Theming/ControlStyles.axaml` |

Strings: `ShareX/Localization/Strings.resx` for windows in `ShareX/`, `ShareX.UploadersLib/Localization/Strings.resx`
for the four UploadersLib windows. Cited by resource key.

## 0. Shared pieces

### 0.1 The header band (TU, SU, UU, CB, BU, AU, FE)

`Border` with `Background.Toolbar`, padding 18,12. Inside, a two column grid with 10 column spacing:

- an icon tile 40x40, radius 6, fill `Background.Panel`, with an `IconPresenter` of 20 in `Accent.Icon`, centred;
- a stack (spacing 2, vertically centred) with the heading (19, SemiBold, `Accent.Text`) and, when the window has
  one, a subtitle line (13, SemiBold from the base style, `Text.Secondary`).

The band has no bottom border (unlike the Response window header, 1.3). Body content then sits at margin 18,14
(left/right 18, top 14), and the button row at 18,0,18,18.

### 0.2 Buttons in these windows

The base `Button` style sets **Height 40** (`CS:86-87`). A window's `Button.compact` class that only sets `MinHeight`
does not lower it, so `compact` buttons in TU, SU, UU, CB, BU, MU, LF and the Response window are 40 tall. Classes that
set `Height` do change it: Destination settings `compact` (32), After upload `compact`/`icon-button` (40), Custom
uploader `icon-button` (30) and `key-value-button` (30x30).

- `compact` in TU/SU/UU/BU/MU/LF: MinWidth 96, padding 14,5. In CB: MinWidth 92.
- `primary` (`CS:157-191`): `ShareX.Brush.Accent` gradient fill, border `Accent.Border`, text and icons
  `Accent.Foreground` (#111111). Hover `SystemAccentColorLight1`, pressed `SystemAccentColorDark1`. Disabled: control
  background at opacity 0.35.
- Button text is 13 Normal (`CS:99-102`).
- `IsDefault="True"` buttons react to Enter, `IsCancel="True"` to Escape (Avalonia).

### 0.3 Cards

Every window's card style is: background `Background.Panel`, border 1 `Border`, radius 6 (MU/LF: radius 8, padding
14). Paddings per window are listed with the window.

### 0.4 Segmented section bar (RW, CUS)

`Border` `Background.Toolbar`, radius 6, padding 4, left aligned, holding a horizontal `ListBox`. Items: padding 11,6,
margin 0,0,3,0, radius 4, transparent; hover `Control.Background.Hover`; selected = `Accent` gradient fill with
`Accent.Foreground` text and icon. Each item is an icon (15) and its title 6 apart. Text is SemiBold (base TextBlock).

### 0.5 Prompts that wait for an answer

Five windows are questions a worker thread waits on (ShareX pushes a dispatcher frame or blocks on a
`TaskCompletionSource`). What each returns when it is closed without a button:

| Window | Opened by | Waits | Title bar close / Escape returns | Cite |
|---|---|---|---|---|
| Multi upload | `UM.UploadFile(string[])` when `files.Length > 10` and `ShowMultiUploadWarning` | yes | not confirmed, `DontShowAgain` as ticked | `MUI:39-76`, `UM:73,83-92` |
| Large file | `WT.DoUploadJob` when `ShowLargeFileSizeWarning > 0` and the data is larger | yes | not continue, `DontShowAgain` as ticked | `WT:373-381` |
| Before upload | `WT.DoUploadJob` when After capture task `ShowBeforeUploadWindow` | yes | not accepted (upload cancelled) | `BUI:37-57`, `WT:395-398` |
| File exist | `TH.HandleExistsFile` when `FileExistAction = Ask` and the file exists | yes | **the original path** (overwrite). Only Cancel and Escape return "" | `FE.cs:44,112-116,151-155`, `FEI:37-71` |
| Parser select | `{select:a|b}` in a custom uploader | yes | the first text (`SelectedText` starts at `Texts[0]`) | `PS.cs:50-51`, `PSI:37-78` |

A window that fails to open returns the same default as closing it (`MUI:71-75`, `FEI:66-70`, `PSI:72-77`), except
Before upload, which returns false (`BUI:49-53`).

## 1. Custom uploader settings

`CUS.axaml:1-731`. Title `CustomUploaderSettingsWindow_Title` "ShareX - Custom uploader settings". 1120x760, min
900x620, centred, resizable. One instance (`CustomUploaderSettingsIntegration.cs:36-55`); on close the config is saved
and menus refreshed. `.sxcu` files can be dropped on the window (`CUS.cs:212-229`).

### 1.1 Layout

Grid with columns 260 and *.

**Library (left)**: `Background.Toolbar`, right border 1 `Border`, padding 10. Rows Auto, Auto, Auto, *, Auto with 8
spacing:

1. "Uploader library" (16 SemiBold) over a count line (`field-label`: 12, `Text.Secondary`, SemiBold). Count:
   `"{0} uploader"` / `"{0} uploaders"` with no search, `"{0} of {1}"` while searching (`CUVM:99-103`). Right: a
   32x30 icon button (Help, 16) with tooltip "Custom uploader guide...", opens
   `https://getsharex.com/docs/custom-uploader`.
2. Search box, `dense` (MinHeight 30, padding 7,4), left padding 29, placeholder "Search uploaders", with a Search icon
   (15) at left 9.
3. Two equal buttons, 5 apart: **New** (primary, Plus icon) and **Import...** (Download icon). Icon and text 6 apart,
   centred.
4. The uploader list: rows margin 0,1 radius 4, each row a 29x29 tile (radius 4, `Background.Panel`) holding Braces
   (15, accent icon) then title (13 SemiBold) over host name (`field-label`), 8 apart, row margin 7,6. Selected row =
   accent gradient fill, all text and icon `Accent.Foreground`. Hover `Control.Background.Hover`.
   When the filtered list is empty: a centred Search icon (24, `Text.Secondary`) over `EmptyLibraryMessage`
   ("Create a custom uploader or import an .sxcu file." with no uploaders, else "No uploaders match this search.").
5. Bottom: three equal icon buttons 4 apart (Copy "Duplicate selected uploader", Upload "Export selected uploader...",
   Trash "Remove selected uploader"), enabled with a selection; then two equal buttons "Export all..." and
   "Clear all..." enabled when there are uploaders; then "Update folder..." only in developer mode.

**Editor (right)**: margin 16,12,16,10, rows Auto, Auto, *, Auto, 10 apart.

1. With a selection: a 42x42 tile (radius 6, `Background.Panel`, Braces 21 accent) and the title (20 SemiBold) over
   the host name (`field-label`).
2. The section bar (0.4): Overview (dashboard), Request (send), Body (braces), Response (reply), Test (flask).
3. The section (a vertical scroll, stack spacing 10, right margin 4). Each starts with its title (`section-title`: 20
   SemiBold `Accent.Text`). Cards (`card`: padding 12, radius 6). Card titles 14 SemiBold. Field labels `field-label`.
   - **Overview**: card "Identity" (spacing 7) with "Name" and a dense box, placeholder "Uses the request host when
     left empty". Card "Capabilities": a 2-column grid (7 spacing) of `choice-card`s (`Background.Main`, border 1,
     radius 4, padding 9,7) each holding a check box (Normal weight): Image uploader, Text uploader, File uploader,
     URL shortener, URL sharing service. Card "Endpoint": FilePath icon (20 accent) and "Endpoint" over the request
     URL (`description`: 12 `Text.Secondary`, wraps; trimmed).
   - **Request**: card "Endpoint" with a 120 wide Method combo (GET, POST, PUT, PATCH, DELETE) and the Request URL
     box (monospace `Cascadia Mono, Consolas`), 7 apart, labels 3 above. Below, two key/value editors side by side
     (8 apart), "Parameters" and "Headers", each 300 tall.
   - **Body**: card with "Body type" and a combo (max width 360): "No body", "Form data (multipart/form-data)",
     "Form URL encoded (application/x-www-form-urlencoded)", "JSON (application/json)", "XML (application/xml)",
     "Binary". Multipart and URL encoded: an "Arguments" key/value editor (330 tall) and, for multipart only, a 250
     wide card "Uploaded file" with "File form name" (monospace box) and the description "The multipart field name
     used to send the uploaded file.". JSON and XML: a card "Request data" with "Beautify" and (JSON only) "Minify"
     buttons at the right and a monospace multi-line box, min height 300. No body and Binary: a card with FileCode
     (28, `Text.Secondary`) over "This body type has no additional fields.".
   - **Response**: four cards, each a title and a monospace box: "Result URL" (with a right aligned "Test URL
     syntax..." button, Flask icon), "Thumbnail URL", "Deletion URL", "Error message".
   - **Test**: a 2-column grid (8 spacing) of five cards: Image uploader (image), Text uploader (file-text), File
     uploader (file-code), URL shortener (link), URL sharing service (share). Each: icon (18 accent) and title, then a
     combo of all uploaders (selected per type) and a primary "Test" button 5 apart. The whole section is disabled while
     a test runs.
4. Status line: top border 1, padding 2,8,2,0: CircleCheck (14 accent) and the status message (`field-label`).
   Starts as "Changes are applied immediately.".

With no selection, rows 0-2 are replaced by a card with Braces (34, `Text.Secondary`) over "Select an uploader to
edit" (17 SemiBold).

**Key/value editor** (`KVE`): border 1, radius 4, padding 12, `Background.Panel`. Header (SemiBold) and a 30x30 Plus
button ("Add"). Rows: name box (0.38*), value box (0.62*, monospace), and a 30x30 Trash button ("Remove"), 4 apart,
3 below each. Duplicate names get the tooltip "Duplicate names are not allowed." and only the first is kept
(`CUM:141-161`).

**Syntax test** (modal over the whole window, `Overlay.Modal`): a 720 wide card (max height 600, padding 16): Flask (21)
"Test URL syntax" (19 SemiBold) and a 32x30 close button; "Response text" box (230 tall, multi-line), "URL syntax" box,
"Result" (90 tall, read only, wraps); "Close" button (min width 84) at the right. Opens with the last test's response or
an example JSON (`{"status": 200, "data": {"link": "https:\/\/example.com\/image.png"}}`) and the uploader's result URL,
else `{json:data.link}` (`CUVM:399-423`). The result updates on every key with file name `example.png`
(`CUVM:478-501`); errors show "Error" and the message on the next line.

Every monospace box has a context menu of syntax tokens that inserts the token at the caret (`CUS.cs:236-270`):
request fields get `{input}`, `{filename}`, `{random:input1|input2}`, `{select:input1|input2}`,
`{inputbox:title|default_value}`, `{base64:input}`; response fields additionally get `{response}`, `{responseurl}`,
`{header:header_name}`, `{json:path}`, `{xml:path}`, `{regex:pattern|group}`, `{outputbox:title|text}`.

### 1.2 Behaviour

- Title of an uploader: its name, else the request URL's host without `www.`, else "Name" (`CUI:111-126`).
- New: `POST`, multipart body, empty everything; selected; "New custom uploader created." (`CUVM:239-243`).
- Duplicate: a copy appended and selected; "Custom uploader duplicated.". Remove: "Custom uploader removed.", the
  next row (or the last) selected; per-type selections pointing past it move down one, the removed one resets to the
  last (`CUVM:599-614`). Clear all asks "Remove all custom uploaders?" (Yes/No) and then "All custom uploaders removed.".
- Import (multi-select `*.sxcu`, or drop): each file added; "Imported {0} custom uploader(s).".
- Export: needs a request URL ("Request URL must be configured before exporting.") and at least one destination type
  ("At least one destination type must be selected before exporting."); writes JSON with defaults and nulls left out;
  "Exported {0}.". Export all writes `<title>.sxcu` per uploader into a folder: "Exported {0} custom uploader(s).".
- Searching matches title, host or request URL, case-insensitive (`CUVM:543-567`).
- Test (`CUVM:381-397, 427-476`): image and file uploaders send the ShareX logo as `Test.png`; text asks first in a Text
  upload window seeded "ShareX text upload test" and sends it as `Test.txt`; the shortener and sharing service send
  `https://getsharex.com`. Status "Testing {0}...", then "Test completed." / "Test failed." / "Test cancelled.". The
  result opens in the Response window.
- Escape closes the syntax test, else the window.

**LawyerX settings**: uploaders are `settings.destinations` (lx-core `Destination`); the five per-type selections are
names: `upload_to` (image), and new `upload_text_to`, `upload_file_to`, `shorten_with`, `share_with`, each falling back
to `upload_to` while unset. Body mapping: JSON = `Body::Text { content_type: "application/json" }`, XML =
`Body::Text { "application/xml" }`, Parameters = `query`.

## 2. Destination settings

`DS.axaml:1-86`, `DS.cs`, `DSVM`, `DSPB`. Title "ShareX - Destination settings". 1100x760, min 880x620, centred. One
instance; opening it again (or with a service) navigates to that service's page (`DestinationSettingsIntegration.cs`).
Escape closes (`DS.cs:81-88`).

Layout: column 220 with `Background.Toolbar`, padding 8, right border 1, holding the `SettingsNavigation` control
(search box and tree, the same control as Application settings); then the page.

Navigation (`DSVM:41-75`), four categories, each with its icon; selecting a category selects its first page:

- **Image uploaders** (image): Imgur, ImageShack, Flickr, Photobucket, Chevereto, vgy.me.
- **Text uploaders** (file-text): Pastebin, Paste.ee, GitHub Gist, uPaste, Hastebin, OneTimeSecret, Pastie, PrivateBin.
- **File uploaders** (file-upload): FTP / FTPS / SFTP, Dropbox, OneDrive, Google Drive, puush, Box, MEGA, Amazon S3,
  Google Cloud Storage, Azure Storage, Backblaze B2, ownCloud / Nextcloud, Immich, MediaFire, Pushbullet, SendSpace,
  Hostr, Lambda, img.fish, LobFile, Pomf, Seafile, s-ul, Streamable, Plik, YouTube, Shared folder, Email.
- **URL shorteners** (short-link): bit.ly, YOURLS, Polr, Firebase Dynamic Links, Kutt, Zero Width Shortener.

Page (`DSPB:994-1014`): a scroll with content margin 28,24,28,32, max width 780, left aligned. Title row (9 spacing):
the category icon (22, `Accent.Icon`) and the page title (24 SemiBold `Accent.Text`), 14 below. Then cards
(`section-card`: `Background.Panel`, border 1, radius 6, padding 12, 8 below), each a `section-title` (15 SemiBold,
margin 0,1,0,3) and its rows (spacing 4). A row is a 210 label column and the editor, 8 apart (`DSPB` `Row`).
Text boxes min width 300 / min height 32 / padding 8,4; combos min width 250; numbers 130 wide; buttons 32 tall,
padding 10,4. The pages are generated from `UploadersConfig` by reflection: account cards (OAuth, log in, API key),
album and folder pickers, list editors (FTP accounts) and a "Settings" card of every simple field.

**LawyerX** has no built-in services (a product decision: it uploads through custom uploaders only). The window
keeps ShareX's frame, navigation, search and four categories, and each category has one page, "Custom uploader"
(titled with its category's icon): a Settings card with the custom uploader that kind of upload goes to, chosen
from the uploaders marked for it (all of them when none is), and "Custom uploader settings...". With no uploaders
the card says how to add one. The main window's Destinations menu lists the same choices per kind.

## 3. Text upload

`TU.axaml:1-89`, `TU.cs`. Title "ShareX - Text upload". 680x560, min 480x380, centred, resizable. Not a single instance:
each call opens a new window (`TU.cs:156-176`).

- Header (0.1): FileText; "Text upload"; "Enter or paste the text you want to upload.".
- Card (`editor-card`, radius 6, margin 18,14): a borderless transparent multi-line text box, padding 12, no wrapping,
  both scroll bars on demand.
- Bottom (margin 18,0,18,18): character count at the left (`"{0:N0} character"` / `"{0:N0} characters"`, thousands
  separated, `Text.Secondary`) and, 7 apart at the right, "Cancel" (Escape) and "Upload" (primary; not default, Enter
  types a new line).
- Opening: when given no text and the clipboard holds text, the clipboard text is used; given text is selected and the
  box focused (`TU.cs:141-187`).
- Upload returns the text (even empty); Cancel or close returns nothing. `UM.ShowTextUploadDialog` uploads non-empty
  results as text (`UM:259-269`).

Hotkey **UploadText** opens it. The Custom uploader Test for text uploaders opens it seeded with the sample text.

## 4. Response

`RW.axaml:1-261`, `RW.cs`. Title "ShareX - Response". 820x600, min 620x440, centred. One instance: a new result
replaces the shown one and the window is restored and raised (`RW.cs:65-92`).

- Header: `Background.Toolbar`, bottom border 1, padding 20,18; a 44x44 tile, radius 10, **accent gradient** fill,
  Server icon 22 in `Accent.Foreground`; 14 apart, "Upload response" (24 SemiBold `Text`) over the summary (13,
  `Text.Secondary`, wraps): "Inspect the URLs and response returned by the destination." or, on error, "The upload
  completed with an error.".
- Body margin 16: the section bar (0.4) with Result (circle-check), Response info (info), Response text (code); then 8
  below, the panel:
  - **Result**: a card (padding 8) of buttons in a wrap panel, 6 apart, each an icon (15) and text: "Copy shortened
    URL", "Copy URL", "Open URL", "Copy thumbnail URL", "Copy deletion URL", each visible only when its value exists.
    8 below, a card with the read-only text: "Shortened URL:", "URL:", "Thumbnail URL:", "Deletion URL:" and on error
    "Error:", each name line then value, blocks separated by a blank line; empty: "No result details are available."
  - **Response info**: "Copy response info" and "Open response URL" (when there is one); the text: "Status code:"
    `(200) OK`, "Response URL:", "Headers:" (one `Name: value` per line), "Response text:". Without info: "No response
    information is available.".
  - **Response text**: "JSON format", "XML format", "Copy response"; a red (`TaskMode.Cancel.Border` #EF4444) line
    "Formatting failed." when formatting throws; the response in an **editable** text box.
- Text boxes: monospace (Cascadia Mono, Consolas) 12, padding 11, no wrap, transparent, read only except the response.
- Opened by the task list's "Show response" (`UploadInfoManager.cs:529`) and by Custom uploader tests.

## 5. Parser select

`PS.axaml:1-30`, `PS.cs`. Title "ShareX - Select". Sizes to content, min 200x50, not resizable, topmost, centred.
Buttons in columns of 10 (column spacing 6, row spacing 6, margin 8). Button: min height 38 (base Height 40 wins),
padding 12,7, font 16, all as wide as the widest. Empty texts are dropped. A click returns that text and closes;
closing returns the first text. Opened by `{select:a|b|c}` while an upload is evaluated (`CustomUploaderFunctionSelect.cs:43`).

## 6. Shorten URL and URL upload

`SU.axaml:1-88` / `UU.axaml:1-90`, `SU.cs` / `UU.cs`. Width 620, height sizes to content, min width 480, not
resizable, centred. New window per call.

- Header: ShortLink, "Shorten URL" (no subtitle) / Link, "URL upload" with the subtitle "URL to download and upload".
- Card (`input-card`, padding 12, margin 18,14), stack spacing 6: "URL" (SemiBold), a text box (min height 32, padding
  8,5, placeholder `https://example.com/long-url` / `https://example.com/file`), and a validation line (12,
  `SystemControlErrorTextForegroundBrush`) "Enter a valid HTTP, HTTPS, or FTP URL." shown when the trimmed text is
  not empty and not valid.
- Buttons at the right (spacing 7, margin 18,0,18,18): "Cancel" (Escape), "Shorten" / "Upload" (primary, Enter),
  enabled only for a valid URL: an absolute URI with scheme http, https or ftp (`ShareX/URLInputValidation.cs:34-40`).
- Opening: the clipboard text when it is a valid URL (`URLHelpers.IsValidURL`), selected; focus in the box.
- Result: the trimmed URL. Hotkey **ShortenURL** shortens it with the URL shortener; **UploadURL** downloads the file
  and uploads it (`UM:288-327`).

## 7. Clipboard upload (content viewer)

`CB.axaml:1-119`, `CB.cs`, `CBI`. Title "ShareX - Clipboard upload". 620x500, min 480x380, centred. One instance
(`CBI:37-57`).

- Header: Clipboard; "Clipboard upload"; the summary (trimmed): "Clipboard content: Image, Size: {0} × {1}",
  "Clipboard content: Text, Length: {0}", "Clipboard content: Files, Count: {0}", or "Clipboard is empty or contains
  unsupported data.".
- Card (`preview-card`, margin 18,14), one of: the image on a checkerboard (radius 5, image margin 10, uniform, hand
  cursor; a left press opens it in the image viewer); the text read only (padding 12, no wrap); the file paths as a
  list (padding 6); the empty message centred (margin 24, wraps).
- Bottom: "Don't show this window again" check box (Normal weight) at the left, only when opened from the main window;
  "Cancel" and "Upload" (primary, default) 7 apart, Upload disabled when empty.
- Check order: image, then text, then files (`CB.cs:78-127`). Upload sends the image as an image task, text as text,
  files as file uploads, then closes.
- Hotkey **ClipboardUploadWithContentViewer** opens it (no check box). The main window's clipboard upload opens it
  with the check box when `ShowClipboardContentViewer` (default true), and ticking it clears that setting
  (`UM:238-257`).

## 8. Drag and drop upload

`DD.axaml:1-56`, `DD.cs`, `DDI`. Title "ShareX - Drag and drop upload". Borderless, transparent, topmost, not in the
taskbar, not resizable. One instance.

- Size `DropSize` clamped 10..300 square (default 150). Placed in the primary screen's working area by `DropAlignment`
  (default BottomRight) and `DropOffset` (default 5) from the edges (`DD.cs:95-122`).
- Opacity `DropOpacity` (default 100) / 255, and `DropHoverOpacity` (default 255) / 255 while a supported drag is over
  it.
- One rounded surface (radius 10) filled with the accent gradient, border 2 (3 while dragging over) in
  `Accent.Foreground`. Centred stack (spacing 5, margin 6): Upload icon, size `clamp(size/3, 16, 42)`, shown when
  size >= 35; "Drop here" (SemiBold, `clamp(size/7, 10, 20)`, wraps), shown when size >= 55; both `Accent.Foreground`.
- Left press moves the window; right press closes it. Size-all cursor.
- Drop: files upload as files (with the >10 check), else a bitmap runs as an image task, else text uploads as text.
- Hotkey **DragDropUpload** opens it (`TH:852-861`).

## 9. Before upload

`BU.axaml:1-184`, `BU.cs`, `BUI`. Title "ShareX - Before upload". 900x560, min 720x460, topmost, centred. Opened (and
waited for) on the upload thread when the task's After capture tasks include `ShowBeforeUploadWindow`.

- Header: Upload; "Before upload"; the prompt (wraps): "{0} is about to be uploaded to {1}. You may choose a
  different destination." with the file name and the selected destination, or "Please choose a destination.".
- Body (margin 18,14,18,18), columns 360 and * (14 apart), rows * and Auto (10 apart):
  - Left card (padding 8): a band (`Background.Toolbar`, radius 6, padding 10,7) with Upload (16 accent) and
    "Destination" (SemiBold), 7 apart; then the destinations as radio buttons (Normal weight, min height 28, margin
    2,0, padding 7,1), list padding 4,2,4,8.
  - Right card: the preview on a checkerboard (image margin 10, uniform, hand cursor, left press opens the viewer,
    context menu "Copy preview image"), a size badge at the bottom right (margin 8, padding 7,3, radius 4, #CC202020,
    white 12) "{w} × {h}"; without an image: FileText (48, opacity 0.45) over the file name (or "No preview
    available"), max width 320.
  - Buttons right aligned, 7 apart: "Cancel" (Escape), "Upload" (primary, default).
- Destinations (`BU.cs:94-198`): only those that validate. Images: the image destinations except "File uploader", then
  the file destinations (choosing one sets the image destination to "File uploader"). Text: likewise with text
  destinations. Files: the file destinations. URLs: the shorteners. The custom ones read "Custom [{0}]" with the
  uploader chosen for that type.
- **LawyerX** lists its custom uploaders that way (image: "Custom [image uploader]", "Custom [file uploader]"); the
  choice applies to this upload only.

## 10. After upload

`AU.axaml:1-236`, `AU.cs`. Title "ShareX - After upload - {file path or name}". 940x580, min 760x460, centred, **not
activated** when shown. A new window per upload (`AfterUploadWindowIntegration.cs`). Shown after a successful upload
when After upload tasks include `ShowAfterUploadWindow` (`TM:294-297`).

- Header: CircleCheck; "Upload complete"; the URL (or file name), trimmed.
- Body (margin 18,14,18,18), columns * and 380 (14 apart):
  - Left card: band with Link and "Clipboard formats"; the format list (rows padding 8,6, margin 0,1, radius 4;
    selected = accent fill). Each row: a 130 column with the group (11, opacity 0.8) over the description, and the
    text (monospace 12, trimmed, tooltip) 10 apart. Double click copies the row. First row selected.
  - Right card: preview as in Before upload; empty: Link (48, 0.45) over "No image preview available"; context menu
    "Copy preview image".
  - Bottom row, 6 apart: five 40x40 icon buttons (15): Image "Copy image", Copy "Copy selected format", ExternalLink
    "Open link", File "Open file", Folder "Open containing folder"; "Close" (min width 96, Escape) at the right.
- Formats (`AU.cs:85-147`), in `LinkFormatEnum` order, skipping empty values and, unless the URL is an image file, the
  six image formats: Links "Full URL"; Forums "Full Image for Forums" `[img]$url[/img]`; HTML "Full Image as HTML"
  `<img src="$url">`; Wiki "Full Image for Wiki" `[$url]`; Links "Shortened URL"; Forums "Linked Thumbnail for Forums"
  `[url=$url][img]$thumbnailurl[/img][/url]`; HTML "Linked Thumbnail as HTML"
  `<a href="$url"><img src="$thumbnailurl"></a>`; Wiki "Linked Thumbnail for Wiki" `[$url $thumbnailurl]`; Links
  "Thumbnail"; Local "Local File path"; Local "Local File path as URI". For image URLs, each of
  `ClipboardContentFormats` (default none) follows under "Custom".
- Buttons: Copy image needs a preview; copy format needs a format; Open link needs a URL; the file buttons need the
  file to exist.
- Preview: the local image file, else the task image; for image tasks without one, the URL is downloaded.
- `AdvancedSettings.AutoCloseAfterUploadForm` (default false) closes it after 60 s.

## 11. Multi upload confirmation and Large file warning

`MU.axaml` / `LF.axaml` (same layout), `MU.cs` / `LF.cs`. Titles "ShareX - Upload files" / "ShareX - Large file
upload". Width 440, min 360, height sizes to content, not resizable, no maximize, topmost, not in the taskbar,
centred.

- Margin 18, rows 12 apart. A card (`message-group`: radius 8, padding 14) with a 2x2 grid (14 row, 16 column
  spacing): the icon (32, top) spanning both rows: Files in `Accent.Icon` / Warning in `TaskMode.Cancel.Border`
  (#EF4444); the message (15 Normal, wraps): "Are you sure you want to upload {0} files?" / "You are attempting to
  upload a large file."; the check box "Don't show this message again." (Normal).
- Buttons right aligned, 7 apart: "Upload" / "Continue" (primary, default) then "Cancel" (Escape).
- Multi: asked when more than 10 files are uploaded at once and `ShowMultiUploadWarning` (default true); ticking the
  box clears that setting whatever the answer (`UM:83-92`).
- Large file: asked when `ShowLargeFileSizeWarning` (MB, default 100, 0 = off) is above zero and the data is larger
  than that many MB (MiB with `BinaryUnits`); ticking the box sets it to 0; Cancel stops the task (`WT:373-381`).

## 12. File exist

`FE.axaml:1-162`, `FE.cs`, `FEI`. Title "ShareX - How should the file be saved?". Width 580, height sizes to content,
not resizable, topmost, centred.

- Header: Warning (in `Accent.Icon`); "A file with this name already exists"; "Choose a new file name or select how
  ShareX should continue.".
- Body (margin 18,14,18,18), rows 8 apart:
  1. Card (`panel-card`, padding 10,8): File (16 accent) and the full path (monospace, Normal, trimmed, tooltip).
  2. "New file name" (SemiBold) over a text box (min height 32, padding 8,5) holding the name without extension,
     focused and selected.
  3. Four `action-button`s (height 52, stretched, padding 11,6), each an icon (17 accent) and, 10 apart, a title
     (SemiBold) over a file line (12, `Text.Secondary`, trimmed, tooltip):
     - Edit "Use new name": `<new name><ext>`; enabled when the name is not empty and differs (case-insensitively) from
       the original.
     - File "Overwrite": the file name.
     - Duplicate "Use unique name": `GetUniqueFilePath`: `name (n).ext`, continuing an existing ` (n)` suffix
       (`FileHelpers.cs:357-381`).
     - Close (no colour) "Cancel" (Escape), no file line.
- Enter: the new name if it differs, else overwrite; Escape: cancel. Title bar close: overwrite (0.5).
- Used when saving and `ImageSettings.FileExistAction` = Ask (the default). Overwrite / UniqueName / Cancel answer
  without asking (`TH:829-849`).

## 13. Hotkey tasks and after upload tasks

| HotkeyType / task | Does | Window |
|---|---|---|
| UploadText | `UM.ShowTextUploadDialog` | Text upload |
| UploadURL | `UM.UploadURL` | URL upload |
| ShortenURL | `UM.ShowShortenURLDialog` | Shorten URL |
| ClipboardUploadWithContentViewer | `UM.ClipboardUploadWithContentViewer` | Clipboard upload |
| DragDropUpload | `TH.OpenDropWindow` | Drag and drop |
| FolderUpload | `UM.UploadFolder`: all files under a folder | (Multi upload when > 10) |
| AfterUploadTasks.ShowAfterUploadWindow | after a successful upload | After upload |
| AfterCaptureTasks.ShowBeforeUploadWindow | before each upload | Before upload |

## 14. Destinations each window needs

| Window | Needs |
|---|---|
| Custom uploader settings, Test | custom image, text, file uploader, URL shortener, URL sharing service |
| Text upload, Clipboard (text), Drag and drop (text) | a text destination: custom text uploader |
| Shorten URL | a URL shortener: custom URL shortener |
| URL upload, Clipboard (files), Drag and drop (files), Multi upload | a file destination: custom file uploader (images: image uploader) |
| Before upload | every image, text, file destination and shortener that validates |
| After upload | none (shows a finished result) |
| Destination settings | the custom uploader chosen for images, text, files and URL shortening |
