# ShareX 22.5 utility tools: 1:1 port spec

The ShareX.Tools windows LawyerX ports in this pass: Hash checker, Directory indexer, Clipboard viewer, Metadata,
Monitor test, Network monitor, Inspect window (with its picker overlay), Borderless window, Classic ruler, QR code,
OCR and Analyze image (with its options window). Everything comes from the ShareX 22.5 Avalonia source in
`reference/sharex`; paths below are relative to `reference/sharex/ShareX.Tools/Tools` unless they start with a
project folder.

Units, theme colours and the base control styles are the ones in `small-windows-spec.md` section 0 (Button 40 high,
padding 10,6; TextBox and ComboBox min height 40, padding 8,6; TextBlock SemiBold by default; CheckBox 13 SemiBold).
The tool windows use ShareX's base sizes, not the 32 px "Settings density" ones the settings windows use.

Shared tool styles (`ShareX.Avalonia/Theming/ToolStyles.axaml`):

| Class | Look |
|---|---|
| `Border.tool-panel` | `Background.Panel`, border 1 `Border`, radius 4, padding 12 (`TS:3-9`) |
| `Border.docked-top-toolbar` | padding 8, border 1,0,1,1, radius 0,0,4,4; its Grid has column spacing 6 (`TS:11-19`) |
| `TextBlock.section-heading` | font 15, `Text`, centred vertically (SemiBold, the TextBlock default) (`TS:21-25`) |
| `TextBlock.row-label` | Normal weight, `Text.Secondary`, centred vertically (`TS:27-31`) |
| `TextBlock.path-text` | Normal, ellipsis trimming, `Text.Secondary` (`TS:33-37`) |

English strings come from `ShareX.Tools/Localization/Strings.resx`, cited by key. "ShareX" in a window title
becomes "LawyerX".

How each window is reached in ShareX: the hotkey task (`ShareX/TaskHelpers.cs` `ExecuteJob`, lines 330-400) and the
Tools menu (`MainMenuBuilder`) call `ToolsIntegration.Show*` (`ShareX.Tools/Integration/ToolsIntegration.cs`), which
makes a new window each time (`Show`, line 271), except the Network monitor, which is a single window that is
brought forward (lines 115-134).

In LawyerX every tool window is a dialog window (`Dialog::Tool(Tool)`, `crates/lawyerx/src/tools.rs`); one of each
is open at a time and a second open brings it forward.

## 1. Hash checker

Files: `HashChecker/HashCheckerWindow.axaml` (`HCW.axaml`), `.axaml.cs` (`HCW.cs`), `HashCheckerViewModel.cs`
(`HCVM`), `HashCheckerContracts.cs`; the hashing is `ShareX.HelpersLib/Cryptographic/HashChecker.cs` (`HC`) and
`Crc32.cs`. Opened by `TaskHelpers.OpenHashCheck(filePath, taskSettings)` (`ShareX/TaskHelpers.cs:1012-1020`) for the
`HashCheck` hotkey task and Tools > Hash checker...; the file path is set when the task runs on a file (Explorer
"Hash check" or a watch folder), else empty.

### 1.1 Window

- Title `HashCheckerWindow_ShareX_Hash_Checker` = "ShareX - Hash Checker" (LawyerX: "LawyerX - Hash Checker").
- Width 700, MinWidth 700, `SizeToContent="Height"`, centred on screen (`HCW.axaml:13-16`). The height follows the
  content: it grows by one row (10 + 40) when "Compare two files" is ticked.
- Background `Background.Main`; content grid margin 16, three rows, row spacing 12 (`HCW.axaml:27-28`).
- `TextBox.hash-value` uses font Consolas; `Button.browse-button` has MinWidth 88 (`HCW.axaml:18-25`).

### 1.2 Layout

Panel 1, `tool-panel` (`HCW.axaml:29-76`):
- Row 0: grid `*,Auto`: "Files" (`HashCheckerWindow_Files`, `section-heading`) left; check box "Compare two files"
  (`HashCheckerWindow_Compare_two_files`, its text Normal weight) right, enabled while idle.
- Row 1, margin top 10: grid `100,*,Auto`, column spacing 10: label "File" (`row-label`), text box bound to the
  first path with placeholder "Choose a file or drop it here", button "Browse..." (`browse-button`). Both enabled
  while idle.
- Row 2, margin top 10, only when comparing: the same with "Second file", placeholder "Choose a second file or drop
  it here". This row is its own drop zone (`SecondFileDropZone`).

Panel 2, `tool-panel` (`HCW.axaml:78-118`): grid `100,180,*,Auto`, column spacing 10: label "Hash type"; a combo box
180 wide with CRC-32, MD5, SHA-1, SHA-256, SHA-384, SHA-512 (`HCVM:11-19`), default SHA-256 (`HCVM:40`), enabled
while idle; a progress bar 0-100, height 6, centred, visible while working; then either the "Check" button (icon
`search-check`, 8 between icon and text; enabled when it can check; visible while idle) or the "Stop" button (icon
`stop`, visible while working).

Panel 3, `tool-panel` (`HCW.axaml:120-156`): rows with spacing 10: "Results" heading; grid `100,*`: label (Result /
"First file hash" when comparing) and a read-only Consolas text box with the result, placeholder "Calculated hash
will appear here"; grid `100,*`: label (Target hash / "Second file hash" when comparing) and a Consolas text box,
read-only only when comparing, placeholder "Paste a hash to compare". Over the bottom of that text box (inset 1, 2
high) a green bar #36B37E when the hashes match, a red bar #E05252 when they differ.

There is no status line: `StatusText` is set by the view model but not bound in the XAML.

### 1.3 Behaviour (`HCVM`)

- `CanCheck` = idle, the first file exists, and (not comparing, or the second file exists) (`HCVM:78`).
- Match: both hashes non-blank and `Result == Target.Trim()` ignoring case; differ: both non-blank and not matching
  (`HCVM:81-83`).
- Check (`HCVM:124-205`): working; progress 0; result cleared; the target cleared when comparing; hash the first
  file; on success the result is the hash in upper case. When comparing, progress back to 0 and hash the second
  into the target (upper case). When not stopped: progress 100 and the "action completed" sound. Stop cancels.
  A failed or stopped hash leaves the boxes as they were at that point.
- On open with an existing first file the check starts at once (`HCW.cs:51-55`, `HCVM:115-121`).
- Browse opens a file picker titled "Select file" / "Select second file", all files, starting in the current file's
  folder (`HCW.cs:57-75`).
- Dropping a file on the window sets the first file; dropping on the second-file row sets the second; ignored while
  working (`HCW.cs:77-107`).
- Hashing (`HC:83-123`): reads the file, progress at most every 200 ms as read/length*100, 100 at the end; the hash
  bytes as hex. CRC-32 is the reflected 0xEDB88320 CRC with seed and final xor 0xFFFFFFFF, written big-endian
  (`Crc32.cs:33-38,64-69`), so it reads like every other CRC-32 tool.

### 1.4 LawyerX

- MD5 and the SHA family come from Windows' CNG (BCrypt, `lx_platform::os::hash`), CRC-32 from `crc32fast`; files are
  read 1 MB at a time on a worker thread (ShareX reads 8 KB through a CryptoStream).
- The notification sound: LawyerX plays no sounds yet (nothing greyed: the window has no control for it).

## 2. Directory indexer

Files: `DirectoryIndexer/DirectoryIndexerWindow.axaml` (`DIW.axaml`), `.axaml.cs` (`DIW.cs`),
`DirectoryIndexerViewModel.cs` (`DIVM`), `Indexer.cs`, `IndexerText.cs`, `IndexerHtml.cs`, `IndexerXml.cs`,
`IndexerJson.cs`, `FolderInfo.cs`, `HtmlHelper.cs`, `IndexerSettings.cs`, `IndexerDefault.css`.

