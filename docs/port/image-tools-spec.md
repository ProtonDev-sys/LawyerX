# ShareX 22.5 image tools: 1:1 port spec

Eight windows of `ShareX.Tools`, specified for the Rust/egui rebuild: Image combiner, Image splitter, Image resizer,
Image converter, Image thumbnailer, Image watermark, Icon converter and Image comparer. Everything comes from the
ShareX 22.5 Avalonia source in `reference/sharex`; paths below are relative to that folder. Shared conventions (units,
theme colours, base control styles) are in `small-windows-spec.md` section 0 and are not repeated here.

**Fidelity target.** Same layout, controls, defaults, options and semantics as ShareX. Encoded files are not
byte-identical (ShareX encodes with Skia, LawyerX with its own encoders), except the `.ico` container of the Icon
converter, whose layout is specified to the byte and tested that way.

Short names used in citations:

| Short | File |
|---|---|
| `IC.axaml` / `IC.cs` / `ICVM` | `ShareX.Tools/Tools/ImageCombiner/ImageCombinerWindow.axaml` / `.axaml.cs` / `ImageCombinerViewModel.cs` |
| `ICO` / `ICC` | `.../ImageCombiner/ImageCombinerOptions.cs` / `ImageCombinerContracts.cs` |
| `IS.axaml` / `IS.cs` / `ISVM` | `ShareX.Tools/Tools/ImageSplitter/ImageSplitterWindow.axaml` / `.axaml.cs` / `ImageSplitterViewModel.cs` |
| `IR.axaml` / `IR.cs` / `IRVM` / `IRS` | `ShareX.Tools/Tools/ImageResizer/ImageResizerWindow.axaml` / `.axaml.cs` / `ImageResizerViewModel.cs` / `ImageResizerService.cs` |
| `CV.axaml` / `CV.cs` / `CVVM` / `CVS` | `ShareX.Tools/Tools/ImageConverter/ImageConverterWindow.axaml` / `.axaml.cs` / `ImageConverterViewModel.cs` / `ImageConverterService.cs` |
| `IT.axaml` / `IT.cs` / `ITVM` | `ShareX.Tools/Tools/ImageThumbnailer/ImageThumbnailerWindow.axaml` / `.axaml.cs` / `ImageThumbnailerViewModel.cs` |
| `IW.axaml` / `IW.cs` / `IWVM` / `IWS` | `ShareX.Tools/Tools/ImageWatermark/ImageWatermarkWindow.axaml` / `.axaml.cs` / `ImageWatermarkViewModel.cs` / `ImageWatermarkService.cs` |
| `IK.axaml` / `IK.cs` / `IKVM` / `IKS` | `ShareX.Tools/Tools/IconConverter/IconConverterWindow.axaml` / `.axaml.cs` / `IconConverterViewModel.cs` / `IconConverterService.cs` |
| `CP.axaml` / `CP.cs` / `CPVM` / `CPS` / `CPR` | `ShareX.Tools/Tools/ImageComparer/ImageComparerWindow.axaml` / `.axaml.cs` / `ImageComparerViewModel.cs` / `ImageComparisonService.cs` / `ImageComparisonResult.cs` |
| `SLD` | `ShareX.Tools/Controls/ImageComparisonSlider.cs` |
| `TH` | `ShareX/TaskHelpers.cs` |
| `TI` | `ShareX.Tools/Integration/ToolsIntegration.cs` |
| `SIH` / `SIO` / `SD` | `ShareX.HelpersLib/Helpers/SkiaImageHelpers.cs` / `SkiaImageHelpers.Operations.cs` / `SkiaDrawing.cs` |
| `TS` / `CS` | `ShareX.Avalonia/Theming/ToolStyles.axaml` / `ControlStyles.axaml` |

English strings come from `ShareX.Tools/Localization/Strings.resx` and are cited by resource key. Enum descriptions
(`GIFQuality_*`, `PNGBitDepth_*`, `BMPBitDepth_*`) come from `ShareX.HelpersLib/Localization/Strings.resx`.

## 0. What the eight windows share

### 0.1 Opening

- Hotkey tasks `ImageComparer`, `IconConverter`, `ImageCombiner`, `ImageSplitter`, `ImageResizer`, `ImageConverter`,
  `ImageWatermark`, `ImageThumbnailer` open the window (`TH:288-311`). Only the Combiner gets the hotkey's task
  settings (`OpenImageCombiner(null, safeTaskSettings)`, `TH:294-296`); the others take nothing.
