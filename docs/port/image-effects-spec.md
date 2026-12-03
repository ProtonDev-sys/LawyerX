# ShareX 22.5 image effects: spec for the LawyerX port

Source: `reference/sharex/ShareX.ImageEffectsLib` (abbreviated **IEL**) and the helpers it calls in
`ShareX.HelpersLib` (**HL**). Paths below are relative to those folders. Sizes are Avalonia DIPs.

What is ported: the three windows (ImageEffectsWindow, ImageEffectPackagerWindow,
ImageEffectsConfirmationWindow), the options panel and gradient editor they use, all 51 effects,
presets as ShareX stores them, `.sxie` packages, the "Add image effects" after-capture task, the
"Image effects" hotkey/tool, and the Task settings button "Image effects configuration...".

## 1. Data model and JSON

### 1.1 Where presets live

`TaskSettings.ImageSettings` (`ShareX/TaskSettings.cs:362-367`):

| Field | Type | Default |
|---|---|---|
| `ImageEffectPresets` | list of `ImageEffectPreset` | `[ImageEffectPreset.GetDefaultPreset()]` |
| `SelectedImageEffectPreset` | int | 0 |
| `ShowImageEffectsWindowAfterCapture` | bool | false |
| `ImageEffectOnlyRegionCapture` | bool | false |
| `UseRandomImageEffect` | bool | false |

`GetDefaultPreset()` (IEL `ImageEffectPreset.cs`): Name `""`, effects `Canvas{Margin 0,0,0,30}` then
`DrawText{Offset 0,0, UseGradient true}` (all else default). LawyerX's
`res/sharex-task-defaults.json` already holds this preset exactly as Json.NET writes it.

### 1.2 Preset

`{"Name": "", "Effects": [ ... ]}`. `ToString()` is `Name`, or `"Name"` when empty (the After
capture menu shows that). `ApplyEffects(bmp)` copies the bitmap, then runs each *enabled* effect in
order, each taking the previous result; a null result stops the chain.

### 1.3 Effect

Json.NET with `TypeNameHandling.Auto` on the list items: every effect object starts with
`"$type": "ShareX.ImageEffectsLib.<Class>, ShareX.ImageEffectsLib"`, then its own properties in
declaration order, then `"Enabled": true|false`. `Name` (custom display name) is written only when not
empty (`DefaultValueHandling.Ignore`, `ImageEffect.cs:38-40`). Both `Enabled` and `Name` are
`[Browsable(false)]` (not in the options panel).

Value encodings (Json.NET uses each type's TypeConverter):

| Type | JSON | Example |
|---|---|---|
| `Color` | string: known colour name, or `"R, G, B"`, or `"A, R, G, B"` | `"Red"`, `"235, 235, 235"`, `"125, 0, 0, 0"`, `"Transparent"` |
| `Point` | `"X, Y"` | `"-5, 0"` |
| `Size` | `"W, H"` | `"0, 0"` |
| `ImageMargins` | `"L, T, R, B"` (one value = all four) | `"0, 0, 0, 30"` |
| `ImageFont` | `"Name, Size<unit>[, style=Bold, Italic]"`, units pt px in world display doc mm | `"Arial, 11.25pt"` |
| enum | its name | `"BottomRight"` |
| flags enum (`ImageSides`) | names joined by `", "` | `"Top, Bottom, Left, Right"` |
| `GradientInfo` | `{"Type": "Vertical", "Colors": [{"Color": c, "Location": 0.0}, ...]}` | |
| numbers, bools, strings | plain | |

LawyerX keeps unknown `$type`s and unknown fields when it rewrites a preset (lossless round trip).

`DisplayName` of an effect (`ImageEffect.ToString`, `ImageEffect.cs:51-67`): the custom `Name` if set,
else the localized effect name, plus `": " + GetSummary()` when the summary is not empty. Each summary
is listed in §4.

### 1.4 `.sxie` packages (`ImageEffectPackager.cs`)

A zip. `Config.json` (UTF-8, the preset serialized with type names) plus, when an assets folder is
given and exists, every image file under it (recursive), stored under the path relative to the assets
folder's *parent* (so entries start with the asset folder's name). Extract: entries that are image
files are extracted to the destination (the ShareX image effects folder, overwrite on, at most
100 000 000 bytes in total); `Config.json` (case-insensitive, at the root) is read as the preset JSON
and returned; other entries are skipped. Image file = ShareX's `FileHelpers.IsImageFile` extensions
(jpg jpeg png gif bmp ico webp, `FileHelpers.cs:42`).

The image effects folder is `<personal folder>/ImageEffects` (`ShareX/Infrastructure/AppPaths.cs:100`).
LawyerX: `<LawyerX home>/ImageEffects`.

Import (`ShareX/TaskHelpers.cs:2694-2716`): extract, open the preset window (singleton) importing the
JSON; when the default task's After capture tasks do not include AddImageEffects, ask
"Would you like to enable image effects?\n\nYou can later disable it from "After capture tasks" menu."
(Yes/No) and add it on Yes. The CLI form is `-ImageEffect "<file>.sxie"`.

Imported presets are sanitized (`ImageEffectsViewModel.cs:461-475`): an `ImageLocation` (Image),
`ImageFilePath` (Background image) or `ImageFolder` (Particles) not inside the image effects folder is
cleared. An import whose preset has no effects is ignored.

