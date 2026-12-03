# ShareX 22.5 small windows: 1:1 port spec

Six windows, specified for a Rust/egui rebuild: History, Image history, the toast notification, About, Debug log and
the screen recorder setup bar. Everything comes from the ShareX 22.5 Avalonia source in `reference/sharex`. Paths
below are relative to that folder.

Short names used in citations:

| Short | File |
|---|---|
| `HW.axaml` / `HW.cs` | `ShareX.HistoryLib/Views/HistoryWindow.axaml` / `.axaml.cs` |
| `IHW.axaml` / `IHW.cs` | `ShareX.HistoryLib/Views/ImageHistoryWindow.axaml` / `.axaml.cs` |
| `IHM` | `ShareX.HistoryLib/Models/ImageHistoryModels.cs` (thumbnail entry and loader) |
| `HCP` | `ShareX.HistoryLib/Views/HistoryColumnsPanel.cs` |
| `HCL` | `ShareX.HistoryLib/Models/HistoryColumnLayout.cs` |
| `HCM` | `ShareX.HistoryLib/Helpers/HistoryContextMenuHelpers.cs` |
| `HF` | `ShareX.HistoryLib/Models/HistoryFilter.cs` |
| `NW.axaml` / `NW.cs` | `ShareX/Presentation/Notification/NotificationWindow.axaml` / `NotificationWindow.cs` |
| `NWC` | `ShareX/Presentation/Notification/NotificationWindowConfig.cs` |
| `NAB` | `ShareX/Presentation/Notification/NotificationActionButton.cs` |
| `AW.axaml` / `AW.cs` | `ShareX/Presentation/About/AboutWindow.axaml` / `.axaml.cs` |
| `SCC` / `SCG` | `ShareX/EasterEggs/ShareXClicker/ShareXClickerControl.cs` / `ShareXClickerGame.cs` |
| `DLW.axaml` / `DLW.cs` | `ShareX/Presentation/DebugLog/DebugLogWindow.axaml` / `.axaml.cs` |
| `SRB.axaml` / `SRB.cs` | `ShareX/Presentation/ScreenRecording/ScreenRecorderBarWindow.axaml` / `.axaml.cs` |
| `SRBS` | `ShareX/Presentation/ScreenRecording/ScreenRecorderBarSettings.cs` |
| `CS` | `ShareX.Avalonia/Theming/ControlStyles.axaml` |
| `TS` | `ShareX.Avalonia/Theming/ToolStyles.axaml` |
| `ST` | `ShareX.Avalonia/Theming/ShareXTheme.axaml` |

English strings are quoted from the `Strings.resx` of the view's project and cited by resource key (the resx dump has
no useful line numbers). History windows use `ShareX.HistoryLib/Localization/Strings.resx`. The toast, About, Debug
log and recorder bar use `ShareX/Localization/Strings.resx`, plus `ShareX.HelpersLib/Localization/Strings.resx` for
enum names (`ToastClickAction_*`) and `ShareX.Tools/Localization/Strings.resx` for `MouseHighlighter_*`.

## 0. Shared conventions

### 0.1 Units

- **[dip]** Avalonia device independent pixels. All XAML sizes, margins, font sizes and paddings are [dip] unless
  marked otherwise. A [dip] is one physical pixel at 100 % scaling.
- **[px]** physical screen pixels. Window `Position`, screen working areas, saved window locations and the toast
  offset are [px].
- **[ms]**, **[s]** time. Settings fields in seconds are converted to ms with `(int)(seconds * 1000)` (truncates).
- Font sizes are [dip] (Avalonia font size = em height in dip).

### 0.2 Theme resources used by these windows

Two built-in themes, Dark and Light (`ST:13-120`, `ST:123-230`). The accent colours in the table are the defaults.
`ThemeManager` replaces `Accent.Text`, `Accent.Border`, `Link`, the hyperlink foregrounds and
`ShareX.BoxShadow.Accent.Outline` per chosen accent (`ShareX.Avalonia/Theming/ThemeManager.cs:447-468`), and also
`Accent.Start/End`, `Accent.Foreground`, `Accent.Icon` and the `ShareX.Brush.Accent` gradient from the accent palette
(`ThemeManager.cs:357-379`). Read them from the live theme, not from this table.

| Resource | Dark | Light | Notes |
|---|---|---|---|
| `ShareX.Brush.Accent` | gradient #09AAFF -> #0899E6 | same | linear, top-left to bottom-right |
| `ShareX.Brush.Accent.Start` | #09AAFF | #09AAFF | text selection fill |
| `ShareX.Brush.Accent.Foreground` | #111111 | #111111 | text and icons drawn on the accent fill |
| `ShareX.Brush.Accent.Text` | #0EACFF | #0670A8 | accent coloured text, hyperlink text |
| `ShareX.Brush.Accent.Border` | #09AAFF | #078DD4 | |
| `ShareX.Brush.Accent.Icon` | #09AAFF | #09AAFF | |
| `ShareX.Brush.Text` | #D8DADB | #4E4E4E | |
| `ShareX.Brush.Text.Secondary` | #D8DADB | #4E4E4E | same value as Text in both themes |
| `ShareX.Brush.Background.Main` | #272727 | #F5F5F7 | window background |
| `ShareX.Brush.Background.Panel` | #242424 | #FDFDFD | `tool-panel`, About left pane |
| `ShareX.Brush.Background.Toolbar` | #222222 | #FDFDFD | recorder bar |
| `ShareX.Brush.Background.Menu` / `MenuFlyoutPresenterBackground` | #2B2B2B | #F2F2F2 | context menus |
| `ShareX.Brush.Border` | #1F1F1F | #E5E5E8 | |
| `ShareX.Brush.Control.Background` | #2E2E2E | #F5F5F7 | buttons, text boxes, list header |
| `ShareX.Brush.Control.Background.Hover` | #3A3A3A | #EBEBEF | |
| `ShareX.Brush.Control.Background.Disabled` | #383838 | #AEAEB2 | |
| `ShareX.Brush.Separator` | #333333 | #E3E3E3 | |
| `ShareX.Brush.Overlay.Modal` | #80000000 | #80000000 | in-window modal backdrop |
| `ShareX.Brush.TaskMode.Cancel.Border` | #EF4444 | #EF4444 | Debug log warning icon |
| `ShareX.Brush.Checkered` | 30x30 tile, #272727 with #2E2E2E 15x15 squares | #FFFFFF with #EBEBEB | History preview background |
| `ShareX.FontFamily.Default` | `Segoe UI`, fallback Inter | | `ST:5` |
| `ShareX.FontSize.Default` | 13 | | `ST:7` |

### 0.3 Base control styles that change what the XAML says

- **TextBlock default is SemiBold** in `Text.Secondary`, font 13 (`CS:74-79`). A TextBlock without its own
  `FontWeight` is SemiBold. Inside a `Button` all TextBlocks are Normal (`CS:99-102`).
- **Button** (`CS:86-197`): Height 40, padding 10,6, radius 4, border 1 `Border`, background `Control.Background`,
  hover `Control.Background.Hover`, pressed = normal background, no press scale, font 13 Normal, foreground `Text`.
  Disabled: opacity 0.35. Class `active`: accent gradient fill, `Accent.Foreground` text and icons (`CS:128-154`).
  `toolbar-button`: width 40, font 18 (`CS:251-255`). This type selector matches `Button` only, not `ToggleButton`
  (Avalonia selector rule, no ShareX citation).
- **ToggleButton** has no ShareX base style. It uses the Fluent default look, except where a window sets a class.
- **TextBox** (`CS:520-570`): background `Control.Background`, hover `Control.Background.Hover`, border 1, radius 4,
  padding 8,6, min height 40, selection fill `Accent.Start` with `Accent.Foreground` text. Focus keeps the normal
  border (no accent focus ring).
- **AutoCompleteBox** (`CS:577-595`): same colours as TextBox, padding 8,6, min height 40, radius 4.
- **ComboBox** (`CS:607-654`): like TextBox, min height 40, padding 8,6. Items padding 10,8, radius 4; selected item
  accent fill with `Accent.Foreground` text.
- **NumericUpDown** (`CS:732-825`): min height 40, padding 8,0, centered text; spinner buttons 18 wide on
  `Control.Background.Disabled`, hover `Control.Background.Hover`.
- **CheckBox** (`CS:841-878`): text `Text`, 13 SemiBold. Checked box = accent fill + accent border.
- **ToggleSwitch** (`CS:895-932`): text `Text`, 13 SemiBold, no On/Off labels. Checked track = accent fill, knob
  `Accent.Foreground`.
- **Slider** (`CS:827-839`): track fill and thumb `Accent.Border`; thumb ring 4 [dip] of `Control.Background`, 3 on hover.
- **ListBox selection** (`CS:714-730`): a selected item in a list without class `neutral-selection` gets the accent
  gradient fill, a 1 [dip] inset outline in `Accent.Border`, and `Accent.Foreground` for every TextBlock and icon in it.
- **ContextMenu** (`CS:1058-1092`): background `MenuFlyoutPresenterBackground`, border 1, radius 6, padding
  `ShareX.Density.Menu.Padding` (6,2 normal, 2 compact). Items font 13, padding 12,8, radius 4, foreground `Text`.
  Hover = accent gradient fill with `Accent.Foreground` text. Separators `Separator` colour. Checked toggle items
  show a `Check` icon (16, `Accent.Icon`) in the toggle slot (`CS:1145-1153`). Menu icon margin 0,0,8,0 in compact mode.
- **Separator** (`CS:1043-1056`): `Separator` colour, no margin.
- **Not restyled by ShareX** (use the Fluent default look): DatePicker, TabControl/TabItem, ProgressBar,
  HyperlinkButton (except its foreground = `Accent.Text`), ToolTip, GridSplitter, ScrollBar.
- **IconPresenter** draws an icon key (`AppIcons.X` = `app/<kebab>`) as a square of side = its `FontSize`, which is
  inherited from the parent (13 in buttons and menus) unless set (`ShareX.Avalonia/Controls/IconPresenter.cs:112-113`).
  Default colour = inherited foreground. Icon files: `ShareX.Icons/Modern/app.<kebab>.svg`. Every icon key named in
  this document was checked to exist.
- **Window icon** `ShareX.WindowIcon` on every window (`CS:62-64`).

### 0.4 Shared tool styles (`TS`)

| Class | Look |
|---|---|
| `Border.tool-panel` | background `Background.Panel`, border 1 `Border`, radius 4, padding 12 (`TS:3-9`) |
| `Border.docked-top-toolbar` | padding 8, border thickness 1,0,1,1 (no top edge), radius 0,0,4,4; its child Grid gets column spacing 6 (`TS:11-19`) |
| `TextBlock.section-heading` | font 15, `Text`, vertically centered; SemiBold from the base style (`TS:21-25`) |
| `TextBlock.row-label` | Normal weight, `Text.Secondary`, vertically centered (`TS:27-31`) |

### 0.5 Theme per window

| Window | Theme |
|---|---|
| History, Image history, About, Debug log, recorder bar | current app theme at creation (`ThemeManager.GetCurrentTheme()`); not re-read on later theme changes |
| Toast | always Dark (`NW.cs:82`), whatever the app theme |

## 1. History window

Sources: `HW.axaml`, `HW.cs`, `HCP`, `HCL`, `HCM`, `HF`, `ShareX.HistoryLib/Views/HistoryItemIconConverter.cs`,
`ShareX.HistoryLib/Helpers/HistoryHelpers.cs`, `ShareX.HistoryLib/Models/HistoryItem.cs`, `HistorySettings.cs`,
`ShareX.HistoryLib/Integration/HistoryIntegration.cs`, `HistoryWindowServices.cs`,
`ShareX.HistoryLib/Managers/HistoryManager.cs`, `HistoryManagerSQLite.cs`, `ShareX/TaskHelpers.cs:928-943`.

### 1.1 Opening and window

- Opened by `TaskHelpers.OpenHistory()` (hotkey `OpenHistory`, tray and main window menus). Every call makes a **new**
  window. It is not a single instance (`HistoryIntegration.cs:39-44`).
- Title `ShareX - History` (`HistoryWindows_ShareX_History`). After every filter run it becomes
  `ShareX - History (N items)` with N formatted `N0` (thousands separators) (`HW.cs:380`, `HistoryWindow_ItemsFormat`
  = `{0:N0} items`).