- Every open makes a new window (`TI:271-275`, `Show(() => new XWindow(...))`), `WindowStartupLocation=CenterScreen`.
  **LawyerX:** one window per tool; opening it again raises it (as LawyerX's other dialogs).
- No window except the Combiner keeps anything: each opens with the defaults below.
- `RequestedThemeVariant = ThemeManager.GetCurrentTheme()` in every constructor: the current theme, not live.

### 0.2 Shared styles (`TS:3-37`)

| Class | Look |
|---|---|
| `Border.tool-panel` | `Background.Panel`, border 1 `Border`, radius 4, padding 12 (windows override padding to 16 or 0) |
| `TextBlock.section-heading` | font 15, `Text`, SemiBold (TextBlock default), vertically centred |
| `TextBlock.row-label` | Normal weight, `Text.Secondary`, vertically centred |
| `TextBlock.path-text` | Normal weight, `Text.Secondary`, trimmed with an ellipsis |

The Icon converter and Image comparer define the same looks locally as `converter-panel` / `comparer-panel` (no
padding default) and their own `path-text` / `section-heading` (`IK.axaml:19-36`, `CP.axaml:18-33`); the Icon
converter's heading has a 0,0,0,8 margin.

Base control sizes that apply here (ControlStyles; see `small-windows-spec.md` 0.3): Button 40 high, padding 10,6,
SemiBold-free (Normal) text, icon + text 8 apart where the XAML says `Spacing="8"`; TextBox, ComboBox and NumericUpDown
at least 40 high and stretched to their grid column; CheckBox and RadioButton text 13 SemiBold unless the XAML wraps the
text in a `TextBlock FontWeight="Normal"`. A TextBlock without its own weight is SemiBold (`CS:74-79`).

List boxes (`IC.axaml:49-69` and the same block in Resizer, Converter, Thumbnailer, Watermark):
`SelectionMode="Multiple"` (Avalonia's rules: a click selects that row only, Ctrl+click adds or removes a row,
Shift+click selects the range from the last row clicked; `SelectedItem` is the first selected), an item template of an `Image` icon (13, list
icon `Text.Secondary`, `CS:702-704`) then the full path, trimmed, 10 apart, margin 4,3. Selected rows: accent gradient
fill, `Accent.Foreground` text and icon (`CS:714-730`). The Combiner's row text is Normal weight; the others inherit
SemiBold.

Empty list hint (same block in five windows, `IC.axaml:70-82`): centred, not hit-testable, `DragDropUpload` icon 42 in
`Text.Secondary`, 8 below it the text "Drop images here or use the Add button" (`Text.Secondary`; Normal in the
Combiner, SemiBold elsewhere).

### 0.3 The list toolbar

`Add...` button (`Plus` icon + text, 8 apart), then the remove button (`Trash` icon only), each 8 apart; the count
text right-aligned in the rest ("{0} image" for one, "{0} images" otherwise, `ImageThumbnailerViewModel_One_image` /
`_Image_count`; the Combiner has its own keys with the same text). Remove is enabled when rows are selected or there is
a selected item. The Combiner adds Up (`ArrowUp`) and Down (`ArrowDown`) buttons.

`Add...` opens a multi-select file picker titled "Add images" with the "All images" filter. Every chosen path that
exists is appended, duplicates included (`ICVM:125-138`). Dropped files are appended the same way (`IC.cs:95-115`).

### 0.4 Output naming (Resizer, Converter, Thumbnailer, Watermark)

`Path.Combine(outputFolder, template.Replace("$filename", nameWithoutExtension))`, then
`Path.ChangeExtension(path, ext)` (`IRVM:370-374`). Consequences kept as they are:
- The template may contain folders; missing folders are created (`FileHelpers.CreateDirectoryFromFilePath`).
- `ChangeExtension` replaces whatever follows the last dot of the *result*: a source named `a.b.png` with
  `$filename_x` gives `a.b_x`, then `a.png`.
- Existing files are overwritten without asking (`FileMode.Create`).
- A source that no longer exists or cannot be decoded is skipped silently.
- After a run, the folder of the first output file opens with it selected (`FileHelpers.OpenFolderWithFile`).
- Errors set the window's message panel to the exception text.

### 0.5 Preview pane (Resizer, Converter, Watermark; `IR.axaml:72-106`)

A `tool-panel` with padding 0, clipped: a header strip (`Background.Toolbar`, bottom border 1 `Border`, padding 12,10)
holding the preview file path (`path-text`) and, right-aligned 10 apart, the size text (`Text.Secondary`, SemiBold).
Below it an indeterminate 4 high progress bar while a preview is being made, and the preview: an
`ImageComparisonSlider` with only `RightImage` set, `StretchDirection=DownOnly`, in a 12 margin, hand cursor; a left
click opens the preview in ShareX's image viewer (`IR.cs:95-106`). With no images, a centred `Image` icon 54 in
`Text.Secondary`.

Previews refresh 100 ms after the last change (`IRVM:291`), on a worker, newest wins (`_previewVersion`). The preview
file is the selected item, else the first (`PreviewFilePath`). Previews are made at most 1600 px on the long side
(`IRS:47`, `CVS:44`, `IWS:72`), from the full image.

`ImageComparisonSlider` with one image (`SLD:125-146`): fits the image in its bounds, never upscaled (DownOnly),
centred with rounded edges (`SLD:245-271`), over a checkerboard of 12 px cells #EBEBEB / #CDCDCD (`SLD:210-243`).
With two images (Comparer) the right image is drawn whole and the left one clipped to the left of the divider; the
divider is a 2 px white line, the handle a 34 x 52 rounded rectangle (radius 16), fill #E6232323, 2 px white border,
two 2 px white grip lines at x - 5 and x + 5 from top + 17 to bottom - 17 (`SLD:273-292`). Dragging with the left
button moves the divider (position 0..1 of the image width, default 0.5, `SLD:161-196`, `SLD:294-310`); the cursor is
SizeWestEast while both images are set.

### 0.6 Window title

| Window | Title (resx) |
|---|---|
| Combiner | "ShareX - Image Combiner" |
| Splitter | "ShareX - Image Splitter" |
| Resizer | "Image resizer" |
| Converter | "Image converter" |
| Thumbnailer | "ShareX - Image Thumbnailer" |
| Watermark | "Image watermark" |
| Icon converter | "ShareX - Icon Converter" |
| Comparer | "ShareX - Image Comparer" |

**LawyerX:** "LawyerX - Image combiner" style for all eight, as LawyerX's other windows.

## 1. Image combiner

Window 980 x 650, minimum 820 x 560 (`IC.axaml:13-16`). Background `Background.Main`; margin 16; rows `*,Auto`,
spacing 12 (`IC.axaml:19-20`).

Row 0: columns `440,*`, spacing 12 (`IC.axaml:21`).
- **Left** `tool-panel`, padding 12 (`IC.axaml:22-85`): rows `Auto,*`, spacing 10. Toolbar columns
  `Auto,Auto,Auto,Auto,*`, spacing 8: `Add...`, remove (`CanRemove`), up (`CanMoveUp`), down (`CanMoveDown`), count
  text (Normal, `Text.Secondary`, right). The list and the empty hint (section 0.2).
- **Right** rows `Auto,*`, spacing 12 (`IC.axaml:87`):
  - Layout `tool-panel`, padding 16, rows spacing 10 (`IC.axaml:88-128`):
    - "Layout" section heading.
    - Row columns `120,*`, spacing 10: row label "Orientation"; radio buttons "Horizontal" and "Vertical" (Normal
      text), 16 apart (`IC.axaml:91-101`).
    - Row columns `120,*,120,*`, spacing 10: "Alignment" label, ComboBox; "Spacing" label, NumericUpDown 0..1000,
      format "0" (`IC.axaml:102-113`). Alignment choices are "Top", "Center", "Bottom" when horizontal, else "Left",
      "Center", "Right" (`ICVM:104-106`).
    - Row columns `120,*,120,*`: "Wrap after" label, NumericUpDown 0..1000; CheckBox "Auto fill background" (Normal
      text) over the last two columns (`IC.axaml:114-126`).
  - Preview `tool-panel`, padding 16, clipped (`IC.axaml:130-148`): the combined image, `Stretch=Uniform` (scaled up
    and down), high quality. Without a preview: centred `Images` icon 46 and "Add at least two images to preview"
    (Normal, `Text.Secondary`), 8 apart.

Row 1, right-aligned: "Combine images" button with the `Combine` icon, enabled by `CanCombine` = at least 2 images and
not busy (`IC.axaml:152-161`, `ICVM:110`).

Behaviour:
- Selection is multiple; `SelectedImage` is the anchor item. Up/down move `SelectedImage` one place
  (`ICVM:167-189`). Remove removes the selected rows, else `SelectedImage`, then clears the selection
  (`ICVM:150-165`).
- Any list or option change re-renders the preview immediately (no delay) on a worker, newest wins
  (`ICVM:231-247`, `ICVM:270-298`). Fewer than two images clears it.
- Combine renders on a worker and sends the bitmap to `UploadManager.RunImageTask(output, taskSettings)`: the normal
  after-capture tasks of the task settings the window was opened with (`TH:1121-1128`).
- `StatusText` changes ("Combining images...", "Images combined and sent to the configured after-capture workflow.",
  errors) but no element shows it.

Settings JSON (`ICO:28-35`), saved in the task settings at `ToolsSettings.ImageCombinerOptions`, written back on every
option change (`ICVM:231-237`):

| Field | Type | Default |
|---|---|---|
| `Orientation` | `"Horizontal"` / `"Vertical"` (string enum) | `Vertical` |
| `Alignment` | `"LeftOrTop"` / `"Center"` / `"RightOrBottom"` | `LeftOrTop` |
| `Space` | int | 0 |
| `WrapAfter` | int | 0 |
| `AutoFillBackground` | bool | true |

Combining (`SIO:1773-1918`): images that fail to load are dropped; fewer than two loaded images gives nothing. For
image `i`, horizontal (vertical is the same with x and y swapped):
- With `WrapAfter > 0`, at `i % WrapAfter == 0` (and `i > 0`) the line breaks: x = 0, y += line size + space; the line
  size is the tallest of the next `WrapAfter` images. Without wrapping the line size is the tallest image.
- Offset across: LeftOrTop 0; Center `size/2 - h/2` (integer division each side); RightOrBottom `size - h`.
- Image at (x, y + offset); x += w + space.
The canvas is the bounding box of all rectangles (all start at 0, so its size is max right x max bottom), transparent.
With auto fill, the canvas is first cleared to the bottom-right pixel of the first image. Images are drawn source-over.

**LawyerX:** the hotkey row's own task settings are not passed through; the defaults' after-capture tasks are used.

## 2. Image splitter

Window width 680, minimum width 580, height sized to the content (`IS.axaml:13-16`). Margin 16, rows `Auto x4`, spacing
12 (`IS.axaml:19`).

- Row 0 `tool-panel` (padding 12): columns `Auto,*,Auto`, spacing 12: "Image" section heading (margin 0), path text,
  "Browse..." button (`IS.axaml:20-32`). The path binding's `TargetNullValue` "Choose an image to split" never shows:
  the path starts as an empty string, not null, so the text is empty until an image is chosen.
- Row 1 `tool-panel`: the same with "Output folder" (its "Choose an output folder" never shows either) (`IS.axaml:34-46`).
- Row 2 `tool-panel`, padding 16 (`IS.axaml:48-68`): rows spacing 14: "Split layout" heading; columns `*,Auto,*`,
  spacing 24: "Columns" row label over a NumericUpDown 1..100 (centred text), 6 apart; the grid size "{0} × {1}"
  (columns × rows) at 28 SemiBold in `Accent.Text`; "Rows" with its NumericUpDown.
- Row 3, right: "Split image" button with the `Split` icon, enabled by `CanProcess` (`IS.axaml:70-77`).

Defaults: rows 1, columns 1, no image, no folder (`ISVM:36-46`). `CanProcess` = not busy, the image file exists, the
folder exists, and rows > 1 or columns > 1 (`ISVM:54-55`).

- Browse (image) opens a single-file picker "Choose image"; choosing or dropping a file that exists sets the image and,
  if the folder is still empty, the folder to the image's folder (`ISVM:89-101`, `IS.cs:86-94`).
- Browse (folder) opens a folder picker "Choose output folder" starting in the current folder (`IS.cs:66-77`).
- Split (`ISVM:142-171`, `SIO:1921-1946`): tile size `w / columns` x `h / rows` (integer division; the remainder at the
  right and bottom is dropped); tiles row by row, left to right, saved as PNG named `{name}{i + 1}.png`, `i` from 0,
  in the output folder, overwriting. Then the folder opens with the first file selected. Errors are only logged.

## 3. Image resizer

Window 1180 x 650, minimum 960 x 560 (`IR.axaml:15-18`). Margin 16, rows `*,Auto`, spacing 12. Row 0 columns
`360,340,*`, spacing 12 (`IR.axaml:23`):

- Column 0: list `tool-panel` (padding 12), toolbar `Add...`, remove, count (section 0.3) (`IR.axaml:24-70`).
- Column 1: a stack, spacing 12 (`IR.axaml:108-172`):
  - `tool-panel` padding 16, rows spacing 10: "Resize image" heading; rows with columns `90,*`, spacing 10: "Width"
    NumericUpDown 1..10000; "Height" NumericUpDown 1..10000; "Resize mode" ComboBox Fill / Fit / Stretch.
  - `tool-panel` padding 16, rows spacing 10: "Output" heading; columns `110,*`: "Output format" ComboBox PNG / JPEG;
    when JPEG: "JPEG quality" Slider 0..100 with "{0}%" (min width 40, right) in columns `110,*,Auto`, and
    "Background color" ColorPicker (no alpha); "File name template" row label; TextBox; columns `*,Auto`, spacing 8:
    the output folder (`path-text`) and "Browse...".
  - Message `tool-panel` (padding 12), visible when there is a message, wrapped `Text.Secondary` text.
- Column 2: the preview pane (section 0.5). Its size text is "{w} × {h}" of the chosen size (`IRVM:111`).

Row 1, right: "Resize image" button with the `Resize` icon, enabled by `CanResize` = not busy, images, width and height
> 0, the folder exists and the template is not blank (`IRVM:105-106`).

Defaults (`IRVM:49-72`): 1920 x 1080, Fit, PNG, quality 90, background white, template `$filename_resized`, folder
empty until the first image is added (then its folder, `IRVM:132-135`). Adding selects the first image if none
(`IRVM:138-141`); removing selects the first remaining (`IRVM:169`).

Resize (`IRS:49-70`), output exactly width x height, transparent canvas:
- Stretch: the whole image to the whole canvas.
- Fit: scale `min(W/w, H/h)`, size `max(1, round(w*s))` x `max(1, round(h*s))` (round half to even), centred with
  integer division `(W - fw) / 2`; the rest transparent (`IRS:125-133`).
- Fill: source crop of the destination aspect, centred (`IRS:110-123`), drawn over the whole canvas.
Scaled draws use Mitchell cubic sampling (`SIH:38`, `SIH:251-266`). JPEG is flattened on the background colour first
(`IRS:96-108`). Preview size: the chosen size scaled to at most 1600 on the long side (`IRS:135-146`).

## 4. Image converter

Window 1180 x 650, minimum 960 x 560 (`CV.axaml:15-18`); the same three columns as the Resizer. Column 1 is a
vertical `ScrollViewer` (`CV.axaml:72-169`) holding:

- Output `tool-panel` padding 16, rows `Auto x7` spacing 10:
  - "Output" heading; "Output format:" (columns `110,*`) ComboBox PNG / JPEG / WebP / GIF / BMP (`CVVM:127`).
  - Row 2, by format (all in the same grid row, only one visible):
    - WebP: CheckBox "Lossless"; when lossy, "Quality:" Slider 0..100 "{0}%"; when lossless, "Compression effort:"
      Slider 0..100 "{0}" with the tooltip "Lower values encode faster. Higher values produce smaller files. All
      values preserve image quality.".
    - JPEG: "Quality:" Slider "{0}%".
    - PNG (spacing 8): "PNG bit depth:" ComboBox "Automatically detect" / "32 bit" / "24 bit"; "PNG compression
      level:" ComboBox 0..9 (tooltip "0 = no compression, 1 = fastest, 9 = smallest files. All levels are
      lossless."); "PNG filter:" ComboBox "Automatic (all filters)" / "No filtering" / "Sub (left pixel)" / "Up
      (pixel above)" / "Average (left and above)" / "Paeth (prediction)".
    - BMP: "BMP bit depth:" ComboBox "Automatically detect" / "32 bit" / "24 bit".
    - GIF: "Quality:" ComboBox of the five `GIFQuality` descriptions.
  - Row 3, JPEG only: "JPEG chroma subsampling:" ComboBox "4:2:0 (smaller files)" / "4:2:2 (balanced)" / "4:4:4 (full
    color resolution)" with a tooltip.
  - Row 4: "Background color:" ColorPicker when JPEG, PNG not 32 bit, or BMP not 32 bit (`CVVM:160`).
  - "File name template:" and its TextBox.
