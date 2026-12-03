# ShareX 22.5 Application settings window: 1:1 port spec

Sources (read-only, under `reference/sharex`):
`ShareX/Presentation/ApplicationSettings/ApplicationSettingsWindow.axaml` (all pages, overlay), `ApplicationSettingsWindow.axaml.cs` (click handlers, code menus, overlay, Escape), `ApplicationSettingsViewModel.cs` (bindings, option lists, actions, navigation), `ApplicationSettingsIntegration.cs` (open), `ApplicationSettingsModels.cs` (option records, clipboard format item), `SpacingPreview.cs` (theme page preview), plus `ShareX/ApplicationConfig.cs` (settings + defaults), `ShareX.Avalonia/Theming/ApplicationThemeOptions.cs`, `ThemeManager.cs`, `SpacingArea.cs`, `ShareX.HelpersLib/ProxyInfo.cs`, `ClipboardFormat.cs`, `Printer/PrintSettings.cs`, `Presentation/Print/PrintWindow.axaml(.cs)`, `ShareX/Infrastructure/ApplicationSettingsRuntime.cs`, `PersonalPathManager.cs`, `AppPaths.cs`, `ShareX/IntegrationHelpers.cs`, `StartupManager.cs`, `LanguageHelper.cs`, `Presentation/LanguageFlags.cs`, `SettingManager.cs`, `TaskHelpers.cs` (`GetScreenshotsFolder`, `DownloadDevBuild`), `ShareX.Avalonia/Controls/SettingsNavigation*`, `SettingsSearch.cs`, `ShareX.HelpersLib/NameParser/CodeMenuEntryFilename.cs`.

String resolution: every `Strings.Xxx` used by this window exists exactly once in `ShareX/Localization/Strings.resx` (window strings) except the search placeholder (`ShareX.Avalonia/Localization/Strings.resx`) and the Print window strings (`ShareX.HelpersLib/Localization/Strings.resx`). Enum display names (`CreateEnumOptions<T>` = `GetLocalizedDescription()`): resx key `<EnumTypeName>_<Value>` in `ShareX.HelpersLib/Localization/Strings.resx`, else `[Description]`, else raw name. All of these resolved with no raw-name fallbacks (`ImageContentAlignment`, theme and icon pack use explicit strings, see 4.12).

## 0. Conventions used in this document

Same as `task-settings-spec.md` section 0 (read it first). Differences and additions for this window:

- Control kinds: `Check`, `Number` (NumericUpDown, class `form-control`, Width 130, left aligned), `Combo` (ComboBox `form-control`, MinWidth 250, left aligned), `Text` (TextBox `form-control`, MinWidth 300, stretch), `Button` (class `compact`), `Hint` (12 px, secondary color, wrapping), `List` (ListBox `settings-list`), `Slider`, `Color` (image-editor `ColorPickerDropdown`).
- `Row "Label:" (label col N) editor` = a two-column grid, label column fixed at N px, 8 px gap, editor in column 2. The label column width is NOT constant in this window (it varies per card; it is listed on every row). Labels are plain TextBlocks, FontWeight Normal, vertically centered.
- Cards = `section-card` (same style as Task settings). Card titles are `section-title`. Some cards have NO title (stated explicitly).
- The window has NO tooltips anywhere (no `ToolTip` in the axaml; the `[Description]` text on `ApplicationConfig` advanced properties is not shown). The only tooltips are on the items of the clipboard-format variable menu (see A.3).
- No override cards, no disabled cards, no per-task logic. Every control edits the global `ApplicationConfig` (`ApplicationState.Settings`) live. Property paths below are relative to `ApplicationConfig` unless stated. `ThemeOptions.X` = `ApplicationConfig.ThemeOptions.X`, `ProxySettings.X`, `PrintSettings.X` likewise.
- Defaults come from the field initializers / `[DefaultValue]` in `ApplicationConfig` (`ApplyDefaultPropertyValues()` in its constructor applies the `[DefaultValue]`s), `ApplicationThemeOptions`, `ProxyInfo`, `PrintSettings`.
- Number boxes bind to `decimal` view-model properties that are converted with `decimal.ToInt32`. They have `Minimum`/`Maximum` as given, no `Increment` (Avalonia default 1), no `FormatString`.
- "Windows-only" = the setting is implemented by Windows registry/shortcut/taskbar APIs; the control is still shown on every platform (see section 1 for gating).
- Icons: `AppIcons.X` -> Modern svg `ShareX.Icons/Modern/app.<kebab-name>.svg` (all verified to exist).

## 1. Window

- Title: `ShareX - Application settings` (`ApplicationSettingsWindow_WindowTitle`).
- Size: Width = density resource `ShareX.Density.Settings.WindowWidth` (950 normal, 840 compact; it follows the "Settings windows" spacing slider: width = round(lerp(840, 950, min(spacing/100, 1))), so more than 100 % never widens it), Height 720 (fixed value, resizable), MinWidth = same width resource, MinHeight 600, `WindowStartupLocation=CenterScreen`, no owner. `RequestedThemeVariant` = current theme at creation and on every `ThemeManager.ThemeChanged` (on theme change the view model also re-raises `UseSystemTheme`, `CanEditTheme`, `SelectedTheme` so the Theme page refreshes).
- Single instance (`ApplicationSettingsIntegration.Show`, posted to the UI thread): if the window already exists it is shown again if hidden and activated; otherwise a new one is created and shown. `Opened` -> `Activate()`. When closed the singleton reference is cleared.
- Layout: two columns, left nav pane 220 px (Border padding 8, toolbar background, 1 px right border), right = Grid with three rows:
  1. Restart banner (visible only when `RestartRequired`): Border margin 20,14,20,0, padding 12,8, panel background, accent border 1 px, radius 5; a 3-column grid (8 px gap): `AppIcons.Reset` icon 17 px, text `Restart ShareX to apply this change.` (FontWeight Normal), Button `Restart now` (compact) -> `ApplicationLifecycle.Restart()`.
  2. Status banner (visible only when `StatusMessage` is not blank): Border margin 20,10,20,0, padding 12,8, control background, 1 px border, radius 5; a 2-column grid (8 px gap): indeterminate ProgressBar 18x18 (visible only while `IsBusy`) + wrapped message text (FontWeight Normal). The message is not cleared automatically (it stays until another operation replaces it; `Reload()` does not clear it).
  3. Page host: all 12 pages stacked in one Grid; only the selected page is visible. Each page is a vertical `ScrollViewer` (horizontal scrollbar disabled, content stretches) holding a `StackPanel.settings-page` (margin = density `PageMargin`: 28,24,28,32 comfortable / 18,12,18,16 compact).
- Page title header (every page, identical to Task settings): icon (accent, 22 px / 18 compact) + title text (24 px / 19 compact, SemiBold, accent text color), margin below 14 / 8.
- Style differences from Task settings windows: no `EnabledCard`/override cards; no hint line is attached to a card header; labels columns vary; hint lines exist on Paths/Settings/Clipboard formats/Upload pages only (listed).
- Closing: no OK/Cancel/Apply. On `Closed`: unsubscribe `ThemeChanged`; then `ViewModel.Dispose()` which, unless `ApplicationLifecycle.IsClosing`: (1) flushes the personal folder path (section 4.4) (2) runs `ApplicationSettingsRuntime.Apply()` (3) `SettingManager.SaveApplicationConfigAsync()`.
  - `ApplicationSettingsRuntime.Apply()` copies settings into runtime options: `HelpersOptions.CurrentProxy = ProxySettings`, `URLEncodeIgnoreEmoji`, `DefaultCopyImageFillBackground = DefaultClipboardCopyImageFillBackground`, `UseAlternativeClipboardCopyImage`, `UseAlternativeClipboardGetImage`, `RotateImageByExifOrientationData`, `BrowserPath`, `RecentColors`, `DevMode`; `TaskManager.RecentManager.MaxCount = RecentTasksMaxCount`; re-applies hotkey settings; updates the tray icon; updates the update manager (`AllowAutoUpdate = !SystemOptions.DisableUpdateCheck && AutoCheckUpdate`, `UpdateChannel`, reconfigure auto update); sets the main window title; `SetTrayVisible(ShowTray)`; refreshes the main window menus. So many settings take effect at window close (not live): everything in that list, hotkey settings, recent task count, update settings.
  - Settings that apply immediately while editing: `ShowTray` (tray visibility), `TaskbarProgressEnabled` (`TaskbarManager.Enabled`), `UseWhiteShareXIcon` (tray icon refresh), all `ThemeOptions` (theme, accent, icon pack, compact mode, scroll bars, spacing via `ThemeManager`), Language (culture switch), Windows integration/startup toggles (registry/shortcuts), screenshots folder preview.
