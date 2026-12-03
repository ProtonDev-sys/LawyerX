# ShareX 22.5 app windows: 1:1 port spec

The floating actions toolbar and its editor, the quick task menu and its editor, the first-run start screen, and
ShareX's tray menu and main window task menu, specified for LawyerX's Rust/egui rebuild. Everything comes from the
ShareX 22.5 Avalonia source in `reference/sharex` (paths below are relative to its `ShareX/` folder). The After
capture window is already ported (`crates/lawyerx/src/aftercapture.rs`, commit 0471a8bce) and is not repeated here.
The actions toolbar and its editor (sections 1 and 2) were ported on main (`actionsbar.rs`, commit 2040029c1); they
are kept here as the reference for them.

| Short | File |
|---|---|
| `ATW.axaml` / `ATW.cs` | `Presentation/ActionsToolbar/ActionsToolbarWindow.axaml` / `.axaml.cs` |
| `ATI` | `Presentation/ActionsToolbar/ActionsToolbarWindowIntegration.cs` |
| `ATE.axaml` / `ATE.cs` | `Presentation/ActionsToolbar/ActionsToolbarEditorWindow.axaml` / `.axaml.cs` |
| `QTM` | `QuickTaskMenu.cs` |
| `QTI` | `QuickTaskInfo.cs` |
| `QTE.axaml` / `QTE.cs` | `Presentation/QuickTaskMenuEditor/QuickTaskMenuEditorWindow.axaml` / `.axaml.cs` |
| `QTEI` | `Presentation/QuickTaskMenuEditor/QuickTaskMenuEditorIntegration.cs` |
| `SSW.axaml` / `SSW.cs` | `Presentation/StartScreen/StartScreenWindow.axaml` / `.axaml.cs` |
| `SSVM` | `Presentation/StartScreen/StartScreenViewModel.cs` |
| `MMB` | `Presentation/MainWindow/MainMenuBuilder.cs` |
| `MW.cs` | `Presentation/MainWindow/MainWindow.axaml.cs` |
| `UM` | `UploadManager.cs` |
| `AC` | `ApplicationConfig.cs` |

Strings are English values from `Localization/Strings.resx`, cited by key. "ShareX" in a window title or label
becomes "LawyerX". Units are dip unless marked [px] (physical pixels: window positions and saved points).

## 0. Settings (ApplicationConfig)

| Field | Type, default | Use |
|---|---|---|
| `ActionsToolbarList` | `List<HotkeyType>`, `[RectangleRegion, PrintScreen, ScreenRecorder, None, FileUpload, ClipboardUploadWithContentViewer]` (`AC:298`) | toolbar buttons in order; `None` is a separator |
| `ActionsToolbarRunAtStartup` | bool, false (`AC:301`) | open the toolbar after startup (`Program.cs:158-161`) |
| `ActionsToolbarPosition` | `System.Drawing.Point`, `Point.Empty` (`AC:303`), written by Json.NET as `"X, Y"` [px] | `"0, 0"` = never placed |
| `ActionsToolbarLockPosition` | bool, false (`AC:305`) | title handle does not drag |
| `ActionsToolbarStayTopMost` | bool, true (`AC:307`) | window topmost |
| `QuickTaskPresets` | `List<QuickTaskInfo>`, `QTI.GetDefaultPresets()` (`AC:45`) | quick task menu entries |
| `ShowStartScreen` | bool, true (`AC:41`) | show the start screen before the app starts |
| `ShowIconPackPrompt` | bool, true (`AC:42`) | cleared when the start screen closes |

`QuickTaskInfo` (`QTI`): `Name` (string, may be null), `AfterCaptureTasks` (flags), `AfterUploadTasks` (flags).
Json.NET writes flags as their names joined by `", "` in enum order, `"None"` for none. `IsValid` =
`AfterCaptureTasks != None`; an invalid entry is a separator. `ToString()`: the name if not empty, else the after
capture task descriptions joined by `", "`, and when `UploadImageToHost` is set, `", "` and the after upload
descriptions (`QTI:74-95`). Defaults (`QTI:45-56`), in order:

1. "Save, Upload, Copy URL": SaveImageToFile | UploadImageToHost; CopyURLToClipboard
2. "Save, Copy image": SaveImageToFile | CopyImageToClipboard
3. "Save, Copy image file": SaveImageToFile | CopyFileToClipboard
4. "Annotate, Save, Upload, Copy URL": AnnotateImage | SaveImageToFile | UploadImageToHost; CopyURLToClipboard
5. (separator: no name, None)
6. "Upload, Copy URL": UploadImageToHost; CopyURLToClipboard
7. "Save": SaveImageToFile
8. "Copy image": CopyImageToClipboard
9. "Annotate": AnnotateImage

## 1. Actions toolbar (ActionsToolbarWindow)

Opened by the `ToggleActionsToolbar` hotkey task (`TaskHelpers.cs:416`, `ATI.Toggle`: open if closed, else close),
by the tray menu's "Actions toolbar" item (`MMB:114`, also Toggle) and at startup when `ActionsToolbarRunAtStartup`
(`ATI.Show`: open or activate). One window at a time; closing it saves ApplicationConfig.

**Window** (`ATW.axaml:1-23`): title `ActionsToolbarWindow_Title` "ShareX - Actions toolbar"; no decorations, not
resizable, not in the taskbar, sized to content, background `Background.Toolbar`, accepts drops; `Topmost =
ActionsToolbarStayTopMost` (`ATW.cs:52`).

**Layout** (`ATW.axaml:61-101`): a Border `Padding 2`, background `Background.Toolbar`, 1 px `Border`, corner 5,
holding a horizontal StackPanel with spacing 2:

- Title handle (`ATW.axaml:69-77`): Border height 34, padding 8,0, corner 4, transparent (hover
  `Control.Background.Hover`), TextBlock "ShareX" (LawyerX: "LawyerX") 13 SemiBold, vertically centred. Tooltip
  `ActionsToolbarWindow_Tip` "Drag to move; right-click for menu", placed above, offset -4, show delay 400 ms.
  Cursor SizeAll, Arrow when locked (`ATW.cs:240-245`). Left press drags the window unless locked; middle press
  closes it (`ATW.cs:225-238`). Right click opens the toolbar menu.
- One item per `ActionsToolbarList` entry (`ATW.cs:69-118`):
  - `None`: a separator Border 1 wide, 22 high, margin 3,0, centred, `Border` brush.
  - else a Button 34 x 34, padding 0, corner 4, transparent; hover `Control.Background.Hover`; pressed
    `Control.Background`; content the task's menu icon (`TaskHelpers.FindMenuIcon`) at 17 in
    `Accent.Icon`. Tooltip: the task's description, above, offset -4, delay 400 ms.
- Drop overlay (`ATW.axaml:80-98`): over the whole content, `Overlay.Modal`, corner 4; a horizontal StackPanel,
  spacing 7, centred: Upload icon 16 in `Accent.Icon` and `ActionsToolbarWindow_DropToUpload` "Drop to upload".
  Shown while files or text are dragged over; a drop uploads them (`UploadManager.DragDropUpload`).

**Clicking a task** (`ATW.cs:121-144`): when Stay on top is on, Topmost goes off while the task runs
(`TaskHelpers.ExecuteJob(action)`, default task settings) and back on after.

**Toolbar menu** (`ATW.cs:146-206`), opened from the title handle:

1. `ActionsToolbarWindow_Close` "Close"
2. separator
3. `ActionsToolbarWindow_LockPosition` "Lock position" (check, `ActionsToolbarLockPosition`; updates the cursor, saves)
4. `ActionsToolbarWindow_StayOnTop` "Stay on top" (check, `ActionsToolbarStayTopMost`; sets Topmost, saves)
5. `ActionsToolbarWindow_OpenAtStartup` "Open at ShareX startup" (check, `ActionsToolbarRunAtStartup`, saves)
6. separator
7. `ActionsToolbarWindow_Edit` "Edit..." opens the editor as a dialog of the toolbar (Topmost off meanwhile); on
   close the toolbar is rebuilt (`ATW.cs:208-223`).