- A `tool-panel` padding 16 with the output folder and "Browse...".
- The message panel.

Row 1: "Convert images" button with the `Refresh` icon (`CV.axaml:208-214`). `CanConvert` = not busy, images, folder
exists, template not blank.

Defaults (`CVVM:66-105`): PNG; quality 90; WebP lossy, effort 75; PNG compression 1, filter automatic, bit depth
automatic; BMP 24 bit; JPEG 4:2:0; GIF Adaptive; background white; template `$filename_converted`.

Encoding (`CVS:134-192`):
- PNG: 24 bit is flattened on the background; Automatic writes RGB when the image has no transparent pixel, else RGBA;
  32 bit always RGBA; the chosen compression level and filter.
- JPEG: flattened on the background, quality, subsampling.
- WebP: lossy at quality, or lossless with effort.
- GIF: quantised by the chosen quality (`SIH:164-188`): Adaptive = adaptive palette with Sierra Lite dithering
  (255 colours plus transparency when any pixel has alpha < 128); Grayscale = a fixed 256-grey palette; Bit4 = octree 16
  colours; Default and Bit8 = octree 256 colours.
- BMP: 24 bit flattened; 32 bit (BITMAPV4HEADER with masks, sRGB); Automatic picks 32 bit when a pixel is transparent
  (`SIH:295-330`).