- Escape (window-level KeyDown): if the clipboard-format overlay is open it is cancelled (closed without saving); otherwise the window closes. There is NO click-the-backdrop-to-cancel for the overlay (unlike Task settings overlays).
- Platform / feature-flag gating (only these exist in this window):
  - Build flags: `STEAM` (Steam card visible, Updates card hidden, startup target = `../ShareX_Launcher.exe`), `MicrosoftStore` (Windows card keeps only the startup checkbox; the four Explorer/Send-to checkboxes, the Chrome extension card and the Firefox addon card are hidden; startup uses the packaged StartupTask; integration states are not read).
  - `SystemOptions.DisableUpdateCheck` (registry `HKLM\SOFTWARE\ShareX\DisableUpdateCheck`) hides the Updates card.
  - `TaskbarManager.IsPlatformSupported` (Windows 7+) = enabled state of "Show progress in taskbar button" (a port: enabled only on Windows).
  - Windows-only implementations without extra gating: start with Windows, Explorer context menus, Send to, Chrome/Firefox native messaging registry keys, taskbar progress, tray icon progress.
- Initial selection: the first nav item (`general`). The view model's `Reload()` (run at construction, after Import and after Reset) rebuilds the navigation items, reselects the first item (General), reloads the clipboard formats list (selecting the first one), re-reads the personal folder path, integration states and start-with-Windows state, refreshes buffer-size options, and raises `PropertyChanged("")` for everything.

## 2. Hotkey-only vs default-only differences

None. This window has a single mode (no `isDefault`, no override mechanism).

## 3. Navigation tree (left pane)

Top of pane: a TextBox with a search icon (`AppIcons.Search` -> `app.search.svg`, 16 px, inside the box on the left, margin-left 8, padding `30,8,8,8` / compact `30,4,8,4`), placeholder `Search settings` (`SettingsNavigation_Search_settings`), live bound. Below it a TreeView (no horizontal scroll, items margin 0,1, radius 4, min height = density NavItemMinHeight 32 / compact 24). Selected item = accent fill + accent foreground + accent outline; item icon 16 px accent colored (foreground color when selected). Row spacing between search box and tree = density NavSpacing (10 / compact 6).

Items (all top-level, NO children, no parents; ids used by the page host):

| # | id | Title | Icon -> svg |
|---|----|-------|-------------|
| 1 | `general` | General | `AppIcons.Settings` -> `app.settings.svg` |
| 2 | `theme` | Theme | `AppIcons.Palette` -> `app.palette.svg` |
| 3 | `integration` | Integration | `AppIcons.Plug` -> `app.plug.svg` |
| 4 | `paths` | Paths | `AppIcons.Folder` -> `app.folder.svg` |
| 5 | `settings` | Settings | `AppIcons.DatabaseBackup` -> `app.database-backup.svg` |
| 6 | `main-window` | Main window | `AppIcons.Monitor` -> `app.monitor.svg` |
| 7 | `clipboard-formats` | Clipboard formats | `AppIcons.ClipboardList` -> `app.clipboard-list.svg` |
| 8 | `upload` | Upload | `AppIcons.Upload` -> `app.upload.svg` |
| 9 | `history` | History | `AppIcons.History` -> `app.history.svg` |
| 10 | `print` | Print | `AppIcons.Printer` -> `app.printer.svg` |
| 11 | `proxy` | Proxy | `AppIcons.Network` -> `app.network.svg` |
| 12 | `advanced` | Advanced | `AppIcons.Sliders` -> `app.sliders.svg` |

Every page title text and header icon equal the nav title/icon of its item.

Search/filter behavior (`SettingsNavigation` + `SettingsSearch`, same engine as Task settings): query split on spaces, every term must be contained (culture-ignore-case) in the text. A page's searchable text = page title + every card's text. A card's text = all `Text`/`Content`/`Header`/`Watermark` strings of every control inside it (TextBox `Text` excluded) plus the display strings of every ItemsControl `ItemsSource` item (property values of type string/IEnumerable, depth <= 4). Consequences specific to this window: all ComboBox option names are searchable (e.g. "Upload file" finds General because the tray-action combos list every hotkey name; language names find General; hotkey names; "Octree"-style option names do not exist here), the clipboard-formats list items (`Description` and `Format` strings) are searchable, live hint texts (`PersonalFolderPreview`, `ScreenshotsFolderPreview`) are searchable by their current value, the Theme page's spacing preview contributes its menu header strings. Cards that don't match are hidden (`IsVisible=false`) while the page is filtered; nav items that don't match are hidden; if the selected item becomes hidden the first visible leaf is selected. Availability containers (their hidden state removes card text from search and hides nothing else): Updates card (`UpdatesVisible`), Chrome extension card and Firefox addon card (`WindowsIntegrationVisible`), Steam card (`SteamIntegrationVisible`). Rows hidden by their own `IsVisible` (theme combo when following system theme, accent color row, default printer override row, the four Explorer/Send-to checkboxes) still contribute text. The filter is recomputed only when the query, items, selected item or search root change (no extra refresh calls for dynamic changes, unlike Task settings).

Total pages: 12.

## 4. Pages

### 4.1 `general` General — icon `AppIcons.Settings`

Card "Application" (stack spacing 4):
- Row "Language:" (label col 190) Combo -> `Language` (SupportedLanguage; default `Automatic`; options in enum order, 30 entries, list in B.1). Each item = a 16x16 slot + 8 px gap + name: for `Automatic` the slot shows `AppIcons.Language` (`app.language.svg`, 16 px) and the text `Automatic`; every other language shows its country flag svg (4:3 at 16x12, radius 2, 1 px `#26000000` outline) and its native name. Selecting a language: if the value is unchanged nothing happens; else `Language` is stored and `LanguageHelper.ChangeLanguage(language)` is called (culture = `InstalledUICulture` for Automatic, else the culture of B.1; if it differs from the current UI culture the default UI culture is switched); if that returned true the restart banner is shown. Visible text of the window does not change until restart.
- Check "Show tray icon" -> `ShowTray` (default true); on change `MainWindowIntegration.SetTrayVisible(value)` immediately, and it enables/disables the next check.
- Check "Minimize to tray on start" -> `SilentRun` (default false); enabled only when `ShowTray` is on.
- Check "Show progress in tray icon" -> `TrayIconProgressEnabled` (default true)
- Check "Show progress in taskbar button" -> `TaskbarProgressEnabled` (default true); enabled only when `TaskbarManager.IsPlatformSupported`; on change `TaskbarManager.Enabled = value`.
- Check "Use white ShareX icon" -> `UseWhiteShareXIcon` (default false); on change the tray icon is refreshed.
- Check "Remember main window position" -> `RememberMainFormPosition` (default false)
- Check "Remember main window size" -> `RememberMainFormSize` (default false)

Card "Tray actions" (stack spacing 6):
- Row "On tray icon double left click:" (label col 220) Combo -> `TrayLeftDoubleClickAction` (HotkeyType; default `OpenMainWindow` = "Open main window"; options = every `HotkeyType` in enum declaration order, flat, 86 entries, list in A.1)
- Row "On tray icon left click:" (label col 220) Combo -> `TrayLeftClickAction` (default `RectangleRegion` = "Capture region"; same options)
- Row "On tray icon middle click:" (label col 220) Combo -> `TrayMiddleClickAction` (default `ClipboardUploadWithContentViewer` = "Upload from clipboard with content viewer"; same options)
- Button "Edit quick task menu..." (left aligned) -> `QuickTaskMenuEditorIntegration.Show()`: opens the singleton window `QuickTaskMenuEditorWindow` (title `ShareX - Quick task menu editor`) editing `QuickTaskPresets`; when that window closes `SaveApplicationConfigAsync()` runs. (That window is a separate spec, not expanded.)