- Size 1300 x 700 [dip], min 850 x 560, centered on screen (`HW.axaml:14-18`), resizable, normal decorations.
- Services wired by ShareX (`TaskHelpers.cs:931-942`): UploadFile, EditImage (image editor), EditImageInPhotoEditor,
  TrimVideo, TrimAnimatedGif, PinToScreen, AnalyzeImage, ShowImage and ShowImages (image viewer). All are set, so
  every service-gated menu item can appear.
- On open: activate, focus the window, load history, then queue a list relayout (`HW.cs:124-132`).

### 1.2 Layout

Root: Grid, background `Background.Main`. Inner Grid margin 10,0,10,10, rows `Auto,*`, row spacing 10 (`HW.axaml:93-94`).

**Row 0, toolbar** (`HW.axaml:95-143`): `Border.tool-panel.docked-top-toolbar` (sits flush with the window top, no top
border, bottom corners rounded 4). Grid columns `250, Auto x5, *`, spacing 6.

| Col | Control | Content | Action |
|---|---|---|---|
| 0 | AutoCompleteBox `SearchTextBox` | placeholder `Search file names and tags`; padding 12,7,38,7; search icon (`AppIcons.Search`, size inherited from the window, not verified; `Text.Secondary`) right-aligned, margin right 12, not hit-testable | live filter (1.5) |
| 1 | Button `AdvancedButton` | `AppIcons.Filter` + `Advanced` (8 gap) | toggles the Advanced panel; class `active` while it is open |
| 2 | Button `FavoritesButton` | `AppIcons.Star` + `Favorites` | toggles `HistorySettings.Favorites`; class `active` while on |
| 3 | Button | `AppIcons.BarChart` + `Stats` | Stats dialog (1.10.1) |
| 4 | Button | `AppIcons.FolderSearch` + `Import` | Import dialog (1.10.2) |
| 5 | Button | `AppIcons.Settings` + `Settings` | Settings dialog (1.10.3) |

The search box suggests process names: `ItemsSource` = distinct non-blank `Tags["ProcessName"]` values,
case-insensitive distinct, sorted ordinal-ignore-case (`HistoryHelpers.cs:37-44`), match mode "contains, ordinal"
(`HW.axaml:102`). Suggestions refresh on load, after Save in Edit item and after Delete.

**Row 1, main grid** `MainGrid` (`HW.axaml:145`): columns `650, 10, *`.
- Column 0 width at open: if `RememberWindowState` (default true) it is `max(500, HistorySettings.HistoryListWidth)`,
  default 720 (`HW.cs:203`). So with defaults the list is 720 wide, not 650.
- Column 1: GridSplitter, transparent, resizes columns. No min width on either side.
- Column 2: right pane.

### 1.3 History list (left pane)

Container: `Border.tool-panel` with padding 0, clips content (`HW.axaml:146`). Grid rows `Auto,*`.

**Header row** (`HW.axaml:148-201`): Border padding 10,8, background `Control.Background`, bottom border 1 `Border`.
Right-click on the header opens the columns menu (1.3.3). Inside, a columns panel (1.3.1) with one header cell per
column. Header text: SemiBold, `Text.Secondary`, vertically centered. Each header cell except the fill column has a
resize grip: 8 wide, right aligned, margin 0,-8,-8,-8 (so it straddles the gap to the next column and covers the
header padding), transparent, cursor west-east, showing a 1 [dip] vertical line in `Separator` colour inset 5 from top
and bottom (`HW.axaml:43-56`). Dragging changes the column width by the drag delta, min 40; drag end saves the layout
(`HW.cs:607-617`). The header cells do nothing on click. **There is no sorting.**

**Rows** (`HW.axaml:204-257`): ListBox, multi-select, horizontal scroll disabled, virtualizing stack panel, transparent,
no border. Item padding 0, margin 0, min height 34, radius 0. Each row is a columns panel 34 high with margin 10,0.

| Column | Cell | Style |
|---|---|---|
| Icon | icon from 1.3.2, size 16, centered in its 18 wide column | `Text.Secondary`; `Accent.Foreground` when selected |
| Date | `DateTime` formatted `g` (current culture short date + short time) | Normal, `Text`, one line, character ellipsis, vertically centered |
| File name | `FileName` | same |
| File path | `FilePath` | same, colour `Text.Secondary` |
| Type | `Type` | Normal `Text` |
| Host | `Host` | Normal `Text` |
| URL | `URL` | `Text.Secondary` |
| Shortened URL | `ShortenedURL` | `Text.Secondary` |
| Process name | `Tags["ProcessName"]` | Normal `Text` |
| Window title | `Tags["WindowTitle"]` | Normal `Text` |
| Tag | `Tags["Tag"]` | Normal `Text` |

Selected rows: accent gradient fill, inset accent outline, all text and icons `Accent.Foreground` (0.3 and
`HW.axaml:69-74`). No hover style is defined by ShareX (Fluent default list hover).

#### 1.3.1 Column layout (`HCL`, `HCP`)

Display order is the enum order. The icon column is always visible and 18 wide. The last visible text column fills the
remaining width and has no resize grip. Gap between cells 8 [dip]. Fill width = available width minus the fixed
widths minus gaps, never below 40 (`HCP:151-179`).

| Column | Header text (resx key) | Default visible | Default width [dip] |
|---|---|---|---|
| Icon | none | always | 18 (fixed) |
| Date | `Date` (`HistoryWindows_Date`) | yes | 105 |
| FileName | `File name` | yes | 220 |
| FilePath | `File path` | no | 250 |
| Type | `Type` | no | 60 |
| Host | `Host` | no | 120 |
| URL | `URL` | yes | 250 (fills when it is the last visible one, which it is by default) |
| ShortenedURL | `Shortened URL` | no | 180 |
| ProcessName | `Process name` (`HistoryWindow_ProcessName`) | no | 110 |
| WindowTitle | `Window title` | no | 200 |
| Tag | `Tag` | no | 120 |

At least one text column stays visible. Loading saved columns (`HCL:152-179`): reset to defaults, then apply each saved
entry whose name parses to a known column (visible flag, width if > 0, min 40). If none is visible, File name is
turned on. Saving (`HCL:181-186`) writes all 10 text columns in enum order as `{Name, Visible, Width}` with the width
rounded to a whole number.

#### 1.3.2 Row icon (`HistoryItemIconConverter.cs:37-56`)

First match wins: favorite -> `AppIcons.Star`; `Type` (lower case) `image` -> `AppIcons.Image`; `text` ->
`AppIcons.FileText`; `file` -> `AppIcons.File`; anything else (URL, empty) -> `AppIcons.Link`.

#### 1.3.3 Columns menu (header right-click, `HW.cs:619-653`)

Rebuilt each time it opens:
1. One check item per text column in enum order, header = the column title, checked = visible. Disabled when it is
   visible and it is the only visible text column. Click toggles visibility and saves the layout.
2. Separator.
3. `Reset columns` (`HistoryWindow_ResetColumns`): back to the defaults above, saves.

#### 1.3.4 Loading and empty states (`HW.axaml:378-411`)

Both centered over the list, spacing 8, not hit-testable.
- Loading: `AppIcons.Loading` 44, `Accent.Icon`, spinning 360 degrees per 1 s forever; text `Loading...` Normal
  `Text.Secondary`. Visible from window open until the first filter result.
- Empty: `AppIcons.History` 44 `Text.Secondary`; text `No history items` if the database is empty, else
  `No items match the current filters` (`HistoryWindow_NoItemsMatchCurrentFilters`) (`HW.cs:383-385`).

### 1.4 Right pane

Grid rows `Auto,*`, clips (`HW.axaml:420-503`).

**Advanced panel** (row 0, hidden at open, `HW.axaml:422-454`): padding 12, bottom border 1 `Border`. Rows with
spacing 8:
1. Grid `*,Auto`: heading `Advanced filters` (section-heading); button 32 x 32, class `toolbar-button` (icon 18),
   icon `AppIcons.Reset`, tooltip `Reset filters`.
2. TextBox placeholder `File name`.
3. TextBox placeholder `URL`.
4. Grid `Auto,*` spacing 8: CheckBox `Type`; ComboBox placeholder `All types`, items = distinct non-blank `Type`
   values, case-insensitive, sorted (`HW.cs:254-258`).
5. Grid `Auto,*` spacing 8: CheckBox `Host`; editable ComboBox placeholder `All hosts`, items = distinct hosts sorted.
6. CheckBox `Date range`.
7. DatePicker (from) and below it DatePicker (to), spacing 8. Both start at today. They are always enabled; the
   checkbox only decides whether they filter.

Reset filters (`HW.cs:684-699`): clears both text boxes, unchecks the three checkboxes, clears both combos (host text
too), sets both dates to today, then filters once.

**Preview area** (row 1, `HW.axaml:456-501`):
- No selection: centered stack (spacing 8) with `AppIcons.PointerClick` 40 `Text.Secondary` and text
  `Select an item to preview` (Normal, `Text.Secondary`, centered).
- With a selection: Border filling the area, background `ShareX.Brush.Checkered`, border 1 `Border`, radius 4, clips,
  hand cursor. Inside, the image scaled down to fit (uniform, never enlarged), centered. While there is no bitmap it
  shows `AppIcons.File` 38 `Text.Secondary` and `No image preview`.
- Left mouse press on the preview = Show image preview (1.8, `HW.cs:1093-1096`). It does nothing when the preview
  came from a URL, because that action needs an existing local image file (`HW.cs:1100`).

Preview source for the first selected item (`HW.cs:413-487`):
1. If `FilePath` is set, the file exists and has an image extension, decode the local file.
2. Else if `URL` has an image extension (checked on the URL string), download it with a shared `HttpClient`
   (no custom timeout) and decode.
3. Else nothing (placeholder stays).

The previous bitmap is disposed first. Loads run off the UI thread and are cancelled when the selection changes.
Errors are logged only. The full image is decoded at full resolution (no thumbnail size).

Image extensions (`ShareX.HelpersLib/Helpers/FileHelpers.cs:42`): jpg, jpeg, png, gif, bmp, ico, webp. Text extensions
(`:43-44`): txt, log, nfo, c, cpp, cc, cxx, h, hpp, hxx, cs, vb, html, htm, xhtml, xht, xml, css, js, php, bat, java,
lua, py, pl, cfg, ini, dart, go, gohtml. Video extensions (`:45-46`): mp4, webm, mkv, avi, vob, ogv, ogg, mov, qt,
wmv, m4p, m4v, mpg, mp2, mpeg, mpe, mpv, m2v, flv, f4v. Matching is by extension only, case-insensitive.

### 1.5 Loading, search and filter

**Loading** (`HW.cs:241-280`): read every row of the SQLite `History` table (`SELECT * FROM History;`, no ORDER BY,
`HistoryManagerSQLite.cs:91`), then reverse the list. Rows come back in insert order, so the list shows the most
recently **added** item first. It is not sorted by date: imported files added later appear on top even if they are
old. A read error shows a message box `Error occurred while reading history file: <path>` + exception, title
`ShareX - Error`, and gives an empty list (`HistoryManager.cs:51-66`). F5 reloads everything.

**When filtering runs**: search text change, advanced filter change, date change. Each restarts a 220 ms debounce
timer (`HW.cs:95, 301-316`). Toggling Advanced or Favorites, Reset filters, Delete and import refresh filter at once.
Filtering runs on a worker thread, checks for cancellation every 1024 items, and drops stale results by version
number (`HW.cs:343-406`).

**Which filter applies** (`HW.cs:318-341`, `HF:53-96`):

| State | Filter used |
|---|---|
| Advanced panel closed | file name pattern = search box text; favorites = `HistorySettings.Favorites` |
| Advanced panel open | file name box, URL box, type/host/date from the panel. The search box and the Favorites toggle are **ignored** |

Rules inside the filter, in order:
1. If favorites is on: keep only favorites and **skip every other rule** (search text is ignored while Favorites is
   active).
2. Type (if its checkbox is on and a type is chosen): exact match, case-insensitive.
3. Host (if its checkbox is on and the text is not empty): host contains the text, case-insensitive.
4. File name pattern (if not empty): a wildcard pattern. `*` = any run, `?` = one character, everything else literal;
   unanchored (matches anywhere), case-insensitive. An item matches if its `FileName` matches or any tag value matches
   (so process name, window title, tag and OCR text are searchable).