Path safety (`ImageEffectPathHelpers.cs`): file paths used by effects are expanded (ShareX folder
variables), file:// URIs become local paths, UNC and device paths are refused, relative paths are
taken from the program folder, and a path through a reparse point (symlink/junction) is refused.

## 2. Pixel conventions

- ShareX's bitmaps are Skia BGRA premultiplied; every per-pixel loop goes through `SkiaPixelBuffer`
  (HL `SkiaPixelBuffer.cs`), which hands out **straight (unpremultiplied) BGRA**. LawyerX's `Bitmap` is
  straight BGRA, so loops port directly.
- Canvas drawing (DrawImage, paths, gradients) is Skia: source-over, antialiased, premultiplied.
  LawyerX draws these with tiny-skia, which is a port of the same raster pipeline.
- Colour matrices (`ImageColorMatrix.CreateFilter`, HL `ImageColorMatrix.cs`): values are stored
  row-vector (GDI+ layout: `values[input][output]`, row 4 is the offset) and transposed for Skia.
  Skia applies the matrix to **unpremultiplied** colour in 0..1, offsets in 0..1, then clamps to 0..1.
  So for each pixel (r, g, b, a in 0..1):
  `out_c = r*m[0][c] + g*m[1][c] + b*m[2][c] + a*m[3][c] + m[4][c]`, clamped, c in {R, G, B, A}.
  The result is drawn onto a fresh transparent bitmap (source-over onto transparent = copy).
- `RandomFast.Next(min, max)` and `Next(max)` are **inclusive** of max (HL `RandomFast.cs`).
- `CreateEmptyBitmap(dw, dh)` = transparent bitmap of size (w + dw, h + dh).
- `Helpers.GetPosition(placement, offset, background, object)` (HL `Helpers.cs:480-511`):
  midX = round(bw/2 - ow/2), midY likewise, right = bw - ow, bottom = bh - oh;
  TopLeft (ox, oy), TopCenter (midX, oy), TopRight (right - ox, oy), MiddleLeft (ox, midY),
  MiddleCenter (midX, midY), MiddleRight (right - ox, midY), BottomLeft (ox, bottom - oy),
  BottomCenter (midX, bottom - oy), BottomRight (right - ox, bottom - oy). Rounding is .NET's
  banker's rounding (`Math.Round`).
- `ApplyAspectRatio(w, h, bmp)` (HL `SkiaImageHelpers.Operations.cs:2174`): w = 0 → round(h / bmpH * bmpW);
  h = 0 → round(w / bmpW * bmpH); else as given.
- `ResizeImage(bmp, w, h)` (HL `SkiaImageHelpers.cs:70`): returns the source when w < 1 or h < 1 or
  the size is unchanged; else draws with Mitchell cubic sampling (B = C = 1/3) to exactly w × h.
- `ResizeImage(bmp, w, h, allowEnlarge, center, backColor)` (`:100`): scale = min(w/bw, h/bh), capped at 1
  without enlarge; resized = max(1, trunc(b * scale)); placed centred (integer division) on a w × h
  canvas cleared to backColor.
- `CropBitmap(bmp, rect)` (`:60`): null (effect keeps the input) unless the rect is non-empty and
  inside the bitmap.
- Gradient paint (HL `SkiaDrawing.Gradient`, `SkiaGradientExtensions.GetSkiaPaint`): stops sorted by
  location, positions = location / 100, linear, clamp. Horizontal: (L,T)→(R,T); Vertical: (L,T)→(L,B);
  ForwardDiagonal: (L,T)→(R,B); BackwardDiagonal: (R,T)→(L,B). One stop = solid; none = transparent.
- Dash styles (`SkiaDrawing.DashEffect`, w = stroke width): Dash [3w, w], Dot [w, w], DashDot
  [3w, w, w, w], DashDotDot [3w, w, w, w, w, w], Solid/Custom none.
- `DrawRectangleProper(paint, x, y, w, h)`: stroke rect inset by width/2, size reduced by width.
- `AddRoundedRectangleProper(rect, radius, penWidth = 1)`: rect inflated by -penWidth/2, then a round
  rect with radius (both radii).
- `FillClosedCurve(points)` (Catmull-Rom with tension 1/6): for each i, cubic from p[i] to p[i+1] with
  controls p[i] + (p[i+1] - p[i-1])/6 and p[i+1] - (p[i+2] - p[i])/6, closed; fewer than 3 points =
  polygon.
- Text (`SkiaDrawing.MeasureText/DrawText/TextPath`): font = family + bold/italic, size in pixels
  (pt × 96/72). Lines split on `\n` (`\r` removed). Measure: width = ceil(max line advance), height =
  ceil(lines × spacing) where spacing = descent − ascent + leading. A line's baseline is
  y − ascent + i × spacing. Underline: rect at baseline + underlinePosition (else size/10), thickness
  (else size/16); strikeout at baseline + strikeoutPosition (else −size/3).
- `NameParser(NameParserType.Text)` expands the text (`%width`, `%height` and the usual date/time
  tokens) with the image's width and height.

## 3. Effects catalogue

Order and categories as the Add effect menu (`Presentation/ImageEffectCatalog.cs:45-54`):

- **Drawings**: Background, Background image, Border, Checkerboard, Image, Particles, Text, Text watermark
- **Manipulations**: Auto crop, Canvas, Crop, Flip, Force proportions, Resize, Rotate, Rounded corners, Scale, Skew
- **Adjustments**: Alpha, Black & white, Brightness, Color matrix, Colorize, Contrast, Gamma, Grayscale,
  Hue, Inverse, Polaroid, Replace color, Saturation, Selective color, Sepia