Card "Updates" (availability container, hidden when `STEAM` or `MicrosoftStore` build or `SystemOptions.DisableUpdateCheck`) (stack spacing 6):
- Check "Automatically check for updates" -> `AutoCheckUpdate` (default true)
- Row "Update channel:" (label col 190) Combo -> `UpdateChannel` (default `Release`; options in order: `Release`, `Pre-release`); enabled only when `AutoCheckUpdate` is on.
- Button "Install dev build..." (left aligned; disabled while `IsBusy`) -> sets `IsBusy`, `TaskHelpers.DownloadDevBuild()`: `GitHubUpdateChecker("ShareX", "DevBuilds") { IsDev = true, IsPortable = StartupOptions.Portable }.CheckUpdateAsync()`; if an update is available it opens `UpdateMessageWindow` for it; if up to date shows a message box `ShareX is up to date!` (title `ShareX`, OK button, information icon); clears `IsBusy` afterwards.

### 4.2 `theme` Theme — icon `AppIcons.Palette`

All values are `ThemeOptions.*` (class `ApplicationThemeOptions`). Any change raises PropertyChanged which makes `ThemeManager` re-apply (theme variant, accent palette, `IconCatalog.Pack`, spacing resources, `ShareX.ScrollBar.AllowAutoHide`). Spacing changes only re-apply the spacing resources.

Card "Application theme" (stack spacing 6):
- Check "Follow system theme" -> `ThemeOptions.UseSystemTheme` (default false); toggling shows/hides the theme row below.
- Row "Theme:" (label col 190) Combo (Width 130, MinWidth 130) -> `ThemeOptions.Theme` (string; default `Dark`; options in order: `Dark`, `Light`; the stored value is "Dark"/"Light"; a stored value containing "Light" case-insensitively reads as Light, anything else as Dark); row visible only when `UseSystemTheme` is OFF.
- Check "Always show full-width scroll bars" -> `ThemeOptions.AlwaysExpandScrollBars` (default false; sets resource `ShareX.ScrollBar.AllowAutoHide = !value`)

Card "Spacing" (stack spacing 6):
- Check "Compact mode" -> `ThemeOptions.CompactMode` (default false). On change (if different) it FIRST calls `ThemeOptions.ResetSpacing()` (all four per-area spacings back to null = follow compact mode), then stores the value, then refreshes the four sliders and readouts.
- Four slider rows in a 2 px-spaced stack, each a 3-column grid (190, *, 80; 8 px gap): label, Slider (`spacing-slider`: Minimum 0, Maximum 200, tick frequency 5, snap to ticks, SmallChange 5, LargeChange 25, vertically centered; the Fluent slider pre/post content margin resources are set to 2 so the row is only as tall as the track), readout TextBlock (FontWeight Normal, left aligned in its 80 px column):
  - Row "Sidebar:" -> `ThemeOptions.SidebarSpacing` (int?, default null = follows CompactMode: shown as 0 in compact mode else 100)
  - Row "Menus:" -> `ThemeOptions.MenuSpacing` (same)
  - Row "Tool menus:" -> `ThemeOptions.ToolMenuSpacing` (same)
  - Row "Settings windows:" -> `ThemeOptions.SettingsSpacing` (same)
  - Slider value semantics: value shown = `ThemeOptions.GetSpacing(area)` (explicit value, or 0 if CompactMode else 100 when null). Setting: `round(value/5)*5` clamped to 0..200; if equal to the current effective value nothing happens; else stored as an explicit int (never back to null except via Reset/Compact mode toggle) and the readout updates. Readout text: `0` -> `Compact`, `100` -> `Default`, otherwise `{n}%`.
  - Moving the Sidebar/Menus/Tool menus slider also switches the preview combo below to that area (the Settings windows slider does not switch it; "the settings windows have no preview because this window is one").
  - Spacing percentage meaning: every `ShareX.Density.<area>.*` resource is interpolated between its compact value (0) and its default value (100) using value/100 (values above 100 extrapolate past the default), text/icon sizes (`...FontSize`, `...IconSize`) round to half pixels, everything else to whole pixels, never below 0.
- Button "Reset" (left aligned) -> `ThemeOptions.ResetSpacing()`: all four spacings set to null (follow CompactMode), readouts/sliders refresh.
- Row "Preview:" (label col 190) Combo (MinWidth 130) -> not saved (`SelectedSpacingPreview`, default = first option); options in order: `Sidebar`, `Menus`, `Tool menus`.
- Preview panel (`spacing-preview` Border: main background, 1 px border, radius 6, padding 12, clipped; non-interactive, no focus, left aligned): draws one of three parts, sized to that part, using the same style classes and density resources as the real main window:
  - Sidebar: bordered panel (min width = density `Nav.MinWidth`, toolbar background, 1 px right border, top aligned, margin = density `Nav.PanelMargin`) containing the first 6 visible sections of `MainMenuBuilder.BuildNavigation()` as `nav-button` buttons (`MainWindow.CreateNavigationContent(section)`), spacing 0, with a separator (margin 5,2) inserted before the 5th button.
  - Menus: a context menu (top aligned) listing the first 7 visible entries of the first navigation section that has `CreateChildren` and no `CreateCategories`; separators use class `compact-menu-separator`; items class `compact-menu-item` with header, input gesture, 16 px accent icon (`MainWindow.CreateAccentMenuIcon`), and a placeholder child so the submenu arrow shows for entries that have children/categories.
  - Tool menus: a `FlyoutPresenter.tool-grid-flyout` (left aligned) populated by `MainWindow.PopulateGridMenuCategories` with the first category plus the first 3 entries of the second category (non-editing mode, no-op execute).

Card "Icons" (stack spacing 6):
- Row "Icon pack:" (label col 190) Combo (MinWidth 130) -> `ThemeOptions.IconPack` (default `Modern`; options in order: `Modern`, `Legacy`)

Card "Accent color" (stack spacing 6):
- Check "Follow system accent color" -> `ThemeOptions.UseSystemAccentColor` (default false)
- Row "Accent color:" (label col 190) Color (`imageEditorControls:ColorPickerDropdown`, MinWidth 130, left aligned, vertically centered; two-way `SelectedColorValue`) -> `ThemeOptions.AccentColor` (stored as `AccentColorHex` string `#AARRGGBB` uppercase; default `#09AAFF`; an unparsable value or alpha 0 falls back to `#09AAFF`); row visible only when `UseSystemAccentColor` is OFF.

### 4.3 `integration` Integration — icon `AppIcons.Plug`

None of these are `ApplicationConfig` fields: their state is read from the OS when the window opens (`RefreshIntegrations()`, skipped entirely in the `MicrosoftStore` build) and each toggle writes to the OS immediately (errors are logged and swallowed, no dialog, except Steam). The Start-with-Windows state is re-read every time the Integration page is selected.

Card "Windows" (stack spacing 4):
- Check (text depends on state, see below) -> `StartupManager.State`; bound to view-model `StartWithWindows`; enabled only when `StartWithWindowsEnabled`. Text and enabled state:
  - state `Disabled` or `Enabled`: text `Run ShareX when Windows starts`, enabled, checked when `Enabled`.
  - `DisabledByUser`: text `Startup has been disabled in Task Manager`, checkbox disabled, unchecked.
  - `DisabledByPolicy`: text `Startup has been disabled by your organization`, disabled, unchecked.
  - `EnabledByPolicy`: text `Startup has been enabled by your organization`, disabled, checked.
  - Toggling runs `StartupManager.State = Enabled/Disabled` on the UI thread, then re-reads the state (so a failure reverts the check); exception -> `StatusMessage = exception message`. Implementation (non-Store): a shortcut `ShareX.lnk` in the user's Startup folder (`Environment.SpecialFolder.Startup`) targeting `Environment.ProcessPath` (Steam: `../ShareX_Launcher.exe`) with argument `-silent`; `DisabledByUser` when that shortcut exists and the byte at `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder` value `ShareX.lnk` starts with 3. Store build: `StartupTask` enable/disable.