5. URL (if not empty): URL contains the text, case-insensitive.
6. Date (if checked): item local date (date part) is between From and To, inclusive.

After filtering: list replaced, title updated, the first item is selected (which loads its preview); if the result is
empty the preview shows the no-selection state (`HW.cs:378-394`).

### 1.6 Selection, mouse and drag

- Multi-select (Avalonia `SelectionMode.Multiple`): plain click selects one, Ctrl+click toggles, Shift+click selects
  a range, Ctrl+A selects all. (Avalonia ListBox defaults, no ShareX citation.)
- Right-click on an unselected row selects only that row before the menu opens (`HW.cs:500-505`).
- The preview follows the first item of the selection.
- **Double-click** a row (`HW.cs:570, 1013-1020`): open `ShortenedURL` if set, else `URL`, else the file (if it
  exists) with the default app.
- **Drag out** (`HW.cs:494-568`): a left press on a row (not on the scrollbar) arms a drag; moving 5 [dip] or more on
  either axis starts an OS file drag of the selected items' existing files (distinct paths), effect Copy. Nothing
  happens if no selected file exists.

### 1.7 Keyboard

These keys work only while the list has focus (tunnel handler on the list, `HW.cs:1142-1159`). The `InputGesture`
texts in the menu are labels only.

| Key | Action |
|---|---|
| Enter | double-click action (1.6) |
| Ctrl+Enter | Open > File |
| Shift+Enter | Open > Folder |
| Ctrl+C | Copy > URL |
| Shift+C | Copy > File |
| Alt+C | Copy > Image |
| Ctrl+Shift+C | Copy > File path |
| Delete | Delete from history... |
| Shift+Delete | Delete file and history item... |
| Ctrl+U | Upload file |
| Ctrl+E | Edit image... |
| Ctrl+P | Pin to screen |

Window level (`HW.cs:1161-1174`): F5 = reload from the database; Escape = close the open modal, else close the window.

### 1.8 Row context menu

Opens on right-click over the list. If nothing is selected it does not open. Each time it opens, items are **hidden**
(not disabled) by the rules below (`HCM:39-90`), and separators are shown only between two visible groups (a separator
shows only if a visible item came before it and another comes after it, `HCM:92-121`). A submenu with no visible child
is hidden.

Terms: `single` = exactly one item selected. `file` = single and its file exists. `imageFile` / `textFile` = file with
an image / text extension. `hasX` = at least one selected item has a non-blank X. `hasFile` = at least one selected
file exists. `hasImageUrl` = some item's URL has an image extension. `hasLinkedImage` = hasImageUrl and that item has a
thumbnail URL. `hasFolder` = some item's file path has a directory part.

| Item (icon) | Gesture label | Shown when | Action |
|---|---|---|---|
| **Open** (`AppIcons.ExternalLink`) > | | any child shown | |
| URL | Enter | single and hasURL | open URL in browser |
| Shortened URL | | single and has short URL | open it |
| Thumbnail URL | | single and has thumbnail URL | open it |
| Deletion URL | | single and has deletion URL | open it |
| separator | | | |
| File | Ctrl+Enter | file | open with default app |
| Folder | Shift+Enter | file | open folder and select the file |
| **Copy** (`AppIcons.Copy`) > | | any child shown | |
| URL | Ctrl+C | hasURL | copy URLs |
| Shortened URL | | has short URL | copy |
| Thumbnail URL | | has thumbnail URL | copy |
| Deletion URL | | has deletion URL | copy |
| separator | | | |
| File | Shift+C | hasFile | copy the existing files as a file list |
| Image | Alt+C | imageFile | copy the image from the file |
| Text | | textFile | copy the file's text |
| separator | | | |
| HTML link | | hasURL | `<a href="URL">URL</a>` |
| HTML image | | hasImageUrl | `<img src="URL"/>` |
| HTML linked image | | hasLinkedImage | `<a href="URL"><img src="ThumbnailURL"/></a>` |
| separator | | | |
| Forum (BBCode) link | | hasURL | `[url]URL[/url]` |
| Forum (BBCode) image | | hasImageUrl | `[img]URL[/img]` |
| Forum (BBCode) linked image | | hasLinkedImage | `[url=URL][img]ThumbnailURL[/img][/url]` |
| separator | | | |
| Markdown link | | hasURL | `[FileName](URL)` |
| Markdown image | | hasImageUrl | `![FileName](URL)` |
| Markdown linked image | | hasLinkedImage | `[![FileName](ThumbnailURL)](URL)` |
| separator | | | |
| File path | Ctrl+Shift+C | has file path | full path |
| File name | | has file path | name without extension |
| File name with extension | | has file path | name with extension |
| Folder | | hasFolder | directory of the path |
| separator | | | |
| Favorite / Unfavorite (`AppIcons.Star`) | | always (any selection) | header is `Unfavorite` if the **first** selected item is a favorite, else `Favorite`. Click flips each selected item on its own and saves it |
| Edit tag... (`AppIcons.Tag`) | | single | tag prompt (1.10.5) |
| Edit item... (`AppIcons.Edit`) | | single | edit dialog (1.10.4) |
| Rename file... (`AppIcons.FileEdit`) | | file | rename prompt |
| Delete from history... (`AppIcons.ClearList`) | Delete | always | confirm, then remove rows |
| Delete file and history item... (`AppIcons.FileDelete`) | Shift+Delete | hasFile | confirm, delete files, remove rows |
| separator | | | |
| Show image preview (`AppIcons.Eye`) | | imageFile | image viewer (below) |
| Upload file (`AppIcons.Upload`) | Ctrl+U | file | upload the file |
| Edit image... (`AppIcons.ImageEditor`) | Ctrl+E | imageFile | image editor |
| Edit in Photo editor... (`AppIcons.Layers`) | | imageFile | photo editor |
| Trim video... (`AppIcons.Scissors`) | | file with video extension | video trimmer |
| Trim animated GIF... (`AppIcons.Scissors`) | | file with `.gif` extension | GIF trimmer |
| Pin to screen (`AppIcons.Pin`) | Ctrl+P | imageFile | pin the file |
| Analyze image... (`AppIcons.InspectWindow`) | | imageFile | analyze image |

Menu source: `HW.axaml:258-375`. Copy actions (`HW.cs:1045-1090`) join the values of all selected items that pass
the rule with the platform newline and copy them as text; blank values are skipped. Open actions and the file
services act on the first selected item only. Item actions that need a file re-check that it exists.

Show image preview (`HW.cs:1097-1115`): builds a list of existing image files from the filtered list, a window of up to
201 entries starting 100 before the current item, and opens the image viewer on the current one.

Favorite after toggling: if the Favorites filter is on, re-filter; otherwise rebind the list and reselect the first
toggled item (`HW.cs:1001-1011`). Favorite is stored as tag key `Favorite` with a null value (`HistoryItem.cs:76-98`).

### 1.9 Modal layer