- **Filters**: Blur, Color depth, Convolution matrix, Edge detect, Emboss, Gaussian blur, Glow,
  Mean removal, Outline, Pixelate, Reflection, RGB split, Shadow, Sharpen, Slice, Smooth, Torn edge,
  Wave edge

Effect display names come from `Localization/Strings.resx` `ImageEffect_<Class>` (English shown above);
property labels `ImageEffectProperty_<Name>`, descriptions (tooltips) `ImageEffectPropertyDescription_<Class>_<Name>`,
enum values `ImageEffectEnum_<Type>_<Value>` (§5).

## 4. Effects: parameters, defaults and maths

Notation: properties in declaration order (that is also the panel order). "Clamp" is the setter's
clamp, applied when the value is set (also on JSON load). Summary = `GetSummary()`.

### 4.1 Adjustments (IEL `Adjustments/*.cs`, matrices in HL `SkiaColorMatrixManager.cs`)

Grey weights rw = 0.212671, gw = 0.715160, bw = 0.072169. Matrices written as rows m[0..4]
(inputs R, G, B, A, offset), columns (outputs R, G, B, A); omitted entries are identity.

| Effect | Properties (default) | Maths | Summary |
|---|---|---|---|
| Alpha | Value (1), Addition (0) | m[3][3] = Value, m[4][3] = Addition | `"{Value}, {Addition}"` |
| Black & white | none | rows 0-2 = (1.5, 1.5, 1.5, 0), offsets (−1, −1, −1, 0) | |
| Brightness | Value (0) | offsets (V, V, V, 0) | `Value` |
| Color matrix | Rr 1, Rg 0, Rb 0, Ra 0, Ro 0, Gr 0, Gg 1, Gb 0, Ga 0, Go 0, Br 0, Bg 0, Bb 1, Ba 0, Bo 0, Ar 0, Ag 0, Ab 0, Aa 1, Ao 0 | m = [[Rr, Gr, Br, Ar], [Rg, Gg, Bg, Ag], [Rb, Gb, Bb, Ab], [Ra, Ga, Ba, Aa], [Ro, Go, Bo, Ao]] (so Red = R·Rr + G·Rg + B·Rb + A·Ra + Ro) | |
| Colorize | Color (Red), Value (0) | r,g,b = Color/255, inv = 1 − V: row0 = (inv + V·r·rw, V·g·rw, V·b·rw), row1 = (V·r·gw, inv + V·g·gw, V·b·gw), row2 = (V·r·bw, V·g·bw, inv + V·b·bw) | `"{R}, {G}, {B}"` |
| Contrast | Value (1) | diagonal (V, V, V, 1) | `Value` |
| Gamma | Value (1), tooltip "Min 0.1, Max 5.0" | V clamped 0.1..5 at apply; table t[x] = clamp(round(255·(x/255)^(1/V))) on R, G, B (alpha kept) | `Value` |
| Grayscale | Value (1) | row0 = (rw·V)×3, row1 = (gw·V)×3, row2 = (bw·V)×3 | `Value` |
| Hue | Angle (0), "From 0 to 360" | a = Angle·π/180, c = cos a, s = sin a; row0 = (rw + c(1−rw) − s·rw, rw − c·rw + 0.143s, rw − c·rw − s(1−rw)); row1 = (gw − c·gw − s·gw, gw + c(1−gw) + 0.14s, gw − c·gw + s·gw); row2 = (bw − c·bw + s(1−bw), bw − c·bw − 0.283s, bw + c(1−bw) + s·bw) | `"{Angle}°"` |
| Inverse | none | diagonal (−1, −1, −1, 1), offsets (1, 1, 1, 0) | |
| Polaroid | none | row0 = (1.438, −0.062, −0.062), row1 = (−0.122, 1.378, −0.122), row2 = (−0.016, −0.016, 1.483), offsets (−0.03, 0.05, −0.02, 0) | |
| Replace color | SourceColor (White), AutoSourceColor (false), TargetColor (Transparent), Threshold (0) | in place: auto → source = pixel 0. Threshold 0: pixel == source (all four channels) → target. Else when \|ΔR\|+\|ΔG\|+\|ΔB\| ≤ Threshold → target (alpha ignored in the test) | |
| Saturation | Value (1) | k = 1 − V: row0 = (k·rw + V, k·rw, k·rw), row1 = (k·gw, k·gw + V, k·gw), row2 = (k·bw, k·bw, k·bw + V) | `Value` |
| Selective color | LightColor (White), DarkColor (Black), PaletteSize (10, clamped 2..100 at apply) | palette i = 0..n−1: Lerp(light, dark, i/(n−1)) per channel truncated to int; key = PerceivedBrightness = trunc(√(0.299R² + 0.587G² + 0.114B²)), first colour per key kept. Each pixel: the palette entry with the closest key (ties: the later one, `Aggregate` with `<`) sets R, G, B; alpha kept | |
| Sepia | Value (1) | row0 = (.393, .349, .272)·V, row1 = (.769, .686, .534)·V, row2 = (.189, .168, .131)·V | `Value` |

### 4.2 Filters (IEL `Filters/*.cs`, HL `SkiaImageHelpers.Operations.cs`, `SkiaConvolutionMatrixManager.cs`)