- Check "Show "Upload with ShareX" button in Windows Explorer context menu" -> registry (visible only if `WindowsIntegrationVisible`, i.e. not Store build). Checked when both `HKCU\Software\Classes\*\shell\ShareX\command` and `HKCU\Software\Classes\Directory\shell\ShareX\command` default values equal `"<exe>" "%1"`. On toggle: remove both keys, and if checking recreate them (key default = `Upload with ShareX`, value `Icon` = `"<exe>",0`, `command` default = `"<exe>" "%1"`).
- Check "Show "Edit with ShareX Image editor" button in Windows Explorer context menu" -> `HKCU\Software\Classes\SystemFileAssociations\image\shell\ShareXImageEditor` (default text `Edit with ShareX Image editor`, `Icon` `"<exe>",0`, `command` default `"<exe>" -ImageEditor "%1"`); same create/remove logic; same visibility rule.
- Check "Show "Edit with ShareX Photo editor" button in Windows Explorer context menu" -> `HKCU\Software\Classes\SystemFileAssociations\image\shell\ShareXPhotoEditor` (default `Edit with ShareX Photo editor`, `command` `"<exe>" -PhotoEditor "%1"`); remove always, then recreate if checking; same visibility rule.
- Check "Show ShareX in "Send to" menu" -> a shortcut named `ShareX` in `Environment.SpecialFolder.SendTo` targeting `Environment.ProcessPath` (created/removed on toggle; checked when it exists); same visibility rule.

Card "Chrome extension" (availability container; hidden when `MicrosoftStore`):
- Check "Enable Chrome extension support" -> registry `HKCU\SOFTWARE\Google\Chrome\NativeMessagingHosts\com.getsharex.sharex` default = absolute path of `host-manifest-chrome.json` (checked when that value matches and the file exists; unchecking removes the key).
- Button "Install ShareX Chrome extension..." (left aligned; enabled only when the check above is on) -> opens `https://chrome.google.com/webstore/detail/sharex/nlkoigbdolhchiicbonbihbphgamnaoc` in the browser (`URLHelpers.OpenURL`).

Card "Firefox addon" (availability container; hidden when `MicrosoftStore`):
- Check "Enable Firefox addon support" -> registry `HKCU\SOFTWARE\Mozilla\NativeMessagingHosts\ShareX` default = absolute path of `host-manifest-firefox.json` (same logic as Chrome).
- Button "Install ShareX Firefox addon..." (enabled only when the check is on) -> opens `https://addons.mozilla.org/en-US/firefox/addon/sharex/`.

Card "Steam" (availability container; visible only in the `STEAM` build):
- Check "While ShareX is open, show "In-App" in Steam" -> presence of an empty file `AppPaths.SteamInAppFilePath` (= `<app dir>/Steam`): checking creates it, unchecking deletes it; either way a message box `For settings to take effect ShareX needs to be reopened from Steam.` (title `ShareX`, OK, information) is shown; on exception an error dialog is shown and nothing else happens.

(`CheckCustomUploaderExtension`/`CheckImageEffectExtension` file-association helpers exist in `IntegrationHelpers` but are not on this page.)

### 4.4 `paths` Paths — icon `AppIcons.Folder`

Card "ShareX personal folder" (stack spacing 6):
- Text (grid col 1 stretch, class form-control) -> `PersonalFolderPath` (NOT an `ApplicationConfig` setting; it is the content of `PersonalPath.cfg`, read via `PersonalPathManager.ReadConfig()` at open/Reload; default "" = no custom path); updates on every keystroke (`UpdateSourceTrigger=PropertyChanged`) and marks the path dirty.
- Button "Browse..." -> folder picker titled `Choose ShareX personal folder path`; a chosen local path is written into the TextBox.
- Button "Open..." -> `FileHelpers.OpenFolder(PersonalFolderPreview)`.
- Hint (live) -> `PersonalFolderPreview`: the resolved folder: `FileHelpers.SanitizePath(text)`; if empty then `AppPaths.PortablePersonalFolder` when the app runs portable else `AppPaths.DefaultPersonalFolder` (= `<Documents>/ShareX`); otherwise `FileHelpers.GetAbsolutePath(path)`; on exception `Error: <message>`.
- Hint "Changes to the personal folder are stored immediately and take effect after restart." (static text). Note: the path is actually written only when the window is disposed (`FlushPersonalPath`: `PersonalPathManager.WriteConfig(sanitized path)`; writes `PersonalPath.cfg` (UTF-8, trimmed) only if the text differs from the current file content, and not when blank with no existing file; `UnauthorizedAccessException` shows a warning box `Can't access to "{0}" file.\nPlease run ShareX as administrator to change personal folder path.` (title app name); if a write happened `RestartRequired = true`, which is not visible because the window is closing).

Card "Screenshots folder" (stack spacing 6):
- Check "Use custom screenshots folder" -> `UseCustomScreenshotsPath` (default false); updates the folder preview.
- Text + Button (2-column grid: *, Auto, 8 px gap): Text -> `CustomScreenshotsPath` (default ""; sanitized with `FileHelpers.SanitizePath` as it is typed, preview refreshes); Button "Browse..." -> folder picker titled `Choose screenshots folder path` writing the chosen path. NOT disabled when the check above is off.
- Row "Sub folder pattern:" (label col 210) Text -> `SaveImageSubFolderPattern` (default `%y-%mo`; sanitized as typed; preview refreshes). Name-pattern code menu attached (A.2.1): opens automatically on focus and on pointer release.
- Row "Sub folder pattern for window:" (label col 210) Text -> `SaveImageSubFolderPatternWindow` (default ""; sanitized as typed). Name-pattern code menu attached (A.2.2).
- Row (2-column grid: *, Auto): Hint (live, vertically centered) -> `ScreenshotsFolderPreview` = `TaskHelpers.GetScreenshotsFolder()` (current screenshots folder resolved from the screenshots parent folder + sub folder pattern; on exception `Error: <message>`); Button "Open..." -> `FileHelpers.OpenFolder(ScreenshotsFolderPreview)`.

Code menu behaviour for the two pattern boxes (`AttachFilenamePatternMenu`): a context menu with `Placement=RightEdgeAlignedTop`, `PlacementTarget` = the box, non-focusable; it opens on `GotFocus` and on `PointerReleased` (if another code menu is open it is closed first; at most one open at a time). Item header = `"{prefix}{code} - {description}"`; clicking inserts `"{prefix}{code}"` at the selection start (selection is NOT removed), caret after it, box refocused. Entries are grouped by category into submenus (category order = order of first appearance among the allowed entries); uncategorized entries are root items (see A.2; none remain for these two boxes because `%n` is ignored).

### 4.5 `settings` Settings — icon `AppIcons.DatabaseBackup`

