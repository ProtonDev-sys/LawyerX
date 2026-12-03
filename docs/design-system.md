# Design system

Source of truth in code: `crates/lawyerx/src/theme.rs` (colours, fonts), `icons.rs` (icons),
`menus.rs` (menus).

## Direction

**The interface is ShareX's.** The project owner asked for ShareX's whole interface, the same
layout, menus, icons and dialogs, changed only where a change is a real improvement. Someone who
knows ShareX should find every item where they expect it, with the same name.

- Main window: ShareX's left menu (Capture, Upload, Workflows, Tools, After capture tasks, After
  upload tasks, Destinations, the settings windows, Screenshots folder, History, Image history,
  Debug, About), each dropdown opening ShareX's submenu to the right. Captures fill the rest as
  thumbnails (or a list), with ShareX's task menu on right-click. With no captures, the window shows
  ShareX's hint line and the hotkey table.
- Tray: ShareX's tray menu in ShareX's order, with icons. Left click captures a region; double
  click opens the main window.
- Settings: separate windows, as in ShareX. Hotkey settings has ShareX's button row and one row per
  hotkey (task, task settings, hotkey). Application and Task settings have a tab list on the left.
- Region capture, image editor and the after-capture toast follow ShareX's look (see below).

ShareX's code is GPL and none of it is used. The icons are ShareX's icon set (CC BY 3.0, see
`crates/lawyerx/res/icons/NOTICE.md`); the ShareX name and logo are not used.

### Where LawyerX differs, and why

- History and Image history search the text inside captures (read locally by Windows OCR).
- A workflow's steps are edited inline under its row in Hotkey settings instead of in a further
  window.
- The command palette (Alt+Shift+Space) finds commands and past captures by typing. ShareX has no
  equivalent.
- Toast clicks: left click opens the editor (ShareX opens the URL or file), right click closes,
  middle click shows the file in its folder. Editing is the common next step after a capture.
- The editor adds Redact (opaque boxes, not blur), Find sensitive information and Copy text (OCR).

## Colour

ShareX's dark theme, measured from ShareX 22.5. One accent, ShareX's blue `#09AAFF`.

| Token | Dark | Light | Use |
|---|---|---|---|
| `bg0` | `#272727` | `#F2F2F2` | Window background |
| `bg1` | `#222222` | `#EBEBEB` | Side panels, toolbars |
| `bg2` | `#2E2E2E` | `#F7F7F7` | Resting controls, hover rows |
| `bg3` | `#383838` | `#E1E9F4` | Hovered and pressed controls |
| `line` | `#1F1F1F` | `#C9C9C9` | Dividers |
| `line_strong` | `#3F3F3F` | `#608FE2` | Control and menu borders |
| `text` | `#E7E9EA` | `#454545` | Text |
| `accent` | `#09AAFF` | `#2E7DD6` | Selection, current tool |

## Type

Segoe UI 13 px for the interface, as ShareX. Verdana for region-capture information labels, as
ShareX. Monospace (Cascadia Mono) only for values that line up.

## Icons

ShareX's 16 px icon set, embedded as SVG and rasterised at the exact pixel size (resvg), so they
stay sharp at every display scale. The white variants (`arrow-white`, `text-white`, ...) are used
on the dark editor toolbar, as ShareX does.

## Menus

Flat panel in the window background with a 1 px border; 24 px rows; icons in a 28 px left column;
hover rows lighter with a border; check marks on a tinted square; solid triangle submenu arrows;
two-tone separators. No fade.

## Region capture

- The frozen screen dimmed by 20 % black; the active area is left clear.
- Selection and hovered window: 1 px black line under a 1 px white dashed line (5 on, 5 off). The
  dashes march at 15 px a second while dragging.
- Blue information labels (`#2A83C7` at 78 %, white outer and dark-blue inner border, Verdana):
  `X: Y: W: H:` above the area, `X: Y:` under the magnifier, and RGB and hex in colour picker mode.
- Round magnifier beside the pointer: 15 x 15 pixels at 10 px each, black grid at 30 %, the centre
  row and column in light blue, the centre pixel outlined, white ring with a black edge. Mouse wheel
  zooms it.
- F1 shows the hotkey list in the top-left corner.

## Image editor

- Checkerboard canvas, 15 px squares in two greys.
- One rounded toolbar centred at the top: Save, Copy, Upload, Pin | the tools in ShareX's order
  (Select, Rectangle, Ellipse, Freehand, Line, Arrow, Text, Step, Blur, Pixelate, Redact,
  Highlight, Crop) | colour and thickness dropdown | Undo, Redo, Delete | OCR, Find sensitive
  information | Copy and close.
- Each tool has one letter key; Enter copies and closes; Escape closes.
- Image size and zoom in a small label at the bottom right; notices at the bottom centre.

## After-capture toast

- The image itself, fitted inside 400 x 300, with a 1 px border; bottom right of the monitor the
  capture came from. It never takes the keyboard and is hidden from screen capture.
- Hovering shows a 40 px black bar (40 %) along the top with the link, else the file path.
- Stays while hovered or uploading; otherwise leaves after the set number of seconds.
