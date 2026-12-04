# ShareX 22.5 capture windows: 1:1 port spec

Five windows, specified for a Rust/egui rebuild: the screen recording window (shown while recording), Auto capture,
After capture, the Actions toolbar and its editor. Everything comes from the ShareX 22.5 Avalonia source in
`reference/sharex`. Paths below are relative to that folder.

Short names used in citations:

| Short | File |
|---|---|
| `SRW.axaml` / `SRW.cs` | `ShareX.ScreenCaptureLib/Presentation/ScreenRecording/ScreenRecordWindow.axaml` / `.axaml.cs` |
| `RRB` | `ShareX.ScreenCaptureLib/Presentation/ScreenRecording/RecordingRegionBorder.cs` |
| `SRM` | `ShareX/ScreenRecordManager.cs` |
| `ACW.axaml` / `ACW.cs` | `ShareX/Presentation/AutoCapture/AutoCaptureWindow.axaml` / `.axaml.cs` |
| `ACWI` | `ShareX/Presentation/AutoCapture/AutoCaptureWindowIntegration.cs` |
| `AFW.axaml` / `AFW.cs` | `ShareX/Presentation/AfterCapture/AfterCaptureWindow.axaml` / `.axaml.cs` |
| `AFG` | `ShareX/Presentation/AfterCapture/AfterCaptureGoals.cs` |
| `AFWI` | `ShareX/Presentation/AfterCapture/AfterCaptureWindowIntegration.cs` |
| `ATW.axaml` / `ATW.cs` | `ShareX/Presentation/ActionsToolbar/ActionsToolbarWindow.axaml` / `.axaml.cs` |
| `ATWI` | `ShareX/Presentation/ActionsToolbar/ActionsToolbarWindowIntegration.cs` |
| `ATE.axaml` / `ATE.cs` | `ShareX/Presentation/ActionsToolbar/ActionsToolbarEditorWindow.axaml` / `.axaml.cs` |
| `TH` | `ShareX/TaskHelpers.cs` |
| `UM` | `ShareX/UploadManager.cs` |
| `AC` | `ShareX/ApplicationConfig.cs` |
| `MainMenuBuilder.cs` | `ShareX/Presentation/MainWindow/MainMenuBuilder.cs` |
| `WorkerTask.cs` | `ShareX/WorkerTask.cs` |
| `TSet` | `ShareX/TaskSettings.cs` |
| `CS` | `ShareX.Avalonia/Theming/ControlStyles.axaml` |
| `TS` | `ShareX.Avalonia/Theming/ToolStyles.axaml` |
| `ST` | `ShareX.Avalonia/Theming/ShareXTheme.axaml` |

English strings are quoted from `.resx` files and cited by resource key. The recording window uses
`ShareX.ScreenCaptureLib/Localization/Strings.resx`. Auto capture, After capture and the toolbar windows use
`ShareX/Localization/Strings.resx`. Enum names (`AfterCaptureTasks_*`, `AfterUploadTasks_*`, `HotkeyType_*`,
`ImageDestination_*`, `FileDestination_*`) come from `ShareX.HelpersLib/Localization/Strings.resx`; an enum value with
no resource key falls back to its `[Description]` attribute (`ShareX.HelpersLib/Extensions/EnumExtensions.cs:77-88`).
The full `HotkeyType` name list is in `docs/port/application-settings-spec.md:347`.

## 0. Shared conventions

Units, theme brushes, base control styles and tool styles are exactly as in `docs/port/small-windows-spec.md`
section 0 (0.1 to 0.4). Brush names below drop the `ShareX.Brush.` prefix the same way. Every window here sets
`RequestedThemeVariant = ThemeManager.GetCurrentTheme()` once in its constructor and does not follow later theme
changes. Additions used only by these windows:

- **Button class `primary`** (`CS:156-191`): background `ShareX.Brush.Accent` (gradient), border `Accent.Border`, text
  and icons `Accent.Foreground`. Hover fill `SystemAccentColorLight1`, pressed `SystemAccentColorDark1`; both come from
  the accent palette (`ThemeManager.cs:477-480`), `FillStart` moved 10 % towards white or black
  (`AccentPalette.cs:90-93`). Disabled: `Control.Background` at opacity 0.35.
- **Base Button height is a fixed `Height` 40** (`CS:87`), not a min height. A window class that only sets `MinHeight`
  leaves the button 40 tall.
- **`ShareX.Brush.Checkered.Small`** (`ST:101`, `ST:211`): 8x8 tile, Dark #272727 with #2E2E2E 4x4 squares, Light
  #FFFFFF with #EBEBEB. Applied by `Border.checkered-surface` (`CS:459-461`).
- **RadioButton** (`CS:880-893`): Fluent look, except hover outer ring `Accent.Border`, and checked+hover fill
  `ShareX.Brush.Accent` with an `Accent.Foreground` dot.
- **Tray icon images** (`ShareX.HelpersLib/Helpers/TrayIconImage.cs:47-130`): an icon key rendered at sizes 16, 20,
  24, 32, 40, 48 and 64 into one .ico. Default colour is black on a light Windows taskbar, white on a dark one.
  Named colours below are .NET colours: Gold #FFD700, Goldenrod #DAA520, Red #FF0000, DodgerBlue #1E90FF,
  Gray #808080.
- **JSON shapes.** `ApplicationConfig` is written by Newtonsoft with enums as strings
  (`ShareX.HelpersLib/Settings/SettingsBase.cs:206`). `System.Drawing.Rectangle` is written as the string
  `"X, Y, Width, Height"` and `Point` as `"X, Y"`. Source for the shape: LawyerX's own
  `crates/lawyerx/res/sharex-app-defaults.json:171-187` (not ShareX source).
- Every `AppIcons.*` key named in this document, and every key returned by `TH.FindMenuIcon` (`TH:2474-2576`), was
  checked to exist as `ShareX.Icons/Modern/app.<kebab>.svg`.

## 1. Screen recording window (during recording)

Sources: `SRW.axaml`, `SRW.cs`, `RRB`, `SRM`, `ShareX.ScreenCaptureLib/Enums.cs:231-249`, `TSet:408-438`.

This is the frame and control strip shown **while** recording. The setup bar shown before recording
(`ScreenRecorderBarWindow`) is `small-windows-spec.md` section 6.

### 1.1 When it opens and closes

`SRM.StartRecording` (`SRM:99-477`), reached from the recording hotkeys (`TH:161-184`) and the Capture menu items
`Screen recording` / `Screen recording (GIF)` (`MainMenuBuilder.cs:133-136`):

1. Pick the region (start method Region, ActiveWindow, CustomRegion or LastRegion, `SRM:143-175`), clip it to the
   virtual screen, make it even-sized when the encoder needs it, then show the setup bar if
   `ScreenRecordShowBar` (`SRM:177-223`). A cancelled bar ends here.
2. Save the final rectangle to `ApplicationConfig.ScreenRecordRegion` (`SRM:225`). This is what "last region"
   reuses. Later drags of the recording window do not update it.