All dialogs live inside the window (`HW.axaml:507-602`). The modal layer covers the whole window (toolbar too) with
`Overlay.Modal` (#80000000). Only one dialog shows at a time. Dialogs are `Border.tool-panel` with padding 18, centered.
Clicking the backdrop does nothing. Escape closes the dialog without saving. Closing a dialog returns focus to the list
(`HW.cs:817-841`).

### 1.10 Dialogs

#### 1.10.1 Stats (640 x 540)

Grid rows `Auto,*,Auto`, spacing 12: heading `History statistics`; read-only multi-line TextBox (no wrap, both scroll
bars auto, text top aligned); button `Close` right aligned. Shows `Calculating statistics...` first, then the text
from `HistoryHelpers.OutputStats` over **all** items, not the filtered ones (`HW.cs:701-706`). This is a plain text
dialog; it is not the separate `StatsWindow`.

Text format (`HistoryHelpers.cs:46-105`), lines joined with the platform newline:
```
History item counts:
Total: <n>
<Type>: <count> (<pct>%)          one line per type, most frequent first; pct = count/total*100, format N0
(blank)
Yearly usages:
<year>: <count> (<pct>%)          newest year first
(blank)
File extensions:
[<count>] <ext>                   from FileName; names ending in ")" skipped; no extension -> "(empty)"; most frequent first
(blank)
Hosts:
[<count>] <host or (empty)>
(blank)
Process names:
[<count>] <process name or (empty)>
```

#### 1.10.2 Import (width 540)

Rows spacing 12 (`HW.axaml:522-541`):
1. Heading `Import folder`.
2. Grid `*,Auto` spacing 8: TextBox placeholder `Folder path`; button `Browse...` (folder picker titled
   `Select folder to import`, single folder; keeps the old text if cancelled).
3. Stack spacing 8: CheckBox `Only import image files` (unchecked by default here); CheckBox `Skip duplicate files`
   (checked).
4. Status text (Normal, `Text.Secondary`, wraps).
5. Right-aligned buttons spacing 8: `Import` (enabled only when the path is not blank and nothing is busy), `Cancel`.

Opening clears the path and the status; the checkboxes keep their last state for the window's life.

Import (`HW.cs:728-800`): if the folder does not exist, status `The selected folder does not exist.` and stop. Else
status `Importing files...`, then on a worker thread: every file in the folder and all subfolders, optionally only
image files, sorted by last write time ascending, skipping paths already in history (case-insensitive) when Skip
duplicates is on. Each becomes an item with `FileName` = name, `FilePath` = full path, `DateTime` = last write time,
`Type` = `Image` / `Text` / `File` by extension. Items are appended in one transaction. Status
`Successfully imported {0:N0} files.`. If any were imported, the whole history reloads. Exceptions show their message
as the status. The dialog stays open.

#### 1.10.3 Settings (width 440)

Rows spacing 14: heading `History settings`; ToggleSwitch `Remember search text`; ToggleSwitch
`Remember window size and position`; button `Done` right aligned (`HW.axaml:543-551`). Opening loads the toggles from
settings. Done writes both, and sets `SearchText` to the current search text if Remember search text is on, else
empty (`HW.cs:802-815`). Escape discards.

#### 1.10.4 Edit history item (width 700, max height 650)

Rows `Auto,*,Auto` spacing 12: heading `Edit history item`; scroll area (vertical auto) with a 2-column grid
(120, *; row spacing 8, column spacing 10, right margin 8); buttons `Save`, `Cancel` right aligned (`HW.axaml:553-588`).

| Label (row-label) | Field | Notes |
|---|---|---|
| File name | TextBox | |
| File path | TextBox | |
| Date | TextBox, read-only | `DateTime` formatted `G` (culture short date + long time) |
| Type | TextBox | |
| Host | TextBox | |
| URL | TextBox | |
| Thumbnail URL | TextBox | |
| Deletion URL | TextBox | |
| Shortened URL | TextBox | |
| Tags (label top aligned, margin top 8) | multi-line TextBox, height 110, no wrap, placeholder `One key=value pair per line` | one `key=value` per line, keys sorted |

Save (`HW.cs:905-937`) writes all fields except the date. Tags are parsed line by line (empty lines dropped): key =
text before the first `=`, trimmed; value = text after it, untrimmed; a line without `=` gives a key with a null
value; blank keys are skipped; a later duplicate key wins. The row is updated in SQLite (`Tags` stored as JSON) and the
list rebinds. The `Favorite` tag can be added or removed here too.

#### 1.10.5 Prompt (width 480)

Rows spacing 12: title (section-heading), message (Normal, wraps), optional TextBox, buttons [confirm] and `Cancel`
right aligned. When a text field is shown it gets focus and its text is selected (`HW.cs:843-871`).

| Use | Title | Message | Confirm | Field |
|---|---|---|---|---|
| Edit tag | `Edit tag` | `Enter a tag for this history item.` | `Save` | current tag. Saving empty text removes the tag |
| Rename file | `Rename file` | `Enter a new file name.` | `Rename` | file name without extension |
| Delete from history | `Delete history items?` | `Do you really want to delete {0}? This action cannot be undone.` | `Delete` | none |
| Delete files | `Delete files?` | same | `Delete` | none |

`{0}` = `this item` / `this file` for one item, else `these {0:N0} items` / `these {0:N0} files`.

- Rename (`HW.cs:939-957`): trimmed new name; does nothing if blank or equal to the old name (case-insensitive).
  The old extension is appended. The file is moved within its folder. If the move fails a message box shows the error
  and the path stays the same, but `FileName` is still changed to the new name.
- Delete files (`HW.cs:962-990`): deletes each existing file **permanently** (`File.Delete`, not the recycle bin),
  then deletes the rows, then re-filters.

### 1.11 Settings fields (`ApplicationConfig.HistorySettings`, `HistorySettings.cs:31-41`)

| JSON field | Type | Default | Read / written by |
|---|---|---|---|
| `RememberWindowState` | bool | true | Settings dialog; gates all window-state save and restore |
| `WindowState.Location` | point [px] | empty | saved on move and resize while in normal state |
| `WindowState.Size` | size [dip], rounded | empty | same |
| `WindowState.IsMaximized` | bool | false | saved on close |
| `SplitterDistance` | int | 550 | not used by the Avalonia window |
| `RememberSearchText` | bool | false | Settings dialog |
| `SearchText` | string | "" | written on every search change while remembering; restored at open |
| `Favorites` | bool | false | Favorites button |
| `HistoryListWidth` | double [dip] | 720 | saved on close (if > 0), restored as `max(500, value)` |
| `Columns` | list of `{Name, Visible, Width}` | null (= defaults) | written after a column resize, toggle or reset |

Restore (`HW.cs:178-207`): size if not empty; position only if some screen contains it (then manual placement);
maximized flag. The window only changes the in-memory `ApplicationConfig`; it never saves the file. ShareX writes it
at its normal save points (exit, hide to tray, after tasks when `SaveSettingsAfterTaskCompleted`).

### 1.12 Performance notes

- The whole table is read into memory every time (open, F5, after import). No paging.
- Filtering is a linear scan on a worker thread with a cancel check every 1024 items and a compiled regex.
- The list is virtualized with a fixed 34 [dip] row height; a resize posts one relayout of the virtualizing panel
  (`HW.cs:152-171`).
- Editing a single item rebinds the whole list (`HW.cs:992-999`).
- The preview decodes the full-size image (local or downloaded) for one item at a time.

## 2. Image history window

Sources: `IHW.axaml`, `IHW.cs`, `IHM`, `ShareX.HistoryLib/Models/ImageHistorySettings.cs`, plus the shared History
files. This section lists what differs from History. Anything not mentioned (modal layer, Stats, Edit item, Prompt,
Rename, Delete, copy formats, drag-out threshold, service wiring) works as in section 1.

### 2.1 Window and layout

- Opened by `TaskHelpers.OpenImageHistory()` (`ShareX/TaskHelpers.cs:945-960`); a new window every call.
- Title `ShareX - Image History`, then `ShareX - Image History (N items)` where N = filtered count, `N0`
  (`IHW.cs:372`). Size 1100 x 720 [dip], min 720 x 500, centered (`IHW.axaml:13-18`).
- On open: activate, focus the **search box**, hook the scroll viewer, load (`IHW.cs:122-131`).
- Root Grid (`Background.Main`) rows `Auto,*`, no outer margin. Toolbar Border has margin 10,0 (`IHW.axaml:72-114`),
  columns `280, Auto x4, *`: search box (same as History, width 280), then `Favorites`, `Stats`, `Import`, `Settings`
  buttons. There is **no Advanced button** and no preview pane.
- Row 1: Grid margin 6, clips. It holds the thumbnail list, a marquee canvas, and the loading / empty states
  (`IHW.axaml:116-386`). Empty state icon is `AppIcons.Images`; texts `No image history items` or
  `No items match the current filter` (singular, `ImageHistoryWindow_NoItemsMatchCurrentFilter`).

### 2.2 Thumbnail grid

The list is a virtualized vertical list of **rows**; each row is a horizontal stack of cards (`IHW.axaml:117-343`). The
ListBox has class `neutral-selection`, so ListBox selection draws nothing; card selection is drawn by the card itself.
Row items have padding 0, margin 0, transparent background. Focus changes do not scroll.

Columns per row (`IHW.cs:400-409`): `max(1, floor(listWidth / max(50, ThumbnailWidth + 18)))`. 18 = card margin 4 x 2 +
border 1 x 2 + padding 4 x 2. Recomputed when the list changes size; rows are rebuilt only when the count changes.

**Card** (`IHW.axaml:35-51, 138-218`):

| Part | Look |
|---|---|
| Card border | background `Control.Background`, border 1 `Border`, radius 6, padding 4, margin 4, hand cursor |
| Hover or selected | background `Control.Background.Hover`, border `Accent.Border`. No transition |
| Content | vertical stack, width = thumbnail width, spacing 3 |
| Header (Top or Bottom) | file name, Normal, `Text`, centered, one line, character ellipsis. File name = `FileName`, or the name from `FilePath` if blank (`IHM:73`) |
| Thumbnail box | thumbnail width x height, background `Background.Panel`, radius 4, clips |
| Image | uniform, never enlarged, centered |
| Play badge | only when a thumbnail is shown **and** the file has a video extension: circle 50 x 50 [dip] #B8181818, `AppIcons.Play` 18 #A9A9A9 centered, not hit-testable |
| Placeholder | while there is no thumbnail: icon 30 `Text.Secondary` (`AppIcons.FileVideo` for videos, `AppIcons.Image` otherwise), and `Loading...` below it (spacing 6) while a load runs |
| Favorite star | `AppIcons.Star` (size inherited from the window, not verified), `Accent.Icon`, top-right, margin 6, when the item is a favorite |

Thumbnail size limits: each side is at least 32 (`IHM:62-63`). Header position values other than None/Top become
Bottom.

**Marquee** (`IHW.cs:457-529`): rectangle outline 1 [dip] `Accent.Border`, no fill, drawn on a canvas over the list.

### 2.3 Loading, filter and batches

Loading is the same as History (all rows, reversed, newest added first). Filter (`IHW.cs:271-328`), on a worker
thread with the same 220 ms debounce, cancel and version checks. The search text is **trimmed** first. An item is kept
when all of these hold:
1. `FilePath` is not blank (URL-only items never appear).
2. Favorites toggle off, or the item is a favorite. Favorites and search **combine** here (unlike History).
3. `ImageOnly` off, or the path has an image or video extension.
4. `FilterMissingFiles` off, or the file exists (one disk check per item per filter run).
5. Search empty, or the wildcard pattern matches `FileName` or any tag value (same pattern rules as History, regex
   not compiled).

After a filter run all cards are disposed, the list scrolls to the top, nothing is selected, and the first batch
loads (`IHW.cs:330-367`).

**Batches**: `MaxItemCount` cards per batch (default 500); 0 = all at once. The next batch loads when
`AutoLoadMoreItems` is on and either the user scrolls to within `max(120, ThumbnailHeight)` [dip] of the bottom
(`IHW.cs:380-385`), or the content does not fill the viewport after a batch or resize (`IHW.cs:387-396`). With
`AutoLoadMoreItems` off, only the first batch is ever shown; there is no "load more" control.

### 2.4 Thumbnail loading and caching (`IHM:123-289`, `IHW.cs:426-455`)

- A card asks for its thumbnail when it is attached to the visual tree (scrolled into view) and releases it when
  detached. Releasing cancels a running load and **disposes the bitmap**. There is no cache: scrolling back decodes
  again.
- A shared loader runs at most `clamp(cores / 2, 2, 4)` decodes at once.
- Decode size = thumbnail size x the window's render scaling when the scaling is above 1, rounded up [px].
- First try: the Windows shell thumbnail of the file at that size (`NativeMethods.GetFileThumbnail`), converted to a
  bitmap of exactly that pixel size (`BitmapConversionHelpers.CreatePreview`).
- Fallback, non-video files only: decode the file scaled to the target width; if the result is taller than the target
  height, decode again scaled to the target height. Videos without a shell thumbnail keep the placeholder.
- A load cancelled while the card is still on screen is retried.

### 2.5 Selection and mouse

Selection is a flag on each loaded card, not ListBox selection (`IHW.cs:531-585`). The anchor is a loaded-card index.

| Input on a card | Result |
|---|---|
| Left press | select only this card; anchor = it |
| Ctrl + left press | toggle this card; anchor = it |
| Shift + left press (anchor set) | select the range anchor..this card, everything else unselected |
| Left release without a drag and without Ctrl/Shift at press | **open the item** (2.7). A single click opens |
| Double-click | open the item (again) |
| Right press on an unselected card | select only it |
| Left press + move 5 [dip] | drag the selected existing files out (Copy) |

Marquee (`IHW.cs:457-529`): starts on a plain left **mouse** press (no modifier keys, not touch or pen) on empty
space in the list (not on a card), when no dialog is open and at least one card is loaded. After 5 [dip] of movement
the pointer is captured and the outline shows, clipped to the visible area. On release every **realized** card whose
bounds intersect the rectangle becomes selected and all others unselected; anchor = first selected. Cards that were
scrolled out of view cannot be marquee-selected. Losing capture cancels.

### 2.6 Keyboard (`IHW.cs:1104-1153`)

One handler, attached both as a tunnel handler on the list and as the window key handler, so it also sees keys from
the search box that the box does not consume.

| Key | Action |
|---|---|
| Escape | close the open dialog, else the window |
| F5 | reload |
| (any other key while a dialog is open) | ignored |
| Ctrl+A | select all loaded cards |
| Left / Right | move to previous / next card |
| Up / Down | move by one row (columns count) |
| Home / End | first / last loaded card |
| Shift + any of the six above | extend from the anchor |
| Enter | open the item |
| Ctrl+Enter / Shift+Enter | Open > File / Open > Folder |
| Ctrl+C / Shift+C / Alt+C | Copy URL / Copy file / Copy image |
| Delete / Shift+Delete | Delete from history / Delete file and history item |
| Ctrl+U / Ctrl+E / Ctrl+P | Upload / Edit image / Pin to screen |

Moving starts from the first selected card (or index 0), clamps to the loaded range, and scrolls the row into view.
There is no Ctrl+Shift+C here.

### 2.7 Open item (`IHW.cs:958-980`)

First selected item, only if its file exists: image extension -> image viewer (same 201-entry window as History);
text or video extension -> open with the default app; anything else -> prompt titled `Open file?`, message
`Would you like to open this file?` + blank line + full path, confirm button `Open`.

### 2.8 Card context menu (`IHW.axaml:220-336`)

Visibility rules are the same as History (`HCM`). Order and wording differ:

1. `Open image` (`AppIcons.Image`, label Enter). Shown for a single existing image file. Opens the image viewer.
2. `Open` > URL, Shortened URL, Thumbnail URL, Deletion URL, separator, File (Ctrl+Enter), Folder (Shift+Enter).
   No gesture label on URL.
3. separator
4. `Copy` > URL (Ctrl+C), Shortened URL, Thumbnail URL, Deletion URL, separator, File (Shift+C), Image (Alt+C), Text,
   separator, HTML link, File path (no gesture label), File name, File name with extension, Folder, separator,
   HTML image, HTML linked image, `Forum link`, `Forum image`, `Forum linked image`, Markdown link, Markdown image,
   Markdown linked image. (The forum items are named without "(BBCode)" here.)
5. separator
6. `Toggle favorite` (`AppIcons.Star`): always shown, the header never changes. Flips each selected item, updates its
   star, re-filters if Favorites is on.
7. Edit tag..., Edit item..., Rename file..., Delete from history..., Delete file and history item... (as History).
8. separator
9. Upload file, Edit image..., Edit in Photo editor..., Trim video..., Trim animated GIF..., Pin to screen,
   Analyze image... (as History). There is no `Show image preview` item.

Editing an item refreshes only that card's name, star and video flags, not its thumbnail (`IHW.cs:889-892`).

### 2.9 Dialog differences

- Import: `Only import image files` is **checked** by default (`IHW.axaml:413`). Skip-duplicates always uses the set,
  even when empty (same result).
- Stats: same text, over all history items (not only images). Placeholder text key
  `ImageHistoryWindow_CalculatingStatistics` (same English).
- Settings dialog (`IHW.axaml:425-455`): width 480, max height 650, rows `Auto,*,Auto` spacing 14. Heading
  `Image history settings`. Scroll area (vertical auto) holding a grid `170,*`, row spacing 10, column spacing 10,
  right margin 8:

| Row | Control | Range / options | Field |
|---|---|---|---|
| `Thumbnail width` | NumericUpDown | 32..800, step 10 | `ThumbnailSize.Width` |
| `Thumbnail height` | NumericUpDown | 32..800, step 10 | `ThumbnailSize.Height` |
| `Thumbnail header` | ComboBox | `None`, `Top`, `Bottom` | `ThumbnailHeaderPosition` |
| `Items per batch` | NumericUpDown | 0..100000, step 50 | `MaxItemCount` |
| (spans both columns) | ToggleSwitch `Load the next batch near the end` | | `AutoLoadMoreItems` |
| | ToggleSwitch `Hide missing files` | | `FilterMissingFiles` |
| | ToggleSwitch `Show image and video files only` | | `ImageOnly` |
| | ToggleSwitch `Remember search text`, ToggleSwitch `Remember window size and position` (stack spacing 10) | | `RememberSearchText`, `RememberWindowState` |

`Done` (right aligned) writes everything (an empty number box falls back to 250, 150 and 500), updates `SearchText`
like History, closes, recomputes the column count and re-filters, which rebuilds every card (`IHW.cs:755-775`).

### 2.10 Settings fields (`ApplicationConfig.ImageHistorySettings`, `ImageHistorySettings.cs:38-51`)

| JSON field | Type | Default |
|---|---|---|
| `RememberWindowState` | bool | true |
| `WindowState` | `{Location [px], Size [dip], IsMaximized}` | empty |
| `ThumbnailSize` | `{Width, Height}` [dip] | 250 x 150 |
| `ThumbnailHeaderPosition` | `None` / `Top` / `Bottom` | `Top` |
| `MaxItemCount` | int | 500 |
| `AutoLoadMoreItems` | bool | true |
| `FilterMissingFiles` | bool | false |
| `ImageOnly` | bool | true |
| `RememberSearchText` | bool | false |
| `SearchText` | string | "" |
| `Favorites` | bool | false |

Window state is saved and restored as in History, without the list width (`IHW.cs:156-232`).

## 3. Toast notification window

Sources: `NW.axaml`, `NW.cs`, `NWC`, `NAB`, `ShareX/TaskManager.cs:185-300`, `ShareX/TaskHelpers.cs:2935-2957`,
`ShareX/TaskSettings.cs:312-325`, `ShareX/Enums.cs:379-400`. The settings UI for these fields is already in
`task-settings-spec.md` 4.3 and 5.3.

### 3.1 When it shows

There are two ways to build a toast.

**A. Task completed** (`TaskManager.cs:246-299`), using the task's own settings. Conditions, all required:
- the task finished without error and was not stopped, and its job is not "Share URL";
- there is a result text or the task still holds an image. Result text = `UploadResult.ToString()` (shortened URL,
  else URL) or, if empty, the file path (`TaskInfo.cs:195-205`). Whenever that text is not empty and
  `AdvancedSettings.BalloonTipContentFormat` is set, the text becomes that format parsed for the task (default
  `$result`), also for a plain saved file with no upload (`TaskManager.cs:256-263`);
- `GeneralSettings.ShowToastNotificationAfterTaskCompleted` is true;
- `DisableNotificationsOnFullscreen` is false, or the foreground window is not full screen.

The config: duration, fade, placement, monitor, size, the three click actions, button size and a copy of the button
list from the task settings; `FilePath` = task file path; `Image` = the task image (kept alive for the toast);
`Title` = `ShareX - Task completed`; `Text` = result; `URL` = `UploadResult.ToString()`. Only when this toast is
shown, and only for upload jobs with the "Show after upload window" after-upload task, the After upload window opens
too (`TaskManager.cs:294-297`).

**B. Notification tip** (`TaskHelpers.ShowNotificationTip(text, title = "ShareX", duration = -1)`), using the
**default** task settings for fade, placement, monitor, size, button size and buttons. Duration = the given ms, or
the default task's `ToastWindowDuration` when -1. The three click actions are **not** set, so they are all
`CloseNotification`. There is no image, file or URL, so no action button can show (3.5).

| Caller | Title | Text | Duration [ms] | Gated by |
|---|---|---|---|---|
| Task failed with an error text (`TaskManager.cs:239-243`) | `ShareX - ` + error title or `Error` | error text | 5000 | task's ShowToast... and fullscreen setting |
| Screen color picker copy (`TaskHelpers.cs:1003-1007`) | `ShareX - Screen color picker` | `Copied to clipboard: {0}` | default | ShowToast... |
| Toggle hotkeys (`TaskHelpers.cs:2372-2375`) | `ShareX` | `Hotkeys disabled.` / `Hotkeys enabled.` | default | ShowToast... |
| Remote delete (`MainWindow.axaml.cs:2139`) | `ShareX - ` + `MainWindow_RemoteDeletion` | succeeded / failed string | default | nothing |
| First close to tray (`MainWindow.axaml.cs:2574`) | `ShareX` | `ShareXIsMinimizedToTheSystemTray` | 8000 | only the first time |
| Settings save failed (`SettingManager.cs:175`) | `ShareX - ` + `FailedToSaveSettings` | message | 5000 | nothing |

**Rejected configs** (`NW.cs:113-130`, `NWC:43`): nothing shows unless (duration > 0 or fade > 0) and width > 0 and
height > 0. If there is no image, ShareX tries to load one from `FilePath`; if there is still no image and the text is
empty, nothing shows.

**Auto hide**: when `ToastWindowAutoHide` is on (default), the open toast closes at the start of any screen capture
(`CaptureHelpers/CaptureBase.cs:87-90`) and screen recording (`ScreenRecordManager.cs:134-137`).

### 3.2 Single instance

Only one toast window exists (`NW.cs:132-149`). A new toast reuses it: timers stop, opacity resets to 1, hover state
resets, the old config and image are freed, new content loads, the window repositions, and the duration timer
restarts. There is no queue or stacking.

### 3.3 Window

`NW.axaml:1-15`: no title bar, not resizable, topmost, not activated when shown, not in the taskbar, sized to its
content, transparent background, default ShareX font. On Windows it also gets the tool-window and no-activate extended
styles so it stays out of Alt+Tab and never takes focus (`NW.cs:99-111`). Theme forced to Dark (`NW.cs:82`), so
accent brushes use their Dark values.

Structure (`NW.axaml:52-138`):
- Grid margin 14 [dip] on every side (room for the shadow).
- Shadow border: transparent, radius 4, box shadow offset 0,0 blur 15 #80000000.
- Card `NotificationCard`: radius 4, clips, border 1 `Accent.Border`. Children layered in one Grid: preview image,
  text content, image caption, action bar.

### 3.4 Content modes

**Image mode** (there is an image) (`NW.cs:198-227, 229-268`):
- Image size = source size scaled down (never up) to fit inside `ToastWindowSize` width x height [dip], rounded,
  at least 1. The bitmap is resampled once to that size x render scaling. The image corners are clipped with radius 3.
- Card width = image width + 2 (the border); height follows the image. Card background transparent.
- Text content hidden.
- Caption (only if there is a title or text): top of the card, full width, padding 10,7, radius 3,3,0,0, background
  #C01B1B1B, not hit-testable. Title 13 SemiBold white, wraps, max 2 lines, ellipsis; text 12 #D9FFFFFF, wraps, max 2
  lines, ellipsis; spacing 2.

**Text mode** (no image):
- Card width = `clamp(ToastWindowSize.Width, 240, 520)` [dip]; height follows content. Card background = config
  `BackgroundColor` = rgb(50,50,50). Text content max height = `max(96, ToastWindowSize.Height)`.
- Text content margin 18,16 (bottom becomes button size + 20 when there are action buttons). Grid `Auto,*` spacing 12:
  - Badge 34 x 34, radius 9, accent gradient, holding `AppIcons.Image` 17 in `Accent.Foreground`.
  - Stack spacing 3, vertically centered: title 14 SemiBold, one line, ellipsis, colour rgb(240,240,240); body 13,
    line height 19, wraps, max 6 lines, word ellipsis, colour rgb(210,210,210). Each line is hidden when its string is
    blank.

`NWC` also holds `BorderColor`, `TextPadding`, `TextFont`, `TitleFont`; this window ignores them.

### 3.5 Action bar (`NW.cs:270-323`, `NW.axaml:17-50, 125-133`)

- Bottom of the card, padding 6, radius 0,0,3,3, background #C01B1B1B. Buttons in a centered wrap panel (they wrap
  when the card is narrow).
