# Using LawyerX

LawyerX waits in the tray. Everything starts from a key; the windows are there when you want
them, never in the way.

## Capturing

| Key (default) | What happens |
|---|---|
| `PrtSc` | Region. The screen freezes; drag an area, or click to take the window under the pointer, or click empty desktop to take that monitor. |
| `Alt + PrtSc` | The window you are working in, no overlay. |
| `Ctrl + PrtSc` | Every monitor in one image. |
| `Shift + PrtSc` | Record the screen (MP4). Pick the area as for a region. Press again to stop. |
| `Ctrl + Shift + PrtSc` | Record a GIF. Same as above. |
| `Alt + Shift + Space` | Command palette. |

On Windows 11, Print Screen opens Snipping Tool until you turn off "Use the Print screen key to
open screen capture" (Settings › Accessibility › Keyboard). LawyerX tells you on first run if
that is the case, with a button to the setting.

### In the region overlay

| Key | Does |
|---|---|
| Drag | Select an area. It can cross monitors. |
| Click | Take the window or monitor under the pointer. |
| Arrows (Shift: 10 px) | Move the pointer one pixel at a time. |
| Space, while dragging | Move the whole selection. |
| Wheel | Zoom the magnifier. |
| `Enter` | Take what is highlighted. |
| `P` | Pin what is highlighted to the screen instead. |
| `C` | Copy the colour under the pointer as hex. |
| `Esc` | First: drop the selection. Second: leave. |

## After a capture

By default the image is copied, saved to `Pictures\LawyerX\<year-month>`, added to history, and
a small card appears in the corner. Click the card to edit. It also has buttons to pin and show
in folder. It never takes the keyboard and never shows up in your next capture. Change all of
this under **After capture**.

## Editing

One letter per tool: `V` select, `A` arrow, `L` line, `R` rectangle, `E` ellipse, `P` pen,
`H` highlighter, `T` text, `N` step number, `B` blur, `X` pixelate, `D` redact, `C` crop.
`1`–`8` pick a colour, `[` `]` change thickness. `Ctrl+Z` / `Ctrl+Y` undo and redo, and
`Delete` removes the selected item. Use `Ctrl+0` to fit and `Ctrl+1` for 100%; hold Space or the
middle button to pan.

- `Enter` copies the result and closes. `Ctrl+C` copies and keeps editing. `Ctrl+S` saves.
- `Ctrl+T` copies the text in the image.
- `Ctrl+R` finds sensitive information (email addresses, card numbers, keys, tokens, passwords,
  phone numbers and more) and offers to cover it. Click one to redact it, or choose Redact all.
  Always check by eye before sharing.
- Redact is a solid box: nothing can be recovered from it. Blur and pixelate are for a look,
  not for secrets.

## History and the command palette

Every capture is kept in a local list with the text read from it, so you can find a capture
by a word that was in it. Open **History** from the tray, or press the palette key and type.
In the palette:

- `Enter` copies the highlighted capture.
- `Ctrl+E` edits it, and `Ctrl+P` pins it.
- `Ctrl+T` copies its text, and `Ctrl+O` shows it in its folder.
- `Ctrl+K` lists all of its actions.
- Commands and your workflows are in the same list.

The list and the text index stay on this computer. Recognition uses Windows' own built-in
engine; nothing is sent anywhere.

## Pins

A pin keeps a capture on top of everything, in the place it was taken. Drag it to move it,
scroll to zoom, and press `Esc` or double-click to close it.

## Workflows

A workflow is a capture with its own key, an optional delay, and its own steps. The steps are
copy, save, upload, open editor, pin, copy text and show card. Make them under **Workflows**.
Start from a template: Annotate, Reference pin, Grab text, or Menu in 3 seconds.

## Uploads

Nothing is uploaded unless you choose a destination. Under **Destinations**, import a ShareX
custom uploader (`.sxcu`) file and choose it. LawyerX then uploads each capture and copies the
link.

## Recording

The control bar shows the time, and has pause and stop. Like the frame around the area, it is
invisible in the recording. When you stop, the file goes on the clipboard as a file, so pasting
attaches it in chat and mail. It is also saved to `Videos\LawyerX\<year-month>`.

## Command line

`lx.exe` captures without any window: `lx capture region X,Y,W,H -o file.png`,
`lx capture monitor 1`, `lx capture window`. `lx ocr file.png` prints the text in an image. Any
app command, such as `lx record`, goes to the running LawyerX. See `lx --help`.

## Files

| What | Where |
|---|---|
| Settings | `%APPDATA%\LawyerX\settings.json` (readable JSON) |
| History | `%APPDATA%\LawyerX\history.db` |
| Log | `%APPDATA%\LawyerX\logs\lawyerx.log`: timings and errors, never sent anywhere |

A folder named `data` next to `lawyerx.exe` makes LawyerX keep all of this there instead
(portable mode).