3. Create the window with that rectangle [px] and set (`SRM:234-252`):
   - `ActivateWindow` = start method is Region. For the other start methods the window shows without taking focus
     (`SRW.cs:111-119`, `SRW.cs:615-618`).
   - `Duration` = `ScreenRecordDuration` if `ScreenRecordFixedDuration`, else 0.
   - `AskConfirmationOnAbort` = `ScreenRecordAskConfirmationOnAbort`.
   - `ShowRecordingTimer` = `ScreenRecordShowTimer`; `ShowRecordingButtonLabels` = `ScreenRecordShowButtonLabels`.
   - `UseInProcessPause` and `ExcludeFromCapture` = `ScreenRecordUseNative` (native recorder).
   - `StopRequested` -> `SRM.StopRecording`; `PauseRequested` / `ResumeRequested` -> native pause / resume (resume
     passes the window's current `RecordingRegion` unless a window handle is being recorded).
4. `Show()`. The recording itself runs on a worker task (`SRM:254-439`).
5. When the worker finishes (stopped, aborted or failed), it closes and disposes the window on the UI thread
   (`SRM:412-420`). Then, if not aborted and the output file exists, the After capture flow runs (section 3,
   `SRM:440-476`).

The window also hides itself during encoding (1.5) and does not come back.

Any close, including the worker's own `Close()` at the end, runs `AbortRecording` unless the status is already
Stopped or Aborted, then disposes the window (`SRW.cs:903-911`). The worker's close can reach this with the status
still Recording (Stop hotkey, fixed duration ended), so the window then reports Aborted. The finished file survives
because the worker decides deletion and the After capture step from its own local `abortRequested`
(`SRM:412-436, 467`), computed before the close. A port must not decide "aborted" from the window status at close
time. A user close (for example Alt+F4 while focused; there is no close button) aborts a running recording.

### 1.2 Window

- Title `ShareX - Screen recording` (`ScreenRecordWindow_Title`). No decorations, not resizable, not in the taskbar,
  topmost, transparent background (`SRW.axaml:13-22`). The XAML size 430 x 180 is replaced at once by the geometry
  code (1.7).
- `WS_EX_TOOLWINDOW` is added before first show and kept whenever Avalonia rewrites the styles, so backdrop tools do
  not paint the transparent area (`SRW.cs:714-727`).
- Native recorder only: `SetWindowDisplayAffinity(hwnd, 0x11)` (WDA_EXCLUDEFROMCAPTURE) so the frame and toolbar are
  not in the video. Failure only logs (`SRW.cs:729-741`).
- One window holds both the region frame and the toolbar. The OS window region is set to the 1 [px] frame ring plus
  the toolbar rectangle, so the recorded area itself is not part of the window and clicks go through to whatever is
  under it (`SRW.cs:743-787`). The region is re-applied on open, again at Loaded priority, and after every geometry
  change while visible.

### 1.3 Layout (`SRW.axaml:90-209`)

A `Canvas` with two children placed by code (1.7):

**Region frame** `RegionBorder` (`RRB`), not hit-testable. Size = region + 1 [px] on each side. Drawn as a rectangle
inset 0.5 with two 1-wide pens, both dash 5 on / 5 off: first ARGB(220,20,20,20) at phase 0, then the accent brush
at phase 5, so dark and coloured dashes alternate (`RRB:34-37, 51-63`). The accent brush is Goldenrod by default and
Red while recording (1.5).

**Toolbar** `Toolbar` Border: width per table below, height 42, padding 0, radius 8, clips, background
`Background.Toolbar`, border 1 `Border` (`SRW.axaml:97-106`). Inside, two grids in the same cell; only one is visible.

Toolbar width (`SRW.cs:55-60, 143-147`). Inner content = timer 112 + four buttons + three 1-dip gaps, plus the 2-dip
border:

| Timer (`ScreenRecordShowTimer`) | Labels (`ScreenRecordShowButtonLabels`) | Button width | Toolbar width [dip] |
|---|---|---|---|
| on | on | 86 | 461 |
| on | off (default) | 40 | 277 |
| off | on | 86 | 349 |
| off | off | 40 | 165 |
| abort confirmation showing | any | | always 461 |

With the defaults (timer on, labels off) the toolbar is 277 wide with icon-only buttons and tooltips.

**`RecorderControls`** grid, columns `112, *` (column 0 becomes 0 when the timer is hidden, `SRW.cs:136-137`):

- Column 0, `TimerDragHandle` Border: background `Background.Panel`, radius 7,0,0,7, cursor SizeAll; hidden when the
  timer is off. Centered horizontal stack, spacing 9:
  - `StatusIndicator`: 8 x 8 circle (radius 4), Goldenrod; same accent as the frame (1.5).
  - `TimerText`: font `Cascadia Mono,Consolas`, 14, Normal, default TextBlock colour `Text.Secondary`. Text is
    `TimeSpan.ToString("mm\:ss\:ff")` (`SRW.cs:509`): **minutes : seconds : hundredths**, no hours; the minutes field
    wraps after 59. At rest it reads `00:00:00`.
- Column 1: horizontal stack, spacing 1 (the 1-dip gaps show the toolbar background as dividers), four buttons.

Button style `recorder-action` (`SRW.axaml:25-76`): width / min width 86 (or 40 when labels are off,
`SRW.cs:166-171`), height 40, margin 0, padding 8,4, border 0, radius 0, content centered. The first button adds
`left-rounded` (radius 7,0,0,7), the last `right-rounded` (radius 0,7,7,0). Colours are the base Button ones
(`Control.Background`, hover `Control.Background.Hover`, disabled opacity 0.35). Content: horizontal stack spacing 7,
icon (`action-icon`: size 15, `Accent.Icon`, vertically centered) and label (13 Normal, `Text`; hidden when labels
are off).

| Button | Initial icon / label | Tooltip | Action |
|---|---|---|---|
| `StartButton` (left-rounded) | `AppIcons.CirclePlay` / `Start` (`ScreenRecordWindow_Start`) | the current label, only when labels are off | Start/Stop (1.4) |
| `PauseButton` | `AppIcons.Pause` / `Pause` (`ScreenRecordWindow_Pause`) | same rule | Pause/Resume (1.4) |
| `RestartButton`, disabled at start | `AppIcons.Reset` / `Restart` (`ScreenRecordWindow_Restart`) | same rule | Restart (1.4) |
| `AbortButton` (right-rounded) | `AppIcons.Close` / `Abort` (`ScreenRecordWindow_Abort`) | same rule | Abort request (1.4) |

Tooltips are refreshed after every state change (`SRW.cs:571-577`).

**`AbortConfirmation`** grid, hidden, columns `*,Auto,Auto`, spacing 1 (`SRW.axaml:188-205`):
- Text `Abort this recording?` (`ScreenRecordWindow_Abort_this_recording`), margin 10,0, SemiBold, vertically centered.
- `Cancel` (`ScreenRecordWindow_Cancel`), `recorder-action`, 86 wide, text only: hides the confirmation.
- `Abort` (`ScreenRecordWindow_Abort`), `recorder-action right-rounded`, 86 wide, text only: aborts.

These two buttons stay 86 wide even when labels are off; the label setting only resizes the four main buttons.

### 1.4 Actions

Statuses (`ScreenCaptureLib/Enums.cs:241-249`): Waiting, Working (recorder starting), Recording, Paused, Stopped,
Aborted. `RecordResetEvent` is a ManualResetEvent the worker waits on during the start delay and while an FFmpeg
recording is paused.

**Start/Stop** (`StartStopRecording`, `SRW.cs:251-272`):
- Working: **aborts** (calls `AbortRecording`), even though the button already reads `Stop`.
- Recording: status Stopped, raise `StopRequested`.
- Paused: status Stopped; native also raises `StopRequested`; set the event.
- Waiting: set the event. This only cuts the start-delay countdown short; with no delay it has no visible effect.

**Pause/Resume** (`PauseResumeRecording`, `SRW.cs:274-301`):
- Recording: status Paused, reset the event. Native: pause the recorder, stop the timer, refresh. FFmpeg: raise
  `StopRequested`, which ends the current segment; the worker later joins the segments with FFmpeg concat
  (`SRM:330-335, 384-392`).
- Paused with the native recorder: resume (the region passed is the window's current `RecordingRegion`), status
  Recording, restart the timers, refresh.
- Anything else (Waiting, Working, Paused with FFmpeg): set the event. In Waiting this cuts the countdown short. With
  FFmpeg in Paused it starts the next segment at the window's current region (`SRM:339`).

**Restart** (`RestartRecording`, `SRW.cs:311-333`), only in Recording or Paused: mark a restart, status Waiting, reset
the stopwatch, end the countdown mode, stop the timers, refresh to the Waiting look; if a recorder is running (Recording,
or Paused with native) raise `StopRequested`; set the event. The worker deletes the partial output and starts over
(`SRM:321-328, 376-379`; native `SRM:567-571`).

**Abort button and tray Abort** (`RequestAbortRecording`, `SRW.cs:579-589`): if `AskConfirmationOnAbort`, show the
confirmation strip, else abort. **`AbortRecording`** (`SRW.cs:303-309`): hide the confirmation, status Aborted,
raise `StopRequested`, set the event. The Abort hotkey and window close call `AbortRecording` directly, with no
confirmation.

Every state change (`UpdateUI`, `SRW.cs:512-569`) hides the confirmation strip first.

**Set event is never reset by the start path.** Only Pause from Recording resets it (`SRW.cs:279`). After Restart, or
after pressing Start/Resume during a countdown, the event stays set, so the next `WaitOne(delay)` returns at once: the
countdown display starts but recording begins immediately and the recording timer replaces it.

### 1.5 States and their look

| Status | Start button | Pause button | Restart | Dot + frame accent | Timer drag / cursor | Tray icon | Tray tooltip |
|---|---|---|---|---|---|---|---|
| after construction (`ChangeState(Waiting)`, `SRW.cs:381-386`) | `Start`, CirclePlay | `Pause`, Pause | disabled | Goldenrod | allowed / SizeAll | VideoOff, Gold | `ShareX - Waiting...`; tray menu all disabled |
| Waiting (from BeforeStart or Restart) | `Start`, CirclePlay | `Resume`, Play | disabled | Goldenrod | allowed / SizeAll | VideoOff, Gold | `ShareX - Click to start recording.` |
| Working | `Stop`, Stop | unchanged (still `Resume`, Play after Waiting) | disabled | Goldenrod | not allowed / unchanged (SizeAll) | Video, Red | `ShareX - Click to stop recording.` |
| Recording | `Stop`, Stop | `Pause`, Pause | enabled | Red, except after a native resume: stays Goldenrod (see below) | not allowed / Arrow (default) | Video, Red | unchanged (`Click to stop recording.`) |
| Paused | `Stop`, Stop | `Resume`, Play | enabled | Goldenrod | allowed / SizeAll | VideoOff, Gold | `ShareX - Click to stop recording.` |
| Encoding (`SRW.cs:405-410`) | window hidden | | | | | FileVideo, theme colour | `ShareX - Encoding...`, then `ShareX - Encoding... N%` |

Strings: `Start` = `ScreenRecordForm_Start`, `Stop` = `ScreenRecordForm_Stop`, `Pause` = `Pause`, `Resume` = `Resume`,
`Waiting...` = `ScreenRecordForm_StartRecording_Waiting___`, `Click to start recording.` =
`ScreenRecordForm_StartRecording_Click_tray_icon_to_start_recording_`, `Click to stop recording.` =
`ScreenRecordForm_StartRecording_Click_tray_icon_to_stop_recording_`, `Encoding...` =
`ScreenRecordForm_StartRecording_Encoding___`. Red is set only by `StartRecordingTimer` (`SRW.cs:362`, via
AfterRecordingStart); Goldenrod by the Working, Waiting and Paused branches of `UpdateUI`. The Recording branch sets
no colour, and the native resume path (`SRW.cs:288-296`) does not call `StartRecordingTimer`, so after a native pause
and resume the dot and frame stay Goldenrod for the rest of the recording. An FFmpeg resume starts a new segment that
goes through AfterRecordingStart and turns Red again.

Who drives the state (`ChangeState`, `SRW.cs:375-413`):
- BeforeStart (worker, before the countdown; native also before `PrepareAsync`): enable the tray menu, refresh with
  status Waiting.
- AfterStart (recorder about to start): status Working.
- AfterRecordingStart (first frames): status Recording, start the recording timer.
- RecordingEnd: stop the timers, refresh.
- Encoding: hide, disable the tray menu. Native sends RecordingEnd then Encoding when encoding progress reports 0
  (`SRM:591-599`); FFmpeg sends Encoding before two-pass encoding (`SRM:405-410`).

### 1.6 Tray icon (`SRW.cs:203-228, 853-901`)

The window owns a second tray icon, separate from the main ShareX tray icon. Hidden until the first
`ChangeState(Waiting)`, removed on dispose.
- Left click: Start/Stop (posted to the UI thread).
- Menu: `Start` / `Pause` / `Restart` / `Abort` (`ScreenRecordForm_Start`, `Pause`, `ScreenRecordWindow_Restart`,
  `ScreenRecordWindow_Abort`), with icons CirclePlay, Pause, Reset, Close drawn white in the Dark theme and black in
  Light. Headers and icons follow the window buttons. Restart is enabled only in Recording or Paused. Abort goes
  through `RequestAbortRecording`, so it may show the confirmation strip in the window.
- Tooltip text is truncated to 63 characters.
- Encoding progress (`SRW.cs:415-452`): a 16 x 16 (system small icon size) image, background RGB(39,39,39), filled
  from the bottom by the percentage in RGB(140,0,36) with a lighter 1-px top line, the number (max 99) in white Arial
  10 centered, corner pixels transparent (`ShareX.HelpersLib/Helpers/Helpers.cs:833-862`). Negative progress shows
  the FileVideo icon.

### 1.7 Geometry and placement (`SRW.cs:604-711`)

Inputs: capture size `capW x capH` [px], recording top-left `(recX, recY)` [px], toolbar width `W` [dip] from the
table in 1.3, toolbar height 42 [dip], border 1 [px], gap 3 [px].

1. `s = max(0.5, scaling)` [no unit]. At construction `s = 1`. On open, the scaling of the screen containing the
   initial window position `(regionX - 1, regionY - 1)` (`SRW.cs:606`). On every later move, the scaling of the screen
   containing the window `Position` (`SRW.cs:628`); geometry is redone only when it differs by more than 0.001. If
   no screen matches: the primary's scaling, else 1 (`SRW.cs:709-712`).
2. `frameW = capW + 2`, `frameH = capH + 2`, `tbW = ceil(W * s)`, `tbH = ceil(42 * s)`, `contentW = max(frameW, tbW)`.
3. `frameOffX = (contentW - frameW) / 2`, `toolbarOffX = (contentW - tbW) / 2` (integer division), offsets inside
   the window [px].
4. Above/below test, using the working area of the screen containing `(recX, recY)` (`SRW.cs:657`) and the frame's
   screen top `frameScreenTop = recY - 1`: `fitsBelow = frameScreenTop + frameH + 3 + tbH <= area.Bottom`,
   `fitsAbove = frameScreenTop - 3 - tbH >= area.Y`. The toolbar goes **above** only if it does not fit below and
   does fit above; otherwise below. No screen found: below.
5. Offsets inside the window [px]. Above: `frameOffY = tbH + 3`, `toolbarOffY = 0`. Below: `frameOffY = 0`,
   `toolbarOffY = frameH + 3`.
6. Window position = `(recX - frameOffX - 1, recY - frameOffY - 1)`; window size = `contentW / s` by
   `frameH / s + 3 / s + 42` [dip]. Frame and toolbar are placed in the canvas at their offsets divided by `s`.

The toolbar is centered on the region horizontally and is never clamped to the screen. For a region that fills the
working area (fits neither above nor below) it lands below, which can be off-screen; the tray icon and hotkeys still
work. After open, `Helpers.EnsureWindowPosition` moves the native window to the exact pixel position if Avalonia
shifted it (`ShareX.HelpersLib/Helpers/Helpers.cs:919-935`).

Geometry is recomputed on open, on a scaling change, when the timer or labels setting changes, and when the abort
confirmation shows or hides (the toolbar widens to 461 and recenters).

### 1.8 Mouse and keyboard

- **Drag** (`SRW.cs:789-843`): left press on the timer area, only in Waiting or Paused, captures the pointer. Moving
  computes the new window position; the move is applied only if the resulting recording rectangle stays fully inside
  the virtual screen bounds (`CaptureHelpers.GetScreenBounds()`); otherwise the drag origin is re-anchored to the
  current pointer and position, so the frame stops at the edge. Release or capture loss ends the drag. AfterStart
  clears the drag flag. `RecordingRegion` is always derived from the window position (`SRW.cs:178-182`), so a drag
  moves what gets recorded. The native recorder rebuilds itself if the region moved during the countdown
  (`SRM:530-536`). With the timer hidden there is no drag handle.
- Buttons are plain Avalonia buttons; no key handlers are defined. Space/Enter on a focused button clicks it
  (framework default).
- **Hotkeys while recording** (`SRM:51-97`): any start-recording hotkey calls Start/Stop on this window. Pause hotkey
  calls Pause/Resume. Abort hotkey calls `AbortRecording` (no confirmation). The Stop hotkey calls `SRM.StopRecording`
  directly (native `RequestStop`, or `RequestAbort` if the window is Aborted or restarting; FFmpeg
  `ScreenRecorder.StopRecording`) and does not change the window status.

### 1.9 Timers (`SRW.cs:200-201, 339-373, 488-510`)

- Refresh timer 50 ms, updates `TimerText` only.
- Countdown (`StartCountdown(ms)`, start delay = `ScreenRecordStartDelay * 1000` when `ScreenRecordStartDelayEnabled`,
  `SRM:305-313`, `SRM:520-526`): shows `delay - elapsed`, floored at 0.
- Recording timer (`StartRecordingTimer`): if a countdown was showing, reset the stopwatch. If `Duration > 0`
  (fixed duration), it counts down from the duration; otherwise it counts up. The stopwatch keeps its value across a
  pause and resume (native, and FFmpeg without a fixed duration). With FFmpeg and a fixed duration, each resumed
  segment resets the countdown display to the full duration.

### 1.10 Settings read

All in `TaskSettings.CaptureSettings` (read only; this window writes nothing there):

| JSON field | Default | Use |
|---|---|---|
| `ScreenRecordUseNative` (`TSet:408`) | true | native vs FFmpeg behaviour (pause mode, capture exclusion) |
| `ScreenRecordShowTimer` (`TSet:431`) | true | timer area |
| `ScreenRecordShowButtonLabels` (`TSet:432`) | false | 86 vs 40 wide buttons, tooltips |
| `ScreenRecordStartDelayEnabled` (`TSet:433`) | false | countdown |
| `ScreenRecordStartDelay` (`TSet:434`) | 3 [s] | countdown length |
| `ScreenRecordFixedDuration` (`TSet:435`) | false | countdown timer while recording |
| `ScreenRecordDuration` (`TSet:436`) | 3 [s] | |
| `ScreenRecordAskConfirmationOnAbort` (`TSet:438`) | false | abort confirmation strip |

Written: `ApplicationConfig.ScreenRecordRegion` (`AC:292`, default `"0, 0, 0, 0"`), once, before the window opens
(`SRM:225`).

## 2. Auto capture window

Sources: `ACW.axaml`, `ACW.cs`, `ACWI`, `TH:151-159, 895-912`, `AC:281-288`.

### 2.1 Opening and closing

Single instance, created on demand by `ACWI` (`ACWI:76-85`); `Closed` clears the reference.
- Hotkey `AutoCapture` and Capture menu `Auto capture...` (`MainMenuBuilder_AutoCapture`, `MainMenuBuilder.cs:138`):
  `Show(taskSettings)` sets the window's task settings, shows it if hidden, restores it from minimized and activates
  it (`ACWI:38-45`, `ACW.cs:92-101`). This also replaces the task settings of a run in progress.
- Hotkey `StartAutoCapture`: if not running, set task settings, show, start (`ACWI:47-58`).
- Hotkey `StopAutoCapture`: if a window exists and is running, stop. It never creates the window (`ACWI:60-69`).

The task settings are a per-run copy (`TH:84`, `TH:897`, `TSet:160-186`), so the edits in 2.4 never reach the saved
defaults. Closing the window stops the run, hides its tray icon and releases it (`ACW.cs:310-317`).

### 2.2 Window (`ACW.axaml:1-13`)

Title `ShareX - Auto capture` (`AutoCaptureWindow_Title`). 460 x 430 [dip], not resizable (so the 420 x 390 min size has
no effect), centered on screen, normal decorations, in the taskbar, not topmost.

### 2.3 Layout top to bottom

Root grid, background `Background.Main`, rows `*,Auto` (`ACW.axaml:24-25`). Content grid margin 14, three auto rows,
row spacing 12 (`ACW.axaml:26`).

**Panel 1, region** (`ACW.axaml:27-64`): `Border.tool-panel` with padding 14. Rows spacing 10.
1. Grid `*,*`, spacing 8: RadioButton `Custom region` (`AutoCaptureWindow_CustomRegion`, checked on open) and
   RadioButton `Fullscreen` (`AutoCaptureWindow_Fullscreen`), group `CaptureRegion`.
2. Grid `*,Auto`, spacing 8:
   - Read-only box: Border, background `Control.Background`, border 1 `Border`, radius 4, padding 9,7. Text
     `RegionText`: Normal weight, ellipsis trimming, vertically centered, default colour `Text.Secondary`. Shows
     `No region selected` (`AutoCaptureWindow_NoRegion`) when the region is empty, else
     `X: {0}, Y: {1}, Width: {2}, Height: {3}` (`AutoCaptureWindow_Region`) in [px].
   - Button `SelectRegionButton`: `AppIcons.Region` + `Select region...` (`AutoCaptureWindow_SelectRegion`),
     spacing 7, base Button look (height 40). Disabled while Fullscreen is chosen.

**Panel 2, timing** (`ACW.axaml:66-88`): `Border.tool-panel`, padding 14. Rows spacing 12.
1. Grid `Auto,120,Auto`, spacing 8: label `Repeat time:` (`AutoCaptureWindow_RepeatTime`); NumericUpDown, width 120,
   min 1, max 86400, increment 0.1, format `0.0`; label `seconds` (`AutoCaptureWindow_Seconds`). Labels use class
   `field-label`: Normal weight, `Text.Secondary`, vertically centered (`ACW.axaml:16-20`).
2. Stack spacing 8: CheckBox `Automatically minimize to tray` (`AutoCaptureWindow_AutoMinimize`), CheckBox
   `Wait until tasks complete` (`AutoCaptureWindow_WaitTasks`).

**Execute button** (`ACW.axaml:90-102`): 240 x 42, centered, disabled until a region exists. Content stack spacing 8:
icon `AppIcons.Play` + `Start` (`AutoCaptureWindow_Start`); while running `AppIcons.Stop` + `Stop`
(`AutoCaptureWindow_Stop`).

**Status bar** (`ACW.axaml:105-130`): Border, background `Background.Panel`, top border 1 `Border`, padding 12,8.
Rows spacing 6:
1. Grid `Auto,*`, spacing 7: icon `AppIcons.Timer`, size 16, `Text.Secondary`; text `Ready` (`AutoCaptureWindow_Ready`),
   Normal, `Text.Secondary`, ellipsis.
2. ProgressBar 0..100, height 4, Fluent look.

### 2.4 Behaviour

- **Load** (`ACW.cs:62-90`): read `AutoCaptureRegion`, `AutoCaptureRepeatTime`, `AutoCaptureMinimizeToTray`,
  `AutoCaptureWaitUpload` into the controls; update the region text and button state. The change handlers ignore
  events until loading ends.
- **Region radios** (`ACW.cs:250-269`): Fullscreen remembers the current region, overwrites
  `AutoCaptureRegion` with the virtual screen bounds, disables Select region. Custom region restores the remembered
  region and enables the button. The radio choice is not saved; the window always opens on Custom region, and if
  Fullscreen was used last time the saved region now holds the full virtual screen bounds.
- **Select region** (`ACW.cs:209-217`): runs the region capture UI (`RegionCaptureTasks.GetRectangleRegionAsync`
  with `CaptureSettings.RegionCaptureOptions`, see `region-capture-spec.md`); on success stores the rectangle in
  `AutoCaptureRegion`. Cancel changes nothing.
- **Inputs** write their settings field on every change (`ACW.cs:271-293`). No explicit config save happens in these
  files.
- **Start** (`ACW.cs:115-132`): running; button to Stop; capture interval timer at 1 s; snapshot
  `delay = (int)(AutoCaptureRepeatTime * 1000)` [ms] and `waitUploads = AutoCaptureWaitUpload`; start both timers; if
  `AutoCaptureMinimizeToTray`, hide to tray at once. Changing the inputs while running affects only the next Start
  (the region is read live, see below).
- **Capture tick** (`ACW.cs:148-165`): if waiting for uploads and `TaskManager.IsBusy`, set the interval to 1 s and
  try again next second. Otherwise restart the stopwatch, set the interval to `delay`, increment the count, capture.
  The first capture comes 1 s after Start, then every `delay`.
- **Capture** (`ACW.cs:167-188`): read `AutoCaptureRegion` now; if empty do nothing (the count was already
  incremented). Capture that rectangle with `TaskHelpers.GetScreenshot(TaskSettings)`. Then on the task settings: remove
  `AnnotateImage` and `OpenInPhotoEditor` from `AfterCaptureJob`; set `GeneralSettings.PlaySoundAfterUpload`,
  `PlaySoundAfterAction` and `ShowToastNotificationAfterTaskCompleted` to false. Run the image task with the quick task
  menu and the After capture window both skipped (`UM:331-386`).
- **Status timer** 250 ms (`ACW.cs:190-207`): `timeLeft = max(0, delay - stopwatch)`;
  `percent = (int)(100 - timeLeft / delay * 100)`; progress = percent clamped 0..100; text
  `Time left: {0} s ({1}%) — Total: {2}` (`AutoCaptureWindow_Status`, the separator is an em dash) with seconds
  formatted `0.0` in the current culture and Total = capture count; icon colour DodgerBlue. Before the first capture the
  stopwatch is not running, so it shows the full delay at 0 %. While waiting for busy tasks it shows 0.0 s at 100 %.
- **Stop** (`ACW.cs:134-146`): not running, timers stopped, stopwatch reset, progress 0, text `Ready`, icon Timer in
  **Gray** (not `Text.Secondary`), button back to Start. The capture count is **not** reset; it counts for the life of
  the window.
- **Tray** (`ACW.cs:72-79, 234-244, 295-308`): own tray icon, `AppIcons.Clock` in the taskbar-theme colour, tooltip
  `ShareX - Auto capture`, hidden by default. Hide to tray = hide window, show the icon. Minimizing the window while
  `AutoCaptureMinimizeToTray` is on also hides it to tray, running or not. Clicking the icon hides it and restores and
  activates the window. No tray menu.
- Keyboard: no handlers beyond framework defaults.

### 2.5 Settings

`ApplicationConfig` (`AC:281-288`), all written live by this window:

| JSON field | Type | Default | Control |
|---|---|---|---|
| `AutoCaptureRegion` | Rectangle [px] | `"0, 0, 0, 0"` (empty) | region radios, Select region |
| `AutoCaptureRepeatTime` | decimal [s] | 60 (written `60.0`) | Repeat time |
| `AutoCaptureMinimizeToTray` | bool | true | first check box |
| `AutoCaptureWaitUpload` | bool | true | second check box |

Task settings read from the run's copy: `CaptureSettings.RegionCaptureOptions` and the capture options used by
`GetScreenshot` (`TH:2578-2590`), plus `AfterCaptureJob` and the general settings it overrides (on the copy only).

## 3. After capture window

Sources: `AFW.axaml`, `AFW.cs`, `AFG`, `AFWI`, `TH:688-706`, `UM:337-386`, `SRM:440-476`, `TSet:55-74`.

### 3.1 When it opens

`TaskHelpers.ShowAfterCaptureWindow` (`TH:688-706`) opens it only if the task's `AfterCaptureJob` has
`ShowAfterCaptureWindow` (flag `1 << 1`, label `Show "After capture" window`, `ShareX/Enums.cs:143`). Otherwise the
caller continues as if accepted with no file name. This flag is off by default (`AfterCaptureJob` default
`CopyImageToClipboard | SaveImageToFile`, `TSet:56`). Callers:
- **Image tasks** (`UM.RunImageTask`, `UM:337-386`): any in-memory image (captures, clipboard image upload, dropped
  bitmaps, tool outputs). If `ShowQuickTaskMenu` is also set, the quick task menu comes first. A valid menu choice
  replaces `AfterCaptureJob` and `AfterUploadJob` with that choice's flags (`UM:353-357`), so this window then opens
  only if the chosen job still has `ShowAfterCaptureWindow`; a null choice keeps the original job. Skipped for Auto capture (`skipAfterCaptureWindow`). Accept starts
  `CreateImageUploaderTask(metadata, taskSettings, fileName)`.
- **Screen recordings** (`SRM:467-470`): after a recording that was not aborted and whose file exists, with
  `metadata = null` and `filePath` = the saved video. Accept renames the file if the typed name differs
  (case-insensitive compare) and keeps the extension, then starts `CreateFileJobTask`. `IsRecording` stays true until
  the window closes, so recording hotkeys do nothing while it is open (`SRM:51-67, 442-465`).

On cancel: image tasks dispose the metadata and nothing runs (`TH:699-702`); a recording stays on disk with no task.

`AFWI` (`AFWI:37-58`) posts to the UI thread, creates the window, hooks `Closed` to report `Result`, calls
`DesktopServices.PlaceOnCursorScreen`, then `Show()` (not modal). If construction throws, it logs and reports
cancelled. Every capture opens its own window.

### 3.2 Window (`AFW.axaml:1-16`)

- Title `ShareX - After capture` (`AfterCaptureWindow_Title`). 1040 x 680 [dip], min 820 x 540, resizable, normal
  decorations, in the taskbar, **topmost**, background `Background.Main`.
- Placement: centered on the screen under the cursor. `PlaceOnCursorScreen` sets CenterScreen and moves the window to
  that screen's working-area origin first (`ShareX.Avalonia/Integration/DesktopServices.cs:80-101`); on non-Windows
  or without a cursor screen it centers on the default screen.
- On open: activate, focus the file name box, select all its text (`AFW.cs:113-118`).

### 3.3 Layout top to bottom

Window styles (`AFW.axaml:18-59`):

| Class | Look |
|---|---|
| `Border.panel-card` | background `Background.Panel`, border 1 `Border`, radius 6 |
| `CheckBox.task-option` | Normal weight, min height 28, margin 2,0, padding 7,1, content vertically centered |
| `Button.compact` | min height 32, min width 96, padding 14,5. Height stays 40 from the base style |
| `Button.icon-button` | 32 x 32, min 32 x 32, padding 0 |
| `TextBlock.section-title` | SemiBold, `Accent.Text`, font 13 |
| `TextBlock.section-caption` | Normal, wraps, `Text.Secondary` |
| `RadioButton.goal-option` | margin 2,3, padding 7,1, stretch, content top-aligned |

Root grid rows `Auto,*`.

**Header** (`AFW.axaml:62-84`): Border, background `Background.Toolbar`, padding 18,12. Grid `Auto,*`, spacing 10:
- 40 x 40 Border, radius 6, background `Background.Panel`, with `AppIcons.Image` size 20 in `Accent.Icon`, centered.
- Stack, spacing 2, vertically centered: `After capture` (`AfterCaptureWindow_Heading`) 19 SemiBold `Accent.Text`;
  `Review the captured content and choose what happens next.` (`AfterCaptureWindow_Subtitle`) in `Text.Secondary`
  (SemiBold from the base TextBlock style).

**Body** (`AFW.axaml:86-245`): grid columns `390,*`, spacing 14, margin 18,14,18,18.

Left column, rows `*,Auto,Auto`, spacing 10:

1. `panel-card` with padding 4 holding a ScrollViewer (vertical auto, horizontal off) and a stack, spacing 12, margin
   8,6:
   1. Stack spacing 2: `What do you want on the clipboard?` (`AfterCaptureWindow_GoalHeading`, section-title);
      `Required steps follow from your goal. Add any extras you want.` (`AfterCaptureWindow_GoalDescription`,
      section-caption).
   2. Goal radios (3.4), one per available goal, group `AfterCaptureGoal`. Content stack spacing 1: label SemiBold,
      description section-caption.
   3. `RequiredPanel`, spacing 2: `Required for this goal` (`AfterCaptureWindow_RequiredHeading`), then one
      `task-option` CheckBox per required task, checked and disabled. Hidden when the list is empty.
   4. `DestinationPanel`, spacing 4: `Destinations` (`AfterCaptureWindow_Destinations`) and a stretched ComboBox of
      destination labels (3.5). Visible only for the Copy URL goal.
   5. Stack spacing 2: `Also` (`AfterCaptureWindow_AlsoHeading`), then one `task-option` CheckBox per extra (3.4),
      each hidden when not offered for the goal.
   6. `AfterUploadPanel`, spacing 2: `After upload` (`AfterCaptureWindow_AfterUpload`), then one `task-option`
      CheckBox per after-upload extra. Visible only for Copy URL.
2. File name, rows spacing 4: `File name` (`AfterCaptureWindow_FileName`, SemiBold); TextBox `FileNameTextBox`, min
   height 32 (the local value overrides the base 40), padding 8,5.
3. Buttons, grid `Auto,*,Auto,Auto`, spacing 7:
   - Col 0, `CopyButton`, `compact icon-button` (32 x 32): `AppIcons.Copy` size 15, tooltip `Copy image`
     (`AfterCaptureWindow_CopyImage`). Enabled only when the task has an in-memory image, so disabled for recordings.
   - Col 2, `Continue` (`AfterCaptureWindow_Continue`), `compact primary`, default button (Enter).
   - Col 3, `Cancel` (`AfterCaptureWindow_Cancel`), `compact`, cancel button (Escape).

Right column, `PreviewSurface` (`AFW.axaml:202-244`): Border with classes `panel-card checkered-surface`, hand cursor,
clips. Both classes set Background; see section 6. Grid of three layers:
- `PreviewImage`, margin 10, uniform stretch. Context menu with one item `Copy preview image`
  (`AfterCaptureWindow_CopyPreviewImage`), which copies the source image to the clipboard.
- `EmptyPreview`, centered stack spacing 8: `AppIcons.FileVideo` size 48 at opacity 0.45; text max width 360,
  centered, wrapping, `Text.Secondary`.
- `ImageSizeBadge`, bottom right, margin 8, padding 7,3, radius 4, background #CC202020: text white 12, `W × H` in
  [px] (`AFW.cs:131`, multiplication sign U+00D7 with spaces).

Preview source (`AFW.cs:89-142`): with a file path, the file name without extension goes in the box, and if
`FileHelpers.IsImageFile(path)` the file is decoded as the preview. Without a path, the preview is the task's
in-memory image and the box gets `TaskHelpers.GetFileName(taskSettings, null, metadata)` (name pattern, no extension;
this advances `NameParserAutoIncrementNumber`, `TH:603-643`). With a preview: image and badge visible, empty state
hidden. Without: the empty state shows the file name with extension, or `No image preview available`
(`AfterCaptureWindow_NoPreview`) when there is no path.

Left click on the preview surface opens the source image in the image viewer (`ImageViewerWindowIntegration.ShowImage`)
when there is one (`AFW.cs:295-303`). The hand cursor shows even when there is nothing to open.

### 3.4 Goals, required tasks and extras (`AFG`, `AFW.cs:70-111, 144-192`)

Available goals, in this order (`AFG:62-81`):

| Goal | Label / description key | Shown when |
|---|---|---|
| CopyImage | `Copy image` / `Puts the picture on the clipboard.` (`AfterCaptureWindow_GoalCopyImage[Description]`) | the task has an in-memory image |
| CopyFile | `Copy file` / `Puts the saved file on the clipboard.` | always |
| CopyFilePath | `Copy file path` / `Copies the path of the saved file.` | always |
| CopyFolderPath | `Copy folder path` / `Copies the folder of the saved file.` | always |
| CopyUrl | `Copy URL` / `Uploads it, then copies the link.` | upload allowed: not `SystemOptions.DisableUpload`, not `ApplicationConfig.DisableUpload`, and at least one destination (3.5) |

Initial goal (`AFG:84-97`), first match on the saved `AfterCaptureJob`: UploadImageToHost -> CopyUrl;
CopyFileToClipboard -> CopyFile; CopyFilePathToClipboard -> CopyFilePath; CopyFolderPathToClipboard -> CopyFolderPath;
CopyImageToClipboard -> CopyImage; else None. A goal that is not available becomes None, which means no radio is
checked. Checking a radio sets the goal and refreshes the panels.

Required tasks (`AFG:103-133`), shown as disabled checked boxes:
- CopyFile, CopyFilePath, CopyFolderPath, when the file is not already saved (not a recording): `Save image to file`.
- Then the goal's own task: CopyImage `Copy image to clipboard`; CopyFile `Copy file to clipboard`; CopyFilePath
  `Copy file path to clipboard`; CopyFolderPath `Copy folder path to clipboard`; CopyUrl `Upload image to host` and
  `Copy URL to clipboard`.

Extras list (`AFW.cs:169-184`): every `AfterCaptureTasks` value in enum order except None, ShowQuickTaskMenu,
ShowAfterCaptureWindow and the goal tasks (CopyImageToClipboard, CopyFileToClipboard, CopyFilePathToClipboard,
CopyFolderPathToClipboard, UploadImageToHost). Initial check = the flag is in the saved `AfterCaptureJob`.

| Extra | Label | Offered when (`AFG:136-157`) |
|---|---|---|
| BeautifyImage | `Beautify image` | not a recording |
| AddImageEffects | `Add image effects` | not a recording |
| AnnotateImage | `Open in image editor` | not a recording |
| OpenInPhotoEditor | `Open in photo editor` | not a recording |
| PinToScreen | `Pin to screen` | not a recording |
| SendImageToPrinter | `Print image` | not a recording |
| SaveImageToFile | `Save image to file` | not a recording, and goal is not CopyFile / CopyFilePath / CopyFolderPath |
| SaveImageToFileWithDialog | `Save image to file as...` | not a recording |
| SaveThumbnailImageToFile | `Save thumbnail image to file` | not a recording |
| PerformActions | `Perform actions` | always |
| ShowInExplorer | `Show file in explorer` | always |
| AnalyzeImage | `Analyze image` | always |
| ScanQRCode | `Scan QR code` | always |
| DoOCR | `Recognize text (OCR)` | always |
| ShowBeforeUploadWindow | `Show "Before upload" window` | goal is CopyUrl |
| DeleteFile | `Delete file locally` | goal is not CopyFile / CopyFilePath / CopyFolderPath |

After-upload extras (`AFW.cs:186-192`): every `AfterUploadTasks` value except None and CopyURLToClipboard, in enum
order: `Show "After upload" window`, `Shorten URL`, `Share URL`, `Open URL`, `Show QR code window`. Initial check =
flag in the saved `AfterUploadJob`.

### 3.5 Destinations (`AFW.cs:194-252`)

Combo items, in this order:
1. Each `ImageDestination` except FileUploader, in enum order (Imgur, ImageShack, Flickr, Photobucket, Chevereto,
   vgy.me, Custom image uploader), kept only if `UploadersConfigValidator.Validate` says it is configured. Label = the
   enum's description. For CustomImageUploader, when a custom uploader is selected the label is `Custom [{0}]`
   (`AfterCaptureWindow_CustomUploader`) with the uploader's name (or host name, or `Name`). The index is
   `UploadersConfig.CustomImageUploaderSelected`, or, when `OverrideCustomUploader`, `TaskSettings.CustomUploaderIndex`
   if it is a valid list index and 0 otherwise (`BetweenOrDefault`, `ShareX.HelpersLib/Extensions/NumberExtensions.cs:55-58`).
   An invalid index falls back to the plain enum label.
2. Each configured `FileDestination` in enum order (`ShareX.UploadersLib/Enums.cs`): Dropbox, FTP, OneDrive, Google
   Drive, puush, Box, MEGA, Amazon S3, Google Cloud Storage, Azure Storage, Backblaze B2, ownCloud / Nextcloud, Immich,
   MediaFire, Pushbullet, SendSpace, Hostr, Lambda, img.fish, Pomf, Uguu, Seafile, Streamable, s-ul, LobFile,
   transfer.sh, Plik, YouTube, `Shared folder`, `Email`, `Custom file uploader`. Same custom-uploader labelling, with
   `CustomFileUploaderSelected`.

Preselected: the item matching `ImageDestination` (or `FileUploader` + `ImageFileDestination` for file items). If none
matches, the combo starts empty.

### 3.6 Buttons and results

- **Continue** (`AFW.cs:254-279`): collect checked extras and checked after-upload extras; keep
  `CopyURLToClipboard` from the saved `AfterUploadJob`. `AFG.Resolve` (`AFG:160-187`) keeps only extras offered for
  the goal (hidden but checked boxes are dropped) and adds the required tasks. Write `AfterCaptureJob` and
  `AfterUploadJob`. For CopyUrl, apply the selected destination: an image item sets `ImageDestination`; a file item sets
  `ImageDestination = FileUploader` and `ImageFileDestination` to that file destination. Result accepted with the file name text (empty string when blank).
  Note that ShowQuickTaskMenu and ShowAfterCaptureWindow are not in the resolved job.
- **Copy image** (`AFW.cs:281-285`): `AfterCaptureJob = CopyImageToClipboard` only (no save, no upload), accept.
- **Cancel**, Escape, or the title-bar close: result `(false, null)` (`AFW.cs:293`).
- An empty file name falls back to the generated name for images (`WorkerTask.cs:140-146`) and means no rename for
  recordings.

All writes go to the `TaskSettings` object of this run, which is a copy (`TSet:160-186`); nothing is saved to disk.

Keyboard: Enter = Continue, Escape = Cancel (button `IsDefault` / `IsCancel`). No other handlers.

### 3.7 Settings fields

`TaskSettings` (per-run copy, read and written):

| JSON field | Default | Use |
|---|---|---|
| `AfterCaptureJob` (`TSet:56`) | `CopyImageToClipboard, SaveImageToFile` | opens the window (flag), initial goal and extras; written on accept |
| `AfterUploadJob` (`TSet:59`) | `CopyURLToClipboard` | initial upload extras; written on Continue |
| `ImageDestination` (`TSet:62`) | `Imgur` | preselect; written for Copy URL |
| `ImageFileDestination` (`TSet:63`) | `Dropbox` | preselect; written for Copy URL with a file destination |
| `OverrideCustomUploader` / `CustomUploaderIndex` (`TSet:73-74`) | false / 0 | custom uploader label |
| `UploadSettings.NameFormatPattern*`, `AdvancedSettings.NamePattern*` | | initial file name via `GetFileName` |

Read only: `ApplicationConfig.DisableUpload` (default false, `AC:239`), `SystemOptions.DisableUpload`
(`ShareX/SystemOptions.cs:37-44`), `UploadersConfig` (validation and custom uploader names).

## 4. Actions toolbar

Sources: `ATW.axaml`, `ATW.cs`, `ATWI`, `TH:416-417, 2474-2576, 2808-2816`, `ShareX/Program.cs:158-161`, `AC:296-309`.

### 4.1 Opening and closing

Single instance (`ATWI`).
- `Show()` (`ATWI:36-53`): create and show if missing, then activate. Called by `TaskHelpers.OpenActionsToolbar`,
  which runs at startup when `ActionsToolbarRunAtStartup` (`Program.cs:158-161`).
- `Toggle()` (`ATWI:55-75`): create, show and activate if missing, else close. Called by hotkey
  `ToggleActionsToolbar` (`TH:416-417`) and the main and tray menu item `Actions toolbar`
  (`MainMenuBuilder_ActionsToolbar`, `MainMenuBuilder.cs:114`).
- On close: clear the instance and save `ApplicationConfig` (`ATWI:43-47`).

### 4.2 Window (`ATW.axaml:1-23`, `ATW.cs:51-70`)

Title `ShareX - Actions toolbar` (`ActionsToolbarWindow_Title`, not visible). No decorations, not resizable, not in the
taskbar, sizes to content, background `Background.Toolbar`, accepts drops, manual position. Topmost =
`ActionsToolbarStayTopMost`. It activates on open.

### 4.3 Layout (`ATW.axaml:62-101`)

`ToolbarFrame` Border: padding 2, background `Background.Toolbar`, border 1 `Border`, radius 5. The window
background is the same colour, so the area outside the rounded corners is filled, not transparent. Inside, a grid
with the item row and the drop overlay in one cell.

Item row: horizontal StackPanel, spacing 2.
1. `TitleHandle` Border (class `toolbar-title`): height 34, padding 8,0, radius 4, transparent, hover
   `Control.Background.Hover`. Text `ShareX` (literal), 13 SemiBold, default colour `Text.Secondary`, not
   hit-testable, vertically centered. Cursor SizeAll, or Arrow when the position is locked (`ATW.cs:243-248`).
   Tooltip `Drag to move; right-click for menu` (`ActionsToolbarWindow_Tip`), placed above, vertical offset -4, show
   delay 400 ms, between-show delay 100 ms. Its context menu is 4.5.
2. One entry per `ActionsToolbarList` item, in order (`ATW.cs:72-119`):
   - `None`: a separator Border, 1 x 22, margin 3,0, vertically centered, background `Border`.
   - Any other action: Button class `toolbar-action`: 34 x 34, padding 0, radius 4, transparent background and border,
     border 0; hover `Control.Background.Hover`; pressed `Control.Background` (`ATW.axaml:26-50`). Content: icon
     `TH.FindMenuIcon(action)` (`TH:2474-2576`), size 17, `Accent.Icon` (follows accent changes), not hit-testable.
     Tooltip: the action's localized name (`HotkeyType_*`), same placement and delays as the title.

Size: height = 34 + 2 x 2 padding + 2 x 1 border = 40 [dip]. Width = 6 + title width + per item (2 spacing + 34
button, or 2 + 7 separator).

Default list (`AC:298-299`): Capture region, Capture entire screen, Start/Stop screen recording, separator, Upload
file, Upload from clipboard with content viewer.

**Drop overlay** `DropOverlay` (`ATW.axaml:84-99`): hidden; covers the frame interior; background
`Overlay.Modal` (#80000000), radius 4. Centered stack spacing 7: `AppIcons.Upload` size 16 in `Accent.Icon` and
`Drop to upload` (`ActionsToolbarWindow_DropToUpload`), Normal weight.

### 4.4 Mouse, drop and keyboard

- **Action button click** (`ATW.cs:121-145`): if `ActionsToolbarStayTopMost`, drop topmost while the job runs; await
  `TaskHelpers.ExecuteJob(action)` with the default task settings (`TH:68-71`); then set topmost back to the current
  setting unless the window is closing.
- **Title** (`ATW.cs:228-241`): left press starts an OS window move (`BeginMoveDrag`) unless the position is locked;
  middle press closes the toolbar; right click opens the context menu.
- **Drag and drop** (`ATW.cs:322-348`): on drag enter and drag over, accept (Copy) when the data has files or
  non-empty text, and show the overlay; otherwise effect None and no overlay. Drag leave hides the overlay. Drop hides
  it and calls `UploadManager.DragDropUpload` with default task settings (`UM:271-287`): local files are uploaded,
  else a bitmap runs as an image task, else text is uploaded as text.
- Keyboard: none.

### 4.5 Context menu (`ATW.cs:147-206`)

Arrow cursor. Items in order:
1. `Close` (`ActionsToolbarWindow_Close`): close the toolbar.
2. Separator.
3. `Lock position` (`ActionsToolbarWindow_LockPosition`), check item = `ActionsToolbarLockPosition`. Toggles the
   setting, updates the title cursor, saves the config.
4. `Stay on top` (`ActionsToolbarWindow_StayOnTop`), check item = `ActionsToolbarStayTopMost`. Toggles the setting,
   applies Topmost at once, saves.
5. `Open at ShareX startup` (`ActionsToolbarWindow_OpenAtStartup`), check item = `ActionsToolbarRunAtStartup`.
   Toggles, saves.
6. Separator.
7. `Edit...` (`ActionsToolbarWindow_Edit`): turn topmost off, open the editor (section 5) as a modal dialog owned by
   the toolbar, and after it closes restore topmost to the value from before and rebuild the toolbar
   (`ATW.cs:208-226`).

The check states are read when the menu is built (window creation) and toggled by the menu itself.

### 4.6 Placement (`ATW.cs:250-320`)

- **On open**: if `ActionsToolbarPosition` is not `0, 0` and lies inside the working area of any screen, use it.
  Otherwise put the toolbar in the bottom-right corner of the working area of the screen under the cursor (else the
  primary): `x = area.Right - width_px`, `y = area.Bottom - height_px`, size = client size x that screen's scaling.
  A toolbar saved at exactly 0,0 counts as unsaved.
- Then clamp and save, and activate.
- **Clamp and save** runs after every position change (once open) and after every toolbar rebuild (at Loaded
  priority): on the screen containing the position (else primary), clamp x to `[area.X, max(area.X, area.Right -
  width_px)]` and y likewise, move the window if needed, and store the clamped point in `ActionsToolbarPosition`
  (memory only; disk saves happen on close and on the menu and editor actions).

### 4.7 Settings fields (`AC:296-309`)

| JSON field | Default | Read / written by |
|---|---|---|
| `ActionsToolbarList` | `["RectangleRegion", "PrintScreen", "ScreenRecorder", "None", "FileUpload", "ClipboardUploadWithContentViewer"]` | toolbar items; editor edits it in place. A null list is replaced with `[]` (`ATW.cs:56`, `ATE.cs:59`) |
| `ActionsToolbarRunAtStartup` | false | menu item 5; `Program.cs:158` |
| `ActionsToolbarPosition` | `"0, 0"` (empty) | placement 4.6 |
| `ActionsToolbarLockPosition` | false | menu item 3, title drag and cursor |
| `ActionsToolbarStayTopMost` | true | Topmost, menu item 4, click and editor handling |

## 5. Actions toolbar editor

Sources: `ATE.axaml`, `ATE.cs`.

### 5.1 Window (`ATE.axaml:12-19`, `ATE.cs:53-70`)

- Opened only from the toolbar's `Edit...` item, as a modal dialog owned by the toolbar (`ATW.cs:215-216`). Closed by
  its Close button, Escape or the title bar.
- Title `ShareX - Edit actions toolbar` (`ActionsToolbarEditorWindow_Title`). 620 x 570 [dip], min 520 x 430,
  resizable, normal decorations, centered on the owner, background `Background.Main`. Not topmost; the toolbar drops
  its own topmost while the editor is open. Activates on open.

### 5.2 Layout (`ATE.axaml:70-156`)

Window styles (`ATE.axaml:21-67`): `Button.compact` height 34, padding 9,4; `Button.square` 34 x 34, padding 0;
`TextBlock.hint` 12 Normal `Text.Secondary`, wraps.

Grid, background `Background.Main`, margin 12,0,12,12, rows `Auto,*,Auto`, spacing 8.

**Row 0, toolbar**: `Border.tool-panel.docked-top-toolbar` (flush with the window top, padding 8, child grid column
spacing 6, see `small-windows-spec.md` 0.4). Columns `Auto x4, *`:

| Col | Control | Content | Tooltip | Enabled |
|---|---|---|---|---|
| 0 | `AddButton`, compact | `AppIcons.Plus` + `Add...` (`ActionsToolbarEditorWindow_Add`), spacing 7 | | always |
| 1 | `RemoveButton`, compact | `AppIcons.Trash` + `Remove` (`ActionsToolbarEditorWindow_Remove`), spacing 7 | | an item is selected |
| 2 | `MoveUpButton`, square | `AppIcons.ChevronUp`, size 16 | `Move up` (`ActionsToolbarEditorWindow_MoveUp`) | selected index > 0 |
| 3 | `MoveDownButton`, square | `AppIcons.ChevronDown`, size 16 | `Move down` (`ActionsToolbarEditorWindow_MoveDown`) | selected and not last |

**Row 1, list** `ActionList`: ListBox classes `action-list neutral-selection` (no accent selection fill), background
`Background.Main`, border 1 `Border`. Items: padding 2, margin 0, no min height, stretched, transparent; the item's own
selected and hover fills are cleared. The row Border (`action-row`: min height 36, padding 8,4, radius 4,
transparent) turns `Control.Background.Hover` when its item is selected or hovered.
- Action row: grid `24,*`, spacing 7: icon `FindMenuIcon(action)` size 16 in `Accent.Icon`, vertically centered;
  the action name (`HotkeyType_*`), Normal weight, ellipsis.
- Separator row (`None`): grid `*,Auto,*`, spacing 10, vertically centered: 1-dip line in `Border`, `Separator`
  (`ActionsToolbarEditorWindow_Separator`, class hint), 1-dip line.

**Row 2**: grid `*,Auto`, spacing 10. Col 1: Button 88 x 34 `Close` (`ActionsToolbarEditorWindow_Close`), closes the
editor.

### 5.3 Behaviour (`ATE.cs:72-209`)

- On open: one list item per `ActionsToolbarList` entry; the first is selected; button states updated.
- **Add...**: opens a context menu below the button, left edges aligned. Built from every `HotkeyType` value in enum
  order (`ATE.cs:79-120`):
  - `None` has no category, so it is a root item `Separator` with icon `AppIcons.CircleDashed`.
  - The rest go into category submenus, created in first-seen order: `Upload`, `Screen capture`, `Screen record`,
    `Tools`, `Other` (`HotkeyType_Category_*`). `AnimatedGifTrimmer` is declared last but belongs to Tools, so it is
    the last Tools item.
  - Each item: header = action name, icon `FindMenuIcon(action)` at size 15, width 18. Category headers have no icon.
  - Clicking an item appends the action at the **end** of the list (not after the selection), selects it, and
    applies (below). Duplicates are allowed.
- **Remove** (also the Delete key): remove the selected index; select the item now at that index, or the new last
  item, or nothing when empty.
- **Move up / Move down**: swap with the neighbour, keep it selected. No-op at the ends.
- **Apply after every change** (`NotifyChanged`): rebuild the toolbar at once, save `ApplicationConfig`, update the
  button states. Edits go straight into `ActionsToolbarList`; there is no cancel.
- **Keyboard** (window `KeyDown`, `ATE.cs:197-209`): Escape closes; Delete removes the selected item. Arrow keys move
  the list selection (framework default).

## 6. Not resolved

- **After capture preview background.** `PreviewSurface` has both `panel-card` (window style, Background
  `Background.Panel`) and `checkered-surface` (app style, `Checkered.Small`). Under Avalonia's style ordering the
  window style should win, giving a plain panel background, but this was not checked at runtime.
- **Recorder Stop hotkey.** It bypasses the window (1.8). With FFmpeg while Paused, the worker waits on
  `RecordResetEvent.WaitOne()` with no timeout and the stop hotkey does not set it; whether the recording can then
  only end through the window, tray or abort was not traced into `ScreenRecorder`.
- **Recorder close by Alt+F4.** The window has no decorations; Avalonia's default Alt+F4 handling on a
  `WS_EX_TOOLWINDOW` window with a custom region was not verified.
- **Recorder toolbar off-screen.** Confirmed from the maths (1.7) for regions that fill the working area; whether
  ShareX expects that was not checked against issues or comments.
- RadioButton text weight and colour (Auto capture, After capture goal radios use explicit SemiBold labels; the Auto
  capture radios take a string content): the base TextBlock style probably applies (SemiBold, `Text.Secondary`), not
  verified.
- `TaskManager.IsBusy` (Auto capture wait), `FileHelpers.IsImageFile` (which recordings get a preview, for example a
  GIF) and `SkiaImageHelpers.LoadImage` on an animated GIF were not read.
- When `ApplicationConfig` is saved after Auto capture changes: the window never saves explicitly; the app-level save
  points were not traced.
- `ActionsToolbarWindow.RestorePosition` uses `ClientSize` inside `Opened`; whether layout has already sized the
  window at that point (so the bottom-right placement is exact) is Avalonia behaviour, not verified.
- Separate specs: the setup bar (`small-windows-spec.md` 6), region selection (`region-capture-spec.md`), the native
  recorder and FFmpeg `ScreenRecorder`, the quick task menu, the image viewer, `UploadersConfigValidator` per service,
  and what each `HotkeyType` job does (`TH:78-420`).
- Fluent default looks (ProgressBar, ToolTip, ComboBox dropdown, NumericUpDown spinner, ScrollViewer) need egui
  equivalents, as in `small-windows-spec.md` 7.