**Position** (`ATW.cs:247-311`), all [px]: on open, the saved point is used when it is not empty and lies inside some
screen's working area; else the toolbar sits in the bottom-right corner of the working area of the screen under the
pointer. After opening and after every move (and every rebuild) the position is clamped into the working area of
the screen it is on (`x in [area.X, max(area.X, area.Right - width)]`, same for y) and saved to
`ActionsToolbarPosition`.

## 2. Actions toolbar editor (ActionsToolbarEditorWindow)

**Window** (`ATE.axaml:1-19`): title `ActionsToolbarEditorWindow_Title` "ShareX - Edit actions toolbar", 620 x 570,
min 520 x 430, `Background.Main`, centred on the toolbar.

**Layout** (`ATE.axaml:69-155`): Grid margin 12,0,12,12, rows Auto, *, Auto, row spacing 8.

- Row 0: the docked top toolbar panel (`tool-panel docked-top-toolbar`: `Background.Panel`, 1 px border, bottom
  corners 4, padding 8) with, in a row: "Add..." (Plus icon), "Remove" (Trash icon) as compact buttons (height 34,
  padding 9,4, icon and text 7 apart), then "Move up" and "Move down" as 34 x 34 square buttons with ChevronUp /
  ChevronDown at 16 (tooltips `ActionsToolbarEditorWindow_MoveUp` / `_MoveDown`).
- Row 1: a ListBox, `Background.Main`, 1 px `Border`. Items padded 2; each row a Border min height 36, padding 8,4,
  corner 4, `Control.Background.Hover` when selected or hovered. A task row: icon column 24 (icon 16,
  `Accent.Icon`), 7 gap, the task description (Normal weight, trimmed). A separator row: a 1 px line, the hint text
  "Separator" (12, `Text.Secondary`), another line, 10 apart.
- Row 2: right-aligned "Close" button 88 x 34.

**Behaviour** (`ATE.cs`): the first item is selected on open. "Add..." opens a menu under the button
(BottomEdgeAlignedLeft) of every HotkeyType (`None` as "Separator") with its icon at 15: items with no category at
the root, then one submenu per category in enum order (`ATE.cs:73-118`). Picking one appends it, selects it, rebuilds
the toolbar and saves. "Remove" removes the selected item and selects the next (or the new last). Move up/down swap
with the neighbour. Remove is enabled with a selection; Move up when index > 0; Move down when not last. Escape
closes; Delete removes.

## 3. Quick task menu (QuickTaskMenu)

Shown instead of running the capture's tasks when the task's after capture tasks include `ShowQuickTaskMenu`
(`UM:343-363`, before the After capture window). The auto capture window skips it (`AutoCaptureWindow.axaml.cs:187`
passes `skipQuickTaskMenu = true`). The choice:

- Continue: the capture runs as it is, the menu is not shown again (the After capture window still can).
- A valid preset: the task's `AfterCaptureJob` and `AfterUploadJob` become the preset's, then it runs as above.
- "Edit this menu...", "Cancel" or Escape: the capture is dropped ("Edit this menu..." also opens the editor).

**Menu** (`QTM:58-170`), a context menu of compact menu items (icons 16 in the accent colour):

1. `QuickTaskMenu_ShowMenu_Continue` "Continue" (CirclePlay)
2. separator
3. one item per preset: valid ones show `ToString()` with the icon of their first after capture task
   (`MMB.GetAfterCaptureTaskIcon`), invalid ones are separators; then a separator (only when there are presets)
4. `QuickTaskMenu_ShowMenu_Edit_this_menu___` "Edit this menu..." (Edit)
5. separator
6. `QuickTaskMenu_ShowMenu_Cancel` "Cancel" (Close)

It opens at the pointer with the centre of "Continue" under it (`QTM:148-157`), slid to stay on screen, topmost,
focused on Continue. Only an item or Escape closes it: clicking elsewhere does not (`QTM:139-140`).

## 4. Quick task menu editor (QuickTaskMenuEditorWindow)

Opened by "Edit this menu..." and by Application settings > "Edit quick task menu..." (`QTEI.Show`: one window,
activated). Closing it saves ApplicationConfig.

**Window** (`QTE.axaml:1-18`): title `QuickTaskMenuEditorWindow_Title` "ShareX - Quick task menu editor", 760 x 640,
min 620 x 500, centred on the screen.