Two ways in:
- Tools > Index folder... calls `TaskHelpers.OpenDirectoryIndexer` (`ShareX/TaskHelpers.cs:1075-1088`): the window,
  with the task's `ToolsSettings.IndexerSettings` and `BinaryUnits` from the application settings.
- The `IndexFolder` hotkey task calls `UploadManager.IndexFolder()` (`ShareX/UploadManager.cs:538-570`): no
  window; a folder picker, the index made with the task's settings, then uploaded as a text task whose file
  extension is the output's.

### 2.1 Window

- Title `DirectoryIndexerWindow_ShareX_Directory_Indexer` = "ShareX - Directory Indexer"; 980 x 680, min 820 x 580,
  centred (`DIW.axaml:12-17`). Background `Background.Main`, margin 16, rows `Auto,*,Auto`, spacing 12.
- Row 0, `tool-panel` (`DIW.axaml:21-37`), grid `Auto,*,Auto,Auto` spacing 10: heading "Folder"; the folder path
  (`path-text`, ellipsis; empty until a folder is chosen); "Browse..." (enabled while idle); "Generate output"
  with icon `folder-search` (enabled when idle and the folder exists).
- Row 1, grid `360,*` spacing 12 (`DIW.axaml:39-206`):
  - Left: a vertical ScrollViewer with a StackPanel, spacing 12, margin right 10, of `tool-panel`s:
    - "Index options" (rows spacing 8): "Output format" (label column 115, spacing 10) combo HTML / Text / XML /
      JSON; "Maximum depth" NumericUpDown 0-1000 (0 is unlimited); toggle rows (text Normal at the left, a
      ToggleSwitch without On/Off text at the right, MinHeight 30): Skip hidden folders, Skip hidden files, Folders
      only, then Show sizes and Add generated-by footer.
    - Only for Text: "Text output" (spacing 10): "Indentation" text box; "Empty line after folders" toggle.
    - Only for HTML: "HTML output" (spacing 9): "Display folder paths"; "Limit paths to root folder" (enabled only
      when Display folder paths is on); "Use custom CSS file"; a text box (placeholder "Select a CSS file") and
      "Browse..." (spacing 8), both enabled only with the custom CSS on.
    - Only for XML: "XML output": "Write information as attributes". Only for JSON: "JSON output": "Create parseable
      structured JSON".
  - Right: a `tool-panel` with padding 0: header (margin 12) "Generated output" and, once there is output, "Ready to
    save or upload" in `Accent.Text` (Normal) at the right; an indeterminate 4 px progress bar while indexing; then
    (margin 12,0,12,12) the output in a read-only Consolas text box without wrapping (not for HTML), or, for HTML,
    icon `file-code` 44 over "The HTML index was generated successfully. HTML preview is unavailable, but the output
    is ready to save or upload.", or, before any output, icon `folder-tree` 44 over "Choose a folder and generate
    output. Nothing is saved until you use Save as or Upload." (both centred, max width 390, spacing 10,
    `Text.Secondary`, Normal).
- Row 2, grid `*,Auto,Auto` spacing 8: the error message (Normal, `TaskMode.Cancel.Border` #EF4444, wrapping);
  "Save as..." (icon `save`); "Upload" (icon `upload`); both enabled when there is output.

### 2.2 Behaviour

- On open the folder picker ("Select folder to index") shows at once; a chosen folder is indexed at once
  (`DIW.cs:57-61`, `DIVM:139-157`).
- Generate output: writes the options into the settings, clears output and error, indexes on a worker; an exception
  becomes the error text (`DIVM:168-192`).
- Changing the output format re-indexes when the folder exists (`DIVM:217-226`). Other options only take effect on
  the next Generate output.
- Save as: a save dialog "Save directory index", name "Index for <folder name>", filters "<EXT> file" (`*.<ext>`) and
  all files, written as UTF-8 with BOM; the window then closes (`DIVM:194-205`, `DIW.cs:94-122`).
- Upload: uploads the output as a text task named with the output's extension, then closes (`DIVM:207-215`,
  `ShareX/TaskHelpers.cs:1081-1087`).
- Dropping a folder on the window sets it without indexing (`DIW.cs:124-139`).

### 2.3 The index (`Indexer*.cs`)

- Scan (`Indexer.cs:57-103`): sub folders (hidden skipped when asked) recursively until `MaxDepthLevel` (0 =
  unlimited; at the limit a folder is listed but not read); files unless "Folders only" (hidden skipped when asked),
  sorted by name; an unreadable folder stays empty. `Update` (`FolderInfo.cs:57-65`) sorts sub folders by name and
  totals size, file and folder counts. Names sort as .NET's culture-aware `CompareTo`.
- Sizes `ToSizeString` (`ShareX.HelpersLib/Extensions/NumberExtensions.cs:75-83`): under 1000 (1024) "N B", else
  two decimals and KB, MB... (KiB, MiB... with binary units).
- Text: folder rows `indent*level + name [size]` (size only when the folder is non-empty), files at level+1 with
  their size; empty lines after folders when asked; trimmed; footer "_" repeated to the footer's length, then
  "Generated by ShareX Directory Indexer on yyyy-MM-dd at HH:mm:ss UTC. Latest version can be downloaded from:
  https://getsharex.com" (`IndexerText_Generated_by`). Line ends CRLF.