- One button per entry of `ToastWindowButtons` (default: Copy image, Edit image, Pin to screen, Upload file; order =
  display order), skipping entries whose action cannot run (3.7). If no button is left the bar is hidden.
- Button: size = `clamp(ToastWindowButtonSize, 16, 128)` square (default 40), radius `clamp(size / 4, 4, 16)`,
  margin 3, padding 0, background #CC383838, border 1 #33FFFFFF, icon colour #F2FFFFFF, icon size = size / 2.
  Hover: accent gradient fill, `Accent.Border` border, `Accent.Foreground` icon. Pressed: scale 0.97.
- Icon = the entry's saved icon key if it is a known icon, else the default per action (`NAB:77-91`).
- Tooltip = the entry's label, else the action name. Placement above, vertical offset -4, show delay 400 ms, delay
  between tooltips 100 ms.
- Click: run the action; close the toast first when the entry's `DismissNotification` is true (default). A press on
  a button never counts as a card click.

Action names (`ToastClickAction_*`): CloseNotification `Close notification`, AnnotateImage `Edit image`,
CopyImageToClipboard `Copy image`, CopyFile `Copy file`, CopyFilePath `Copy file path`, CopyUrl `Copy link`,
OpenFile `Open file`, OpenFolder `Open folder`, OpenUrl `Open link`, Upload `Upload file`, PinToScreen
`Pin to screen`, DeleteFile `Delete file locally`.

### 3.6 Hover, duration and fade (`NW.cs:162-196, 325-487`)

- The caption and the action bar are fully transparent until the pointer is over the card, then fully opaque. The
  switch is instant (no animation). While hidden the action bar does not take clicks.
- Hover is **polled** every 40 ms from the global cursor position against the card's screen rectangle (it works
  without the window being active). Also checked once right after the window opens.
- Duration timer = `ToastWindowDuration` x 1000 [ms] (default 3 s). A duration of 0 or less ends at once.
- When the duration ends and the pointer is not on the card, the fade starts. While the pointer is on the card the
  fade is stopped and opacity goes back to 1; leaving the card after the duration ended restarts the fade from full.
- Fade: a 16 ms timer, window opacity = `1 - elapsed / fade` (linear) until it reaches 1, then the window closes.
  `ToastWindowFadeDuration` x 1000 [ms], default 1 s. A fade of 0 closes at once.
- No fade-in: the window appears at full opacity.

### 3.7 Clicks and drag (`NW.cs:489-743`)

Click on the card = press and release on the card without a file drag. The released button picks the action:
left -> `ToastWindowLeftClickAction` (default OpenUrl), right -> `ToastWindowRightClickAction` (default
CloseNotification), middle -> `ToastWindowMiddleClickAction` (default AnnotateImage), any other button -> close. The
window **always closes**, then the action runs if it can.

Can an action run (`NW.cs:725-743`)? `hasFile` = `FilePath` not blank. `hasImageInMemory` = no file path but an image.

| Action | Runs when | What it does |
|---|---|---|
| CloseNotification | always | nothing besides closing |
| AnnotateImage | image file path, or image in memory | open the image editor on the file or on a copy of the image |
| CopyImageToClipboard | image file path, or image in memory | copy the image |
| PinToScreen | image file path, or image in memory | pin it |
| Upload | file path, or image in memory | upload the file or the image |
| CopyFile | file path | copy the file to the clipboard |
| CopyFilePath | file path | copy the path as text |
| OpenFile | file path | open with default app |
| OpenFolder | file path | open folder with the file selected |
| DeleteFile | file path | ask `TaskHelpers.ConfirmFileDelete()` (skipped when `ShowFileDeleteConfirmation` is off), then delete to the **recycle bin** |
| CopyUrl | file path or URL | copy URL, else the file path |
| OpenUrl | file path or URL | open URL, else open the file |