**Layout** (`QTE.axaml:78-173`): margin 12,0,12,12, rows Auto, *, Auto, spacing 8.

- Row 0, docked top toolbar: "Add..." (Plus), "Edit..." (Settings), "Remove" (Trash), Move up, Move down (square,
  ChevronUp / ChevronDown 16), and at the far right "Reset..." (Reset).
- Row 1, ListBox as in section 2; rows min height 42, padding 8,5, corner 4. A preset row: its title (Normal,
  trimmed) over its summary (12, `Text.Secondary`, trimmed), 1 apart. Title: `ToString()`. Summary: the after
  capture descriptions joined by ", ", and when there are after upload tasks,
  `QuickTaskMenuEditorWindow_AfterUploadSummary` "{0}  •  After upload: {1}". A separator row as in section 2.
- Row 2: hint `QuickTaskMenuEditorWindow_SeparatorHint` "A task with no after-capture actions appears as a separator
  in the Quick Task menu." (12, `Text.Secondary`) and "Close" 88 x 34 at the right.

**Item editor overlay** (`QTE.axaml:175-274`): `Overlay.Modal` over the window; a panel 700 wide, max 600 high,
padding 16, `Background.Panel`, 1 px border, corner 8. Rows Auto, *, Auto, spacing 12:

- Workflows icon 21 in `Accent.Icon`, 9 gap, title "Add quick task" / "Edit quick task" (19 SemiBold) over
  `QuickTaskMenuEditorWindow_ChooseActions` "Choose the actions that this Quick Task menu item should run." (hint).
- Scrolling: "Menu text" label, a text box (min height 32, padding 8,4) whose placeholder is the generated name
  (or "Separator" when nothing is ticked), hint `_MenuTextHint` "Leave empty to generate the menu text from the
  selected actions.", 3 apart; then two equal columns 8 apart, each a Border (padding 10, `Control.Background`,
  1 px border, corner 5) with a heading (14 SemiBold) "After capture tasks" / "After upload tasks" and a check box
  per flag in enum order (margin 0,1), 5 apart.
- Right-aligned "Save" and "Cancel" (min width 84), 8 apart.

**Reset overlay** (`QTE.axaml:276-317`): a panel 420 wide, padding 18, corner 8: Reset icon 20 + "Reset Quick
Tasks?" (18 SemiBold); `_ResetConfirmation` "Reset all Quick Tasks to their defaults? This cannot be undone.";
"Reset" and "Cancel".

**Behaviour** (`QTE.cs`): first item selected on open. Edit and Remove need a selection; Move up/down as in section
2. Double-click edits. Save writes name, flags; a new item is appended and selected. Escape closes the reset
overlay, else the item editor, else the window. Delete removes when no overlay is open. Every change saves.

## 5. Start screen (StartScreenWindow)

Shown on startup while `ShowStartScreen` is true and not in sandbox mode, before the rest of the app starts
(`Program.cs:125-131`). Closing it by any route sets `ShowStartScreen = false` and `ShowIconPackPrompt = false` and
saves (`SSW.cs:101-111`).

**Window** (`SSW.axaml:1-18`): title `StartScreen_Welcome` "Welcome to ShareX", width 700, height to content, not
resizable, `Background.Main`, centred. Capped to the working area on short screens; the content then scrolls above
the footer (`SSW.cs:65-83`).

**Layout** (`SSW.axaml:208-395`), a DockPanel:

- Footer (bottom), margin 32,20,32,24, columns *, Auto, spacing 16: `StartScreen_SettingsNote` "You can change these
  options anytime in Application settings." (12, `Text.Secondary`, wraps) and the primary button
  `StartScreen_GetStarted` "Get started" (corner 8, min height 40, padding 24,8, SemiBold, accent, default button)
  which closes the window.