Extensions png, jpg, webp, gif, bmp (`CVS:110-118`). Images are read with EXIF orientation applied (`CVS:46-88`).
Preview: the converted image re-decoded, at most 1600 on the long side (CatmullRom); the size text is the source size.

**LawyerX:** WebP output is listed greyed "Not in LawyerX yet" (no WebP encoder).

## 5. Image thumbnailer

Window 900 x 590, minimum 760 x 520 (`IT.axaml:13-16`). Row 0 columns `*,360`, spacing 12.
- Column 0: the list `tool-panel` (section 0.3).
- Column 1, stack spacing 12:
  - `tool-panel` padding 16: "Thumbnail size" heading; columns `90,*`: "Width" 1..10000, "Height" 1..10000; columns
    `90,*,Auto`: "JPEG quality" Slider 0..100 with "{0}%" (Normal, min width 40).
  - `tool-panel` padding 16: "Output" heading; "File name template" label; TextBox (placeholder `$filename_th`); folder
    path and "Browse...".
  - Message panel.
- Row 1: "Generate thumbnails" button with the `Images` icon (`IT.axaml:114-120`).

Defaults: 150 x 150, quality 90, `$filename_th` (`ITVM:44-57`). No preview. Generate shows "Generating thumbnails...",
then "Generated {0} thumbnail." / "Generated {0} thumbnails." or "Generation failed: {0}" (`ITVM:146-174`).