"Image file path" means the path has an image extension. These checks do not test that the file exists. Actions on an
in-memory image get their own copy before the window closes and frees the original.

**File drag**: a left press on the card, then a move of 20 [dip] or more on either axis, with an existing file,
starts an OS file drag (Copy or Move allowed). It suppresses the click, stops the fade and holds opacity at 1 during
the drag; afterwards the hover state is re-read and the fade restarts if the duration has ended and the pointer is
away.

### 3.8 Placement (`NW.cs:332-390`)

- Screen: `SpecificMonitor` with a stored device name -> that screen if connected; `ActiveMonitor` -> the screen under
  the cursor; anything else, or not found -> the primary screen.
- All maths in [px] on the screen's **working area** (taskbar excluded). Window size = window bounds x that screen's
  scaling.
- `offset = max(0, Offset) - round(14 x scaling)`, with `Offset` = 5 [px] (never set by callers). The 14 removes the
  shadow margin, so the visible card edge ends up 5 [px] from the working-area edge.
- Left column placements: x = area.X + offset. Center: x = area.X + (area.Width - width) / 2. Right: x = area.Right -
  width - offset. Top row: y = area.Y + offset. Middle: y = area.Y + (area.Height - height) / 2. Bottom: y =
  area.Bottom - height - offset. Center placements ignore the offset.
- Placement values (`ImageContentAlignment`): TopLeft, TopCenter, TopRight, MiddleLeft, MiddleCenter, MiddleRight,
  BottomLeft, BottomCenter, BottomRight (default).
- Positioned after layout when opened and every time a new toast replaces the content.

### 3.9 Settings fields (`TaskSettings.GeneralSettings`, `TaskSettings.cs:312-325`)

| JSON field | Type | Default | Use |
|---|---|---|---|
| `ShowToastNotificationAfterTaskCompleted` | bool | true | gate for A and for some tips |
| `ToastWindowDuration` | float [s] | 3 | visible time before fading |
| `ToastWindowFadeDuration` | float [s] | 1 | fade-out time |
| `ToastWindowPlacement` | ImageContentAlignment | BottomRight | 3.8 |
| `ToastWindowMonitor` | ActiveMonitor / PrimaryMonitor / SpecificMonitor | ActiveMonitor | 3.8 |
| `ToastWindowMonitorDeviceName` | string | "" | for SpecificMonitor |
| `ToastWindowSize` | `{Width, Height}` [dip] | 400 x 300 | image fit box; text width clamp and min text height |
| `ToastWindowLeftClickAction` | ToastClickAction | OpenUrl | 3.7 |
| `ToastWindowRightClickAction` | ToastClickAction | CloseNotification | 3.7 |
| `ToastWindowMiddleClickAction` | ToastClickAction | AnnotateImage | 3.7 |
| `ToastWindowButtonSize` | int [dip] | 40 | 3.5 |
| `ToastWindowButtons` | list of `{Action, Label, Icon, DismissNotification}` | 4 defaults (3.5), `DismissNotification` true | 3.5 |
| `ToastWindowAutoHide` | bool | true | 3.1 |
| `DisableNotificationsOnFullscreen` | bool | false | 3.1 (task-completed and error toasts only) |

## 4. About window

Sources: `AW.axaml`, `AW.cs`, `ShareX/Presentation/About/AboutWindowIntegration.cs`, `SCC`, `SCG`,
`ShareX/EasterEggs/ShareXClicker/ShareXClickerState.cs`, `ShareX/Infrastructure/ApplicationInfo.cs:53-88`,
`ShareX.HelpersLib/Links.cs`.

### 4.1 Window

- Single instance: a second open shows the window again if hidden and activates it (`AboutWindowIntegration.cs:36-55`).
- Title `ShareX - About` (`AboutWindow_Title`). Size 920 x 540 [dip], min 650 x 500, centered (`AW.axaml:6-11`).
- Escape closes (`AW.cs:138-145`).

### 4.2 Layout (`AW.axaml:33-144`)

Grid, background `Background.Main`, columns `300,*`.

**Left pane** `AboutPanel`: background `Background.Panel`, padding 24. Rows `Auto,Auto,Auto,*,Auto`, spacing 14.

| Row | Content |
|---|---|
| 0 | Box 240 x 330 centered. Logo image 160 x 160, margin top 50, centered, top aligned, uniform. `ShareX` text: margin top 225, font 50 Bold, `Text`, centered. A canvas over both for the clicker overlay |
| 1 | Product name = `ApplicationInfo.Title`, font 21 SemiBold, centered, wraps |
| 2 | Details stack, spacing 6, centered: build text (hidden by default); update panel (hidden by default) |
| 4 | `Copyright © 2007–2026 ShareX Team`, font 12 Normal, centered, wraps, `Text.Secondary` |

`ApplicationInfo.Title` (`ApplicationInfo.cs:70-88`): `ShareX ` + version text (`ApplicationInfo.cs:55-68`), where
version = `Major.Minor`, plus `.Build` if Build or Revision > 0, plus `.Revision` if Revision > 0, plus ` Dev` (the
22.5 source has the constant `Dev = true`, `ApplicationInfo.cs:53`), plus ` Portable` in portable mode. When the
`DevMode` setting is on it also appends ` (<build>)` or ` (<build>, Admin)` (build = Release, Steam, MicrosoftStore,
Debug or Unknown).

Build text and update panel (`AW.cs:66-78`):
- Steam build: build text `Steam build`. Microsoft Store build: `Microsoft Store build`. Both Normal, centered,
  `Text.Secondary`. No update panel.
- Other builds, unless update checks are disabled by policy: update panel visible with an indeterminate progress bar
  180 x 3 and status `Checking for updates...` (Normal, centered, wraps).

Update check (`AW.cs:89-118`), once, when the window first opens: create an update checker and run it. Then hide the
progress bar and show `Update check failed.`, or `ShareX is up to date.`, or hide the status and show a hyperlink
`A newer version of ShareX is available` that opens the update message window for that checker.

**Right pane**: ScrollViewer, margin 22,14,14,14, content centered both ways, vertical scroll auto, no horizontal.
A list of sections; each section is a stack with margin 0,0,8,14:
- heading: font 17 SemiBold, margin 0,8,0,4, default text colour;
- one row per link: grid `180,*`, margin 0,2. Left: the label (Normal, `Text.Secondary`, wraps, centered
  vertically). Right: a hyperlink button whose **text is the URL itself** (padding 0, min height 0, Normal weight,
  left aligned, `Accent.Text`). Click opens the URL in the browser.

| Section | Label | URL |
|---|---|---|
| `Team` | Jaex | https://github.com/Jaex |
| | McoreD | https://github.com/McoreD |
| `Links` | `Website` | https://getsharex.com |
| | `Project page` | https://github.com/ShareX/ShareX |
| | `Changelog` | https://getsharex.com/changelog |
| | `Privacy policy` | https://getsharex.com/privacy-policy |
| | `Donate` | https://getsharex.com/donate |
| | X | https://x.com/ShareX |
| | Discord | https://discord.gg/ShareX |
| | Reddit | https://www.reddit.com/r/sharex |
| | Steam | https://store.steampowered.com/app/400040/ShareX/ |
| | Microsoft Store | https://apps.microsoft.com/detail/9nblggh4z1sp |

### 4.3 Hidden clicker game (easter egg)

The logo is clickable. Clicking it turns the About window into a small idle game. The state is new for every About
window and is **never saved** (`AW.cs:58`).

**Trigger and click** (`SCC:144-207`): the logo has a hand cursor and can take focus. A left press on it, or Enter or
Space while it has focus, is one click:
1. gain = click value (4.3.2); add it to logos and lifetime logos; count the click.
2. Play the "action completed" sound.
3. First click only: start a 33 ms timer.
4. Hide the `ShareX` text, the product name, the details stack and the copyright. Show the stats panel.
5. Press feedback: the logo is drawn at scale 0.93 for 0.12 s (applied on timer ticks).
6. Floating text `+<gain>` at the pointer, and ceil(gain) logo particles from the pointer.
7. If lifetime logos >= 10 and the store is not shown yet, show the store. This check runs only on clicks, so passive
   income alone never opens the store.

**Stats panel** (`SCC:101-142`): on the logo canvas at left 5, top 225, width 230, spacing 4.
- Counter `<logos> logos`: 24 Bold, `Accent.Text`, centered, wraps.
- Rate `+<per second>/sec  •  <click value> per click`: 12, opacity 0.75, centered.
- Goal text: 11, opacity 0.75, centered, wraps.
- Progress bar: height 4, range 0..1.
- Tooltip: `<lifetime> lifetime logos • <clicks, N0> clicks • <generators, N0> generators`.

Goal (`SCC:545-593`), shown as `Next: <name> • <remaining> to go`:
- lifetime < 10: name `Store`, progress lifetime / 10.
- else the locked building or upgrade with the lowest unlock threshold. Progress runs from the highest threshold
  already unlocked (or 10) to that threshold.
- all unlocked and lifetime < 10,000,000: name `Complete the empire`, progress from 1,000,000.
- else: `Screenshot empire complete!`, progress 1, and once per window: 80 particles from the centre plus floating
  text `Empire complete!` (24, lasts 1.5 s).

**Store** (`SCC:239-310`): hides the link list and shows the store in the right column. Border padding 18,12,8,12
around a vertical ScrollViewer. Stack spacing 10, margin 4,0,4,0:
1. Header grid `*,Auto`. Left (spacing 2): `AppIcons.Landmark` 18 `Accent.Icon` + `ShareX Clicker` (18,
   `Accent.Text`), spacing 7; below it `Build a tiny screenshot empire.` (12, opacity 0.7). Right: `Generator amount`
   (11, opacity 0.7, right aligned) over three buttons spacing 4: `x1` (40 wide), `x10` (40), `Max` (48), height 30,
   padding 4, tooltips `Buy x1` / `Buy x10` / `Buy Max`. The current mode has class `active`. Default x1.
2. Heading `Upgrades` with `AppIcons.Sparkles` 16 (text 16, spacing 7, margin top 6).
3. Upgrade rows: every unlocked upgrade, then the first locked one.
4. Heading `Generators` with `AppIcons.Factory`.
5. Building rows: every unlocked building, then the next two locked ones.

Row (`SCC:447-471`): Border padding 12,7,8,7, radius 6, background = the About left pane brush. Grid
`26, 1.4*, 1.2*, Auto`: icon 18 `Accent.Icon` (`AppIcons.Lock` while locked); title 15, wraps; details 13, opacity
0.75, right aligned, wraps; buy button (min width 94, left padding 8 around it). Button content: a 12 x 12 logo and the
price (spacing 6), or `Owned`, or `Locked`. A locked row has opacity 0.55.

| Row kind | Title | Details | Price | Button enabled |
|---|---|---|---|---|
| Upgrade | name | effect text, or `Unlock at <n> logos` | cost | unlocked, not owned, affordable |
| Building | `<name> (<owned>)` | `+<each>/sec each • 2x at <next milestone>` or `... • max boost`; locked: `Unlock at <n> logos` | cost of the chosen amount; `x<q>  <cost>` when q > 1 | quantity > 0 and affordable |

Quantity: x1 = 1, x10 = 10, Max = the most you can afford now (priced as 1 when that is 0). Buying a building
celebrates at the button: 8 particles (24 if a milestone was passed), floating text (17, 1.1 s) `Bought <q> <name>` or
`<name> <multiplier>x boost!`, sound. Buying an upgrade: 20 particles and `<name> unlocked!`. Rows are rebuilt when
the set of shown rows changes; texts refresh every 0.2 s and after each click or purchase.

#### 4.3.1 Effects (`SCC:595-738`)

- Floating text: `Accent.Text`, centered. x = point - width / 2 + random(-8..8), clamped to the canvas, where width is
  estimated as `max(40, length x size x 0.55)`. y = point - 16, clamped to 8..height-40. Rises 34 [dip]/s; opacity
  falls linearly to 0 over its life (default 0.65 s; size 24 for click gains).
- Particles: the logo at 15 x 15, at most 200 alive (the oldest is dropped). Start velocity x in [-70, 70], y in
  [-115, -40] [dip/s], gravity +500 [dip/s^2], spin in [-100, 100] degrees/s, life 2.6 to 3.2 s, fading over the last
  0.35 s. Removed at end of life, at the bottom of the window, or 20 beyond either side. Drawn on a canvas over the
  whole window.