Card "Export and import" (stack spacing 6):
- Hint "Do not share an exported backup. It can contain private information such as account details and upload history."
- Row (horizontal, spacing 8): Check "Settings" -> `ExportSettings` (not persisted; default true); Check "History" -> `ExportHistory` (not persisted; default true).
- Row (horizontal, spacing 5): three Buttons:
  - "Export..." (enabled when not busy AND (ExportSettings OR ExportHistory)) -> save-file picker titled `Export ShareX backup`, suggested file name `ShareX-{ApplicationVersion}-{sanitized lowercase machine name}-backup.sxb`, default extension `sxb`, file types `ShareX backup` (`*.sxb`) and All files. If a path is chosen: `IsBusy = true`, status `Exporting backup...`; on a background task: `SettingManager.SaveAllSettings()` then `SettingManager.Export(path, ExportSettings, ExportHistory)` = zip archive containing (if settings) `ApplicationConfig.json`, `UploadersConfig.json`, `HotkeysConfig.json` (serialized from memory) and (if history) `History.db` (history DB closed during the export and reconnected after; export errors show a message box `Error while exporting backup:\n{0}` titled `ShareX - Error`). Status afterwards: `Backup exported to {0}` (path) or `Backup export failed.`; exception -> its message; `IsBusy = false`.
  - "Import..." (enabled when not busy) -> open-file picker titled `Import ShareX backup`, single file, filter `ShareX backup` (`*.sxb`); if the chosen file exists: `IsBusy`, status `Importing backup...`; background task: `SettingManager.Import(path)` (closes history; extracts the zip into the personal folder overwriting existing files, accepting only entries whose extension is `json` or `xml`, max 1,000,000,000 bytes; reconnects history; failure shows `Error while importing backup:\n{0}`) and, on success, `SettingManager.LoadAllSettings()` (application, uploaders and hotkeys configs). On success: `LanguageHelper.ChangeLanguage(Settings.Language)`, `Reload()` (section 1), `ApplicationSettingsRuntime.ReloadAsync()` (re-inits recent tasks, taskbar progress flag, applies runtime options, rebuilds hotkeys, restarts watch folders, refreshes menus), status `Backup imported from {0}`; failure status `Backup import failed.`. (Note: because only json/xml entries are extracted, `History.db` in a backup is not restored.)
  - "Reset settings..." (enabled when not busy) -> confirmation message box (Yes/No, exclamation icon): text `Would you like to reset ShareX settings?`, title `ShareX - Confirmation`; on Yes: `IsBusy`, `SettingManager.ResetSettings()` (deletes ApplicationConfig.json, UploadersConfig.json, HotkeysConfig.json from their paths and reloads default configs) then `SaveAllSettings()`, `ChangeLanguage(Settings.Language)`, `Reload()`, `ReloadAsync()`, status `Settings reset.`; exception -> message.

Card "Automatic cleanup" (stack spacing 4):
- Check "Automatically cleanup old backup files" -> `AutoCleanupBackupFiles` (default false)
- Check "Automatically cleanup old log files" -> `AutoCleanupLogFiles` (default false)
- Row "Number of files to keep:" (label col 190) Number -> `CleanupKeepFileCount` (default 10; range 1..10000)

### 4.6 `main-window` Main window — icon `AppIcons.Monitor`

Card (NO title):
- Row "Task view mode:" (label col 180) Combo -> `TaskViewMode` (default `ThumbnailView`; options in order: `List view`, `Thumbnail view`)

Card "List view" (stack spacing 6):
- Check "Show columns" -> `ShowColumns` (default true)
- Row "Image preview visibility:" (label col 180) Combo -> `ImagePreview` (default `Automatic`; options: `Show`, `Hide`, `Automatic`)
- Row "Image preview location:" (label col 180) Combo -> `ImagePreviewLocation` (default `Side`; options: `Side`, `Bottom`)

Card "Thumbnail view" (stack spacing 6):
- Check "Show title" -> `ShowThumbnailTitle` (default true)
- Row "Title location:" (label col 180) Combo -> `ThumbnailTitleLocation` (default `Top`; options: `Top`, `Bottom`)
- Row "Thumbnail size:" a 5-column grid (180, 130, Auto, 130, Auto; 8 px gaps): label; Number -> `ThumbnailSize.Width` (default 200; range 50..500); text `×` (U+00D7, vertically centered); Number -> `ThumbnailSize.Height` (default 150; range 50..500); Button "Reset" -> sets `ThumbnailSize = 200 x 150` and refreshes both numbers. (Each number write replaces `ThumbnailSize` with a new size keeping the other dimension.)
- Row "Thumbnail click action:" (label col 180) Combo -> `ThumbnailClickAction` (default `Default`; options in order: `Default`, `Select`, `Open image viewer`, `Open file`, `Open folder`, `Open URL`, `Edit image`)

### 4.7 `clipboard-formats` Clipboard formats — icon `AppIcons.ClipboardList`

- Hint (outside any card, margin below 8): "These formats appear under the Copy submenu in the main window context menu."

Card (NO title; stack spacing 5):
- List (`settings-list`: MinHeight 260 here, background main, 1 px border; single selection, selected row uses accent fill/foreground) -> `ClipboardContentFormats` (List of `{Description, Format}`; default empty list). Row template: stack margin 4,2: line 1 = `Description` (FontWeight Normal); line 2 = Hint style `Format` with character-ellipsis trimming. After Reload the first row is selected.
- Row of buttons (horizontal, spacing 5): Button "Add..." -> opens the editor overlay (section 5) in add mode; Button "Edit..." (enabled only when a row is selected) -> overlay in edit mode for the selected row; Button "Remove" (enabled only when a row is selected) -> removes the selected format from the list and the settings immediately (no confirmation); the row at the same index (or the last one) becomes selected, or none when empty.

### 4.8 `upload` Upload — icon `AppIcons.Upload`

Card (NO title; stack spacing 6; label col 240 on every row):
- Row "Simultaneous upload limit:" (label col 240) [Number -> `UploadLimit` (default 0; range 0..25) + Hint "0 disables the limit" (vertically centered, 5 px gap)]
- Row "Buffer size:" (label col 240) Combo -> `BufferSizePower` (int; default 5). Options: 14 entries, power 0..13 shown as the size string of `1024 * 2^power` bytes formatted with 0 decimals using `BinaryUnits` (rebuilt whenever `BinaryUnits` changes; see D.1 for both labelings). Default 5 shows `33 KB` (decimal) / `32 KiB` (binary).
- Row "Number of times to retry if upload fails:" (label col 240) Number -> `MaxUploadFailRetry` (default 1; range 0..5)

### 4.9 `history` History — icon `AppIcons.History`

Card "History" (stack spacing 4):
- Check "Save tasks to history" -> `HistorySaveTasks` (default true)
- Check "Only save if URL is not empty" -> `HistoryCheckURL` (default false)
- Check "Make text in captures searchable in history" -> `HistorySaveOCRText` (default false)

Card "Recent tasks" (stack spacing 4):
- Check "Save recent tasks" -> `RecentTasksSave` (default false)
- Row "Maximum number of tasks to save:" (label col 230) Number -> `RecentTasksMaxCount` (default 10; range 1..10000)
- Check "Show recent tasks in main window on startup" -> `RecentTasksShowInMainWindow` (default true)
- Check "Show recent tasks in tray menu" -> `RecentTasksShowInTrayMenu` (default true)
- Check "In tray menu show most recent tasks first" -> `RecentTasksTrayMenuMostRecentFirst` (default false)

### 4.10 `print` Print — icon `AppIcons.Printer`

Card (NO title; stack spacing 6):
- Check "Don't show image print settings dialog" -> `DontShowPrintSettingsDialog` (default false)
- Button "Image print settings..." (left aligned) -> captures the active monitor (`TaskHelpers.GetScreenshot().CaptureActiveMonitor()`) and opens the print options window in preview-only mode as a modal dialog owned by this window (`PrintWindowIntegration.Show(image, PrintSettings, previewOnly: true, owner)`); the screenshot is disposed afterwards. The print options window: title `ShareX - Print options`, width 470, height to content, not resizable, centered on owner; header band (toolbar background, padding 18,12) with a 40x40 panel holding `AppIcons.Printer` (20 px accent), heading `Print options` (19 px SemiBold accent text) and subtitle `Configure image placement and scaling.`; options panel (padding 14,12, margin 18,14,18,12): Row `Margin:` + Number (width 130, height 34, 0..1000, increment 1, format `0`, centered) -> `PrintSettings.Margin` (default 5) + text `px`; Check `Auto rotate image` -> `PrintSettings.AutoRotateImage` (default true); Check `Auto scale image` -> `PrintSettings.AutoScaleImage` (default true); Check `Allow image to enlarge` (indented 24) -> `PrintSettings.AllowEnlargeImage` (default false); Check `Center image position` (indented 24) -> `PrintSettings.CenterImage` (default false); the last two are enabled only when Auto scale is checked; changes write to the settings object live. Button row (margin 18,0,18,18, 7 px gap): `Preview...` (opens the native print preview of the image), `Print` + `...` when `PrintSettings.ShowPrintDialog` (DISABLED in preview-only mode), `Cancel`. (Separate window, not expanded beyond this.)
- Check "Don't show Windows print dialog" -> `!PrintSettings.ShowPrintDialog` (stored inverted; `PrintSettings.ShowPrintDialog` default true so the check starts unchecked); toggling shows/hides the next row.
- Row "Default printer override:" (label col 190) Text -> `PrintSettings.DefaultPrinterOverride` (default ""); row visible only when the check above is ON (i.e. `ShowPrintDialog` is false).