- HTML: doctype, head with UTF-8 meta, `X-UA-Compatible`, title "Index for <name>", the CSS (custom file, else
  `IndexerDefault.css`) in a style element; each folder an `h1`-`h6` (level+1, at most 6) with the name (or the full
  path, or the path from the root folder's name with "Limit paths") and, when not empty, a `FolderInfo` span "size
  (n files, n folders)"; a `MainFolderBorder` / `FolderBorder` div with a `ul` of files (`FileSize` spans), then
  the sub folders. Footer div "Generated by <a href=...>ShareX Directory Indexer</a> on ... UTC". Text through
  `URLHelpers.HtmlEncode` (HTML entities, then every character above 127 as `&#n;`).
- XML: `XmlWriter`, indented, UTF-8 declaration; `Folder` with `Name`/`Size` as attributes (or elements), `Files` of
  `File`, `Folders` of `Folder`.
- JSON: Json.NET indented; parseable `{ "Name", "Size", "Folders": [..], "Files": [{ "Name", "Size" }] }`, or
  simple `{ "<folder>": [ {sub folders}..., "file names"... ] }`.

### 2.4 LawyerX

- The index is `lx_core::indexer` (same text byte for byte, CRLF). The footers name LawyerX: "Generated by LawyerX
  Directory Indexer on ... UTC." The text footer drops ShareX's "Latest version can be downloaded from: <ShareX
  site>" sentence and the HTML footer has no link, because LawyerX has no public download site.
- Options are read from and written to the default task settings (`ToolsSettings.IndexerSettings`), as the Tools
  menu does in ShareX; a hotkey row's own Tools settings are not used for this window.
- The `IndexFolder` hotkey indexes on the UI thread after the folder is picked (ShareX uses a worker); LawyerX's
  scan is fast enough that this is not noticed on normal folders.

## 3. Clipboard viewer

Files: `ClipboardViewer/ClipboardViewerWindow.axaml` (`CVW.axaml`), `.axaml.cs`, `ClipboardViewerViewModel.cs`
(`CVVM`), `ClipboardViewerData.cs` (`CVD`); the snapshot is `ShareX.HelpersLib/Helpers/AvaloniaClipboard.cs:128-169`
and `ShareX.HelpersLib/ClipboardData.cs`; the image area is `ShareX.Tools/Controls/ImageComparisonSlider.cs` (`ICS`).
Opened by `TaskHelpers.OpenClipboardViewer` (`ShareX/TaskHelpers.cs:1416-1419`) for the `ClipboardViewer` hotkey task
and Tools > Clipboard viewer....

### 3.1 Window

- Title "ShareX - Clipboard Viewer"; 900 x 580, min 720 x 460, centred (`CVW.axaml:13-18`). Background
  `Background.Main`, margin 16, columns `250,*` spacing 12.
- Left `tool-panel`, rows spacing 10 (`CVW.axaml:35-82`): "Formats" heading with the count at the right ("1
  format" / "{n} formats", Normal, `Text.Secondary`); a ListBox of format names, items padded 10,8, each a
  `file-text` icon (`Text.Secondary`) and the name (Normal, ellipsis) 10 apart. With no formats: icon
  `clipboard-clear` 40 over "No formats", centred, spacing 8.
- Right `tool-panel` with padding 0 (`CVW.axaml:84-148`): header (margin 12), grid `*,Auto,Auto` spacing 8: the
  format name (`section-heading`, ellipsis) over its details (Normal, `Text.Secondary`, spacing 2); "Refresh"
  (icon `refresh`); "Clear" (icon `trash`, enabled with formats). Below (margin 12,0,12,12) a 1 px `Border` box,
  radius 4, holding: a read-only Consolas text box (padding 12, no wrap) for text; the image control for images;
  else icon `clipboard-list` 48 over the empty message (max width 360, centred, spacing 10).
- Details: "Image  |  {w} × {h} px" or "Text  |  {n:N0} characters"; before a format is chosen "Select a format to
  inspect its contents" and the title "Clipboard content".
- Empty message: "The clipboard is empty"; with a format chosen "This format contains no previewable content"; if
  the clipboard cannot be read "Unable to read the clipboard\n{error}".

### 3.2 Behaviour

- Refresh on open and on Refresh: snapshot every format; keep the chosen format when it is still there, else the
  first (`CVVM:76-108`). Clear empties the clipboard and refreshes (`CVVM:110-115`).
- Preview (`CVD:76-114`): PNG, `image/png` and `Bitmap` bytes decode as images; `DeviceIndependentBitmap` (CF_DIB)
  and `Format17` (CF_DIBV5) are converted to images; file lists are the paths, one per line; other raw bytes are
  `Convert.ToHexString` (upper case, no spaces); strings as they are.
- Format names (`AvaloniaClipboard.cs:133-142`): text is `UnicodeText`, files `FileDrop`, the bitmap `Bitmap`, CF_DIB
  `DeviceIndependentBitmap`, CF_DIBV5 `Format17`, registered formats by their names (`PNG`, `HTML Format`, ...).
- The image (`ICS:245-270`, `ICS:210-240`): scaled to fit the box both up and down, centred, edges rounded to whole
  pixels, over a checkerboard of 12 px cells #EBEBEB / #CDCDCD. A left click opens the image in ShareX's Image viewer
  (`CVW.cs:42-49`).

### 3.3 LawyerX

- The snapshot is read with Win32 (`lx_platform::os::tools::clipboard_snapshot`), listing formats in the clipboard's
  own order. Standard formats Avalonia has no name for show as `CF_TEXT`, `CF_LOCALE`, ... (Avalonia's own names for
  these are not documented); GDI handles (metafiles, palettes, private formats) have no preview.
- Raw formats are read up to 256 KB each, so a huge private format cannot stall the window.
- Clicking the image does nothing: LawyerX has no Image viewer yet (Tools > Image viewer... is greyed out).

## 4. Metadata

Files: `Metadata/MetadataWindow.axaml` (`MW.axaml`), `.axaml.cs` (`MW.cs`), `MetadataViewModel.cs` (`MVM`),
`MetadataService.cs`, `MetadataReader.cs` and the format readers (`ImageMetadataReader.cs`, `TiffMetadataReader.cs`,
`IsoBaseMediaMetadataReader.cs`, `MatroskaMetadataReader.cs`, `RiffMetadataReader.cs`, `AsfMetadataReader.cs`),
`MetadataStripper.cs`. Opened by `TaskHelpers.OpenMetadataWindow(filePath)` (`ShareX/TaskHelpers.cs:1036-1040`) for
the `Metadata` hotkey task and Tools > Metadata....

### 4.1 Window

- Title "ShareX - Metadata", or "ShareX - Metadata - {file name}" once a file is open; 900 x 650, min 700 x 500,
  centred (`MW.axaml:12-17`, `MVM` `WindowTitle`).
- Background `Background.Main`, margin 16, rows `Auto,*` spacing 12.
- Row 0, `tool-panel`, rows spacing 8 (`MW.axaml:37-77`): grid `Auto,*,Auto,Auto,Auto` spacing 10: icon `file-search`
  28 (`Text.Secondary`); the file name (`section-heading`, ellipsis) over its path (`path-text`), spacing 2 ("No
  file selected" / "Open or drop any supported file" without a file); "Open..." (`folder-open`, enabled when idle);
  "Copy all" (`copy`, enabled when idle with tags); "Strip metadata..." (`eraser`, enabled when idle and the format
  can be stripped). Under it, while busy, an indeterminate progress bar 5 high.
- Row 1, `tool-panel` padding 0 (`MW.axaml:79-176`): header (margin 12) grid `*,260,Auto` spacing 10: "Metadata"
  heading and the tag count 8 apart ("1 tag" / "{n:N0} tags", Normal, `Text.Secondary`); a 260 wide search box
  ("Search metadata", enabled with tags) with a `search` icon drawn inside its right end (margin -38,0,12,0). Below
  (margin 12,0,12,12) a scroll list of groups (margin right 10): each a 1 px `Border` box, radius 4, 7 apart; a header
  on `Control.Background`, padding 10,7, with the group name (`section-heading`) and "{n} tags" at the right; then
  rows (grid `190,*` spacing 12, min height 32, margin 10,2): the tag (Normal, `Text.Secondary`, wrapping) and the
  value (selectable, Normal, `Text`, wrapping); a value holding a web address is `Accent.Text`, underlined, with a
  hand cursor, and a click opens the address. With no groups: icon `tag` 48 over the message (max width 420).
- Strip confirmation (`MW.axaml:179-208`): the modal overlay; a `tool-panel` 470 wide, padding 18, rows spacing 14: a
  `warning` icon 24 in #EF4444 and "Strip all metadata?" (`section-heading`), 10 apart; "This permanently removes
  all non-essential metadata from the selected file. This action cannot be undone." (Normal, wrapping); right
  aligned "Strip metadata" (`eraser`) and "Cancel", 8 apart.

### 4.2 Behaviour (`MVM`)

- On open: read the file given, else show the "Open file" picker (starting in the file's folder).
- Opening a file (picker or drop; ignored while busy or if it does not exist) clears the search and reads it on a
  worker: messages "Reading metadata...", then "No metadata was found in this file" or (with tags but none matching)
  "No metadata matches the current search"; an error shows "Unable to read metadata\n{error}".
- Each value's web address is the first `https?://[^\s]+` match, ignoring case.
- Search: the trimmed text, matched against group, tag and value ignoring case; groups are formed by name ignoring
  case, in order of first appearance.
- Copy all: for each group "# {group}" then "    {tag}: {value}" lines, a blank line between groups, end trimmed.
- Strip: confirmation, then `MetadataStripper.Strip` on a worker, the action-completed sound, and a fresh read; a
  failure shows "Unable to strip metadata\n{error}".

### 4.3 LawyerX

- The readers and the stripper are `lx_core::metadata`, a port of the C# readers (they use no third-party library);
  numbers are formatted as .NET does (checked against .NET). File System dates are shown in the local time zone.
- Strip writes a temporary file and renames it over the original (ShareX uses `File.Replace`): hidden, system,
  archive and read-only attributes and the creation time are kept, but ACLs and alternate data streams (such as
  `Zone.Identifier`) are not.
- XMP is read with a small XML reader: UTF-8 packets only, no DTDs, at most 256 levels deep.
- Text cut at 4096 UTF-16 units drops a half surrogate pair at the end instead of keeping it.
- The `StripMetadata` hotkey task asks for a file and strips it (`ShareX/TaskHelpers.cs:1042-1073`); a failure shows
  LawyerX's notice instead of ShareX's error box.

## 5. Monitor test

Files: `MonitorTest/MonitorTestWindow.axaml` (`MTW.axaml`), `.axaml.cs` (`MTW.cs`), `MonitorTestViewModel.cs`
(`MTVM`), `ShareX.Tools/Controls/MonitorTestPatternControl.cs` (`MTPC`). Opened by `TaskHelpers.OpenMonitorTest`
(`ShareX/TaskHelpers.cs:1782-1785`) for the `MonitorTest` hotkey task and Tools > Monitor test....

### 5.1 Window

- Title "ShareX - Monitor Test"; no decorations, not in the taskbar, not resizable, topmost (`MTW.axaml:14-18`). On
  open it covers the whole monitor under the pointer (else the primary) and takes focus (`MTW.cs:39-56`).
- The surface is black under the pattern control (`MTW.axaml:42-56`).
- The panel (`MTW.axaml:58-252`), shown while `ControlsVisible` (initially on): a `tool-panel` 720 wide, padding 16,
  margin 16, centred at the top; rows spacing 12:
  - "Monitor test" (`section-heading`) over "Choose a test pattern and adjust its properties" (Normal,
    `Text.Secondary`), spacing 2; at the right an icon-only `close` button, tooltip "Close".
  - Five equal mode buttons, spacing 8, icon and text 7 apart: Grayscale (`contrast`), RGB (`palette`), Gradient
    (`blend`), Pattern (`grid`), Motion (`move-horizontal`); the current one has class `active` (accent fill,
    `Accent.Foreground` ink).
  - A 1 px top border in `Border`, padding top 12, then the mode's options in grids with a 96 label column, spacing 12,
    rows 8 apart, values right aligned (min width 52, Normal):
    - Grayscale: "Brightness" slider 0-255 and its value.
    - RGB: "Color" colour button (swatch 24 with radius 4 and border, the `#RRGGBB` text 10 apart) opening a 320 x 320
      ColorView flyout below it; "Red", "Green", "Blue" sliders 0-255.
    - Gradient: "Direction" combo (Horizontal, Vertical, Forward diagonal, Backward diagonal); "Colors": two colour
      buttons side by side, spacing 8 (start, end).
    - Pattern: "Pattern" combo (Horizontal lines, Vertical lines, Checkerboard); "Cell size" slider 1-100.
    - Motion: "Direction" combo (Vertical bars, Horizontal bars); "Speed" slider 100-2000 with "{n} px/s" (value
      column 76).
- Defaults (`MTVM`): Grayscale, brightness 255, RGB 255,0,0, gradient white to black Vertical, Horizontal lines size 5,
  Vertical bars at 500 px/s.

### 5.2 Patterns (`MTPC`)

- Grayscale and RGB fill the screen with the colour (values rounded and clamped to 0-255).
- Gradient: a linear gradient from the start to the end colour; Horizontal from left middle to right middle,
  Vertical top middle to bottom middle, Forward diagonal top left to bottom right, Backward diagonal top right to
  bottom left.
- Pattern: white, tiled every `2 x size` (size rounded, at least 1) with black cells: a `2s x s` bar (horizontal
  lines), an `s x 2s` bar (vertical lines), or two `s x s` squares on the diagonal (checkerboard).
- Motion: white with black bars 50 wide, 100 apart, starting at `offset % 100 - 50` and moving at the speed
  (clamped 100-2000) every 16 ms; the offset restarts when Motion is chosen.

### 5.3 Input (`MTW.cs`)

- On the surface: left click shows or hides the panel, right click closes; the wheel in Motion mode changes the speed
  by 50 per step (100-2000). Clicks and the wheel on the panel stay on the panel.
- Keys: Escape closes, Space shows or hides the panel, Left and Right step through the modes (wrapping).

### 5.4 LawyerX

- The window is a tool dialog made borderless, topmost and out of the taskbar over the monitor under the pointer.
- The colour flyout is LawyerX's own compact colour view (a saturation and value square, a hue strip, the hex value);
  Avalonia's ColorView also has palette and component tabs that are not reproduced.
- The pattern is drawn as a texture at the screen's own pixels, so one-pixel cells stay sharp at any scale.

## 6. Network monitor

Files: `NetworkMonitor/NetworkMonitorWindow.axaml` (`NMW.axaml`), `.axaml.cs`, `NetworkMonitorViewModel.cs` (`NMVM`),
`NetworkMonitorProbe.cs`, `NetworkMonitorEventLog.cs`, `NetworkMonitorContracts.cs`,
`ShareX.Tools/Controls/NetworkMonitorChart.cs` (`NMC`). Opened by `TaskHelpers.OpenNetworkMonitor`
(`ShareX/TaskHelpers.cs:1787-1798`) for the `NetworkMonitor` hotkey task and Tools > Network monitor...; one window,
brought forward when opened again (`ToolsIntegration.cs:115-134`). The log file is `<Logs>/NetworkMonitor.log`.

### 6.1 Window

- Title "ShareX - Network Monitor"; 1080 x 760, min 840 x 620, centred. Margin 16, rows `Auto,Auto,*,1.15*`, spacing 12.
- Row 0, `tool-panel` (`NMW.axaml:93-144`), grid `*,Auto,Auto,Auto` spacing 8: a status dot (11, radius 6, margin
  8,0,6,0; `Text.Secondary`, `Status.Success` when connected, `Status.Error` when disconnected; on every probe it
  pulses: opacity 1, 0.2 at 35 %, 1 at 70 % over 0.6 s) and the status text (18 SemiBold, 14 from the dot):
  "Checking...", "Connected.", "Disconnected.", "Paused"; "Target" over a 235 wide combo; "Check every" over a 78
  wide combo (labels `metric-label`: Normal, `Text.Secondary`, spacing 3); at the bottom "Start" (`play`) or "Pause"
  (`pause`), icon and text 7 apart.
- Row 1: four `metric-card`s (panel fill, border 1, radius 6, padding 14,11), spacing 10: a `metric-label` over the
  value (21 SemiBold), spacing 2: Current latency, Average latency, Availability, Disconnects.
- Row 2, `tool-panel` padding 0: header (margin 12,10): `line-chart` icon (`Accent.Icon`) and "Latency history" 8
  apart; "Range" label and a 150 wide combo (Last 5 minutes, Last 15 minutes, Last hour, Last 6 hours, Session).
  The chart, margin 10,0,10,10.
- Row 3, `tool-panel` padding 0: header (margin 12,10): `list-restart` icon and "Connection events"; "Copy all"
  (`copy`), "Clear log" (`trash`), both enabled with events; "Open log..." (`file-text`). A column bar
  (`Background.Toolbar`, borders, margin 10,7, columns 165 and *, spacing 12): "Date", "Status". The list: rows
  padded 10,8 with a bottom border; the date (Normal) and the status (SemiBold, `Status.Success` / `Status.Error`);
  selected rows take the accent fill. With no events: `activity` 34 over "No connection changes recorded yet."
  (spacing 7).

### 6.2 Behaviour (`NMVM`, `NetworkMonitorProbe.cs`)

- Monitoring starts when the window opens. Each round: probe; if it failed and the state is not already
  disconnected, wait 1 s and probe again; then record the result; then wait the interval (default 2 s; 1, 2, 5, 10,
  30 s). Pause stops (status "Paused" only if nothing was settled yet).
- A probe pings every server of the target at once (two second timeout) and the fastest answer wins. Targets:
  Automatic (recommended) = Cloudflare 1.1.1.1, Google DNS 8.8.8.8, Quad9 9.9.9.9; or one of them.
- Every probe is a sample (kept 24 hours); the cards: current latency "{0:0} ms" or "—"; average and availability
  ("{0:0.0}%") over the samples in the chosen range; disconnects = disconnect events.
- A change of state inserts an event at the top (at most 1000) and appends "yyyy-MM-dd HH:mm:ss - Connected." to the
  log. The list shows the date as "G" (e.g. 12/3/2026 10:44:56 PM).
- Copy all: the events oldest first, one log line each. Clear log empties the log file, then the list. Open log...
  creates the file if needed and opens it.

### 6.3 Chart (`NMC`)

- Nothing under 120 x 80. Plot area: from (52, 12), size (w - 64, h - 42). Colours: text (142,148,158), grid
  (142,148,158) at alpha 55, good line (48,187,108), failure (235,78,78), 2 px lines.
- The span: the range back from now, or for Session from the first sample (a minute when none); under a second it
  becomes the last minute. No samples in it: "No latency samples yet." (12) centred.
- Scale: the highest good latency rounded up to 25, at least 50; five grid lines with "{0:0} ms" labels (11) at
  (2, y - 7); times ("t", e.g. 10:43 PM) under the left, centre and right.
- Samples are joined by lines; a failed sample sits on the bottom line; a segment is red unless both ends succeeded.

### 6.4 LawyerX

- Pings use Windows' ICMP API (`IcmpSendEcho`) on worker threads. ShareX's "no network interface" check is not made
  (it only changes an error text the window never shows).
- The log is `NetworkMonitor.log` in LawyerX's `logs` folder.
- Dates in the list and the chart's times use the en-US forms of "G" and "t" (ShareX follows the current culture).
- Where many samples fall on one point of the chart's width, only those that change the line's colour are drawn.

## 7. Inspect window and its picker overlay

Files: `InspectWindow/InspectWindowWindow.axaml` (`IWW.axaml`), `.axaml.cs` (`IWW.cs`), `InspectWindowViewModel.cs`
(`IWVM`), `InspectWindowService.cs` (`IWS`), `InspectWindowPickerOverlay.axaml` (`IWPO.axaml`), `.axaml.cs`
(`IWPO.cs`); `ShareX.HelpersLib/Native/WindowInfo.cs` and the `WindowStyles` enum
(`ShareX.HelpersLib/Native/NativeEnums.cs:1597`). Opened by `TaskHelpers.OpenInspectWindow`
(`ShareX/TaskHelpers.cs:1411-1414`) for the `InspectWindow` hotkey task and Tools > Inspect window....

### 7.1 Window

- Title "ShareX - Inspect Window"; 940 x 650, min 800 x 540, centred. Margin 16, rows `Auto,*` spacing 12.
- Row 0, `tool-panel`, grid `Auto,Auto,*` spacing 8: "Pick window" (`region`), "Pick control" (`pointer`), and a
  combo of windows (placeholder "Select window", Normal): each item a 20 px icon (else `window` in `Text.Secondary`)
  and "{title}  —  {process}" (ellipsis), 8 apart. Opening the combo reads the list again.
- Row 1, grid `300,*` spacing 12:
  - Left, spacing 12: a `tool-panel` (padding 16), rows spacing 8: the 16 px window icon (else `window` 16) and the
    title (`section-heading`, wrapping, at most 3 lines), 8 apart; under it (spacing 5) the subtitle (Normal,
    `Text.Secondary`, wrapping) and, with a target, a badge (`Control.Background`, border, radius 4, padding 7,3)
    "Window" or "Control". Without a target: "No target selected" / "Pick a window or control to inspect its
    properties".
  - For a top-level window, a second `tool-panel` (padding 16), rows spacing 12: "Window settings"; a ToggleSwitch
    "Always on top" (Normal); "Opacity" (`row-label`) with "{n}%" at the right over a slider 10-100 snapping to 10.
  - Right, `tool-panel` padding 0: header (margin 12): "Window information"; "Copy all" (`copy`) and "Refresh"
    (`refresh`), both enabled with a target. Then (margin 12,0,12,12) a scroll list: for each detail a `row-label`
    and, 5 below, a read-only Consolas text box (padding 10,8, min height 40, top aligned when it has several
    lines), 10 apart. Without a target: icon `inspect-window` 48 over "Pick a target to inspect its window
    properties".

### 7.2 Details (`IWVM` `UpdateWindowInfo`)

Window handle `0x{handle:X8}`; Window title; Class name; Process name (no extension); Process file name; Process
identifier; Window rectangle and Client rectangle as "X: {x}  Y: {y}  |  Width: {w}  Height: {h}" (the frame from
DWM's extended frame bounds, else GetWindowRect; the client area on the screen); Window styles and Extended window
styles: the value cast to `WindowStyles` and written by .NET's `Enum.ToString`, one name per line. Copy all: each
name and value on two lines, a blank line between details.

The subtitle is "{process}  |  {class}" (or whichever exists). The title is "Untitled window" when empty.

### 7.3 Behaviour

- Pick window / Pick control (`IWW.cs:56-95`): the window hides; an overlay covers each screen; a left click picks
  the window under the point (`WindowFromPoint`, then its root for Pick window), the window shows again and inspects
  it; a right click or Escape cancels. The window's own handle is never inspected.
- The list (`IWS:52-97`): visible, uncloaked windows with a title and a size, not `Progman` or `Button`, not this
  window, sorted by title (current culture, ignoring case). Choosing one inspects it as a window.
- Refresh reads the window again. Always on top sets HWND_TOPMOST / HWND_NOTOPMOST; Opacity makes the window layered
  with alpha `round(n / 100 x 255)` (100 % removes the layered style). Both apply at once to top-level windows.
- The overlay (`IWPO.axaml`): no decorations, topmost, not in the taskbar, background #19000000, a cross pointer; a
  `tool-panel` (padding 18,12) at the top centre, margin 16: `crosshair` 20 and "Click a window to inspect  |  Esc
  to cancel" (or "Click a control to inspect  |  Esc to cancel"), Normal, 10 apart.

### 7.4 LawyerX

- The overlay is a layered Win32 window per monitor (the dim and the panel as one image, the panel drawn by egui), so
  the desktop shows through as in ShareX.
- Tests never change a real window: the topmost and opacity setters are not called by any test.

## 8. Borderless window

Files: `BorderlessWindow/BorderlessWindowWindow.axaml` (`BWW.axaml`), `.axaml.cs`, `BorderlessWindowViewModel.cs`
(`BWVM`), `BorderlessWindowManager.cs` (`BWM`), `BorderlessWindowSettings.cs`, `BorderlessWindowInfo.cs`. Opened by
`TaskHelpers.OpenBorderlessWindow` (`ShareX/TaskHelpers.cs:1356-1366`) for the `BorderlessWindow` hotkey task and
Tools > Borderless window...; the `ActiveWindowBorderless` task toggles the foreground window directly
(`TaskHelpers.cs:1368-1387`) with the task's "Keep taskbar visible".

### 8.1 Window

- Title "ShareX - Borderless Window"; width 580 (min 520), height to its content, not resizable, centred.
- Margin 16, rows spacing 12:
  - `tool-panel`: "Window" (`section-heading`, margin bottom 10); "Window list" (`row-label`, column 100, spacing 10)
    with a combo of windows (16 px icons, "{title}  —  {process}", placeholder "Select window"; read again when it
    opens); "Window title" with a 44 high text box (placeholder "Enter a window title manually"), margin top 10;
    the error under it (margin 110,8,0,0, Normal, #EF4444, wrapping).
  - `tool-panel`, rows spacing 10: "Options"; toggle rows (min height 32, text Normal at the left, switch at the
    right): Remember window title, Close after toggling, Keep taskbar visible.
  - Grid `*,Auto` spacing 12: "Toggle again to restore the original border and window size." (Normal,
    `Text.Secondary`) and "Toggle borderless" (icon `resize`), enabled when the title is not blank.

### 8.2 Behaviour

- Settings (`ToolsSettings.BorderlessWindowSettings`): RememberWindowTitle (true), WindowTitle (""), AutoCloseWindow,
  ExcludeTaskbarArea. The title box starts with the remembered title when remembering. Toggles save at once.
- Choosing a list entry puts its title in the box; typing clears the error.
- Toggle (`BWVM:116-150`): find the window (`NativeMethods.SearchWindow`: `FindWindow` with the exact title, else the
  first process whose main window title contains it, ignoring case); none: "Unable to find a window with the
  specified title."; else toggle it, remember the title (or clear it), sound, and close if asked.
- `BWM`: a window toggled before gets its rectangle (GetWindowRect) and styles back; otherwise (restored from
  minimized first) it loses WS_CAPTION, WS_MAXIMIZEBOX, WS_SYSMENU, WS_THICKFRAME and WS_EX_CLIENTEDGE,
  WS_EX_DLGMODALFRAME, WS_EX_STATICEDGE, and is placed over its monitor (or the monitor's working area), with
  SWP_FRAMECHANGED | SWP_NOOWNERZORDER | SWP_NOZORDER.

### 8.3 LawyerX

- The search's second step looks at visible, unowned top-level windows in z-order, which is what .NET's
  `Process.MainWindowHandle` resolves to in practice.
- Tests check the style change (`lx_core::winstyle::borderless`) and never touch a real window.

## 9. Classic ruler

Files: `ClassicRuler/ClassicRulerWindow.axaml` (`CRW.axaml`), `.axaml.cs` (`CRW.cs`), `ClassicRulerOptions.cs`,
`ShareX.Tools/Controls/ClassicRulerOverlayControl.cs` (`CROC`). Opened by `TaskHelpers.OpenClassicRuler`
(`ShareX/TaskHelpers.cs:1971-2006`) for the `ClassicRuler` hotkey task and Tools > Ruler... (the `ruler` icon; the
`measure` icon's "Measure..." is the newer RulerWindow, `OpenRuler`). Options come from the task's region capture
options: ShowInfo, UseCustomInfoText, CustomInfoText, ShowMagnifier, UseSquareMagnifier, MagnifierSize,
MagnifierPixelCount, BackgroundDimStrength, DimAllExceptSelection, ShowCenterCrosshair, ShowScreenCrosshair, and
DetectWindows / DetectControls for the window outlines.

### 9.1 Window

- Title "ShareX - Ruler"; no decorations, not resizable, not in the taskbar, topmost, black background
  (`CRW.axaml:6-11`). Before it shows it captures every monitor as one screenshot and covers the whole desktop;
  content is laid out in physical pixels (`CRW.cs:66-95`). Windows (and controls) are listed on a worker, topmost
  first, for outlining.
- Keys are ignored for 500 ms after opening. Ctrl+C copies the measurement; Escape closes on its release; other keys
  go to the control (`CRW.cs:153-180`).

### 9.2 Interaction (`CROC`)

- Left press: on a handle (15 DIP circles at the corners and edge middles) resizes, inside the rectangle moves,
  elsewhere starts a new one (a click without dragging 4 px takes the hovered window's rectangle). While drawing,
  Shift keeps it square (on screen), Ctrl moves it. Right press while drawing cancels the new rectangle; a right
  click inside the rectangle removes it, elsewhere closes the ruler.
- Keys: arrows move the pointer (no rectangle) or the rectangle; Ctrl resizes from the bottom right, Alt from the top
  left; Shift moves 10 px; Delete removes the rectangle.
- With no rectangle the topmost detected window under the pointer is outlined.

### 9.3 Drawing (`CROC` `Render`)

- The screenshot at 1:1; the dim (BackgroundDimStrength %, black) except over the rectangle (or the hovered window
  unless DimAllExceptSelection).
- The rectangle: a 1 px accent outline through its outer pixels with 5/5 dashes in the halo colour (black or white,
  whichever contrasts with the accent) at alpha 230; ticks of 5 px every 10 px and 15 px every 100 px on every edge;
  the centre crosshair (21 px, halo then accent offset by one) when ShowCenterCrosshair; white handles with a soft
  shadow when not drawing.
- The measurement card below the rectangle (8 DIP gap), else above it, kept on its monitor: "X: {x} | Y: {y} | Right:
  {r} | Bottom: {b}", "Width: {w} px | Height: {h} px | Area: {a} px | Perimeter: {p} px", "Distance: {d:0.00} px |
  Angle: {a:0.00}°" (corner to corner). Cards: `Background.Main`, 1 px `Border`, radius 5, padding 7,4, 12 SemiBold
  `Text`.
- At the pointer (18 DIP away, flipped to stay on its monitor): the magnifier (MagnifierSize 50-500 DIP,
  MagnifierPixelCount 3-35 made odd; white outer ring, black inner ring, round unless square, accent bands at 75/255
  through the centre row and column, a 75/255 black grid, the centre pixel outlined black then white) over the
  pointer card ("X: {x} Y: {y}", or with custom info its codes, or "RGB / Hex / X Y" when the custom text is empty),
  10 DIP apart. The screen crosshair (ant lines with a 5 px gap at the pointer) when ShowScreenCrosshair.

### 9.4 LawyerX

- The window is a tool dialog made borderless, topmost and out of the taskbar over every monitor; the screen is
  captured with GDI before it opens. Windows are found with the region capture's window list (`snap_rects`).
- The magnifier is drawn pixel by pixel on the CPU (as Avalonia draws it with its pixel grid), the rest with egui.

## 10. QR code

Files: `QRCode/QRCodeWindow.axaml` (`QRW.axaml`), `.axaml.cs` (`QRW.cs`), `QRCodeViewModel.cs` (`QRVM`),
`QRCodeContracts.cs`; the services are in `ShareX/TaskHelpers.cs:1846-1965` and `GenerateQRCode` / `BarcodeScan` /
`CheckQRCodeContent` (`TaskHelpers.cs:2852-2933`).

Ways in: the `QRCode` hotkey task and Tools > QR code... (`OpenQRCode`: the clipboard's text when it can be a QR
code); `QRCodeDecodeFromScreen` (the window, scanning the screen); `QRCodeScanRegion` (the window, scanning a region).

### 10.1 Window

- Title "ShareX - QR Code"; 940 x 610, min 760 x 520, centred. Margin 16, rows `Auto,*,Auto`, spacing 12.
- Row 0, left aligned, spacing 8: "Scan screen" (`qr-scan`), "Scan region..." (`scan-line`), "Scan image..."
  (`file-search`), disabled while scanning.
- Row 1, grid `430,*` spacing 12:
  - `tool-panel` (padding 16), rows `Auto,*,Auto` spacing 10: "Content"; a wrapping multi-line text box (placeholder
    "Enter text or a URL to encode", at most 2952 characters) whose web addresses are underlined in `Link` and open
    on Ctrl+click (`TextBoxLinkHighlighter`); "QR code size" (Normal), a 120 wide NumericUpDown 0-2048 step 64, "px".
  - `tool-panel` (padding 16): with a code, a white box (radius 2, padding 8) with the code scaled to fit without
    smoothing; else `qr-code` 48 over "Enter content to generate a QR code".
- Row 2, right aligned, spacing 8: "Copy image" (`copy`), "Save..." (`save`), "Upload" (`upload`), enabled with a
  code. Escape closes. The status text is set but not shown.

### 10.2 Behaviour

- Content can be a code when it is not empty and at most 2952 UTF-8 bytes.
- The size used is the QR code size, or with 0 the preview's room (the panel less 48, at least 64); never under 64.
- The code (`GenerateQRCode`): ZXing's QR writer, UTF-8, error correction L, one module of margin, `size` square;
  the modules are scaled by a whole number and centred.
- Copy image copies the code; Save asks for a file ("Save QR code", name from the first 80 characters, PNG, JPEG,
  Bitmap or SVG; SVG uses ZXing's SVG writer with its default margin); Upload uploads it as an image.
- Scanning: Scan screen hides the window, waits 250 ms and reads the whole screen; Scan region hides it and uses
  region capture; Scan image reads a chosen image file. The window shows again with every value found, a blank line
  apart (or empty), and plays the action sound.

### 10.3 LawyerX

- Codes are made with the `qrcode` crate driven as ZXing drives its encoder (one mode, UTF-8 ECI for bytes, level L,
  smallest version), so the same text gives the same symbol size; the mask choice is the crate's own.
- Reading uses `rqrr`, which reads QR codes only. ShareX's `BarcodeScan` also reads other barcode formats (1D codes,
  Data Matrix, ...); those are not found by LawyerX yet.
- The SVG is LawyerX's own markup of the same modules (one rectangle per dark run).
- LawyerX's earlier QR features change to this window: "QR code from clipboard text" opens it with the text, "Scan
  QR code" scans a region into it.

## 11. OCR

Files: `OCR/OCRWindow.axaml` (`OW.axaml`), `.axaml.cs` (`OW.cs`), `OCRViewModel.cs` (`OVM`), `OCROptions.cs`,
`ShareX.Tools/Controls/OCRPreview.cs` (`OP`), `ShareX.OCR/OCRResult.cs` (`OR`). Run by `TaskHelpers.OCRImage`
(`ShareX/TaskHelpers.cs:2061-2193`) for the `OCR` hotkey task and Tools > OCR...: region capture, then (unless OCR
options > Silent, which only copies the text) the window with the image. Options: `CaptureSettings.OCROptions`.

### 11.1 Window

- Title "ShareX - Optical character recognition"; 1100 x 680, min 820 x 520, centred (size, place, maximized and the
  result panel's width are remembered in OCROptions). Margin 12, columns `*,12,420` (a splitter between; the sheet at
  least 300).
- Left, `ocr-canvas` (#1C1C1C dark / #E9E9EC light, radius 10): the preview (padding 28,28,28,84) and, centred at the
  bottom (margin 20), a floating toolbar (`Background.Popup`, border, radius 22, padding 4, shadow 0 10 28 -8 #60000000)
  with borderless round buttons (36 high, padding 14,0, radius 18, hover `Control.Background.Hover`): "Select
  region..." (`crop`) and "Select image..." (`image`), disabled while reading.
- Right, `ocr-sheet` (`Background.Panel`, border, radius 10), rows `Auto,*,Auto,Auto`:
  - margin 18,16,18,8: `text-recognition` 18 in `Accent.Icon` and "Result" (`section-heading`), 10 apart;
  - the result text: borderless, font 14, padding 18,4,18,12, wrapping, disabled while reading; over it "No text
    found" (icon 34) or the error (`warning` 34 in #EF4444 over the message);
  - options (top border `Separator`, padding 18,10,14,6, rows 34 high, spacing 2): Single line, Separate
    paragraphs (enabled without Single line), Copy recognized text automatically;
  - margin 16,6,16,16, spacing 16: a combo of services with "Open service..." (`external-link`, 40 wide) and "Edit
    services" (`settings`, 40 wide), spacing 6; then "Copy all" (`copy`), a `primary` button 42 high across the
    sheet (accent fill, `Accent.Foreground` ink).
- The service editor (`OW.axaml:275-335`): over the modal overlay an `ocr-sheet` 620 wide, padding 20, shadow;
  rows spacing 14: "Edit services" with "New" (`plus`), "Remove" (`trash`), "Reset" (`reset`); a combo of services
  ("Select a service"); "Name" and "URL" (label column 75; placeholder "Use {0} where the recognized text belongs");
  "Close after opening" check box and a `primary` "Close" (min 96). Escape closes the editor, else the window.

### 11.2 The preview (`OP`)

- The image fitted to its room (at most 4x), centred, with a soft shadow (blur 24, y 6, #5A000000) and 6 px
  corners; enlarged pixels stay sharp, shrinking is smoothed.
- While reading: 20 % black over it and a scan line (2 px accent, a glow of up to 56 px at alpha 110) sweeping down
  and up, 1.4 s each way, eased.
- Each piece of text read: a box with a 1.5 px accent outline, filled at 14 % (32 % hovered, 55 % just copied).
  Hovering shows its text as a tooltip; a click copies it ("Copied to clipboard").
- The wheel zooms around the pointer (1.25x per step, up to 32 screen pixels per image pixel), a drag moves a zoomed
  image (kept covering its room), a double click fits it again.

### 11.3 Behaviour (`OVM`, `OR`)

- Reading clears the result and error; the pieces are joined into lines (pieces overlapping by half the shorter
  height, left to right) and paragraphs start where a line is clearly further from the one above than the usual line
  spacing (the lower quartile of the gaps), changes size by 1.6x or more, or does not sit under it.
- Text: one line per line, an empty line before each paragraph when Separate paragraphs is on; Single line joins
  everything with spaces. Changing either reformats without reading again. Copy automatically copies after reading.
- Select region minimizes the window, waits 250 ms, uses region capture; Select image reads an image file.
- Services: `{0}` in the URL is replaced by the URL-encoded result (letters, digits and `-._~` kept); Open service
  opens it and closes the window when asked. Defaults: Google Translate, Google Search, Google Images, Bing,
  DuckDuckGo, DeepL.

### 11.4 LawyerX

- Text is read with Windows' OCR (ShareX uses PaddleOCR). Windows gives lines of words; each line is one piece for
  the boxes and the line and paragraph rules above.
- The window hides (rather than minimizes) while a region is picked. Its size and place are not remembered yet; the
  result panel's width is.
- With OCR options > Silent, the hotkey copies the text without a window, as ShareX (Single line and Separate
  paragraphs apply; nothing found empties the clipboard); LawyerX shows no toast then. The window's own Select
  region always shows the window.

## 12. Analyze image

Sources: `ShareX.Tools/Tools/AnalyzeImage/` — `AnalyzeImageWindow.axaml` (`AW`), `AnalyzeImageOptionsWindow.axaml`
(`AOW`), `AnalyzeImageViewModel.cs` (`AVM`), `AnalyzeImageOptionsViewModel.cs` (`AOVM`), `AnalyzeImageService.cs`
(`AS`), `AIOptions.cs`, `OpenAIProvider.cs`, `OpenAILegacyProvider.cs`, `GeminiProvider.cs`, `OpenRouterProvider.cs`.
Opened by the Analyze image hotkey (`TaskHelpers.AnalyzeImage`) and Tools > "Analyze image...". Settings:
`ToolsSettings.AIOptions` of the task settings.

### 12.1 The window (`AW`)

- "ShareX - Analyze image", 1000x650 (min 820x560), margin 16, columns 360 and the rest, 12 apart.
- Left, rows (the rest, Auto) 12 apart:
  - The image `tool-panel` (padding 0): "Image" heading with the file name, or "Captured region", after it
    (`path-text`); "Select region..." (`crop`) and "Select image..." (`image`), 8 apart, enabled while idle; the
    preview (control fill, `Border`, 4 px corners, margin 12) with the image fitted (margin 8), or the `image-upload`
    icon (42, `Text.Secondary`) over "Select or drop an image", 10 apart.
  - The prompt `tool-panel`: "Prompt" heading; a combo of the four preset prompts (placeholder "Choose a preset
    prompt"; picking one replaces the prompt); a 110 high multi-line text box holding the prompt.
- Right, a `tool-panel` (padding 0): "Result" heading with "Options..." (`settings`, enabled while idle) and "Copy
  all" (`copy`, enabled with a result) at the right, margin 12; a 4 px moving progress bar while working; the result
  in a read-only multi-line text box (font 15, wrapping), margin 12,0,12,12, with the error over it (`warning` 38 in
  red over the message, centred, at most 430 wide); at the bottom the time ("Time: 1,234 ms", `Text.Secondary`) and
  "Analyze image" (`sparkles`), enabled with an image and a key while idle.
- Presets: "What is in this image?", "Thoroughly describe this image.", "Transcribe the image's text. Do not write
  anything else.", "Translate this text into English. Do not write anything else."

### 12.2 Behaviour (`AVM`, `AS`)

- On opening: with no image and Capture a region when opened on, the window steps aside (250 ms) for region capture;
  then, with an image and Analyze automatically on, it analyzes.
- Select region captures and then analyzes; Select image loads and analyzes; a dropped file only loads.
- Analyze with no key shows "Configure an API key in Options before analyzing.". Otherwise the result shows
  "Thinking...", the time and error clear, and the reply replaces it (line ends as CRLF); Copy result automatically
  copies it. A failure clears the result and shows its message.
- The prompt is `AIOptions.Input` and is kept.
- Requests (all with HttpClient's 100 s timeout):
  - OpenAI: POST `{base}/v1/responses` (base `https://api.openai.com` or the custom URL; the path is not added twice),
    Bearer key, `{model, reasoning:{effort}, input:[{role:"user", content:[{type:"input_text", text}, {type:
    "input_image", image_url:"data:image/jpeg;base64,..."}]}], text:{verbosity}, store:false}`. The image is a JPEG
    at quality 90. An empty prompt is "What is in this image?". For models starting `gpt-5.`, effort minimal is sent
    as `none`. The text is the first output item whose first content part has text. A failure status throws
    "Response status code does not indicate success: 401 (Unauthorized).".
  - OpenAI (legacy): POST `{base}/v1/chat/completions`, `{model, messages:[{role:"user", content:[{type:"text",
    text}, {type:"image_url", image_url:{url}}]}]}`; the text is `choices[0].message.content`.
  - Gemini: POST `https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={key}`,
    `{contents:[{parts:[{text}, {inline_data:{mime_type:"image/png", data}}]}]}`; the text is
    `candidates[0].content.parts[0].text`; a failure is "Error from Gemini API: {body}".
  - OpenRouter: POST `https://openrouter.ai/api/v1/chat/completions`, Bearer key, the legacy body with
    `data:image/png;base64,...` and `max_tokens: 1024`; a failure is "Error from OpenRouter API: {body}".
  - Gemini and OpenRouter send a PNG, or a file's own bytes (still called image/png).

### 12.3 The options window (`AOW`, `AOVM`)

- "ShareX - Analyze image options", 650x590 (min 580x540), modal to the analyze window, margin 16, rows 12 apart.
- A `tool-panel`: "Provider" (label column 100), a combo (OpenAI, Gemini, OpenRouter, OpenAI (legacy)) and "API key
  page..." (`key`, tooltip "Get API key"; opens platform.openai.com/api-keys, aistudio.google.com/app/apikey or
  openrouter.ai/keys).
- Scrolled, 12 apart:
  - OpenAI (for both OpenAI providers): "API key" (password box), "Model" (editable combo; gpt-5.2, gpt-5.1, gpt-5,
    gpt-5-mini, gpt-5-nano and the current one) with "Load models" (`refresh`, enabled while idle), "Custom base URL"
    (placeholder "https://api.openai.com"), "Reasoning" (Minimal, Low, Medium, High) and "Verbosity" (Low, Medium,
    High) side by side; label column 120, rows 10 apart.
  - Google Gemini: API key, Model (gemini-2.0-flash, gemini-2.0-flash-lite, gemini-1.5-flash, gemini-1.5-pro).
  - OpenRouter: API key, Model (openai/gpt-4o, anthropic/claude-3.5-sonnet, google/gemini-pro-1.5).
  - Behavior: toggle rows "Capture a region when opened without an image", "Analyze automatically when opened",
    "Copy result automatically".
- At the bottom: "Test connection" (`plug`), the status (`Text.Secondary`, ellipsis), "Save", "Cancel"; the buttons
  are disabled while a test or model load runs.
- Test connection lists the provider's models (GET `{base}/v1/models`, Gemini `.../v1beta/models?key=`, OpenRouter
  `https://openrouter.ai/api/v1/models`): "Testing...", then "Connection OK." or the reason with up to 200
  characters of the reply. A missing key says "Missing OpenAI API key." (Gemini, OpenRouter alike).
- Load models (OpenAI): "Loading models...", the `data[].id` list sorted ignoring case, "{n} models loaded." (the
  model kept when listed, else the first) or "No models found.".
- Save keeps the analyze window's prompt and stores the rest; Cancel drops the changes.
- Defaults: OpenAI, gpt-5-mini, minimal, medium; gemini-1.5-flash-latest; google/gemini-flash-1.5; both auto
  options on, auto copy off. Keys are stored `[JsonEncrypt]`: `$DPAPIEncrypted$` then base64 of
  `ProtectedData.Protect(UTF-8, no entropy, CurrentUser)`; one that cannot be decrypted reads as empty.

### 12.4 LawyerX

- Keys are stored the same way, so ShareX settings with keys carry over on the same PC and user. Keys never appear
  in logs or errors: Gemini's URL holds the key, so errors that could show the URL are replaced and the key is
  blanked out of server replies.
- No sound plays when a result comes back or is copied (LawyerX has no notification sounds yet).
- A click on the preview does nothing (ShareX opens its Image viewer, which LawyerX does not have yet).
- The window hides (rather than minimizes) while a region is picked. The options window is a window of its own; the
  analyze window's controls are disabled while it is open.
- The hotkey uses the default task settings' options, not a hotkey row's own.
- ShareX opens a new window for each hotkey press; LawyerX's one window starts over (a new image, region capture if
  set) unless it is working or its options are open, and is brought forward.

## 13. Across the tool windows (LawyerX)

- Each tool has one window. A hotkey or menu item brings the open one forward instead of opening another, as ShareX
  would; a hotkey's OCR or QR scan shows its result there. A cancelled hotkey scan leaves an open window as it was.
- A window that steps aside for a region (OCR, QR code, Analyze image) waits 250 ms as ShareX, with no screenshot
  delay on top, and always comes back: when the region is cancelled, cannot be read, or cannot start.
- A window that starts a region or a screen scan as it opens does so from its second frame, once it is on screen.
- No tool plays ShareX's notification sounds (LawyerX has none yet).
- The Classic ruler and Monitor test cover the desktop or a monitor in pixels; when the desktop spans monitors of
  different DPI, the ruler keeps its pixel size and place.