- Passive income: each tick adds `logos per second x dt` (a dt over 2 s counts as 0). Passive particles: a carry gets
  `min(earned, 140 x dt)`, and each whole unit spawns at a random point within 65 [dip] of the logo centre. Every 1 s
  the whole part of the passive gain since the last one shows as `+<n>` near (120 +- 35, 135 +- 20) on the logo canvas.

#### 4.3.2 Numbers (`SCG:37-283`)

- Store unlocks at 10 lifetime logos. Empire goal 10,000,000.
- Click value = (1 + sum of owned click bonuses) x product of owned click multipliers.
- Building cost for item i = ceil(base x 1.15^(owned + i)); buying q sums q items.
- Building output each = base output x 2^(milestones reached) x product of owned production multipliers.
  Milestones at 10, 25, 50, 100 owned.
- Unlocks compare against lifetime logos.

| Building | Icon | Base cost | Output/s | Unlock at |
|---|---|---|---|---|
| Auto Clicker | PointerClick | 15 | 1 | 10 |
| ShareX Bot | Robot | 100 | 6 | 100 |
| Screenshot Station | Monitor | 600 | 30 | 500 |
| Upload Server | Server | 3,500 | 150 | 2,500 |
| Screenshot Factory | Factory | 20,000 | 800 | 10,000 |
| ShareX Datacenter | Database | 120,000 | 4,000 | 50,000 |
| Capture Cloud | Cloud | 700,000 | 20,000 | 250,000 |
| ShareX Satellite | Satellite | 4,000,000 | 100,000 | 1,000,000 |

| Upgrade | Icon | Cost | Unlock at | Effect text | Click bonus | Click x | Output x |
|---|---|---|---|---|---|---|---|
| Better Click | PointerClick | 50 | 25 | `+1 base logo per click` | 1 | 1 | 1 |
| Double Click | Mouse | 500 | 250 | `2x manual click value` | 0 | 2 | 1 |
| Workflow Automation | Zap | 2,500 | 1,000 | `2x generator output` | 0 | 1 | 2 |
| Pixel Perfect | Target | 15,000 | 7,500 | `+4 base logos per click` | 4 | 1 | 1 |
| Parallel Uploads | CloudUpload | 75,000 | 35,000 | `3x generator output` | 0 | 1 | 3 |
| Quantum Compression | Sparkles | 1,000,000 | 500,000 | `2x all logo production` | 0 | 2 | 2 |

Number format (`SCG:265-283`): below 1000, the whole number (floored). Otherwise divide by 1000 until below 1000 and
add a suffix from K, M, B, T, Qa, Qi, Sx, Sp, Oc, No, Dc; one decimal (`0.0`) when the scaled value is below 100,
none otherwise. NaN or infinity shows `0`.

All clicker texts are hard-coded English, not localized.

## 5. Debug log window

Sources: `DLW.axaml`, `DLW.cs`, `ShareX/Presentation/DebugLog/DebugLogWindowIntegration.cs`,
`ShareX.HelpersLib/Logger.cs`, `ShareX/TaskHelpers.cs:968-974`.

### 5.1 Window

- Single instance (`DebugLogWindowIntegration.cs:38-57`), opened by `TaskHelpers.OpenDebugLog()` with the app logger,
  an upload callback (`UploadManager.UploadText`) and the warning text `MainForm_UploadDebugLogWarning`.
- Title `ShareX - Debug log`. Size 850 x 600 [dip], min 600 x 420, centered (`DLW.axaml:7-12`).
- Local style `Button.compact`: height 34, padding 10,4 (`DLW.axaml:15-18`).

### 5.2 Layout (`DLW.axaml:21-121`)

Root Grid `Background.Main`. Inner grid margin 12,0,12,12, rows `Auto,*,Auto`, spacing 8.

**Toolbar** (`tool-panel docked-top-toolbar`), columns `Auto,Auto,Auto,*,Auto`, spacing 6. All buttons `compact`,
icon + text with spacing 7:

| Col | Button | Icon | Enabled / visible | Action |
|---|---|---|---|---|
| 0 | `Loaded assemblies` | `AppIcons.Blocks` | always | writes one log entry `Loaded assemblies:` + newline + the module names of the non-dynamic assemblies loaded from the app folder, one per line (`DLW.cs:122-138`). The result shows up in this log |
| 1 | `Copy all` | `AppIcons.Copy` | always | copy the whole log text, trimmed, if not empty |
| 2 | `Open log file...` | `AppIcons.FileText` | enabled only when the logger writes a file | open the log file with the default app |
| 4 | `Upload log...` | `AppIcons.Upload` | visible when an upload callback exists (always in ShareX) | upload confirmation (5.4), only if the log is not empty |

**Log** (row 1): `tool-panel` with padding 1 holding a read-only multi-line TextBox: no wrap, font
`Cascadia Mono, Consolas, monospace` 12, no border, padding 9, text top aligned, both scroll bars auto.

**Footer** (row 2): grid `Auto,*` spacing 7. `Startup path:` (Normal, `Text.Secondary`, centered vertically) and a
hyperlink button showing the app's base folder (padding 0, min height 0, left aligned). Click opens that folder.

### 5.3 Log content and live updates

- Initial text = everything the logger has kept in memory since startup (`Logger.ToString()`); caret at the end.
- Line format (`Logger.cs:41, 104-130`): `yyyy-MM-dd HH:mm:ss.fff - <message>`, plus a newline for line writes.
  Messages are formatted when written, delivered from a background task, then posted to the UI thread.
- Appending (`DLW.cs:78-102`): the new text goes at the end. A user selection is kept. If the caret was at the end it
  moves to the new end (auto-scroll). Otherwise the caret and scroll stay.
- Double-click in the log (`DLW.cs:169-178, 204-230`): take the run of non-whitespace around the caret, strip
  `" ' ( ) [ ] { } , ;` from both ends; if it is an absolute `http` or `https` URL, open it.
- Escape: close the upload confirmation, else the window.

### 5.4 Upload confirmation