Thumbnail (`SIH:370-382`): cover crop. Scale `max(W/w, H/h)`, the centred source rectangle `W/s x H/s`, drawn to
W x H with Mitchell; flattened on white; JPEG 4:2:0 at the quality; always `.jpg`. Removing clears the selection
(unlike the Resizer).

## 6. Image watermark

Window 1220 x 700, minimum 1000 x 600 (`IW.axaml:15-18`). Row 0 columns `340,360,*`. Column 1 is a vertical
`ScrollViewer` with:
- `tool-panel` padding 16, stack spacing 10 (`IW.axaml:75-151`): "Watermark" heading; columns `110,*`: "Watermark
  type" ComboBox Text / Image;
  - Text: "Text" TextBox; "Font size" NumericUpDown 1..500; "Color" ColorPicker (left aligned, no alpha).
  - Image: "Image" row: path text and "Browse..." (columns `110,*,Auto`, spacing 8); "Scale" Slider 1..100 "{0}%".
  - "Position" ComboBox of nine (Top left, Top center, Top right, Middle left, Center, Middle right, Bottom left, Bottom
    center, Bottom right); "Margin" NumericUpDown 0..10000; "Opacity" Slider 0..100 "{0}%"; "Rotation" Slider -180..180
    "{0}°".
- Output `tool-panel` as the Resizer's (PNG / JPEG, quality, background, template, folder).
- Message panel.
Column 2: the preview pane; its size text is the source size. Row 1: "Apply watermark" with the `Stamp` icon.