**Convolution** (`SkiaConvolutionMatrixManager.Apply`): for each pixel, sum kernel[fy][fx] × source at
(clamp(x + fx − ox), clamp(y + fy − oy)) for R, G, B (and A when ConsiderAlpha) in doubles; add Offset;
clamp 0..255; cast `(byte)` (truncate). Alpha = source alpha unless ConsiderAlpha. Origin = (size−1)/2.

| Effect | Properties (default) | Maths | Summary |
|---|---|---|---|
| Blur | Radius (15; setter: max(3), even → +1) | `BoxBlur(range = Radius)` in place: if range > 1 (even → +1): passes H, V, H, V. Each pass slides a window of `range` (half = range/2) over the row/column clamped to the image (no edge repeat): sum R, G, B, A of pixels with `Bgra != 0` but `hits` counts every pixel in the window; out = (byte)(sum / hits) per channel | `Radius` |
| Color depth | BitsPerChannel (4; clamp 1..8) | n = 2^bits, interval = 255/(n−1); c = (byte)round(round(c/interval)·interval) for R, G, B | `"{n} bit"` / `"{n} bits"` |
| Convolution matrix | X0Y0 0, X1Y0 0, X2Y0 0, X0Y1 0, X1Y1 1, X2Y1 0, X0Y2 0, X1Y2 0, X2Y2 0 (ints), Factor (1.0, double), Offset (0, byte) | kernel[row][col] = X{col}Y{row} / Factor, convolution with Offset | |
| Edge detect | none | rows (−1,−1,−1), (0,0,0), (1,1,1), Offset 127 | |
| Emboss | none | all −1, centre 4, the four edge-neighbours 0, Offset 127 | |
| Gaussian blur | Radius (15; min 1) | size = 2r+1, σ = r/3; 1-D weights G(i − r) normalised to sum 1; horizontal pass then vertical pass, each a full convolution with ConsiderAlpha (bytes in between) | `Radius` |
| Glow | Size (20; min 0), Strength (1; min 0.1), Color (White), UseGradient (false), Gradient (ForwardDiagonal, random of 2 presets†), Offset (0,0) | `AddGlow`: blur = size > 0 ? AddCanvas(bmp, size) then BoxBlur(size) : bmp. Mask = gradient ? CreateGradientMask(blur, gradient, strength) : Mask(strength, color) matrix (rgb ← colour, a ← a·colour.A/255·strength). Result = mask-size canvas grown by \|offset\|; mask drawn at (max(0, ox), max(0, oy)), the original at (max(size, −ox + size), max(size, −oy + size)) | `Size` |
| Mean removal | none | all −1/1 (weight 9: factor 1), centre 9 | |
| Outline | Size (1; min 1), Padding (0; min 0), Color (Black), OutlineOnly (false) | `MakeOutline(bmp, min = Padding, max = Padding + Size + 1)`: for each pixel the distance d to the nearest pixel with alpha 255 within a square of radius max (d = √(min d²), start (max²+1)). If min < d < max: alpha 255, or 255(d − min) when d − min < 1, or 255(max − d) when max − d < 1; colour = Color. Outline only → that layer; else the layer is drawn over the image | `Size` |
| Pixelate | Size (10; min 2), BorderSize (0; min 0), BorderColor (Black) | in place blocks from (0,0): each channel average weighted by alpha/255 (colour / weight sum, alpha = Σ(a·a/255) / pixel count), cast to byte. Border: when BorderSize > 0 and colour visible, a size×size tile with a stroked rect (DrawRectangleProper, width BorderSize) is tiled over the image | `Size` |
| Reflection | Percentage (20; clamp 1..100), MaxAlpha (255; 0..255), MinAlpha (0; 0..255), Offset (0), Skew (false), SkewSize (25) | `AddReflection`: h = max(1, trunc(H·p/100)); the image flipped vertically, its bottom h rows, alpha = min(a, trunc(max − (max − min)·y/max(1, h−1))). Skew → `AddSkew(refl, SkewSize, 0)`. Result w = reflection width, h = H + h' + Offset; the image at (0,0), the reflection at (0, H + Offset) | `Percentage` |
| RGB split | OffsetRed (−5,0), OffsetGreen (0,0), OffsetBlue (5,0) | new bitmap: R from (x − oR) clamped, G from (x − oG), B from (x − oB); out = (B·aB/255, G·aG/255, R·aR/255, (aR + aG + aB)/3) integer maths | |
| Shadow | Opacity (0.6; clamp 0.1..1), Size (10; min 0), Darkness (0), Color (Black), Offset (0,0), AutoResize (true) | `AddShadow(opacity, size, darkness + 1, …)`: shadow = Mask(opacity, color) of the image drawn into a canvas grown by 2·size at (size, size); BoxBlur(size) when size > 0; when darkness > 1 alpha × darkness (Alpha matrix). AutoResize: canvas grown by \|offset\|, shadow at (max(0, ox), max(0, oy)), image at (max(size, −ox + size), max(size, −oy + size)). Else original size: shadow at (−size + ox, −size + oy), image at (0,0) | `Size` |
| Sharpen | none | weight 11, factor 3: centre 11/3, the four edge-neighbours −2/3, corners 0 | |
| Slice | MinSliceHeight (10; min 1), MaxSliceHeight (100; min 1), MinSliceShift (0), MaxSliceShift (10) | min/max sorted. y = 0; while y < H: h = Next(min, max); 50 %: x = Next(−maxShift, −minShift) else Next(minShift, maxShift); rows y..y+h drawn at x; y += h | `"{Min}, {Max}"` (heights) |
| Smooth | none | weight 1, factor 9: all 1/9 | |
| Torn edge | Depth (15), Range (20), Sides (Top, Bottom, Left, Right), CurvedEdges (true) | `TornEdges(depth, range, sides, curved, random = true)`: see §4.5 | `"{Depth}, {Range}"` |
| Wave edge | Depth (15), Range (20), Sides (all four) | `WavyEdges`: see §4.5 | `"{Depth}, {Range}"` |

