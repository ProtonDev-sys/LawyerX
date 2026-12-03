# ShareX 22.5 video tools: 1:1 port spec

Seven windows, specified for the Rust/egui rebuild: Video converter, Video thumbnailer, Screen recording options
(FFmpegOptionsWindow), Animated GIF maker, Animated GIF trimmer, Video player and Video trimmer. Everything comes from
the ShareX 22.5 Avalonia source in `reference/sharex`; paths below are relative to that folder.

Short names used in citations:

| Short | File |
|---|---|
| `VCW.axaml` / `VCW.cs` | `ShareX.Tools/Tools/VideoConverter/VideoConverterWindow.axaml` / `.axaml.cs` |
| `VCVM` / `VCO` / `VCC` | `.../VideoConverter/VideoConverterViewModel.cs` / `VideoConverterOptions.cs` / `VideoConverterContracts.cs` |
| `VTHW.axaml` / `VTHW.cs` | `ShareX.Tools/Tools/VideoThumbnailer/VideoThumbnailerWindow.axaml` / `.axaml.cs` |
| `VTHVM` / `VTH` / `VTHO` | `.../VideoThumbnailer/VideoThumbnailerViewModel.cs` / `VideoThumbnailer.cs` / `VideoThumbnailOptions.cs` |
| `FOW.axaml` / `FOW.cs` | `ShareX.ScreenCaptureLib/Presentation/FFmpegOptions/FFmpegOptionsWindow.axaml` / `.axaml.cs` |
| `FO` / `SRO` | `ShareX.ScreenCaptureLib/ScreenRecording/FFmpegOptions.cs` / `ScreenRecordingOptions.cs` |
| `SCE` | `ShareX.ScreenCaptureLib/Enums.cs` |
| `GMW.axaml` / `GMW.cs` / `GMVM` / `GMS` | `ShareX.Tools/Tools/AnimatedGifMaker/AnimatedGifMaker{Window.axaml,Window.axaml.cs,ViewModel.cs,Service.cs}` |
| `AGC` | `ShareX.HelpersLib/GIF/AnimatedGifCreator.cs` |
| `GTW.axaml` / `GTW.cs` / `GTVM` / `GTS` / `GTT` / `GTC` / `GLT` | `ShareX.Tools/Tools/AnimatedGifTrimmer/AnimatedGifTrimmer{Window.axaml,Window.axaml.cs,ViewModel.cs,Service.cs,Timeline.cs,CropOverlay.cs}`, `GifLosslessTrimmer.cs` |
| `VPW.axaml` / `VPW.cs` / `VPVM` | `ShareX.Tools/Tools/VideoPlayer/VideoPlayer{Window.axaml,Window.axaml.cs,ViewModel.cs}` |
| `VTW.axaml` / `VTW.cs` / `VTVM` / `VTS` / `VTT` | `ShareX.Tools/Tools/VideoTrimmer/VideoTrimmer{Window.axaml,Window.axaml.cs,ViewModel.cs,Service.cs,Timeline.cs}` |
| `WMP` | `ShareX.Tools/Controls/Media/WindowsMediaPlayer.cs` (and `WindowsVideoPresenter.cs`, `WindowsVideoOnlySource.cs`) |
| `FCM` | `ShareX.HelpersLib/Media/FFmpegCLIManager.cs` |
| `TH` | `ShareX/TaskHelpers.cs` |
| `TI` | `ShareX.Tools/Integration/ToolsIntegration.cs` |
| `MMB` | `ShareX/Presentation/MainWindow/MainMenuBuilder.cs` |

English strings are quoted from `ShareX.Tools/Localization/Strings.resx` (tools) and
`ShareX.ScreenCaptureLib/Localization/Strings.resx` (FFmpeg options), cited by resource key.

## 0. Shared conventions

Units, theme colours, base control styles and the tool styles (`tool-panel`, `section-heading`, `row-label`,
`path-text`) are as `docs/port/small-windows-spec.md` section 0 describes. In short: the default TextBlock is 13
SemiBold `Text.Secondary`; Button height 40, padding 10,6, radius 4, Normal text; TextBox/ComboBox/NumericUpDown min
height 40; `tool-panel` = panel fill, 1 px border, radius 4, padding 12; `section-heading` 15 SemiBold `Text`;
`row-label` Normal `Text.Secondary`; `path-text` Normal, `Text.Secondary`, ellipsis.

Controls these windows add that the earlier ports did not have:

- **ToggleSwitch** (Fluent, no On/Off text, `CS:895-932`): track 40x20, radius 10. Off: 1 px `Text` border, knob 10
  dia, `Text` colour, left. On: accent fill, knob 10 dia `Accent.Foreground`, right. Hover knob 12. Rows that hold a
  switch are `Grid ColumnDefinitions="*,Auto" MinHeight="30"`: label left (Normal), switch right.
- **Slider** (Fluent + `CS:827-839`): 32 high, track 4 high radius 2: filled part `Accent.Border`, rest
  `Control.Background.Disabled`-like Fluent grey; thumb 20 dia `Accent.Border` with a 4 px ring of
  `Control.Background` (3 on hover).
- **ProgressBar** (Fluent default, not restyled): track `Control.Background`-ish grey, value in accent, radius = h/2;
  indeterminate = a moving accent segment. Heights are set per window (4, 5 or 6).
- **RadioButton** (Fluent + `CS:879-893`): 20 dia ring, checked = accent fill with a `Accent.Foreground` dot.

### 0.1 How ShareX opens these windows

- Every window is a new, independent window per call (`TI:192-275`: `Dispatcher.UIThread.Post(() => factory().Show())`),
  centred on screen (FFmpeg options: centred on its owner, modal to Task settings). LawyerX keeps one window per tool
  and raises it when it is already open (as its other ports do).
- Hotkey tasks (`TH:312-330`): `VideoConverter` (with the hotkey's file path when one exists), `VideoTrimmer`,
  `VideoThumbnailer`, `AnimatedGifTrimmer`. The Video player and the Animated GIF maker have no hotkey task; they open
  from the main menu's Tools > Video group only (`MMB:292-297`, order: Animated GIF maker..., Animated GIF trimmer...,
  Video converter..., Video player..., Video thumbnailer..., Video trimmer...).
- The task's settings are the hotkey's task settings, else the defaults. `ToolsSettingsReference` is the default
  task's ToolsSettings when `UseDefaultToolsSettings` is on (`ShareX/TaskSettings.cs:126-136`).
- **FFmpeg check** (`TH:2378-2399`, `CheckFFmpeg`): before opening the Video converter and the Video thumbnailer, and
  before a Video trimmer export, ShareX checks that `FFmpegOptions.FFmpegPath` exists; if not it shows a message box
  `FFmpeg is missing` / `FFmpeg does not exist at the following path:\r\n{path}` and does nothing.
- `FFmpegOptions.FFmpegPath` (`FO:69-80`): `CLIPath` (made absolute) when `OverrideCLIPath` and the path is not empty,
  else `ffmpeg.exe` next to `ShareX.exe`.

### 0.2 LawyerX engine choices

ShareX drives `ffmpeg.exe` for the converter, the thumbnailer and the trimmer's export, Windows Media Foundation's
media engine for playback (player and trimmer preview), and its own code for GIFs. LawyerX does the same per tool:

| Tool | Engine in LawyerX | Notes |
|---|---|---|
| Video converter | ffmpeg.exe, same arguments as ShareX | progress from ffmpeg's `time=` lines |
| Video thumbnailer | ffmpeg.exe for the frames; the contact sheet drawn in LawyerX (GDI text, Arial) | WebP/GIF sheets encoded by ffmpeg from a PNG |
| Video trimmer | Media Foundation (`IMFMediaEngine`) for preview; ffmpeg.exe for export | as ShareX |
| Video player | Media Foundation (`IMFMediaEngine`) | as ShareX |
| Animated GIF maker | native (WIC decode, LawyerX's GIF encoder with per-frame delays) | as ShareX (it uses its own `AnimatedGifCreator`) |
| Animated GIF trimmer | native (`gif` crate decode, lossless copy of frames, LawyerX encoder for re-encode) | as ShareX |
| Screen recording options | the window is complete; only the FFmpeg path card is live | LawyerX records with Media Foundation, not ffmpeg |

**Finding ffmpeg** (one helper, `ffmpeg::locate`): (1) the task's `CaptureSettings.FFmpegOptions.CLIPath` when
`OverrideCLIPath` is on (ShareX's rule); (2) `ffmpeg.exe` next to `lawyerx.exe` (ShareX's default rule, applied to
LawyerX); (3) ShareX's own `ffmpeg.exe` in its install folder (`%ProgramFiles%\ShareX\ffmpeg.exe`); (4) `ffmpeg.exe`
on `PATH`. LawyerX never downloads ffmpeg. When none exists, the tools behave as ShareX does without ffmpeg (the
converter and thumbnailer show the missing message instead of opening their work; the trimmer can still play but its
export says ffmpeg is missing).

**Running ffmpeg** (`ffmpeg::Run`): the argument string is built exactly as ShareX builds it and passed raw
(`CommandExt::raw_arg`), with `CREATE_NO_WINDOW`; stdout and stderr are drained on their own threads into one output
buffer; progress = `time=` / `Duration:` as `FCM:149-174`; stop = write `q` to stdin, then kill after two tries
(`FCM:105-122`); a running ffmpeg is killed when its window closes (no orphans).

**Greyed in LawyerX** (shown in place, disabled, tooltip `Not in LawyerX yet`):

- Screen recording options: everything except the FFmpeg executable card, the tab strip, Refresh devices and the
  device status line, and Reset options. LawyerX's recorder is Media Foundation and reads none of these fields.
- Screen recording options: `Get recorder devices` (it opens a download page for ffmpeg recorder devices).

### 0.3 File drag and drop

ShareX accepts dropped files on the converter, thumbnailer, GIF maker, GIF trimmer, player and trimmer. LawyerX's
windows receive dropped files through egui (`RawInput::dropped_files`, fed by winit's `DroppedFile`); each window
takes them as ShareX does (first file, or all image files for the GIF maker) while idle.

## 1. Video converter

Sources: `VCW.axaml`, `VCW.cs`, `VCVM`, `VCO`, `VCC`, `TH:1210-1314`.

### 1.1 Window

- Title `ShareX - Video Converter` (`VideoConverterWindow_ShareX_Video_Converter`); LawyerX: `LawyerX - Video Converter`.
- 850 x 550, min 700 x 550, centred (`VCW.axaml:13-17`).
- Settings object: `ToolsSettings.VideoConverterOptions` of the task (`TH:1241`). Fields and defaults (`VCO:35-78`):

| JSON field | Default | Meaning |
|---|---|---|
| `InputFilePath` | null | last input |
| `OutputFolderPath` | null | |
| `OutputFileName` | null | |
| `VideoCodec` | `"x264"` | enum `ConverterVideoCodecs`: x264, x265, h264_nvenc, hevc_nvenc, h264_amf, hevc_amf, h264_qsv, hevc_qsv, vp8, vp9, av1, xvid, gif, webp, apng |
| `VideoQuality` | 23 | CRF / q |
| `VideoQualityUseBitrate` | false | |
| `VideoQualityBitrate` | 3000 | kbps |
| `UseCustomArguments` | false | not used by the window |
| `CustomArguments` | "" | not used by the window |
| `AutoOpenFolder` | true | |

Every change is written back at once (`VCVM:327-357`, `PersistSettings`).

### 1.2 Layout (`VCW.axaml:44-226`)

Background `Background.Main`. A grid, margin 16, rows `Auto,*,Auto,Auto`, row spacing 12.

1. **Input panel** (`tool-panel`, padding 12): columns `Auto,*,Auto`, spacing 12: heading `Input file` (15, margin 0,
   centred); path text = `InputFileDisplay` (`No file selected` when empty; `path-text`, centred); Button `Browse...`
   (enabled when idle).
2. **Middle row**: columns `360,*`, spacing 12.
   - Left `tool-panel` padding 16, a vertical ScrollViewer, a stack spacing 18:
     - Stack: heading `Encoding` (15, margin bottom 10); field label `Video encoder` (Normal, `Text.Secondary`, margin
       bottom 5); ComboBox stretch, the 15 codec names (1.3), enabled when idle.
     - Stack, visible when `ShowsQualityControls`: heading `Quality` (margin bottom 10); CheckBox
       `Use a target bitrate` (Normal text, margin bottom 10) visible when `CanChooseRateControl`, enabled when idle;
       - when `ShowsQualitySlider`: a row `*,Auto`: field label `Constant quality` (margin 0) and the value
         (`{0:0}`, default SemiBold); a Slider min `QualityMinimum` max `QualityMaximum`, tick 1, snap; a row `*,*` of
         `Higher quality` (left) and `Smaller file` (right), both 12 Normal.
       - when `ShowsBitrate`: field label `Target bitrate`; a row `*,Auto` spacing 8: NumericUpDown 100..100000
         step 100 format `0`, and `kbps` (Normal, centred).
   - Right `tool-panel` padding 16, a stack: heading `Output` (margin bottom 10); field label `Folder`; a row `*,Auto`
     spacing 8, margin bottom 12: TextBox (placeholder `Choose an output folder`) and an icon Button (`FolderOpen`);
     field label `File name`; TextBox (placeholder `video-output`, margin bottom 8); `path-text` showing the computed
     `OutputFilePath` (margin bottom 12); CheckBox `Open the output folder when finished` (Normal, wraps).
     All enabled when idle.
3. **Result panel** (`tool-panel`, padding 16,12): columns `Auto,*,*,*`, spacing 24: heading `Result` (margin right 12,
   centred); three stacks, each a field label and a value (15, `Text`; `Text.Secondary` when there is no result):
   `Average bitrate` / `OutputBitrateText`, `File size` / `OutputFileSizeText`, `Resolution` / `OutputResolutionText`.
   Empty values are `-`.
4. **Footer**: rows `Auto,Auto`. ProgressBar 0..100, height 6, margin bottom 8, visible while encoding. A row `*,Auto`
   spacing 12: status text (Normal, wraps, centred); Button `Start encoding` with a `Play` icon (8 apart) while idle,
   or `Stop encoding` with a `Stop` icon while encoding.

### 1.3 Codecs and quality ranges (`VCVM:38-55`, `147-177`)

| Item | Codec | Quality controls | Rate choice | Slider range | Extension |
|---|---|---|---|---|---|
| H.264 / x264 | X264 | yes | yes | 0..51 | mp4 |
| H.265 / x265 | X265 | yes | yes | 0..51 | mp4 |
| H.264 / NVENC | H264Nvenc | bitrate only | no | | mp4 |
| HEVC / NVENC | HevcNvenc | bitrate only | no | | mp4 |
| H.264 / AMF | H264Amf | bitrate only | no | | mp4 |
| HEVC / AMF | HevcAmf | bitrate only | no | | mp4 |
| H.264 / Quick Sync | H264Qsv | bitrate only | no | | mp4 |
| HEVC / Quick Sync | HevcQsv | bitrate only | no | | mp4 |
| VP8 | Vp8 | yes | yes | 4..63 | webm |
| VP9 | Vp9 | yes | yes | 0..63 | webm |
| AV1 | Av1 | yes | yes | 0..63 | mkv |
| MPEG-4 / Xvid | Xvid | yes | yes | 1..31 | avi |
| GIF, WebP, APNG | Gif, Webp, Apng | none | | | gif, webp, apng |

`ShowsQualitySlider = CanChooseRateControl && !UseBitrate`; `ShowsBitrate = ShowsQualityControls && (!CanChooseRateControl || UseBitrate)`.
Changing the codec clamps the quality into the new range (`VCVM:331-335`).

### 1.4 Behaviour

- `OutputFilePath` (`VCVM:179-191`): empty unless folder and name are set; `folder\name`, and when the name has no
  extension the codec's extension is added.
- `LoadInput(path)` (`VCVM:223-239`, from Browse, a drop, or the hotkey's file): sets the input; fills an empty
  folder with the input's folder and an empty name with `{input name without extension}-output`; clears the result
  and the status.
- Status at start: `Choose a video or animation to get started.` when there is no input, else empty.
- Browse dialog: title `Select video or animation`, filter `Video and animation files` (`*.mp4;*.mkv;*.webm;*.avi;*.mov;*.m4v;*.wmv;*.gif;*.webp;*.png;*.apng`) plus All files, starting in the input's folder.
  Output folder dialog: title `Select output folder`, starting in the current folder.
- **Start encoding** (`VCVM:241-315`): checks in order: input exists, else `Select an existing input file.`; folder
  exists, else `Select an existing output folder.`; name not blank, else `Enter an output file name.`. Then: encoding
  on, progress 0, result cleared, status `Converting video...`; runs ffmpeg with `BuildArguments()` off the UI thread.
  - Success: progress 100, the result from `ffmpeg -hide_banner -i "<output>"` (1.5), status
    `Conversion complete: {output path}`; when `AutoOpenFolder` the folder opens with the file selected (`TH:1267-1270`).
  - Stopped: progress 0, `Conversion stopped.`
  - Failed: progress 0, `Video conversion failed: {last line of ffmpeg output}` (or `Video conversion failed.` when
    there is no output).
- **Stop encoding**: status `Stopping conversion...`, ffmpeg gets `q`.
- Drop: while idle, the first dropped file is loaded.
- Closing the window stops a running conversion.

### 1.5 Arguments (`VCVM:359-458`)

`-i "<input>" ` then per codec (q = quality clamped and rounded, b = max(0, bitrate)):

| Codec | Arguments |
|---|---|
| X264 | `-c:v libx264 -preset medium ` + (`-b:v {b}k ` or `-crf {q} `) + `-pix_fmt yuv420p -movflags +faststart ` |
| X265 | `-c:v libx265 -preset medium ` + (`-b:v {b}k ` or `-crf {q} `) |
| H264Nvenc | `-c:v h264_nvenc -preset p4 -tune hq -profile:v high -b:v {b}k ` |
| HevcNvenc | `-c:v hevc_nvenc -preset p4 -tune hq -profile:v main -b:v {b}k ` |
| H264Amf | `-c:v h264_amf -usage transcoding -profile main -quality balanced -b:v {b}k ` |
| HevcAmf | `-c:v hevc_amf -usage transcoding -profile main -quality balanced -b:v {b}k ` |
| H264Qsv | `-c:v h264_qsv -preset medium -b:v {b}k ` |
| HevcQsv | `-c:v hevc_qsv -preset medium -b:v {b}k ` |
| Vp8 | `-c:v libvpx ` + (`-b:v {b}k ` or `-crf {q} -b:v 100M `) |
| Vp9 | `-c:v libvpx-vp9 ` + (`-b:v {b}k ` or `-crf {q} -b:v 0 `) |
| Av1 | `-c:v libsvtav1 ` + (`-b:v {b}k ` or `-crf {q} `) |
| Xvid | `-c:v libxvid ` + (`-b:v {b}k ` or `-q:v {q} `) |
| Gif | `-lavfi "palettegen=stats_mode=full[palette],[0:v][palette]paletteuse=dither=sierra2_4a" ` |
| Webp | `-c:v libwebp -lossless 0 -preset default -loop 0 ` |
| Apng | `-f apng -plays 0 ` |

Then `-tag:v hvc1 ` for X265 and the three HEVC hardware codecs. Then, unless the input ends in `.gif`, `.webp`,
`.png` or `.apng` (case-insensitive): audio `-c:a aac -b:a 128k ` (x264, x265, NVENC, AMF, QSV), `-c:a libvorbis -q:a 3 `
(VP8, VP9), `-c:a libopus -b:a 128k ` (AV1), `-c:a libmp3lame -q:a 4 ` (Xvid). Then `-y "<output>"`.

Result parsing (`VCC:54-102`): bitrate from `Duration:.*?bitrate:\s*(\d+(\.\d+)?)\s*kb/s` when > 0, else size*8/1000/
seconds from `Duration: h:m:s`; resolution from `Stream #.*?: Video: .*?, (\d+)x(\d+)`. Texts: bitrate
`{N0} kbps` (thousands separators, no decimals), size = `ToSizeString()` (`NumberExtensions.cs:75-90`: 1000-based,
`{n} B` under 1000, else `0.00` and `KB`, `MB`, `GB`, `TB`...), resolution `{w} × {h}`.

## 2. Video thumbnailer

Sources: `VTHW.axaml`, `VTHW.cs`, `VTHVM`, `VTH`, `VTHO`, `TH:1331-1353`, `ShareX.HelpersLib/Media/VideoInfo.cs`.

### 2.1 Window and settings

- Title `ShareX - Video Thumbnailer`; LawyerX `LawyerX - Video Thumbnailer`. 900 x 650, min 760 x 580, centred.
- Opening first runs the FFmpeg check (0.1). `DefaultOutputDirectory` is set to the task's screenshots folder.
- Settings: `ToolsSettings.VideoThumbnailOptions` (`VTHO:35-89`):

| JSON field | Default | Control |
|---|---|---|
| `LastVideoPath` | null | the video path |
| `OutputLocation` | `"DefaultFolder"` | Save to: DefaultFolder / ParentFolder / CustomFolder |
| `CustomOutputDirectory` | "" | |
| `ImageFormat` | `"PNG"` | PNG, JPEG, WEBP, GIF, BMP (shown as PNG, JPEG, WebP, GIF, BMP) |
| `ThumbnailCount` | 9 | 1..100 |
| `FilenameSuffix` | `"_Thumbnail"` | |
| `RandomFrame` | false | |
| `UploadThumbnails` | true | |
| `KeepScreenshots` | false | |
| `OpenDirectory` | false | |
| `MaxThumbnailWidth` | 512 | 0..10000, 0 keeps the size |
| `CombineScreenshots` | true | |
| `Padding` | 10 | 0..500 |
| `Spacing` | 10 | 0..500 |
| `ColumnCount` | 3 | 1..20 |
| `AddVideoInfo` | true | |
| `AddTimestamp` | true | |
| `DrawShadow` | true | |
| `DrawBorder` | true | |

Every control writes its field at once (`VTHVM:131-159`).

### 2.2 Layout (`VTHW.axaml:19-186`)

Margin 16, rows `Auto,*,Auto`, spacing 12.

1. `tool-panel`: columns `Auto,*,Auto` spacing 12: heading `Video`; path (`No video selected` when empty, `path-text`);
   Button `Browse...` (idle only).
2. Columns `*,*` spacing 12.
   - Left: rows `Auto,*` spacing 12.
     - `tool-panel` **Thumbnails**: rows spacing 10: heading `Thumbnails`; rows of `125,*` spacing 10 with a `row-label`:
       `Count` NumericUpDown 1..100; `Image format` ComboBox; `Maximum width` NumericUpDown 0..10000 (placeholder
       `0 keeps original size`); `Filename suffix` TextBox; then a switch row `Choose a random frame for each thumbnail`.
     - `tool-panel` **Output**: heading `Output` (margin bottom 10); `Save to` row (`125,*`) ComboBox
       `Default screenshots folder` / `Same folder as video` / `Custom folder`; when custom, margin top 10, a row `*,Auto`
       spacing 8: TextBox (placeholder `Choose an output folder`) and Button `Browse...`; margin top 10, two switch rows
       8 apart: `Upload created thumbnails`, `Open output folder when finished`.
   - Right `tool-panel`: rows `Auto,*` spacing 12: a switch row (min height 30): heading `Combined contact sheet` and
     its switch (enabled when idle); then rows spacing 10, enabled when `CombineScreenshots && idle`: `150,*` rows
     `Columns` (1..20), `Outer padding` (0..500), `Thumbnail spacing` (0..500); switch rows `Add video information`,
     `Show timestamps`, `Draw thumbnail shadows`, `Draw thumbnail borders`, `Keep individual screenshots`.
3. Footer rows `Auto,Auto` spacing 8: ProgressBar height 5 (0..`ProgressMaximum`) visible while busy; a row `*,Auto`
   spacing 12: the error text (Normal, wraps, `#EF4444`) when there is one; Button `Create thumbnails` with the
   `Images` icon, enabled when `CanStart = video exists && ffmpeg exists && !busy`.

### 2.3 Behaviour

- Browse: `Select video`, filter `Video files` (`*.mp4;*.mkv;*.webm;*.avi;*.mov;*.wmv;*.m4v;*.mpg;*.mpeg;*.flv`) + All.
  Folder browse: `Select output folder`, starting in the custom folder. Drop: the first file, while idle.
- Changing the video clears the error.
- **Create thumbnails** (`VTHVM:180-224`, `VTH:59-153`), off the UI thread:
  1. Video info from `ffmpeg -i "<video>"` (`FCM:186-227`): `Duration: hh:mm:ss.ff, start: x, bitrate: N kb/s` (all
     three must match, else no info), video stream codec / WxH / fps, audio codec. No info or zero duration -> no
     thumbnails.
  2. For i in 0..count: t = `RandomFrame` ? random in slice i of count+2 slices (`VTH:188-198`) : `(int)(duration_s / count) * (i+1)`;
     file `{video name}-{t}.{ext}` in the output folder (DefaultFolder = the task's screenshots folder, i.e. the
     screenshots folder plus its sub folder pattern (`TH.GetScreenshotsFolder`), ParentFolder = the video's
     folder, CustomFolder = the custom folder with ShareX's folder variables expanded; the folder is created);
     `ffmpeg -ss {t} -i "<video>" -f image2 -vframes 1 -y "<file>"`, waiting up to 30 s; kept if the file exists.
     Progress (i+1)/count.
  3. If any: when `CombineScreenshots`, the contact sheet (2.4) is saved as `{video name}{suffix}.{ext}`, and the single
     images are deleted unless `KeepScreenshots`; else the single images are the result. `OpenDirectory` opens the
     folder with the first file selected.
  4. When `UploadThumbnails`, every resulting file is uploaded with the task's settings (`TH:1344-1352`).
  - No results: error `No thumbnails were created. Check that the video is valid and FFmpeg can read it.`; an exception:
    its message.
- Extensions: png, jpg, webp, gif, bmp.

### 2.4 Contact sheet (`VTH:200-340`)

- Each image is scaled to `MaxThumbnailWidth` (height kept in proportion, `(int)`) when wider; the first image's size
  is the cell size for all.
- Info line (when `AddVideoInfo`): `Filename: {name}, Duration: {hh:mm:s}, Bitrate: {N} kb/s` + `, Video codec: {c},
  Resolution: {w}x{h}, FPS: {0.##}` + `, Audio codec: {a}` (`VideoInfo.cs:49-65`); Arial 12 pt (`ImageFont` sizes are
  points: 16 px at 96 dpi); its measured height.
- Size: width = 2*padding + cols*w + (cols-1)*spacing; height = 3*padding + info height + rows*h + (rows-1)*spacing.
- Fill `WhiteSmoke` (#F5F5F5); the info text black at (padding, padding) (top of the text box).
- Cells from (padding, 2*padding + info height), left to right, rows down: shadow rect black 75/255 alpha offset 3,3;
  the image; a 1 px black border on the cell edge (`DrawRectangleProper`: inside the w x h box); timestamp
  `TimeSpan.ToString()` (`hh:mm:ss`) Arial 10 pt Bold (13 px), black at +11,+11 and white at +10,+10.

## 3. Screen recording options (FFmpegOptionsWindow)

Sources: `FOW.axaml`, `FOW.cs`, `FO`, `SRO`, `SCE:38-210`, `ShareX/Presentation/TaskSettings/TaskSettingsPageBuilder.cs:662-676`.

### 3.1 Opening

From Task settings > Capture > Screen recorder, `Screen recording options...` (`TaskSettingsPageBuilder.cs:662-676`):
a modal window owned by Task settings, editing the **edited task's** `CaptureSettings.FFmpegOptions`; the options are
written back when it closes. Title `ShareX - Screen recording options`; LawyerX `LawyerX - Screen recording options`.
940 x 720, min 760 x 620. Escape closes the reset question if open, else the window.

### 3.2 Settings (`FO:34-67`) - JSON fields of `CaptureSettings.FFmpegOptions`

`OverrideCLIPath` false, `CLIPath` "", `VideoSource` "gdigrab", `AudioSource` "", `VideoCodec` "libx264",
`AudioCodec` "libvoaacenc", `UserArgs` "", `UseCustomCommands` false, `CustomCommands` "", `x264_Preset` "ultrafast",
`x264_CRF` 28, `x264_Use_Bitrate` false, `x264_Bitrate` 3000, `VPx_Bitrate` 3000, `XviD_QScale` 10, `NVENC_Preset`
"p4", `NVENC_Tune` "ll", `NVENC_Bitrate` 3000, `GIFStatsMode` "full", `GIFDither` "sierra2_4a", `GIFBayerScale` 2,
`AMF_Usage` "lowlatency", `AMF_Quality` "speed", `AMF_Bitrate` 3000, `QSV_Preset` "fast", `QSV_Bitrate` 3000,
`AAC_Bitrate` 128, `Opus_Bitrate` 128, `Vorbis_QScale` 3, `MP3_QScale` 4.

Enums in order (`SCE`): VideoCodec libx264, libx265, libvpx, libvpx_vp9, libxvid, h264_nvenc, hevc_nvenc, h264_amf,
hevc_amf, h264_qsv, hevc_qsv, gif, libwebp, apng (names `H.264 / x264`, `H.265 / x265`, `VP8`, `VP9`,
`MPEG-4 / Xvid`, `H.264 / NVENC`, `HEVC / NVENC`, `H.264 / AMF`, `HEVC / AMF`, `H.264 / Quick Sync`,
`HEVC / Quick Sync`, `GIF`, `WebP`, `APNG`); AudioCodec libvoaacenc, libopus, libvorbis, libmp3lame (`AAC`, `Opus`,
`Vorbis`, `MP3`); Preset ultrafast..placebo; NVENC preset p1..p7; NVENC tune hq, ll, ull, lossless; AMF usage
transcoding, ultralowlatency, lowlatency, webcam, high_quality, lowlatency_high_quality; AMF quality speed, balanced,
quality; QSV preset veryfast..veryslow; stats mode full, diff, single; dither none, bayer, heckbert, floyd_steinberg,
sierra2, sierra2_4a, sierra3, burkes, atkinson. Combos are indexed by enum order (`FOW.cs:186-262`).

### 3.3 Layout

Local styles (`FOW.axaml:19-98`): `page-title` 24 SemiBold `Text`; `page-description` 13 `Text.Secondary` wrapping;
`section-title` 16 SemiBold `Text`; `field-label` margin bottom 5 `Text.Secondary`; `hint` 12 Normal `Text.Secondary`
wrapping; `section-card` panel fill, 1 px border, radius 8, padding 16; `info-card` toolbar fill, 1 px border, radius 6,
padding 12; `ComboBox.field` stretch, min width 220; `NumericUpDown.number` width 150 left; `Button.icon-button`
width 40 padding 0; the tab strip items padding 11,6, margin right 3, radius 4, hover `Control.Background.Hover`,
selected accent fill with `Accent.Foreground` text.

- **Header** (rows `Auto,*`, row 0): padding 20,18, toolbar fill, bottom border 1. Columns `Auto,*,Auto` spacing 14:
  44x44 radius 10 accent tile with the `Video` icon 22 `Accent.Foreground`; a stack (spacing 3) of `Screen recording`
  (page-title) and `Choose what to capture and how FFmpeg should encode it.` (page-description); right: Button
  `Reset options` (icon `Reset` 15, 8 apart; tooltip `Reset encoding options`) or, while asking, `Reset all options?`
  (SemiBold) + Button `Cancel` + Button `Reset` (class primary) 8 apart.
- **Body** margin 16, rows `Auto,*`: the tab strip (toolbar fill, radius 6, padding 4, left aligned) with
  `Sources` (`Monitor`), `Video` (`Video`), `Audio` (`Audio`), `Advanced` (`Terminal`), icons 15, 6 apart; the page
  below with margin top 8, each page a vertical ScrollViewer with margin 2.
- **Sources**: stack spacing 12.
  - section-card stack 14: `FFmpeg executable`; CheckBox `Use a custom FFmpeg path`; row `*,Auto` spacing 8: TextBox
    (placeholder `Path to ffmpeg.exe`) and icon button `FolderOpen` 16 (tooltip `Browse for ffmpeg.exe`), both enabled
    only when the check is on.
  - section-card stack 14: a row `*,Auto` spacing 12: `Capture sources` and Button `Refresh devices` (`Refresh` 15);
    row `*,*` spacing 12: `Video source` + ComboBox, `Audio source` + ComboBox; an info-card, columns `Auto,*,Auto`
    spacing 10: `Info` icon in `Accent.Icon`, the device status (hint), Button `Get recorder devices`.
- **Video**: columns `300,*` spacing 12.
  - section-card stack 12: `Video encoder`; ComboBox; info-card stack 4: summary (SemiBold, wraps) and hint (3.5).
  - section-card stack 14: `Encoder settings`, then the one panel for the codec:
    - x264/x265 (stack 12): `Preset` + ComboBox (tooltip `Faster presets encode more reliably in real time but produce
      larger files.`); a Goldenrod-bordered info-card with a Goldenrod `Warning` icon and `Slow presets can cause
      dropped frames during screen recording. Fast or faster is recommended.` when the preset is slower than fast;
      CheckBox `Use a target bitrate instead of constant quality`; `Constant Rate Factor (CRF)` NumericUpDown 0..51 +
      hint (margin top 6) `Lower values improve quality and increase file size. 0 is lossless; 28 is the ShareX
      default.`, or `Target bitrate (kbps)` 100..100000 step 100.
    - VP8/VP9 (stack 8): `Target bitrate (kbps)`.
    - Xvid (stack 8): `Variable bitrate quality` 1..31 + hint `1 gives the highest quality and largest file; 31 gives
      the lowest quality and smallest file.`
    - NVENC (stack 12): `Preset` (Fastest (lowest quality) ... Slowest (best quality)), `Tune` (High quality, Low
      latency, Ultra low latency, Lossless), `Target bitrate (kbps)`.
    - GIF (stack 12): `Palette mode` (Full frame, Changed regions only, Each frame separately), `Dithering mode`
      (None, bayer, heckbert, floyd_steinberg, sierra2, sierra2_4a, sierra3, burkes, atkinson), and when bayer
      `Bayer scale` 0..5 + hint `Higher values produce more visible banding. The default is 2.`
    - AMF (stack 12): `Usage` (Generic transcoding, Ultra low latency transcoding, Low latency transcoding, Webcam,
      High quality transcoding, Low latency, high quality transcoding), `Quality` (Prefer speed, Balanced, Prefer
      quality), `Target bitrate (kbps)`.
    - QSV (stack 12): `Preset` (Very fast ... Very slow), `Target bitrate (kbps)`.
    - Others (WebP, APNG): info-card with `CircleCheck` icon and `This encoder does not require additional settings.`
- **Audio**: columns `300,*` spacing 12: `Audio encoder` + ComboBox, and for animated codecs a Goldenrod info-card
  `Animated image formats do not include audio. Choose a video format to enable audio encoding.` (the combo and the
  settings are then disabled); `Encoder settings` + one of: AAC `Bitrate (kbps)` 64..320 step 32; Opus `Bitrate (kbps)`
  32..512 step 32; Vorbis `Quality` 0..10; MP3 `Quality` 9..0 + hint `Lower values produce higher quality.`
  A stored value not in the list selects the default (128, 128, 3, 4).
- **Advanced**: stack spacing 12: section-card stack 10: `Additional arguments` + TextBox (placeholder
  `Example: -vf scale=1920:-2`); section-card rows `Auto,Auto,*` spacing 10: row `*,Auto`: `FFmpeg command` and
  CheckBox `Use custom commands`; info-card hint `Custom command placeholders: $fps$, $area_x$, $area_y$, $area_width$,
  $area_height$, $cursor$, $duration$, and $output$.`; the command TextBox, min height 260, multiline, wraps, Consolas 13,
  read-only unless custom commands are on.

### 3.4 Behaviour

- Devices (`FOW.cs:361-461`): status `Looking for capture devices...`, Refresh disabled; with ffmpeg present,
  `ffmpeg -list_devices true -f dshow -i dummy` is parsed (`FCM:229-280`). Video sources: `None` (""),
  `Desktop capture (GDI)` (gdigrab), `Desktop capture (Desktop Duplication API)` (ddagrab, Windows 10+), then
  `dshow ({name})` per device; audio: `None` + devices. A stored source not listed falls back to gdigrab / "".
  Status: `FFmpeg was not found at {path}`, `FFmpeg could not enumerate DirectShow devices. Desktop capture is still
  available.`, `No DirectShow devices found. Desktop capture is ready.`, `{0} DirectShow device found.`, `{0}
  DirectShow devices found.` (count = devices beyond the built-in sources).
- Browse for ffmpeg: file dialog `Browse for ffmpeg.exe`, filter `FFmpeg executable` `*.exe`, starting in the current
  ffmpeg folder or Program Files; picking a file turns the check on, sets the path and refreshes devices.
- Reset: asks; Reset replaces the options with defaults but keeps `OverrideCLIPath` and `CLIPath`, and reloads.
- Use custom commands: when turned on with empty `CustomCommands`, they are filled from `GetFFmpegArgs(isCustom: true)`.
- The command box shows `CustomCommands` when custom commands are on, else `GetFFmpegArgs()` for the preview options
  (recording, FPS = the task's FPS, output `output.mp4`, capture area = the primary screen, duration = the fixed
  duration when on, cursor = show cursor; `TaskSettingsPageBuilder.cs:664-673`).

### 3.5 Codec summaries (`FOW.cs:626-646`)

libx264 `H.264 software encoding` / `The best default for broad playback compatibility.`; libx265 `H.265 software
encoding` / `Smaller files than H.264, with slower encoding and less playback support.`; libvpx `VP8 software
encoding` / `Creates WebM files for web-focused workflows.`; libvpx_vp9 `VP9 software encoding` / `Efficient WebM output
with higher CPU usage.`; libxvid `MPEG-4 / Xvid` / `A legacy encoder for AVI compatibility.`; h264_nvenc `H.264 NVIDIA
encoding` / `Uses a supported NVIDIA GPU to reduce CPU usage.`; hevc_nvenc `HEVC NVIDIA encoding` / `Efficient GPU
encoding with more limited playback compatibility.`; h264_amf `H.264 AMD encoding` / `Uses a supported AMD GPU to reduce
CPU usage.`; hevc_amf `HEVC AMD encoding` / `Efficient GPU encoding with more limited playback compatibility.`;
h264_qsv `H.264 Intel Quick Sync` / `Uses supported Intel graphics hardware to reduce CPU usage.`; hevc_qsv `HEVC Intel
Quick Sync` / `Efficient Intel hardware encoding with more limited playback compatibility.`; gif `Animated GIF` /
`Widely supported, but produces larger files and does not include audio.`; libwebp `Animated WebP` / `Compact animated
images with no audio track.`; apng `Animated PNG` / `High-quality animation with large files and no audio track.`

### 3.6 Command (`SRO:85-350`)

`GetFFmpegArgs(isCustom)` with `$fps$`, `$area_x$`... in place of values when custom. Recording only (the preview):
null when neither source is selected. gdigrab: [audio: `-f dshow -thread_queue_size 1024 -rtbufsize 256M
-audio_buffer_size 80 -i audio="<a>" `] `-f gdigrab -thread_queue_size 1024 -rtbufsize 256M -framerate {fps} -offset_x {x}
-offset_y {y} -video_size {w}x{h} -draw_mouse {0|1} -i desktop `; ddagrab: `-f lavfi -thread_queue_size 1024
-rtbufsize 256M -i ddagrab=output_idx={i}:draw_mouse={true|false}:framerate={fps}:offset_x=..:offset_y=..:
video_size=WxH:output_fmt=bgra` + `,hwdownload,format=bgra` unless NVENC, then a space; dshow device: `-f dshow ...
[-audio_buffer_size 80] -framerate {fps} -i video="<v>"[:audio="<a>"] `; audio only: dshow audio. Then `UserArgs + " "`;
`-c:v {codec} -r {fps} ` (not for apng; libvpx_vp9 written `libvpx-vp9`); codec options (x264/x265: `-preset {p}
-tune zerolatency [-b:v {b}k | -crf {crf}] -pix_fmt yuv420p -movflags +faststart `; vpx: `-deadline realtime -b:v
{b}k -pix_fmt yuv420p `; xvid `-qscale:v {q} `; nvenc `-preset {p} -tune {t} -b:v {b}k -movflags +faststart `; amf
`-usage {u} -quality {q} -b:v {b}k -pix_fmt yuv420p `; qsv `-preset {p} -b:v {b}k `; webp `-lossless 0 -preset default
-loop 0 `; apng `-f apng -plays 0 `); `-tag:v hvc1 ` for HEVC; audio (`-c:a aac -ac 2 -b:a {n}k `, `-c:a libopus
-b:a {n}k `, `-c:a libvorbis -qscale:a {n} `, `-c:a libmp3lame -qscale:a {n} `) when an audio source is selected and
the codec is not animated; `-t {0.0} ` when a duration is set; `-y "<output with the codec's extension>"`.
`EscapeCLIText` = backslashes and quotes escaped, wrapped in quotes. Extensions (`FO:82-129`): mp4 (x264/x265/nvenc/
amf/qsv), webm (vpx), avi (xvid), gif, webp, apng.

## 4. Animated GIF maker

Sources: `GMW.axaml`, `GMW.cs`, `GMVM`, `GMS`, `AGC`, `ShareX.Tools/Tools/ImageResizer/ImageResizerService.cs:49-70`.

### 4.1 Window

Title `Animated GIF maker` (no `ShareX - ` prefix); LawyerX `LawyerX - Animated GIF maker`. 1120 x 650, min 900 x 560,
centred. No settings are stored; every window starts with delay 500, loop on, repeat 0 and no images.

### 4.2 Layout (`GMW.axaml:19-172`)

Margin 16, rows `*,Auto`, spacing 12. Row 0 columns `360,320,*` spacing 12.

- **Images** (`tool-panel`): rows `Auto,*` spacing 10. Toolbar columns `Auto x4,*` spacing 8: Button `Add...` (`Plus`
  icon, 8 apart); icon Buttons `Trash` (enabled `CanRemove`), `ArrowUp` (`CanMoveUp`), `ArrowDown` (`CanMoveDown`); the
  count (`{0} image` / `{0} images`, `Text.Secondary`, right, centred). The list (multi-select): rows margin 4,3,
  columns `Auto,*` spacing 10: `Image` icon (`list-icon`) and the full path (ellipsis). Empty: centred stack spacing 8:
  `DragDropUpload` icon 42 and `Drop images here or use the Add button` (`Text.Secondary`).
- **Middle column** stack spacing 12:
  - `tool-panel` padding 16: rows spacing 10: heading `Animation`; row `110,*,Auto` spacing 10: `Frame delay`
    (row-label), NumericUpDown 10..60000 step 100 min width 140, `ms` (row-label); CheckBox `Loop animation`; row
    `110,*`: `Repeat count` NumericUpDown 0..65535 (enabled with Loop); `0 repeats forever.` (`Text.Secondary`, wraps).
  - `tool-panel` when the output exists: heading `Output`; row `*,Auto` spacing 8: the path (`path-text`) and an icon
    Button `FolderOpen` (opens the folder with the file selected).
  - `tool-panel` when there is a message: the message (`Text.Secondary`, wraps).
- **Preview** (`tool-panel` padding 0, clipped): rows `Auto,*`. Header: toolbar fill, bottom border 1, padding 12,10:
  heading `Preview` and right `{n} frames • {delay} ms` (`Text.Secondary`). An indeterminate ProgressBar height 4 at
  the top while the preview loads. The frame, margin 12, uniform, down-scale only. Without a preview: centred stack
  spacing 8: `Film` icon 54 and `Add at least two images to preview the animation.`
- Row 1: Button `Create GIF...` (`Film` icon) right aligned, enabled `CanCreate = !busy && images > 1 && 10 <= delay
  <= 655350 && 0 <= repeat <= 65535`.

### 4.3 Behaviour

- Add: `Add images` file dialog, multi-select, image files. Existing files are appended (duplicates allowed); the
  first becomes selected when none is. Drop adds all dropped files.
- The list is `SelectionMode="Multiple"`: a click selects that image alone, Ctrl+click adds or removes it,
  Shift+click selects the range from the last clicked one.
- Remove: the selected items, else the current one; selection goes to the first image.
- Move up / down: the current (last clicked) item.
- Any list change clears the output and the message and rebuilds the preview; any option change clears them too.
- Preview (`GMVM:292-407`): 100 ms after a change, with 2+ images, off the UI thread: every image loaded and fitted
  (aspect kept, centred, transparent around) into the first image's size scaled to at most 1200 on its longer side.
  Played with a timer of `delay` ms; after the last frame: stop if not looping or `repeat > 0` and that many repeats
  are done, else restart. A failed preview shows `Preview failed: {0}`.
- Create GIF...: a save dialog `Save animated GIF`, name `{first image name}_animated.gif`, filter `GIF images`
  `*.gif`, starting in the first image's folder, overwrite prompt. The extension becomes `.gif`. Message
  `Creating animated GIF...`; off the UI thread (`GMS:56-99`): every image fitted into the first image's full size and
  added with the delay; written to a hidden temp file in the folder and moved over the output. Then the output panel
  shows and `Animated GIF created.`; on error `Failed to create GIF: {0}`.
- GIF details (`AGC`): NETSCAPE2.0 loop block only when Loop is on, with repeat count (0 = forever); delay per frame in
  centiseconds (delay / 10); colours quantized per frame (adaptive palette).

## 5. Animated GIF trimmer

Sources: `GTW.axaml`, `GTW.cs`, `GTVM`, `GTS`, `GTT`, `GTC`, `GLT`, `ShareX.Avalonia/Theming/AccentPalette.cs:42-160`.

### 5.1 Window

Title `ShareX - Animated GIF trimmer`; LawyerX `LawyerX - Animated GIF trimmer`. 900 x 720, min 760 x 620, centred.
Opens with the hotkey's file when there is one (`TH:325-327`; loaded once the window is shown). No stored settings.
Errors are also shown in a message box (title = window title, OK, error icon); LawyerX shows them in an in-window
card like its other ports.

### 5.2 Layout (`GTW.axaml:13-173`)

Margin 16, rows `Auto,*,Auto`, spacing 12.

1. `tool-panel`, columns `Auto,*,Auto` spacing 12: heading `Animated GIF`; the path (`Open or drop an animated GIF to
   begin` when none; `path-text`; tooltip = full path); Button `Open GIF…` (`FolderOpen` icon), enabled when not exporting.
2. `tool-panel`, rows `*,Auto x5` spacing 8:
   - Preview: `Background.Main`, radius 4, clipped. The frame centred, uniform, down-scale only. The crop overlay (5.4)
     on top. Without a GIF: centred stack spacing 12: `Film` icon 36 and `Open or drop an animated GIF to begin` (Normal).
   - Transport (margin top 4), centred row spacing 16: buttons 40 wide 8 apart: `StepBack` (tooltip `Previous frame`,
     enabled `CanEdit`), Play/Pause (`Play`/`Pause` icon, tooltip `Play`/`Pause`, enabled `CanPlay`), `StepForward`
     (`Next frame`); then spacing 8: position (Normal, `Text`), `/`, duration, `Frame {0} of {1}` (all Normal).
   - Timeline (5.3), height 72, enabled `CanEdit`.
   - ProgressBar height 4, visible while loading or exporting; indeterminate while loading.
   - Row `*,*,Auto,Auto` spacing 16 (enabled `CanEdit`): `Start:` + centred TextBox (the start time) + 40-wide button
     `ArrowLeftToLine` (`Set start here`); `End:` + TextBox + `ArrowRightToLine` (`Set end here`); `Duration:` +
     selection length (Normal, `Text`); 40-wide `Reset` button (`Reset selection`).
   - Row `Auto,120,Auto,120,Auto,*` spacing 8 (enabled `CanEdit`): `Output size` (row-label), NumericUpDown width
     1..65535, `×`, NumericUpDown height, 40-wide `Reset` button (`Reset crop and size`, enabled when transformed),
     `Drag on the preview to crop` (Normal, ellipsis).
3. `tool-panel`, columns `Auto,Auto,Auto,*` spacing 16: `Trim mode:`; RadioButton `Lossless` (enabled when not
   exporting and not transformed); RadioButton `Re-encode` (enabled when not exporting); right: Button with `Scissors`
   icon `Save trimmed GIF…` (or `Close` icon `Cancel` while exporting), enabled when exporting or `CanTrim`; 40-wide
   `FolderOpen` button (`Show output folder...`, enabled when there is an output).

### 5.3 Timeline (`GTT`; the video trimmer's `VTT` is the same, 7.3)

- Inset 14, track top 12, track height 48 (bottom 60), track width = width - 28. `X(t) = 14 + t / max(0.001, duration) * trackWidth`.
- Track: rounded rect radius 4 in `Control.Background`. With a GIF, clipped to it: 12 thumbnails in cells of
  trackWidth/12 (GIF: cell i at `14 + i*cell`; video: at `X(thumbnail.position)`), each centre-cropped to the cell's
  aspect; shade `#B4000000` over [14, X(start)] and [X(end), X(duration)].
- Selection frame: rect (X(start), 11, X(end)-X(start), 50) radius 4: 4 px halo pen, then 2 px accent pen. Halo =
  black or white, whichever contrasts more with the accent (WCAG contrast). Handles at X(start) and X(end): filled
  accent rect (x-5, 9, 10, 54) radius 3 with a 1 px halo pen, and a 2 px grip line (x, 28)-(x, 44) in the text colour on
  the accent (#FFFFFF or #111111, whichever contrasts more).
- Playhead at X(position): black 4 px line from y 4 to 68, white 2 px line over it, white dot radius 4 at (x, 5).
- Mouse (left, when editable): press within 3 px of the track height and within 12 px of a handle drags the nearer
  handle (start if closer), else seeks; dragging keeps doing so; position = clamp((x-14)/trackWidth, 0, 1) * duration.
- Keys (when focused): GIF: Left/Right step one frame (Shift: 10); video: Left/Right move 0.1 s (Shift: 1 s), Space
  plays, `,` and `.` step one frame back and forward. Home = go to start, End = go to end, I = set start here,
  O = set end here.

### 5.4 Crop overlay (`GTC`)

- The image box: the source size scaled by min(1, w/W, h/H), centred in the preview.
- Shade `#96000000` over the image outside the crop; crop frame (crop deflated 1): 3 px halo pen then 1.5 px accent pen;
  when editable, 8 handles (corners and edge middles) 8x8 filled accent with a 1 px halo pen.
- Hit test: anything within 8 px of the image box. Edge grips 8 px: left/right inside the frame's vertical span ±8,
  top/bottom likewise; corners combine. Inside = move, elsewhere = draw a new box. Cursors: corners diagonal resize,
  edges horizontal/vertical, move = SizeAll, new = Cross.
- Dragging works in source pixels (rounded): new box from the press point; move clamped to the image; edges keep at
  least 1 px. A box under 1x1 is ignored (a click keeps the current box).
- `SetCrop` intersects with the image; any crop or size change turns on Re-encode.

### 5.5 Document (`GTS`, `GLT`)

- Open (off the UI thread): the file must exist and end in `.gif`; the raw GIF is parsed (`GLT:66-159`): header
  `GIF87a`/`GIF89a`, logical screen size non-zero, global colour table skipped; blocks: graphic control extension
  (one per frame, its delay in cs and packed byte: transparency bit 0, disposal bits 2-4), other extensions (a plain
  text block 0x01 is refused: `This GIF contains a plain-text graphic block that the lossless trimmer cannot copy
  safely.`; NETSCAPE2.0/ANIMEXTS1.0 sub-block 1 gives Loop and RepeatCount), images (must lie inside the screen;
  local table skipped; LZW data skipped). A frame's delay is max(1, delay cs); frames without a GCE get 10 cs. The
  trailer `;` ends it; fewer than 2 frames or anything else is `Select an animated GIF with at least two frames.`
- Times: starts[i] in cs, duration = starts[n] / 100 s. `FrameAt(t)` = the frame whose span holds floor(t*100) cs.
  `NearestBoundary(t, includeEnd)` = nearest frame start to round(t*100) cs (end allowed when includeEnd).
- Rendering a frame: fully composited (disposal honoured), drawn down-scaled to at most 640 on its longer side for the
  12 filmstrip thumbnails (at `FrameAt(duration*i/12)`), full size for the preview.
- Lossless copy (`GLT:178-199`): header (incl. global table) as is, every non-frame extension as is, and the GCE +
  image blocks of the kept frames, then `;`. Allowed when the first frame is 0, or a single frame is kept, or the
  first frame's disposal is not 3 (restore to previous). When the first kept frame (not 0) doesn't cover the screen or
  may be transparent, the first trimmed frame is decoded and must equal the original composited frame, else
  `This cut needs earlier frames and cannot be saved losslessly. Select Re-encode trim mode and save again.`
- Re-encode: frames first..end composited, cropped and scaled (high quality) when transformed, written with each
  frame's own delay, the original Loop and RepeatCount, adaptive palette per frame.
- Export (`GTS:150-181`): output must not be the input (`Save the trimmed GIF with a different file name or in another
  folder.`), must end in `.gif` (`Use the .gif extension for the output file.`); written to
  `.sharex-gif-trim-{guid}.gif` beside the output, then moved over it.

### 5.6 Behaviour (`GTVM`)

- `CanEdit` = GIF loaded, not loading, not exporting. `CanPlay` = CanEdit and the selection has more than 1 frame.
  `CanTrim` = CanEdit and (start > 0 or end < frame count or transformed).
- Load: stops playback, clears, status `Preparing GIF timeline…`, opens the document, position = start = 0, end =
  count, crop = the whole GIF, scale 1; first frame; then the 12 thumbnails; status cleared. Failure: the message.
- Times shown `hh:mm:ss.fff` (`VTVM:101-105`). Start/End boxes: on Enter or leaving the box, `h:m:s.fff` parsed
  (3 parts, minutes 0..59, seconds 0..<60), the start snaps to the nearest frame start (at most end-1), the end to the
  nearest boundary (at least start+1); invalid text puts the old value back. Setting start moves the position to
  it; setting end moves it to end-1.
- Set start here = min(position, end-1); Set end here = max(position+1, start+1); Reset = start 0, end count, position 0.
- Play: from start when the position is outside the selection; each frame shows for its own delay; stops at end-1.
- Output size: width/height boxes set the scale (aspect kept): size = clamp(round(crop * scale), 1, 65535). Reset crop
  and size: whole GIF, scale 1.
- Status line: when not loading/exporting and Lossless can't copy the selection: `This cut needs earlier frames...`.
- Save trimmed GIF…: lossless but not copyable -> the error; save dialog `Save trimmed GIF…`, name `{input}-trimmed.gif`,
  `GIF files` `*.gif`, in the input's folder, overwrite prompt. Exporting: status `Saving trimmed GIF…`, progress per
  frame; success: output set, crop reset, progress 100, `Saved: {path}`, the task's "action completed" sound; cancel:
  `Cancelled.`; failure: the message (and the error card).

## 6. Video player

Sources: `VPW.axaml`, `VPW.cs`, `VPVM`, `WMP`.

### 6.1 Window

Title `ShareX - Video player`, or `{file name} - ShareX - Video player` with a video; LawyerX `LawyerX - Video player`
likewise. 960 x 600, min 540 x 320, centred. Opened from the Tools menu (no hotkey task), empty.

### 6.2 Layout

- The viewport fills the window: `Background.Main`, black with a video. The video is centred, letter-boxed to its
  aspect ratio. Without a video: a centred stack (spacing 16, margin 32,32,32,100, max width 640): `Film` icon 40, the
  status text (centred, wraps, Normal: `Open or drop a video to begin`, `Loading video...`, or the error), and an
  indeterminate ProgressBar 160 x 4 while loading.
- Controls: a bar at the bottom centre, its bottom 12 above the viewport's bottom, width min(500, viewport - 24):
  `#80000000` fill, radius 6, padding 8,4; text white Normal. Rows `Auto,Auto` spacing 2:
  - Seek Slider 0..duration, height 30, padding 5,0, track height 28 (Fluent), enabled with a video.
  - Columns `Auto x4,*,Auto x3` spacing 2: 32x32 buttons (transparent, radius 4, white, hover `#30FFFFFF`, pressed
    `#55FFFFFF`, disabled 0.35): `FolderOpen` (`Open video…`), `StepBack`, Play/Pause, `StepForward`; the time
    `{pos} / {dur}` (`m:ss`... see 6.3) centred, margin 6,0; `Volume`/`Mute` button (`Mute`/`Unmute`); volume Slider
    60 x 36, 0..1 (`Playback volume`); `Expand`/`Shrink` button (`Fullscreen`/`Exit fullscreen`).
- The bar shows while the window is active and: paused, or seeking, or the pointer is over it, or keyboard focus is in
  it, or there was pointer movement over the viewport / input in the last 3 s (checked every 200 ms).

### 6.3 Behaviour (`VPVM`, `VPW.cs`)

- Time text: `mm:ss`, or `h:mm:ss` from one hour.
- Load (Open, drop, Ctrl+O): unload, status `Loading video...`; open with Media Foundation; on success duration set,
  status cleared, **playback starts**. Failure: `Windows could not play this video. Check that Windows supports its
  format and that the Windows media components are installed. {0}`. Open dialog `Open video…`, filter `Video files`
  (`*.mp4;*.mkv;*.webm;*.mov;*.avi;*.m4v;*.wmv;*.ts;*.mts;*.m2ts`) + `All files (*.*)`.
- Click on the video toggles play. Play at the end restarts from 0.
- Seek slider: pressing pauses (resumes on release if playback was asked for); dragging seeks as it goes, so the
  picture follows (`VPVM.OnPositionChanged`); a click seeks there.
- Mute toggle: when sound is off (muted or volume 0): volume 0 -> 1, unmute; else mute.
- Keys (no modifiers): Space play/pause, Left/Right -5/+5 s, Up/Down volume ±0.05, M mute; F11 or Alt+Enter
  fullscreen; Escape leaves fullscreen.
- Step back / forward: pause, then step one frame (queued up to ±60 steps).
- Position updates every 33 ms while playing.

## 7. Video trimmer

Sources: `VTW.axaml`, `VTW.cs`, `VTVM`, `VTS`, `VTT`, `ShareX.Tools/Controls/Media/NativeVideoThumbnails.cs`, `TH:1321-1329`.

### 7.1 Window

Title `ShareX - Video trimmer`; LawyerX `LawyerX - Video trimmer`. 900 x 720, min 760 x 620, centred. Opens with the
hotkey's file when there is one. No stored settings; the trim mode starts at Lossless.

### 7.2 Layout (`VTW.axaml:13-161`)

As the GIF trimmer (5.2) with these differences: heading `Video`; Button `Open video…`; the preview is the video
(black behind it once loaded; empty state `Film` 36 + `Open or drop a video to begin`); Play/Pause and the step buttons
are enabled with `CanEdit`; the position text is followed by `/` and the duration only (spacing 6); no output-size
row; a status line (row 5, Normal, wraps) when there is a status; `Lossless` (tooltip `Copies the original streams
without re-encoding. Cut points may shift to nearby keyframes.`) and `Re-encode` (tooltip `Re-encodes to H.264 / AAC
MP4 for exact cut points.`), both enabled when not exporting; primary button `Save trimmed video…` / `Cancel`.

### 7.3 Behaviour (`VTVM`)

- `CanEdit` = a video (duration > 0) and not exporting. `CanTrim` = CanEdit and (start ≥ 0.001 or end ≤ duration-0.001).
- Load: unload, clear, status `Preparing timeline previews…`, open with Media Foundation (paused at 0), duration and
  end set; then 12 filmstrip thumbnails at duration*i/12, each fitted in 160x90 (even sizes), decoded by a separate
  source reader (failures ignored); status cleared. Failure: `Windows could not play this video...{0}`.
- Start/End: seconds, start clamped to [0, end-0.001], end to [start+0.001, duration]; changing either moves the
  position there. Text boxes as 5.6 (no frame snapping).
- Playback stops (pauses and seeks) at the selection end; Play from outside the selection starts at the start.
- Step back/forward = Media Foundation frame step.
- Set start/end here = the position; Reset = 0, duration, position 0.
- Save trimmed video…: ffmpeg is looked up (0.2); missing -> the FFmpeg missing message. Extension = `.mp4` for
  Re-encode, else the input's; save dialog `Save trimmed video…`, name `{input}-trimmed{ext}`, `Video files` filter,
  in the input's folder. Status `Saving trimmed video…`; progress from `out_time_us=`. Success: progress 100, output
  set, `Saved: {path}`, the action-completed sound. Cancel: `Cancelled.` Failure: ffmpeg's error text.
- Arguments (`VTS:39-55`, each a separate argument): `-hide_banner -nostdin -v error -ss {start} -i {input} -t
  {end-start} -map 0:V:0 -map 0:a? -map_chapters -1` + Re-encode: `-c:v libx264 -preset fast -crf 18 -vf
  pad=ceil(iw/2)*2:ceil(ih/2)*2 -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart`, else `-map 0:s? -c copy
  -avoid_negative_ts make_zero`; then `-progress pipe:1 -nostats -n {temp}`. Times as `0.######` invariant. The
  output is written to `.sharex-trim-{guid}{ext}` beside the output and moved over it; an empty result is
  `FFmpeg did not produce an output video.`; the output may not be the input (`The trimmed video cannot replace the
  original video. Save it with a different file name or in another folder.`) and must have the mode's extension
  (`Use the {0} extension for this export mode.`).

## 8. Wiring in LawyerX

- Tools > Video menu entries become live; each opens its window (`Dialog::VideoConverter`, ...).
- Hotkey tasks `VideoConverter`, `VideoTrimmer`, `VideoThumbnailer`, `AnimatedGifTrimmer` open their windows.
- Task settings > Screen recorder > `Screen recording options...` opens the options window for the edited task.
- The tools read and write the default task settings (ShareX's `ToolsSettingsReference` for a default task);
  Screen recording options edits the task open in Task settings (a hotkey row or the defaults), and writes only
  `CaptureSettings.FFmpegOptions`.

## 9. Where LawyerX differs, and why

- **One window per tool.** ShareX opens a new window on every call; LawyerX raises the open one (as its other ports).
- **Hotkeys carry no file.** ShareX passes a file to the converter, trimmers and player when one comes with the task
  (watch folders, history); LawyerX's hotkeys have none, so the windows open empty.
- **Message boxes are in-window cards** (FFmpeg missing, trimmer errors), as the other ported windows do.
- **No "action completed" sound** after a trimmer saves: LawyerX does not play sounds yet.
- **No video-only fallback.** When Windows has no decoder for a file's audio, ShareX reopens it with the audio
  stream removed (`WindowsVideoOnlySource`); LawyerX shows the playback error for such files.
- **GIF colours.** LawyerX's GIF writer picks each frame's palette exactly when it has 256 colours or fewer, else with
  NeuQuant; ShareX's `GIFQuality.Adaptive` uses its own quantizer. Delays, loop count, disposal and sizes match.
- **WebP and GIF contact sheets** are encoded by ffmpeg from a PNG (LawyerX has no WebP encoder of its own).
- **Size limits.** GIFs whose screen is over 100 million pixels are refused (a small file can otherwise ask for
  gigabytes), and so is a GIF trimmer output size over that; the GIF trimmer keeps its frame checkpoints within
  256 MB.
- **Small windows.** The thumbnailer's Output panel scrolls when the window is too small for it.
- **Screen recording options** opened again from another task's settings raises the open window, which keeps the
  task it was opened for (ShareX opens a new modal window each time).
- **The player's controls** are drawn over the video in the same window (ShareX needs a popup above its video HWND).
- **Greyed:** every Screen recording option except the FFmpeg executable card, the tabs, Refresh devices and Reset
  (LawyerX records with Media Foundation), and `Get recorder devices`.