Defaults (`IWVM:52-95`): Text, "Watermark", 48, white text, scale 25, Bottom right, margin 24, opacity 70, rotation 0,
PNG, quality 90, white background, `$filename_watermarked`. `CanApply` also needs a valid watermark: non-blank text, or
an existing image file (`IWVM:146-155`).

Applying (`IWS:101-114`):
- Text (`IWS:138-162`): lines split on `\n` (`\r` removed); the default typeface at the font size, with per-character
  fallback fonts; the bitmap is (widest line + 4) x (line height x lines + 4); each line drawn at x 2, baseline
  `2 - ascent + i * lineHeight`, in the text colour with alpha `round(opacity / 100 * 255)`, antialiased.
- Image (`IWS:219-234`): scale `min(W * p / w, H * p / h)` with `p = scale / 100`, size rounded, drawn with alpha
  `round(opacity * 2.55)`.
- Rotation (`IWS:236-253`): `angle % 360`; below 0.01 none; else the bitmap grows to the rotated bounding box (ceil, in
  doubles: a 90 degree turn of 40 x 10 is 11 x 40) and is rotated about its centre.
- Position (`IWS:255-276`): left = margin, right = `W - w - margin`, centre = `(W - w) / 2`, same for y.
- The watermark is drawn source-over at that point (may fall outside).
Preview: the source scaled to at most 1600, margin and font size scaled with it (`IWS:74-99`).