† Glow and Text pick their default gradient with `RandomFast.Next(0, 2)` (0, 1 or 2): (0,187,138)→(0,105,163),
(255,3,135)→(255,143,3) or (184,11,195)→(98,54,255), stops at 0 and 100.

`CreateGradientMask(bmp, gradient, opacity)`: the gradient drawn over a bitmap the image's size; each
pixel's alpha = min(255, trunc(srcA × gradA/255 × opacity)).

### 4.3 Manipulations (IEL `Manipulations/*.cs`)

| Effect | Properties (default) | Maths | Summary |
|---|---|---|---|
| Auto crop | Sides (all four), Padding (0) | `FindAutoCropRectangle(sameColorCrop = true)`: reference = pixel (0,0); mask = alpha only when its alpha is 0, else all four channels. Left: first column with a differing pixel (none at all → no crop). Top: first such row. Right/Bottom: last such column/row (same reference). Crop to it; padding > 0 → `AddCanvas(padding, colour of the original's pixel (0,0))` | `Padding` when > 0 |
| Canvas | Margin (0,0,0,0), MarginMode (AbsoluteSize), Color (Transparent) | PercentageOfCanvas: L,R = round(m/100·W), T,B = round(m/100·H). `AddCanvas`: nothing when all four 0 or the result < 1 px; image drawn at (L, T) on a (W + L + R) × (H + T + B) canvas; colour fills the four margin bands (Src blend) when visible. Negative margins crop | `All` or `"L, T, R, B"` |
| Crop | Margin (0,0,0,0; ignored if any side < 0) | all 0 → unchanged; else crop (L, T, W − L − R, H − T − B) (no-op when out of bounds) | as Canvas |
| Flip | Horizontally (false), Vertically (false) | mirror | `"{H}, {V}"` (True/False) |
| Force proportions | ProportionalWidth (1; min 1), ProportionalHeight (1; min 1), Method (Grow), GrowFillColor (Transparent) | cur = W/H, target = pw/ph, wider = target > cur. Crop: wider → h = round(W/target), top = (H − h)/2; else w = round(H·target), left = (W − w)/2; crop. Grow: wider → w = round(H·target); else h = round(W/target); `ResizeImage(w, h, enlarge = false, center = true, fill)` | `"{pw}, {ph}"` |
| Resize | Width (250), Height (0), Mode (ResizeAll) | both ≤ 0 → unchanged. size = ApplyAspectRatio. ResizeIfBigger skips when W ≤ w and H ≤ h; ResizeIfSmaller skips when W ≥ w and H ≥ h. Else Mitchell resize | `"{W}px, {H}px"` (px only when > 0) |
| Rotate | Angle (0), Upsize (true), Clip (false) | 0 → unchanged. Upsize or !clip: new = round(W·\|cos\| + H·\|sin\|) × round(W·\|sin\| + H·\|cos\|). !upsize && !clip: scale = min(W/newW, H/newH), size back to W × H. Draw: translate(new/2), scale, rotate(angle), translate(−old/2) | `"{Angle}°"` |
| Rounded corners | CornerRadius (20; min 0) | image as a texture filling the round rect (0,0,W,H) radius r (AddRoundedRectangleProper with penWidth 0), antialiased | `CornerRadius` |
| Scale | WidthPercentage (100), HeightPercentage (0) | both ≤ 0 → unchanged; w = round(p/100·W), h likewise, ApplyAspectRatio, Mitchell resize | `"{W}%, {H}%"` (% only when > 0) |
| Skew | Horizontally (0), Vertically (0) | both 0 → unchanged. `AddSkew(x, y)`: canvas grown by (\|x\|, \|y\|); affine map of the image's corners to (sx, sy), (sx + W − 1, ey), (ex, sy + H − 1) where sx = −min(0,x), sy = −min(0,y), ex = max(0,x), ey = max(0,y) | `"{H}px, {V}px"` |

### 4.4 Drawings (IEL `Drawings/*.cs`)

