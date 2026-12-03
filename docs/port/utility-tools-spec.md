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