- Content, margin 32,32,32,0: the logo 72 x 72 centred; `StartScreen_ThankYou` "Thank you for downloading ShareX"
  (24 Bold, margin 0,16,0,6, centred). Then sections, each with a heading (14 SemiBold, margin 2,22,0,10):
  - **Theme**: three tiles in one row, 12 apart (tile: `Background.Panel`, 1 px border, corner 10, padding
    8,8,8,10; hover `Control.Background.Hover`; selected 2 px `Accent.Border`). Each shows a mini window 186 x 84
    (corner 6, 1 px border; a 28 wide sidebar with an accent line and three grey lines; three lines 64 / 96 / 48 x 5
    and an accent button 46 x 13) and the name (13, centred), 8 apart. Mini window colours: light frame #F5F5F7,
    border #DBDBDF, sidebar #FDFDFD / #E5E5E8, lines #D4D4D8; dark #272727, #3A3A3A, #222222 / #333333, #454545.
    "Use system setting" shows light with the dark one clipped to the polygon (140,0) (186,0) (186,84) (98,84).
    Options: System ("Use system setting", sets `UseSystemTheme`), Light, Dark (set `Theme`, clear UseSystemTheme).
  - **Accent color**: swatches 34 x 34 (2 px ring: transparent, hover `Control.Border`, selected `Text`) holding a
    24 px dot, 2 apart: #09AAFF (default), #6366F1, #8B5CF6, #EC4899, #EF4444, #F97316, #10B981, #64748B; a colour
    picker dropdown 64 wide; and, right-aligned, the check box "Follow system accent color". The swatches and picker
    are disabled (0.4 opacity) while following the system.
  - **Icon pack**: two tiles (padding 14,12): five icons at 20, 12 apart (Camera, ScreenRecording, ImageEditor,
    CloudUpload, History) drawn in that pack, and the name at the right: Modern, Legacy.
  - **Spacing**: two tiles: three bars 72 / 56 / 64 x 4 (corner 2, `Text.Secondary` at 0.6) spaced 6
    ("Spacious") or 2 ("Compact"). Changing it resets the per-area spacings.
  - A settings list (margin 0,24,0,0; `Background.Panel`, 1 px border, corner 10): rows min height 56, margin 16,0,
    columns icon 22 (18, `Accent.Icon`), title (14), control, 12 apart, divided by a 1 px line:
    Language icon + "Language" + a combo box 200 wide (min height 34) of the supported languages with flags;
    Rocket icon + "Run ShareX when Windows starts" + a toggle switch (startup state; disabled with its reason when
    Task Manager or policy controls it).

## 6. Tray menu (MainMenuBuilder.BuildTrayMenu)

`MMB:85-120`, item for item (bool = visible):

Capture >, Upload > (uploads enabled), Workflows >, Tools > (categories), separator, After capture tasks >, After
upload tasks >, Destinations >, separator, Application settings..., Task settings..., Hotkey settings...,
Disable hotkeys / Enable hotkeys (KeyboardOff / Keyboard), Destination settings..., Custom uploader settings...,
separator, Screenshots folder..., History..., Image history..., separator, Restart as administrator, Recent items >
(visible when `RecentTasksSave && RecentTasksShowInTrayMenu` and there are recent tasks; `RecentTasksSave` is false
by default), Actions toolbar (Toolbar icon, `TaskHelpers.ToggleActionsToolbar`), Show ShareX, Exit.

After capture / after upload / destination toggles stay open on click (`staysOpenOnClick`).

## 7. Task right-click menu (MainWindow.BuildTaskContextMenu)

`MW.cs:1898-1978`. The bool on each item is **visibility**, not enabled state (`MW.cs:2708-2717`; `BuildContextMenu`
filters `IsVisible`, `MW.cs:1140`), so items that do not apply are hidden. Separators always show. With
`hasSelection`, `isWorking` (any selected task still working) and `selected` the first selected item:

| Item | Icon | Visible when | Keys |
|---|---|---|---|
| Show errors... | Warning | selection, not working, result is an error | |
| Stop upload | CircleStop | working | |
| Open > | ExternalLink | selection | |
| Copy > | Copy | selection, not working | |
| Upload selected file | FileUpload | uploads on, selection, not working, file exists | Ctrl+U |
| Download selected URL | Download | ..., URL is a file URL | Ctrl+D |
| Edit image... | ImageEditor | ..., image file | Ctrl+E |
| Edit in Photo editor... | Layers | ..., any selected is an image | |
| Edit in Pixel editor... | PixelEditor | ..., any selected is an image | |
| Resize image... | Resize | ..., any selected is an image | |
| Trim video... | Scissors | ..., video file | |
| Trim animated GIF... | Scissors | ..., file exists with .gif | |
| Beautify image... | ImageBeautifier | ..., image file | |
| Add image effects... | MagicWand | ..., image file | |
| Pin to screen | Pin | ..., image file | Ctrl+P |
| Run action > | Play | ..., an action matches the file's extension | |
| Delete selected item | Trash | selection, not working | Delete |
| Delete selected file... | FileDelete | ..., file exists | Shift+Delete |
| Delete item remotely... | CloudOff | Amazon S3 only (built-in service) | |
| Shorten selected URL > | ShortLink | uploads on, URL exists (built-in shorteners) | |
| Share selected URL > | Share | uploads on, URL exists (built-in sharing services) | |
| Analyze image... | Robot | ..., image file | |
| Search with Google Lens... | Search | ..., URL exists | |
| Search with Bing Visual Search... | InspectWindow | ..., URL exists | |
| Show QR code... | QrCode | ..., URL exists | |
| OCR image... | TextRecognition | ..., image file | |
| Combine images... > | Combine | ..., two or more images: Horizontally (Columns), Vertically (Rows) | |
| Show response... | FileText | ..., the result has a response | |
| separator | | | |
| Clear task list / Clear thumbnail view | ClearList | there are items | |
| Switch to thumbnail view (Grid) / Switch to list view (ListView) | | | |

Open > (`MW.cs:1983-2000`): URL (Link, Enter), Shortened URL (ShortLink), Thumbnail URL (Image), Deletion URL
(Trash), separator, File (File, Ctrl+Enter), Folder (FolderOpen, Shift+Enter), Thumbnail file (FileImage); each
visible when that exists.

Copy > (`MW.cs:2002-2049`): URL (Link, Ctrl+C), Shortened URL, Thumbnail URL, Deletion URL, separator, File (File,
Shift+C), Image (Image, Alt+C), Image dimensions (Ruler), Text (FileText), Thumbnail file (FileImage), Thumbnail
image (Images), separator, HTML link (Code), HTML image (FileCode), HTML linked image (Braces), Forum link (Message),
Forum image (Messages), Forum linked image (MessageShare), Markdown link (Link), Markdown image (Image), Markdown
linked image (Images), separator, File path (FilePath, Ctrl+Shift+C), File name (File), File name with extension
(Files), Folder (Folder); then, when `ClipboardContentFormats` has entries, a separator and one item each
(ClipboardCopy). URL items are visible when any selected item has one; file items when the first has a file.

LawyerX leaves out "Delete item remotely...", "Shorten selected URL" and "Share selected URL": they list ShareX's
built-in services only, which are out of scope.

## 8. LawyerX notes

Where the port differs, and why:

- **Quick task menu**: "Continue" has the keyboard focus as in ShareX (Enter picks it); arrow-key navigation is not
  there yet. The after capture tasks LawyerX cannot do are greyed in the editor's check boxes.
- **Start screen**: replaces LawyerX's old first-run behaviour (the main window opening once). Theme and "Run when
  Windows starts" work; accent colour, icon pack, spacing and language are shown greyed ("Not in LawyerX yet")
  because LawyerX does not act on those settings yet. Headless runs (`LAWYERX_TEST_NOFOCUS` / `LAWYERX_TEST_NOTRAY`)
  skip it, as ShareX's sandbox mode does.
- **Tray menu**: "Recent items" is left out (LawyerX keeps no recent task list; ShareX hides it by default too).
  Toggles close the menu when clicked: native menus cannot stay open.
- **Task right-click menu**: the list is LawyerX's history, so Show errors, Stop upload and Show response never
  apply. "Delete selected item" takes items off the list (as ShareX); the files stay. "OCR image..." copies the text
  LawyerX already recognised in the capture. The file delete question has no "Don't remind again" box. The
  shortcuts the menu shows work in the main window as in ShareX (MW.cs:2225-2262), except Ctrl+D (no download yet).
  Separators are kept where ShareX keeps them, even at the top of a submenu (ShareX does not trim them).