| Effect | Properties (default) | Maths | Summary |
|---|---|---|---|
| Background | Color (Black), UseGradient (false), Gradient (Vertical: (68,120,194)@0, (13,58,122)@50, (6,36,78)@50, (23,89,174)@100) | a new bitmap filled with the colour or gradient, the image drawn over it | `"{R}, {G}, {B}"` without gradient |
| Background image | ImageFilePath (""), Center (true), Tile (false) | path must pass the safety check, else unchanged. Tile: the image as a repeating texture, offset ((W − iw)/2 % iw, (H − ih)/2 % ih) when centred. Else cover: w = W, h = trunc(w/aspect); if h < H: h = H, w = trunc(h·aspect); at ((W − w)/2, (H − h)/2) when centred. The image drawn over | file name |
| Border | Type (Outside), Size (1; min 1), DashStyle (Solid), Color (Black), UseGradient (false), Gradient (as Background) | Inside: a stroke rect (DrawRectangleProper) on the image. Outside: canvas grown by 2·size, the stroke rect on the full canvas, the image at (size, size). Gradient over the full (grown) rect | `"{Size}px"` |
| Checkerboard | Size (10; min 1), Color (LightGray), Color2 (White) | pattern 2s × 2s (colour at TL and BR, colour 2 at TR and BL) tiled over a new bitmap, the image over it | `"{s}x{s}"` |
| Image | ImageLocation (""), Placement (TopLeft), Offset (0,0), SizeMode (DontResize), Size (0,0), RotateFlip (None), Tile (false), AutoHide (false), InterpolationMode (HighQualityBicubic), CompositingMode (SourceOver), Opacity (100; clamp 0..100) | Opacity < 1, or a resize mode with both size parts ≤ 0 → unchanged. Load the file (safe path, exists). RotateFlip in place. Size: Absolute (−1 = canvas side), PercentageOfWatermark, PercentageOfCanvas (round(p/100·side)), each through ApplyAspectRatio; DontResize = own size. Position = GetPosition. AutoHide: skip unless the rect lies inside the image. Blend Src for SourceCopy else SrcOver. Tile: a repeating texture translated to the rect's origin fills the rect (opacity not applied). Else drawn into the rect with the interpolation (NearestNeighbor nearest, Bilinear/HQ bilinear linear, else Mitchell), alpha = round(opacity·2.55) when < 100 | file name |
| Particles | ImageFolder (""), ImageCount (1; clamp 1..1000), Background (false), RandomSize (false), RandomSizeMin (64), RandomSizeMax (128), RandomAngle (false), RandomAngleMin (0), RandomAngleMax (360), RandomOpacity (false), RandomOpacityMin (0), RandomOpacityMax (100), NoOverlap (false), NoOverlapOffset (0), EdgeOverlap (false) | folder (safe) with .png/.jpg files; ImageCount times: a random file (cached); size: random s in [min, max], the longer side s, the other round(s·ratio); else own size. Position x in [min(minX, maxX), max(...)] (minX = EdgeOverlap ? −w+1 : 0, maxX = W − (EdgeOverlap ? 0 : w) − 1), same for y; NoOverlap retries (≤ 1000 attempts, then skip) while the rect inflated by NoOverlapOffset intersects an earlier one. Random angle rotates about the rect's centre; random opacity (clamp 0..100)/100 scales alpha. Background: particles first, the image drawn over | folder name |
| Text | Text ("Text"), Placement (TopLeft), Offset (0,0), Angle (0), AutoHide (false), Font (Arial, 36pt), Color (235,235,235), UseGradient (false), Gradient (Horizontal random†), Outline (false), OutlineSize (5), OutlineColor (235,0,0), OutlineUseGradient (false), OutlineGradient (random†), Shadow (false), ShadowOffset (0,5), ShadowColor (125,0,0,0), ShadowUseGradient (false), ShadowGradient (random†) | empty text or font size < 1 → unchanged. Path = text outline (parsed text) rotated by Angle; empty bounds → unchanged. size = (ceil(bw) + 1, ceil(bh) + 1); position = GetPosition; AutoHide; path moved to position. Shadow (when visible): the path + ShadowOffset filled (or stroked with OutlineSize, round join, when Outline is on), gradient over the rect inflated by OutlineSize + 1 (or 1) then offset. Outline (when OutlineSize > 0 and visible): stroke OutlineSize, round join, gradient over rect inflated by OutlineSize + 1. Fill (when visible): colour or gradient over rect inflated by 1 | text: longer than 20 → first 17 + "..." |
| Text watermark | Text ("Text watermark"), Placement (BottomRight), Offset (5,5), AutoHide (false), TextFont (Arial, 11.25pt), TextRenderingMode (SystemDefault), TextColor (235,235,235), DrawTextShadow (true), TextShadowColor (Black), TextShadowOffset (−1,−1), CornerRadius (4; min 0), Padding (5,5,5,5), DrawBorder (true), BorderColor (Black), BorderSize (1), DrawBackground (true), BackgroundColor (42,47,56), UseGradient (false), Gradient (as Background) | empty text or size < 1 → unchanged. Box = text size + padding; position = GetPosition; AutoHide. Round rect path (proper, pen width 1). Background: gradient (over the box) or colour fill. Border: stroke max(1, BorderSize). Text at (x + padL, y + padT): shadow first at + TextShadowOffset, then the text. Antialiased except for the SingleBitPerPixel modes | as Text |

`ImageMargins` editor order is L, T, R, B. `Inflate`/`Offset(n)` on a rect grows it by n on every side.

### 4.5 Edges

**Wave edge** (`WavyEdges`, HL `:1521`): unchanged when depth < 1, range < 1 or no sides.
hCount = max(2, (W/range + 1)/2·2) − 1, vCount likewise with H; hRange = W/hCount, vRange = H/vCount
(integer division); step = min(max(1, range/depth), 10); f(t, max) = trunc((1 − cos(t·π/max))·depth/2).
Points clockwise: Top (x from startX = Left ? depth : 0 to endX = Right ? W − depth : W step `step`,
y = f(x, hRange), plus the end point) else (0,0); Right (x = W − depth + f(y, vRange)) else
(W, last y); Bottom (x from Right ? W − depth : W down to Left ? depth : 0, y = H − depth + f(x, hRange))
else (last x, H); Left (x = f(y, vRange), y from Bottom ? H − depth : H down to Top ? depth : 0) else
(0, last y); without Top the first point becomes (last x, 0). The polygon filled with the image as a
texture onto a transparent bitmap.