**LawyerX:** the colour pickers are a swatch button with a picker popup (Avalonia's ColorPicker flyout is not
reproduced).

## 7. Icon converter

Window 860 x 570, minimum 720 x 500 (`IK.axaml:13-16`). Rows `Auto,*,Auto`, spacing 12, margin 16.
- Row 0 `converter-panel` padding 12: "Image" heading, path text or "No image selected", "Browse..." (`IK.axaml:40-55`).
- Row 1 columns `340,*`, spacing 12:
  - Options panel padding 16, stack spacing 20: "Sizes" heading (margin bottom 8) over a 2 x 3 grid (spacing 12 x 10) of
    check boxes "16 pixels", "32 pixels", "48 pixels", "64 pixels", "128 pixels", "256 pixels" (Normal text, all on);
    "Bit depth" heading over radio buttons "8 bits (256 colors)" and "32 bits (16.7M colors)" (32 on), 8 apart.
  - Preview panel, clipped, margin 16: without an image, centred `FileImage` icon 46, "Drop an image here" (16,
    `Text`, SemiBold) and "or use Browse to choose a file" (Normal), 10 apart; with one, the image (Uniform, margin 8)
    over "{w} × {h} pixels" (Normal), 12 apart.
- Row 2 columns `*,Auto`: the status text (Normal, wrapped) and "Convert..." with the `FileDownload` icon. The button is
  enabled when there is an image, a size is chosen, and nothing is running (`IKVM:167`).

Behaviour: Browse is a single-file picker "Select image"; drops load the first file (ignored while busy). Loading uses
plain `SKBitmap.Decode` (no EXIF rotation) and reports "The selected file could not be loaded as an image." or "Failed
to load image: {0}" in the status. Convert shows "Creating icon...", builds the icon, then a save dialog "Save icon as"
(file name `{name}.ico`, type "Icon file" `*.ico`); after saving "Icon saved to {0}", after cancelling an empty status.
The cursor is Wait while busy.