In-window overlay over the whole window (z-index 10), backdrop `Overlay.Modal` (`DLW.axaml:89-120`). Card
`tool-panel`, width 440, padding 18, centered. Rows spacing 12:
1. Grid `Auto,*` spacing 10: `AppIcons.Warning` 20 in `TaskMode.Cancel.Border` (#EF4444); heading
   `Upload debug log?` (section-heading).
2. `The debug log can contain sensitive information. Are you sure you want to proceed?` (Normal, wraps).
3. Buttons right aligned, spacing 8, in this order: `Cancel`, `Upload`.

Upload hides the overlay and passes the full, untrimmed log text to the text uploader. Cancel or Escape just hides it.

### 5.5 Performance

Every new message replaces the TextBox's whole text (`DLW.cs:91`), so each append costs the full log length. The
in-memory log has no size cap (`Logger.cs:50, 82-85`).

## 6. Screen recorder setup bar

Sources: `SRB.axaml`, `SRB.cs`, `SRBS`, `ShareX/Presentation/ScreenRecording/CameraLayoutPreview.cs`,
`ShareX/ScreenRecordManager.cs:51-225`, `ShareX/TaskSettings.cs:408-438`,
`ShareX.Tools/Tools/MouseHighlighter/MouseHighlighterSettingsControl.cs`,
`ShareX.ScreenCaptureLib/Presentation/ScrollingCapture/ScrollingCaptureRegionWindow.axaml(.cs)`,
`ShareX.ScreenCaptureLib/Presentation/ScreenRecording/RecordingRegionBorder.cs`.

This is the bar shown **before** recording starts, to set up sources and options. The controls shown **during**
recording (stop, pause, timer) belong to `ScreenRecordWindow` and are not part of this spec.

### 6.1 When it shows and what it returns

`ScreenRecordManager.StartRecording` (`ScreenRecordManager.cs:99-225`): after the region or window is chosen, the
toast is auto-hidden (3.1), and the rectangle is clipped to the virtual screen and made even-sized when the encoder
needs it (native non-GIF, or FFmpeg codecs that require it). Then, if `CaptureSettings.ScreenRecordShowBar` (default
true):
1. Create the bar with: task settings, region [px], the captured window handle (only for active-window recording
   without client area, else none), `gif` (GIF output or the FFmpeg gif codec), `native` (`ScreenRecordUseNative`) and
   `evenSize`.
2. Wait for it. Result true = Record, false = cancelled or closed.
3. **Always** commit the edited settings (even on cancel), then save `ApplicationConfig` and the hotkeys config.
4. On cancel stop here. On record use the bar's final region and window, and re-read the FPS.

While the bar is open the recording hotkey acts as Record, and the stop and abort hotkeys act as Cancel
(`ScreenRecordManager.cs:51-97`).

### 6.2 Window (`SRB.axaml:1-13`, `SRB.cs:71-140`)

- Title `Built-in screen recorder` (native) or `Screen recorder` (FFmpeg). No title bar, not resizable, not in the
  taskbar (plus the tool-window extended style), topmost, sized to content, transparent background. It takes focus
  when shown (normal activation).
- Losing focus closes the open settings panel. Escape closes the panel, else cancels.
- Region outline: a second click-through, topmost tool window placed 1 [px] outside the region. Only a 1 [px] frame of
  it is visible (window region with the inside cut out). The frame is drawn twice with a 5 on / 5 off dash: first in
  rgba(20,20,20,220) at phase 0, then Goldenrod at phase 5, so dark and gold dashes alternate. It sits just under the
  bar in z-order and closes with the bar.

### 6.3 Layout and look

Outer Border: padding 2, radius 8, background `Background.Toolbar`, border 1 `Border` (`SRB.axaml:98-118`). Stack
spacing 6:
1. Toolbar grid `Auto,*,Auto,Auto`.
2. Error text: hidden unless there is an error; wraps at max width 550; default text style (SemiBold).
3. Settings panel (hidden): padding 12, radius 6, background `Background.Panel`, border 1 `Border`. Stack spacing 8:
   grid `*,Auto` with the panel title (SemiBold, vertically centered) and a close button (`AppIcons.Close` 16, tooltip
   `Close`); then a ScrollViewer (no horizontal scroll) with the panel content.

Window-local styles (`SRB.axaml:14-96`):

| Class | Look |
|---|---|
| `recorder-setup` (Button and ToggleButton) | height 36, min height 36, padding 10,6. Code gives each control margin 3,2 (the two halves of a split control 0) |
| checked `recorder-setup` ToggleButton | accent gradient fill, `Accent.Border` border, `Accent.Foreground` text and icons, also while hovered or pressed. Unchecked uses the Fluent ToggleButton look |
| `recorder-arrow` | min width 30, padding 6 |
| `recorder-record` | background and border #B8323F, hover #CA3E4B, pressed #A02935, white text; disabled keeps #B8323F at opacity 0.35 |
| `recorder-close` | 28 x 28, padding 0, radius 4, transparent, no border; hover `Control.Background.Hover`, pressed `Control.Background` |

Content of a button (`SRB.cs:586-600`): icon 16 (the "off" icon when a toggle is off), then, unless it is a toolbar
control and `ScreenRecordShowButtonLabels` is off, the label, and for toggles an `On` / `Off` text (11, opacity 0.8);
spacing 6. With the default (labels off) the toolbar shows icons only.

Off icons (`SRB.cs:603-610`): Volume -> Mute, Microphone -> MicrophoneOff, Webcam -> WebcamOff, Timer -> TimerOff.

A **split control** (`SRB.cs:541-555`) is a toggle (radius 5,0,0,5) joined to an arrow button (`AppIcons.ChevronDown`,
radius 0,5,5,0, tooltip `<label> options`); the group has margin 3,2.

### 6.4 Toolbar, left to right (`SRB.cs:178-240`)

| Column | Control | Icon | Tooltip | Action / setting |
|---|---|---|---|---|
| 0 | Grip, 24 x 36, transparent, move cursor | `AppIcons.Grip` 16 | | left drag moves the window |
| 0 | `Record` button (`recorder-record`) | `AppIcons.Circle` | `Record` | Record (6.6). Disabled while a source is invalid |
| 0 | `Start delay` split | `AppIcons.Timer` / `TimerOff` | two lines: `Start delay` and `<n second(s)>` or `Off` | toggle `ScreenRecordStartDelayEnabled`; the arrow opens a menu below (left edges aligned) with radio items `1 second`, `2 seconds` .. `5 seconds`, checked = current `ScreenRecordStartDelay` |
| 1 | horizontal ScrollViewer (scroll bar auto) holding the next five | | | |
| 1 | `System audio` split (native, not GIF) | `AppIcons.Volume` / `Mute` | `System audio` + device name | 6.5 |
| 1 | `Microphone` split (native, not GIF) | `AppIcons.Microphone` / `MicrophoneOff` | `Microphone` + device name | 6.5 |
| 1 | `Camera` split (native only) | `AppIcons.Webcam` / `WebcamOff` | `Camera` + device name | 6.5 |
| 1 | `Cursor` toggle | `AppIcons.Pointer` | `Cursor` | `ScreenRecordShowCursor` |
| 1 | `Mouse highlighter` split | `AppIcons.PointerClick` | `Mouse highlighter` | toggle `ScreenRecordMouseHighlighter`; the arrow opens the highlighter panel (6.7) |
| 2 | `Options` button | `AppIcons.Settings` | `Options` | options panel (6.7) |
| 3 | Cancel, icon only, `recorder-close`, centered vertically | `AppIcons.Close` | `Cancel` | cancel and close |

Two-line tooltips are centered text. Changing "Show recording toolbar button labels" rebuilds the toolbar and keeps
the open panel.

### 6.5 Sources (audio and camera)

Each source has an on/off flag, a selected device id ("" = default), a device list, a resolved default name, and an
`Available` flag (`SRB.cs:287-341`).
- Device lists: system audio = output devices, microphone = input devices, camera = cameras. Default name = the OS
  default device for audio, the first camera for the camera.
- Available = (no device chosen and a default exists) or (the chosen id is in the list).
- Toggle click: refresh devices, set on = clicked state AND available, refresh, validate. The toggle is disabled while
  the source is off and unavailable.
- Validation: the first source that is on but unavailable puts its "unavailable" text in the error line and disables
  Record.
- Tooltip second line: the chosen device's name, else the resolved default, else the unavailable text.

| Source | Default entry text | Unavailable text |
|---|---|---|
| System audio | `Default output device` | `Unavailable output device` |
| Microphone | `Default microphone` | `Unavailable microphone` |
| Camera | `First available camera` | `Camera unavailable` |

Source panel (arrow, title = source name, `SRB.cs:343-386`), stack spacing 10:
1. Grid `*,Auto` spacing 6: device ComboBox (stretch, min width 260) and an icon-only refresh button
   (`AppIcons.Refresh`, tooltip `Refresh devices`). Items: first the default entry
   `<default text> (<resolved default name>)`, or `<default text> (<unavailable text>)` when there is none, or for the
   camera `No cameras detected`; then the devices sorted by name (current culture, ignore case); then, if the saved id
   is missing, an entry with the unavailable text. Device lists refresh when the panel opens, when the dropdown opens
   and on the refresh button. Picking an entry stores its id.
2. Audio sources: label `Recording volume (%)` with the value right aligned (`<n>%`), and a slider 0..400, step 5,
   snapping, small change 5, large 25. Gain = value / 100 (`ScreenRecordSystemAudioGain` / `ScreenRecordMicrophoneGain`).
3. Camera: tabs `Overlay` and `Capture` (tab header font 14).
   - Overlay (margin 0,10, spacing 10): hint `Layout preview` (12, opacity 0.75); preview 140 high (6.5.1);
     `Shape:` combo `Rectangle` / `Circle`; `Placement:` combo `Top left` / `Top right` / `Bottom left` /
     `Bottom right`; `Width (% of recording):` 5..50; `Margin (pixels):` 0..1000.
   - Capture (margin 0,10, spacing 10): `Capture resolution:` combo `640 × 480` / `1280 × 720` / `1920 × 1080`;
     `Camera FPS:` 1..60.

Row layout in these panels (`SRB.cs:673-680`): grid `*,Auto` spacing 12, label wraps with margin 0,3 (default
SemiBold), control on the right. Number boxes are 150 wide, combos min 150. Values apply as they change.

#### 6.5.1 Camera layout preview (`CameraLayoutPreview.cs:60-93`)

A drawing, not a live camera. Fit the recording region into the control (uniform, centered) and draw it filled
rgba(128,128,128,30) with a 1 [dip] `Accent.Border` outline. The camera box is computed in region [px]: aspect 4:3 for
640x480, else 16:9; margin = min(setting, half the smaller side - 1); width = clamp(region width x percent / 100, 2,
region width - 2 x margin); height = width for a circle, else width / aspect (min 2); if that is too tall, use the
available height and recompute the width. Place it in the chosen corner inset by the margin, scale it like the region,
and fill it with the accent gradient plus the 1 [dip] outline (ellipse for circle, rectangle with radius 2 otherwise).
Redraws on any camera setting change and on theme or accent change.

### 6.6 Record (`SRB.cs:150-171`)

Refresh every source and validate; stop if invalid. If recording a window, read the window's current rectangle
(clipped to the virtual screen for FFmpeg). If the window is hidden, minimized or the rectangle is empty, show
`The selected recording window is no longer available.` in the error line and stay open. Else use that rectangle
(made even-sized if needed). Then return Record and close.

### 6.7 Panels

One panel at a time. Opening the panel that is already open closes it (`SRB.cs:478-494`).

**Options** (`SRB.cs:431-460`), tabs `Recording` and `Bar`:
- Recording (margin 0,8, spacing 10): for GIF `GIF FPS:` 1..30 (1..60 in dev mode); otherwise `Screen recording FPS:`
  1..120 and, for the native recorder, `Video bitrate (kbps):` 100..200000 step 100. Then CheckBox
  `Use fixed duration` and `Duration (seconds):` 0.1..86400 step 0.1, enabled only while the check is on.
- Bar (margin 0,8, spacing 10): CheckBoxes `Show recorder bar before recording`, `Show recording timer`,
  `Show recording toolbar button labels`.

**Mouse highlighter** (`MouseHighlighterSettingsControl.cs:40-188`, margin 0,8): stack spacing 12. Rows are a grid
`*,180` spacing 12 with Normal-weight labels.
1. `Highlight mode:` combo `Circle highlight` / `Ripple`.
2. Check `Primary button color:` + colour button (28 x 20 swatch, gray 1 [dip] border, flyout colour picker with
   alpha, disabled while the check is off); then check `Show crosshairs on primary button release` (ripple mode only,
   enabled while the colour check is on). The same pair for `Secondary button color:` /
   `Show crosshairs on secondary button release` and `Middle button color:` / `Show crosshairs on middle button release`.
3. Circle mode only (spacing 10): `Always highlight color:` colour button; gray help text
   `Use a transparent color to disable the persistent highlight.`; `Radius (px):` 5..500; `Fade delay (ms):` 0..10000
   step 10; `Fade duration (ms):` 0..10000 step 10.
4. Ripple mode only (spacing 10): `Ripple size (px):` 10..300; `Ripple intensity:` 0.15..1.35 step 0.05 (format
   0.00); `Ripple duration (ms):` 60..2000 step 10; check `Follow cursor while a button is held`.
5. Check `Automatically activate when ShareX starts`.

Defaults (`MouseHighlighterOptions.cs:39-56`): mode Ripple; primary on, ARGB(166,54,169,225); secondary on,
ARGB(166,89,184,106); middle on, ARGB(166,242,193,78); always colour transparent; radius 20; fade delay 500; fade 250;
ripple size 60; intensity 0.7; ripple duration 500; follow cursor true. The bar edits a copy of these options.

### 6.8 Placement (`SRB.cs:502-536`)

- On open, after layout: the screen that contains the region (else primary), its working area and scaling. Bar size
  [px] = bounds x scaling; gap = ceil(8 x scaling).
- x = centre of the region's part inside the working area minus half the bar width (the whole working area if the
  region is outside it). y = region top - bar height - gap; if that is above the working area, y = max(region top,
  area top) + gap (just inside the region's top).
- Then clamp, and clamp again after every move and every panel open or close: window max width = max(280, area width /
  scaling - 16) [dip]; panel scroll max height = max(100, area height / scaling - toolbar height - 110) [dip]; keep
  the whole bar inside the working area of the screen under its top-left corner.

### 6.9 Settings fields

The bar edits a **draft copy** of `TaskSettings.CaptureSettings` and `ToolsSettings.MouseHighlighterOptions`
(`SRBS:37-41`). Commit (`SRBS:43-88`) copies the fields below into the running task's settings and also into the
settings that own them on disk: the default task settings when the task uses default capture (or tools) settings,
else the task's own. Other fields are never written back.

| JSON field (`CaptureSettings.`) | Default | Control |
|---|---|---|
| `ScreenRecordShowBar` | true | Bar tab check |
| `ScreenRecordSystemAudio` | true | System audio toggle |
| `ScreenRecordSystemAudioDeviceId` | "" | device combo |
| `ScreenRecordSystemAudioGain` | 1.0 | volume slider / 100 |
| `ScreenRecordMicrophone` | false | Microphone toggle |
| `ScreenRecordMicrophoneDeviceId` | "" | device combo |
| `ScreenRecordMicrophoneGain` | 1.0 | volume slider / 100 |
| `ScreenRecordCamera` | false | Camera toggle |
| `ScreenRecordCameraDeviceId` | "" | device combo |
| `ScreenRecordCameraResolution` | Size1280x720 | Capture tab |
| `ScreenRecordCameraFPS` | 30 | Capture tab |
| `ScreenRecordCameraPosition` | BottomRight | Overlay tab |
| `ScreenRecordCameraShape` | Rectangle | Overlay tab |
| `ScreenRecordCameraWidthPercent` | 20 | Overlay tab |
| `ScreenRecordCameraMargin` | 20 [px] | Overlay tab |
| `ScreenRecordRequireHardwareEncoder` | true | not shown, copied |
| `ScreenRecordVideoBitrate` | 10000 [kbps] | Options |
| `ScreenRecordFPS` | 30 | Options |
| `GIFFPS` | 15 | Options (GIF) |
| `ScreenRecordShowCursor` | true | Cursor toggle |
| `ScreenRecordMouseHighlighter` | false | Mouse highlighter toggle |
| `ScreenRecordShowTimer` | true | Bar tab check |
| `ScreenRecordShowButtonLabels` | false | Bar tab check |
| `ScreenRecordStartDelayEnabled` | false | Start delay toggle |
| `ScreenRecordStartDelay` | 3 [s] | Start delay menu (1..5) |
| `ScreenRecordFixedDuration` | false | Options check |
| `ScreenRecordDuration` | 3 [s] | Options |
| `ToolsSettings.MouseHighlighterOptions` | see 6.7 | highlighter panel (whole object) |

A start delay outside 1..5 (set elsewhere) shows as `<n> seconds` with up to two decimals.

## 7. Not resolved

- `NativeMethods.GetFileThumbnail` (Image history) and `BitmapConversionHelpers.CreatePreview` were not read. Their
  scaling, crop and alpha handling are unknown, and a non-Windows port needs its own thumbnail source.
- What `SkiaImageHelpers.LoadImage` returns for a non-image `FilePath` (video, text) was not checked. The toast code
  assumes null, which gives a text toast.
- `CaptureHelpers.IsActiveWindowFullscreen` (the fullscreen gate for toasts) was not read.
- Icons outside buttons and menus with no `FontSize` (History search icon, Image history favorite star) take the
  window's inherited font size. Where that is set was not found; 13 is likely but not verified.
- The multi-select click rules in the History list and the `Button` selector not matching `ToggleButton` are Avalonia
  framework behaviour, not ShareX code.
- Image history: a single click opens the item on release, and a double-click opens it again. Whether the image viewer
  collapses repeated opens into one window was not checked.
- The highlighter panel calls `MouseHighlighterManager.RefreshOptions` on the draft copy while editing. Whether that
  changes a running highlighter before Record was not checked.
- Fluent default looks (DatePicker, TabControl, unchecked ToggleButton, ProgressBar, HyperlinkButton, ToolTip,
  GridSplitter, AutoCompleteBox dropdown) are not described and need egui equivalents.
- `UpdateMessageWindow` (About update link) and the image viewer, editors, trimmers and uploader that the menus open
  are separate specs.