**Torn edge** (`TornEdges`, HL `:1626`): unchanged when depth < 1, range < 1, no sides, or both
W/range < 2 and H/range < 2. Top (when horizontal count > 1): x from startX (Left and vCount > 1 ?
depth : 0) while x < endX (Right ? W − depth : W) step range, y = Next(0, depth). Right: y from startY
while < endY step range, x = W − depth + Next(0, depth). Bottom: x from startX (Right ? W − depth : W)
while x ≥ endX, x = (x/range − 1)·range, y = H − depth + Next(0, depth). Left: y from startY down
likewise, x = Next(0, depth). A side not torn adds its two corners. Duplicate points removed (first
kept). Curved → FillClosedCurve, else polygon; filled with the image texture.

## 5. Options panel (`Presentation/ImageEffectOptionsPanel.axaml(.cs)`)

Heading (section-heading): "Effect options", or "{effect name} options" for the selected effect. A
scroll viewer (no horizontal scroll) with a stack (spacing 8, margin 0,4,12,4) of rows; under it a
validation text (wrap, error colour). No effect: "Select an effect to edit its options."; an effect
with no browsable property: "This effect has no configurable properties."

Each browsable, writable property is a row: grid columns 140, * (spacing 10), min height 36; the
label (normal weight, wrap, centred vertically) with the description as tooltip; the editor by type:

| Type | Editor |
|---|---|
| bool | ToggleSwitch, no on/off text, left aligned |
| flags enum | wrap panel of check boxes, one per single-bit value (margin right 12) |
| enum | combo box of localized names, stretched |
| number | NumericUpDown −1 000 000..1 000 000, step 0.1 (float/double, format `0.###`) or 1 (`0`) |
| Color | button: 28×24 swatch (radius 3, border (112,112,112)) + `#RRGGBB` or `#AARRGGBB`; opens a colour picker flyout (min width 320, alpha) |
| Point | `X` [number] `Y` [number] (columns Auto,*,Auto,*, spacing 6), integer inputs without spinners |
| Size | `W` [number] `H` [number] |
| ImageMargins | four columns: label L/T/R/B centred above an integer input (spacing 3) |
| GradientInfo | button "Edit gradient..." opening the gradient panel flyout; on close the stops are sorted |
| anything else | text box via the type converter (font text `Arial, 11.25pt`; strings as is) |

Every change sets the property (setter clamps apply), clears the validation text, refreshes the
effect's list name and queues a preview. A conversion error shows its message in the validation text.

Gradient panel (`GradientOptionsPanel.axaml(.cs)`): min width 380, padding 12, radius 5, rows spacing
10: "Direction" + combo (Horizontal, Vertical, Forward diagonal, Backward diagonal) right aligned;
"Color stops" + "Add stop" button; a scroll list (max height 300, spacing 8) of rows: a 42-wide button
with a 28×28 swatch (colour picker), a 0..100 `%` number, "Remove". Add stop: White at
min(100, max location + 10) (0 when empty). Changing a location reorders the rows.

## 6. ImageEffectsWindow (`Presentation/ImageEffectsWindow.axaml(.cs)`, `ImageEffectsViewModel.cs`)

Size 1180 × 760, min 1040 × 620, centred on screen. Title "ShareX - Image effects", after each
preview "ShareX - Image effects - {W} × {H} - {ms} ms" (LawyerX: "LawyerX - Image effects ...").

Layout: margin 16; rows (*, Auto) spacing 12. Top row columns 320, 360, * (spacing 12):