Icon (`IKS:41-335`): sizes sorted ascending; each made by fitting the image inside a transparent square (CatmullRom),
centred (float offsets). Entries: 256 is PNG (RGBA, or indexed 8-bit when 8 bits); the others are BMP DIBs: a 40-byte
BITMAPINFOHEADER (width, height x 2, 1 plane, 8 or 32 bpp, BI_RGB, image size = XOR + AND rows, 0, 0, colours 256 or
0, 0), the 8-bit palette (256 x BGRA0), XOR rows bottom-up (32 bpp straight BGRA; 8 bpp indices, rows padded to 4),
then the AND mask bottom-up (bit set when alpha < 128, MSB first, rows padded to 4). The 8-bit palette: index 0
transparent, 1..252 a 6 x 7 x 6 cube (`1 + r*42 + g*6 + b` with r = `(R*5+127)/255`, g = `(G*6+127)/255`, b =
`(B*5+127)/255`), 253..255 greys. Directory: reserved 0, type 1, count; entries width/height (0 for 256), 0 colours,
0 reserved, planes 1, bpp, size, offset; data in the same order.

## 8. Image comparer

Window 1180 x 760, minimum 900 x 600 (`CP.axaml:12-15`). Rows `Auto,*`, spacing 12, margin 16.
- Row 0 columns `*,*`, spacing 12: two `comparer-panel` (padding 12) with "Image 1" / "Image 2" (16, `Text`,
  SemiBold), the path or "No image selected", and "Choose..." (`CP.axaml:37-67`).
- Row 1 `comparer-panel`, clipped: a header (`Background.Toolbar`, bottom border, padding 16,12) with radio buttons
  "Slider" and "Diff View" (16 apart) and, right-aligned, the similarity text (16 SemiBold): "Similarity: -" until two
  images, then "Similarity: {0:0.##}%", green #10B981 at 100 %, else white (in both themes) (`CPVM:196-225`). Below,
  on `Background.Panel`: "Select Image 1 and Image 2 to show the comparison preview." (16, Normal, centred) until both
  are loaded; then the slider control (left = image 1, right = image 2, margin 12, scales both ways) or the diff image
  (Uniform, margin 12).

Choose opens "Select Image {n}"; the file is read with plain decoding; failures set a status nobody sees. No drag and
drop. Previews are at most 2048 on the long side (linear, `CPVM:233-252`).

Diff (`CPS:32-145`): canvas `max(w1, w2)` x `max(h1, h2)`; the diff preview is that size scaled to at most 2048,
black; within the common area each differing source pixel paints its preview pixel white; preview rows that reach
past the common height, and columns past the common width, are all white. Matching = equal BGRA (premultiplied) words
in the common area; similarity = matching / (max width x max height) x 100.

## 9. LawyerX differences (all eight)

- One window per tool (raised when opened again), titles "LawyerX - ...".
- The preview click (Resizer, Converter, Watermark) would open ShareX's image viewer, which LawyerX does not have yet:
  no hand cursor, tooltip "Not in LawyerX yet".
- Images are decoded with Windows Imaging Component; EXIF orientation is not applied yet.
- Colour pickers: swatch + popup picker.
- The Image converter's preview decodes the PNG and GIF it would write; JPEG and BMP previews (and the Resizer's and
  Watermark's JPEG previews) are the image flattened on the background colour: JPEG artefacts are not shown.
- Scaling widens its filter when shrinking (each output pixel reads every source pixel under it); ShareX's plain
  Mitchell and Catmull-Rom sampling aliases on large reductions.
- The Image combiner's preview texture is at most 2048 px on its long side; ShareX encodes the full image to PNG.
- Each change of the Image combiner's options is written to the settings file at once; ShareX keeps it in memory until
  it saves its settings.
- Closing the Image combiner while "Combine images" is still running drops that result; ShareX still runs the
  after-capture tasks.
- The combined image runs the default after-capture tasks, also when the window was opened by a hotkey with its own
  task settings.
- Remove, Up and Down act on the rows clicked. ShareX acts by path, so with the same file listed twice it removes or
  moves the first copy.
- Number boxes step once per wheel notch while they have focus.
- Dropping files on a tool window uses winit's file drop events, new in LawyerX; it is not covered by the headless
  tests.
- The Icon converter's .ico structure (directory, headers, palette, masks) is ShareX's byte for byte; semi-transparent
  pixel values can differ by a unit or two (ShareX reads them back from premultiplied pixels) and the 8-bit PNG entry's
  deflate stream differs (same pixels).
- GIF: the transparent colour is palette index 0 (ShareX puts it last). The quantisers are LawyerX's own: an exact
  palette when the image has 256 colours or fewer, else NeuQuant, with Sierra Lite dithering for Adaptive; Grayscale is
  ShareX's luminance ramp exactly. The five choices are kept.