(`PrintSettings.TextFont` default `Arial 10` is not edited here.)

### 4.11 `proxy` Proxy — icon `AppIcons.Network`

Card (NO title; stack spacing 6; label col 170 on every row). Note: `ProxyInfo` defaults to `ProxyMethod.Manual`:
- Row "Proxy configuration:" (label col 170) Combo -> `ProxySettings.ProxyMethod` (default `Manual`; options in order: `None`, `Manual`, `Automatic`); changing it re-evaluates the enabled states below.
- Row "Username:" (label col 170) Text -> `ProxySettings.Username` (default null, shown ""); enabled when method != `None`
- Row "Password:" (label col 170) Text with `PasswordChar="●"` -> `ProxySettings.Password` (default null, shown ""); enabled when method != `None`
- Row "Host:" (label col 170) Text -> `ProxySettings.Host` (default null, shown ""); enabled only when method == `Manual`
- Row "Port:" (label col 170) Number -> `ProxySettings.Port` (default 0; range 0..65535); enabled only when method == `Manual`

All text boxes update on every keystroke. (Applied to `HelpersOptions.CurrentProxy` when the window closes; valid when Manual with non-empty host and port > 0.)

### 4.12 `advanced` Advanced — icon `AppIcons.Sliders`

Every check is wrapped in its own plain StackPanel (no visual effect). Label col 240 on all rows. All cards stack spacing 6. No descriptions/tooltips are shown (the `[Description]` attributes are unused).

Card "Application":
- Check "Use binary units" -> `BinaryUnits` (default false); changing it rebuilds the Buffer size options on the Upload page.
- Check "Show the most recent task first" -> `ShowMostRecentTaskFirst` (default false)
- Check "Show only customized workflows" -> `WorkflowsOnlyShowEdited` (default false)
- Check "Automatically expand the capture menu" -> `TrayAutoExpandCaptureMenu` (default false)
- Check "Ask for confirmation before deleting files" -> `ShowFileDeleteConfirmation` (default true)
- Row "Browser path" (label col 240; no colon) Text -> `BrowserPath` (default ""; null reads as "")
- Check "Save settings after a task completes" -> `SaveSettingsAfterTaskCompleted` (default false)
- Check "Developer mode" -> `DevMode` (default false)

Card "Hotkeys":
- Check "Disable hotkeys" -> `DisableHotkeys` (default false)
- Check "Disable hotkeys in fullscreen applications" -> `DisableHotkeysOnFullscreen` (default false)
- Row "Hotkey repeat interval (milliseconds)" (label col 240) Number -> `HotkeyRepeatLimit` (default 500; range 200..2147483647; the property setter also clamps to >= 200)

Card "Clipboard":
- Check "Show the clipboard content viewer" -> `ShowClipboardContentViewer` (default true)
- Check "Fill the image background when copying" -> `DefaultClipboardCopyImageFillBackground` (default true)
- Check "Use alternative image copying" -> `UseAlternativeClipboardCopyImage` (default false)
- Check "Use alternative image retrieval" -> `UseAlternativeClipboardGetImage` (default false)

Card "Image":
- Check "Rotate images using EXIF orientation" -> `RotateImageByExifOrientationData` (default true)
- Check "Remove PNG color-space information" -> `PNGStripColorSpaceInformation` (default false)

Card "Upload":
- Check "Disable uploads" -> `DisableUpload` (default false; this is the config setting, distinct from the registry `SystemOptions.DisableUpload`)
- Check "Ignore emoji when URL encoding" -> `URLEncodeIgnoreEmoji` (default true)
- Check "Warn before uploading more than 10 files" -> `ShowMultiUploadWarning` (default true)
- Row "Large-file warning threshold (MB)" (label col 240) Number -> `ShowLargeFileSizeWarning` (default 100; range 0..2147483647)

Card "Paths":
- Check "Use a machine-specific uploaders configuration" -> `UseMachineSpecificUploadersConfig` (default false)
- Row "Custom uploaders configuration path" (label col 240) Text -> `CustomUploadersConfigPath` (default null, shown "")
- Row "Custom hotkeys configuration path" (label col 240) Text -> `CustomHotkeysConfigPath` (default null, shown "")
- Row "Secondary screenshots path" (label col 240) Text -> `CustomScreenshotsPath2` (default null, shown "")

Card "Drag and drop window":
- Row "Drop window size" (label col 240) Number -> `DropSize` (default 150; range 1..2147483647)
- Row "Drop window offset" (label col 240) Number -> `DropOffset` (default 5; range -2147483648..2147483647)
- Row "Drop window position" (label col 240) Combo -> `DropAlignment` (ImageContentAlignment; default `BottomRight`; options in order with explicit English labels: `Top left`, `Top center`, `Top right`, `Middle left`, `Center`, `Middle right`, `Bottom left`, `Bottom center`, `Bottom right`)
- Row "Drop window opacity" (label col 240) Number -> `DropOpacity` (default 100; range 0..255)
- Row "Drop window hover opacity" (label col 240) Number -> `DropHoverOpacity` (default 255; range 0..255)

## 5. Overlay dialog (inside this window, z-index 100)

### 5.1 Clipboard format editor (from Clipboard formats Add.../Edit...)

Backdrop: full-window Border (spans both columns) with `ShareX.Brush.Overlay.Modal`, hidden by default; NO backdrop click to cancel; Escape cancels. Panel: width 640, max height 560, padding 16, radius 8, panel background, 1 px border, centered. Layout rows: header / scroll body / footer (12 px spacing).
- Header: icon `AppIcons.ClipboardList` (21 px accent); title (19 px SemiBold) = `Add clipboard format` (new) or `Edit clipboard format`; subtitle Hint `Customize the text copied from completed uploads.`
- Body (vertical scroll, auto bar, right margin 4, spacing 8):
  - Label "Description" + Text (name `ClipboardFormatDescriptionBox`) -> `ClipboardFormat.Description`
  - Label "Format" + Text (multi-line: height 150, AcceptsReturn, wrapping, top aligned content, vertical scroll auto) -> `ClipboardFormat.Format`; below it Hint `Right-click to insert a variable.` The Format box has a context menu of variables (A.3) replacing the default context menu.
  - Hint (wrapped): `Supported variables: {0} and other variables such as {1} etc.` with {0} = `$result, $url, $shorturl, $thumbnailurl, $deletionurl, $filepath, $filename, $filenamenoext, $thumbnailfilename, $thumbnailfilenamenoext, $folderpath, $foldername, $uploadtime` and {1} = `%y, %mo, %d`.
  - Error text (hidden until used; red = `ShareX.Brush.TaskMode.Cancel.Border`, FontWeight Normal, wrapped).
- Footer (right aligned, 8 px gap): Button "Save" (compact, MinWidth 84), Button "Cancel" (compact, MinWidth 84).
- On open: error text hidden; Description/Format filled from the item (empty for add); focus + select-all in the Description box (posted at Input priority).
- Save validation (in this order): Description whitespace-only/empty -> error `Description can't be empty.` and focus+select-all the Description box, stay open; Format whitespace-only/empty -> `Format can't be empty.` and focus+select-all the Format box, stay open. Otherwise: add mode appends `new ClipboardFormat(description, format)` to `ClipboardContentFormats` and the list, and selects it; edit mode writes both fields into the existing item (the list row updates live); then the overlay closes. Description/Format are stored as typed (not trimmed).
- Cancel closes without changes.