1. Left column, rows (Auto, *) spacing 12:
   - tool-panel **Presets**: heading "Presets" + five 36×36 icon buttons (spacing 4): New preset (plus),
     Remove preset (minus), Duplicate preset (copy), Move up (arrow-up), Move down (arrow-down); a
     combo box of preset names ("Unnamed preset" when empty); a text box (placeholder "Preset name").
   - tool-panel **Effects**: heading "Effects" + Refresh preview (refresh, 36×36); text box
     (placeholder "Custom effect name", enabled with a selected effect); a list (items min height 32,
     padding 4,0: a check box for Enabled + the display name, ellipsis); a row of six equal columns:
     Add effect (plus, opens the category menu below the button), Remove effect (minus), Duplicate effect
     (copy), Move up, Move down, Clear effects (eraser; asks "Clear all effects from the selected
     preset?" in the confirmation window first).
2. tool-panel with the options panel (§5).
3. Preview: border 1 px, checkered background, radius 4, hand cursor. The image stretched to fit, never
   enlarged, high quality, centred. A 4 px indeterminate progress bar at the top while busy. An error
   badge bottom right (padding 8,4, margin 8, panel background, radius 4) with the message in the
   error colour. Left click opens the preview in the image viewer ("Image effects preview" or the file
   name).

Bottom row columns (Auto, *, Auto, Auto, Auto) spacing 8: left a stack (spacing 8) of "Open image..."
(folder-open; tool mode), "Load from clipboard" (clipboard-paste; tool mode), "Package preset..."
(package; enabled with a preset), "Image effects page..." (external-link); then "Save image..." (save;
tool mode), "Upload image" (upload; tool mode) or "Continue" (editor mode; focused when the window opens);
last "Close" ("Cancel" in editor mode).

Modes (`ImageEffectsContracts.cs`): **Presets** (the Task settings button and `.sxie` import; a
singleton; the sample image), **Tool** (Tools > Image effects, the hotkey, history item; a loaded image),
**Editor** (the after-capture "Show image effects window" dialog; the capture). With no image the
sample image (720×480: a forward-diagonal gradient from the main to the panel background, a 200 px
isometric hexagon cube: top face accent blended 16 % towards the accent foreground, left face accent,
right face accent end, 2 px outlines in accent foreground at alpha 100) is used.

Behaviour (`ImageEffectsViewModel.cs`):

- Opening: an empty preset list gets one new preset; the selected preset = clamp(index). Selecting a
  preset lists its effects, selects the first, queues a preview.
- New preset adds an empty one at the end and selects it. Remove deletes the selected one (the list
  never ends empty: a new one is added), selecting the one now at that index (or the last).
  Duplicate copies the preset to the end. Move up/down swap neighbours.
- Add effect inserts after the selected effect (or at the end), selects it, previews. Remove selects
  the one now at that index (or the last). Duplicate inserts a copy after it. Clear empties the list.
  Move up/down swap. Toggling an effect's check box previews.
- Keys: Delete removes the selected effect, F5 refreshes, Escape closes.
- Drag and drop: `.sxie` files are imported (extracted into the effects folder); in tool mode an image
  file replaces the source.
- Preview: 100 ms after the last change; the preset is copied and applied off the UI thread; a newer
  change makes an older result be dropped. Busy bar while running; an exception shows its message.
- Package preset: needs a name ("Enter a preset name before creating a package." in the error badge),
  then opens the packager window (modal) with the preset JSON and name.
- Save image (tool): applies the preset to the full image and shows the save dialog; the path becomes
  the file path. Upload (tool): applies and runs the image task with it.
- Open image / Load from clipboard replace the source.
- Closing returns the selected preset index (and `Accepted` in editor mode).

After capture (`ShareX/TaskHelpers.cs:755-788`, `WorkerTask.cs:575-584`): when AddImageEffects is in
the After capture tasks (after Beautify, before Annotate): if ShowImageEffectsWindowAfterCapture, the
window opens in editor mode and its preset index is kept — **Continue and Cancel both go on and apply
the preset** (`Accepted` is never read). Then the preset is a random one (UseRandomImageEffect) or the
selected one (valid index); the result replaces the image. ImageEffectOnlyRegionCapture removes the task
for captures that are not Region, Last region or Transparent region (`CaptureBase.cs:149-154`).

The After capture tasks menu shows a radio submenu of the presets under "Add image effects"
(`MainMenuBuilder.cs:387-411`; "No image effect presets" when empty).

## 7. ImageEffectPackagerWindow (`Presentation/ImageEffectPackagerWindow.axaml(.cs)`)

Width 680, height to content, not resizable, centred on the owner. Title "ShareX - Package image effect".
Margin 16, rows spacing 12:

1. tool-panel, rows spacing 10: heading "Package preset"; "Assets folder" row (columns 110, *, Auto,
   spacing 8: row label, text box, "Browse..." folder picker "Select effect assets folder"); "Package
   file" row (same; "Browse..." save dialog "Save image effect package", type "ShareX image effect"
   `*.sxie`); "Overwrite an existing package" + toggle switch (min height 30).
2. Status text (wrap, error colour).
3. Buttons (columns *, Auto, Auto, spacing 8): "Open effects folder" (left), "Create package",
   "Close" (Escape).

Defaults: assets = `<effects folder>/<name>`, package = `<effects folder>/<name>.sxie`.
Create package: an assets folder not inside the effects folder (`StartsWith(folder + '\')`) → "The
assets folder must be inside the ShareX image effects folder."; empty output → "Choose a package file
path."; an existing file without overwrite → "A package already exists at this path. Enable overwrite
to replace it."; else package, show the file in its folder, "Package created successfully."; an
exception shows its message.

## 8. ImageEffectsConfirmationWindow (`Presentation/ImageEffectsConfirmationWindow.axaml(.cs)`)

Width 460, height to content, not resizable, centred on the owner, main background. Title "ShareX -
Confirmation". Margin 16, rows spacing 16: the message (16 px, normal weight, wrap; default
"Continue?"); buttons right aligned (spacing 8) "Yes" and "No" (Escape). Returns true for Yes.

## 9. LawyerX notes

- Text effects draw glyph outlines (skrifa) of the Windows font file GDI matches for the family and
  style, so any installed font works as with Skia's `SKTypeface.FromFamilyName`.
- The live preview renders a downscaled copy (pixel parameters scaled to match) for speed, then the
  exact full-size result, which the title, the click-to-view image, Save and Upload use. Continue
  (editor mode) applies the preset afresh after the window closes, as ShareX does.
- Clicking the preview opens the full-size result as a PNG with the system's viewer (LawyerX has no
  image viewer window yet).
- The After capture tasks menu lists the presets in an "Image effect preset" submenu right after
  "Add image effects" (LawyerX's menus cannot hang a submenu off a check item).
- One Image effects window at a time: Tools > Image effects with another image reuses an open one;
  an after-capture editor-mode request while one is open applies the preset without the window.
- The image effects folder is `<LawyerX home>/ImageEffects`; `--image-effect <file>.sxie` imports a
  package (ShareX's `-ImageEffect`). Registering `.sxie` with Windows is not done (no registry writes).
- Effects that would make an image over 65535 px a side or 268 M pixels leave it unchanged.