## 6. Shared control behaviors

- All Check/Text/Number/Combo/Slider controls write to `ApplicationState.Settings` immediately (view-model setters skip the write if the value is unchanged). There is no apply step. Text boxes bound with `UpdateSourceTrigger=PropertyChanged` write on every keystroke (Paths, Print, Proxy and Advanced text boxes; the two screenshot sub-folder patterns and the custom screenshots path sanitize as typed).
- ComboBox for enums shows localized English names in enum declaration order (lists in the appendices); selection of `null` is ignored.
- A busy operation (`IsBusy`) disables Export/Import/Reset settings/Install dev build and shows the indeterminate progress bar in the status banner.
- Disabled controls remain visible; rows hidden by their own `IsVisible` are listed with their condition.

## 7. Counts and what this spec does not expand

- Pages: 12 nav pages (no nesting, no mode differences), 1 overlay (Clipboard format editor).
- Controls (leaf controls: Check, Number, Combo, Text, Button, Slider, Color, List, Hint lines; each slider counts once together with its readout; cards/rows/panels/labels are not counted): General 15, Theme 14 (3 + 8 + 1 + 2), Integration 10 (5 + 2 + 2 + 1), Paths 12, Settings 9, Main window 10, Clipboard formats 5, Upload 4, History 8, Print 4, Proxy 5, Advanced 30 (8 + 3 + 4 + 2 + 4 + 4 + 5) = 126 on pages. Window level: search box 1, restart banner 2 (text + Restart now), status banner 2 (progress + text) = 5. Overlay: 8 (2 Texts, 3 Hints, error text, 2 Buttons). Total 139. The per-page numbers count conditionally visible controls (Steam card check, default printer override row, theme row, accent row).
- Not expanded (outside this window itself, or runtime-dependent):
  - `QuickTaskMenuEditorWindow`, `UpdateMessageWindow`, the native print preview/print dialog, the folder/file pickers.
  - `ColorPickerDropdown` internals (image-editor control).
  - Contents of `MainMenuBuilder.BuildNavigation()` / `MainWindow` used by the spacing preview.
  - Exact NumericUpDown formatting and behavior when a box is emptied (view-model properties are non-nullable `decimal`, so Avalonia's default null-binding behavior applies).
  - Exact menu popup styling of the code menus.

## Appendix A. Option lists and menus

### A.1 Tray action combos: `HotkeyType` (all values in enum declaration order, flat; display = `HotkeyType_<name>` in HelpersLib resx)

1 `None` "None"; 2 `FileUpload` "Upload file"; 3 `FolderUpload` "Upload folder"; 4 `ClipboardUpload` "Upload from clipboard"; 5 `ClipboardUploadWithContentViewer` "Upload from clipboard with content viewer"; 6 `UploadText` "Upload text"; 7 `UploadURL` "Upload from URL"; 8 `DragDropUpload` "Drag and drop upload"; 9 `ShortenURL` "Shorten URL"; 10 `StopUploads` "Stop all active uploads"; 11 `PrintScreen` "Capture entire screen"; 12 `ActiveWindow` "Capture active window"; 13 `CustomWindow` "Capture pre configured window"; 14 `ActiveMonitor` "Capture active monitor"; 15 `RectangleRegion` "Capture region"; 16 `RectangleTransparent` "Capture region (Transparent)"; 17 `CustomRegion` "Capture pre configured region"; 18 `LastRegion` "Capture last region"; 19 `ScrollingCapture` "Start/Stop scrolling capture"; 20 `AutoCapture` "Auto capture"; 21 `StartAutoCapture` "Start auto capture using last region"; 22 `StopAutoCapture` "Stop auto capture"; 23 `ScreenRecorder` "Start/Stop screen recording"; 24 `ScreenRecorderActiveWindow` "Start/Stop screen recording using active window region"; 25 `ScreenRecorderCustomRegion` "Start/Stop screen recording using pre configured region"; 26 `StartScreenRecorder` "Start/Stop screen recording using last region"; 27 `ScreenRecorderGIF` "Start/Stop screen recording (GIF)"; 28 `ScreenRecorderGIFActiveWindow` "Start/Stop screen recording (GIF) using active window region"; 29 `ScreenRecorderGIFCustomRegion` "Start/Stop screen recording (GIF) using pre configured region"; 30 `StartScreenRecorderGIF` "Start/Stop screen recording (GIF) using last region"; 31 `StopScreenRecording` "Stop screen recording"; 32 `PauseScreenRecording` "Pause screen recording"; 33 `AbortScreenRecording` "Abort screen recording"; 34 `ColorPicker` "Color picker"; 35 `ScreenColorPicker` "Screen color picker"; 36 `Ruler` "Measure"; 37 `ClassicRuler` "Ruler"; 38 `MouseHighlighter` "Toggle mouse highlighter"; 39 `PinToScreen` "Pin to screen"; 40 `PinToScreenFromScreen` "Pin to screen (From screen)"; 41 `PinToScreenFromClipboard` "Pin to screen (From clipboard)"; 42 `PinToScreenFromFile` "Pin to screen (From file)"; 43 `PinToScreenCloseAll` "Pin to screen (Close all)"; 44 `ImageEditor` "Image editor"; 45 `PhotoEditor` "Photo editor"; 46 `PixelEditor` "Pixel editor"; 47 `ImageBeautifier` "Image beautifier"; 48 `ImageEffects` "Image effects"; 49 `ImageViewer` "Image viewer"; 50 `BackgroundRemover` "Background remover"; 51 `ImageComparer` "Image comparer"; 52 `IconConverter` "Icon converter"; 53 `ImageCombiner` "Image combiner"; 54 `ImageSplitter` "Image splitter"; 55 `ImageResizer` "Image resizer"; 56 `ImageConverter` "Image converter"; 57 `ImageWatermark` "Image watermark"; 58 `ImageThumbnailer` "Image thumbnailer"; 59 `VideoConverter` "Video converter"; 60 `VideoTrimmer` "Video trimmer"; 61 `VideoThumbnailer` "Video thumbnailer"; 62 `AnalyzeImage` "Analyze image"; 63 `OCR` "OCR"; 64 `QRCode` "QR code"; 65 `QRCodeDecodeFromScreen` "QR code (Scan screen)"; 66 `QRCodeScanRegion` "QR code (Scan region)"; 67 `HashCheck` "Hash checker"; 68 `Metadata` "Metadata"; 69 `StripMetadata` "Strip metadata"; 70 `IndexFolder` "Directory indexer"; 71 `ClipboardViewer` "Clipboard viewer"; 72 `BorderlessWindow` "Borderless window"; 73 `ActiveWindowBorderless` "Make active window borderless"; 74 `ActiveWindowTopMost` "Make active window top most"; 75 `InspectWindow` "Inspect window"; 76 `NetworkMonitor` "Network monitor"; 77 `MonitorTest` "Monitor test"; 78 `DisableHotkeys` "Disable/Enable hotkeys"; 79 `OpenMainWindow` "Open main window"; 80 `OpenScreenshotsFolder` "Open screenshots folder"; 81 `OpenHistory` "Open history window"; 82 `OpenImageHistory` "Open image history window"; 83 `ToggleActionsToolbar` "Toggle actions toolbar"; 84 `ToggleTrayMenu` "Toggle tray menu"; 85 `ExitShareX` "Exit ShareX"; 86 `AnimatedGifTrimmer` "Animated GIF trimmer".

(Unlike the Task settings Task menu, this list is NOT grouped by category and `Animated GIF trimmer` is last because it is declared last.)

### A.2 Name-pattern code menus (`CodeMenuEntryFilename`, prefix `%`; item header `"%code - description"`; entries and descriptions are those of `task-settings-spec.md` Appendix E.1)

Categories: `Window`, `Date and time`, `Incremental`, `Random`, `Image`, `Computer`; `%n` has no category (root item). Category order = order of first appearance of the remaining entries; uncategorized entries are appended at the root after the submenus.

#### A.2.1 Sub folder pattern box (ignores `%t`, `%pn`, `%i`, `%width`, `%height`, `%n`)
- Submenu `Date and time`: `%y`, `%yy`, `%mo`, `%mon`, `%mon2`, `%w`, `%w2`, `%wy`, `%d`, `%h`, `%mi`, `%s`, `%ms`, `%pm`, `%unix`
- Submenu `Incremental`: `%ia`, `%iAa`, `%ib`, `%ix`
- Submenu `Random`: `%rn`, `%ra`, `%rna`, `%rx`, `%guid`, `%radjective`, `%ranimal`, `%remoji`, `%rf`
- Submenu `Computer`: `%un`, `%uln`, `%cn`

#### A.2.2 Sub folder pattern for window box (ignores `%i`, `%n`)
- Submenu `Window`: `%t`, `%pn`
- Submenu `Date and time`: same 15 as above
- Submenu `Incremental`: `%ia`, `%iAa`, `%ib`, `%ix`
- Submenu `Random`: same 9
- Submenu `Image`: `%width`, `%height`
- Submenu `Computer`: `%un`, `%uln`, `%cn`

### A.3 Clipboard format editor variable menu (context menu of the Format box)

Built once from all entries; item header is just the token (no description) and for the `%` entries the description is the item's tooltip (the only tooltips in the window); clicking REPLACES the current selection (start..end) with the token and puts the caret after it.
- First: submenu `Upload result` (`ApplicationSettingsWindow_UploadResult`) with items (headers, no tooltips): `$result`, `$url`, `$shorturl`, `$thumbnailurl`, `$deletionurl`, `$filepath`, `$filename`, `$filenamenoext`, `$thumbnailfilename`, `$thumbnailfilenamenoext`, `$folderpath`, `$foldername`, `$uploadtime`.
- Then one submenu per `CodeMenuEntryFilename` category in this order: `Window` (`%t`, `%pn`), `Date and time` (15), `Incremental` (`%i`, `%ia`, `%iAa`, `%ib`, `%ix`), `Random` (9), `Image` (`%width`, `%height`), `Computer` (`%un`, `%uln`, `%cn`); then the uncategorized root item `%n`. Descriptions per Appendix E.1 of the Task settings spec.

## Appendix B. Language combo (`SupportedLanguage`, enum order; display = `[Description]` except `Automatic` which is resx "Automatic")

Format: name | display | culture | flag file (`Resources/Flags/<code>.svg`, code = lowercase region of the culture, loaded as `avares://ShareX/Resources/Flags/<code>.svg`).

1 `Automatic` | Automatic | InstalledUICulture | no flag, `AppIcons.Language` icon
2 `Arabic` | العربية (Arabic) | ar-YE | ye.svg
3 `Czech` | Čeština (Czech) | cs-CZ | cz.svg
4 `Danish` | Dansk (Danish) | da-DK | dk.svg
5 `Dutch` | Nederlands (Dutch) | nl-NL | nl.svg
6 `English` | English | en-US | us.svg
7 `French` | Français (French) | fr-FR | fr.svg
8 `German` | Deutsch (German) | de-DE | de.svg
9 `Hebrew` | עִברִית (Hebrew) | he-IL | il.svg
10 `Hindi` | हिन्दी (Hindi) | hi-IN | in.svg
11 `Hungarian` | Magyar (Hungarian) | hu-HU | hu.svg
12 `Indonesian` | Bahasa Indonesia (Indonesian) | id-ID | id.svg
13 `Italian` | Italiano (Italian) | it-IT | it.svg
14 `Japanese` | 日本語 (Japanese) | ja-JP | jp.svg
15 `Korean` | 한국어 (Korean) | ko-KR | kr.svg
16 `MexicanSpanish` | Español mexicano (Mexican Spanish) | es-MX | mx.svg
17 `Persian` | فارسی (Persian) | fa-IR | ir.svg
18 `Polish` | Polski (Polish) | pl-PL | pl.svg
19 `Portuguese` | Português (Portuguese) | pt-PT | pt.svg
20 `PortugueseBrazil` | Português-Brasil (Portuguese-Brazil) | pt-BR | br.svg
21 `Romanian` | Română (Romanian) | ro-RO | ro.svg
22 `Russian` | Русский (Russian) | ru-RU | ru.svg
23 `SimplifiedChinese` | 简体中文 (Simplified Chinese) | zh-CN | cn.svg
24 `Spanish` | Español (Spanish) | es-ES | es.svg
25 `Swedish` | Svenska (Swedish) | sv-SE | se.svg
26 `Thai` | ไทย (Thai) | th-TH | th.svg
27 `TraditionalChinese` | 繁體中文 (Traditional Chinese) | zh-TW | tw.svg
28 `Turkish` | Türkçe (Turkish) | tr-TR | tr.svg
29 `Ukrainian` | Українська (Ukrainian) | uk-UA | ua.svg
30 `Vietnamese` | Tiếng Việt (Vietnamese) | vi-VN | vn.svg

## Appendix C. Enum option lists (display strings)

- `UpdateChannel`: Release | Pre-release
- `TaskViewMode`: List view | Thumbnail view
- `ImagePreviewVisibility`: Show | Hide | Automatic
- `ImagePreviewLocation`: Side | Bottom
- `ThumbnailTitleLocation`: Top | Bottom
- `ThumbnailViewClickAction`: Default | Select | Open image viewer | Open file | Open folder | Open URL | Edit image
- `ProxyMethod`: None | Manual | Automatic
- `IconPack` (explicit): Modern | Legacy
- Theme (explicit): Dark | Light
- `ImageContentAlignment` (explicit, see 4.12): Top left | Top center | Top right | Middle left | Center | Middle right | Bottom left | Bottom center | Bottom right
- Spacing preview (explicit): Sidebar | Menus | Tool menus

## Appendix D. Computed options and message strings

### D.1 Buffer size combo (`BufferSizePower` 0..13)

| power | bytes | `BinaryUnits` off (1000-based, 0 decimals) | `BinaryUnits` on (1024-based) |
|---|---|---|---|
| 0 | 1024 | 1 KB | 1 KiB |
| 1 | 2048 | 2 KB | 2 KiB |
| 2 | 4096 | 4 KB | 4 KiB |
| 3 | 8192 | 8 KB | 8 KiB |
| 4 | 16384 | 16 KB | 16 KiB |
| 5 (default) | 32768 | 33 KB | 32 KiB |
| 6 | 65536 | 66 KB | 64 KiB |
| 7 | 131072 | 131 KB | 128 KiB |
| 8 | 262144 | 262 KB | 256 KiB |
| 9 | 524288 | 524 KB | 512 KiB |
| 10 | 1048576 | 1 MB | 1 MiB |
| 11 | 2097152 | 2 MB | 2 MiB |
| 12 | 4194304 | 4 MB | 4 MiB |
| 13 | 8388608 | 8 MB | 8 MiB |

(`ToSizeString`: if size < base show `N B`; else place = floor(log_base(size)), value = size / base^place formatted `0` with half-away rounding, suffix `KB/MB/...` or `KiB/MiB/...`.)

### D.2 Status banner / dialog strings

`Exporting backup...`; `Backup exported to {0}`; `Backup export failed.`; `Importing backup...`; `Backup imported from {0}`; `Backup import failed.`; `Settings reset.`; `Restart ShareX to apply this change.`; `Restart now`; `Error:` (prefix for preview errors, followed by a space and the message); `ShareX is up to date!`; reset confirmation `Would you like to reset ShareX settings?` / `ShareX - Confirmation`; export/import error boxes `Error while exporting backup:\n{0}` / `Error while importing backup:\n{0}` titled `ShareX - Error`.

### D.3 File picker titles and filters

`Choose ShareX personal folder path`; `Choose screenshots folder path`; `Export ShareX backup` (save, `*.sxb` "ShareX backup" + all files, default ext `sxb`, name `ShareX-<version>-<machine>-backup.sxb`); `Import ShareX backup` (open, `*.sxb` "ShareX backup").
