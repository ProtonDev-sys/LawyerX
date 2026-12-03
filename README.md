# LawyerX

Fast, local-first screen capture for Windows, with macOS and Linux planned behind the same core.

The goal is a tool people switch to from ShareX because every step is quicker and calmer: the
overlay is up before you have finished pressing the key, the image is on the clipboard the moment
you release the mouse, and the interface stays out of the way.

**Status: early, Windows only.** What works today is listed in [docs/roadmap.md](docs/roadmap.md).
Nothing here is claimed to be faster than another tool unless [docs/benchmarks.md](docs/benchmarks.md)
has the measurement.

## Principles

1. **Speed is the feature.** Hot paths are measured, and the measurements decide the design.
2. **No friction.** The common action is one key and one drag. Nothing else is required.
3. **Local by default.** No telemetry, no account, no network unless you configure an upload.
4. **Native where it matters.** Capture, clipboard, OCR and recording use each OS's own APIs.
5. **Power without clutter.** Advanced behaviour exists, but you meet it only when you look for it.

## Build and run

```
cargo build --release
target\release\lawyerx.exe            # start the resident app (tray icon)
target\release\lawyerx.exe region     # ask the running app for a region capture
```

Other commands: `window`, `fullscreen`, `record`, `gif`, `palette`, `edit`, `pin`, `show`,
`settings`, `cancel`, `quit`.

### Command line: `lx`

`lx.exe` is a console companion for scripts. Captures and text recognition run in it directly,
with no window and no running app needed:

```powershell
lx capture region -2560,0,1280,720 -o shot.png   # a rectangle in screen pixels
lx capture monitor 1 -o left.png
lx capture window --time                         # timing to stderr
lx ocr shot.png                                  # print the text in an image
lx ocr region 0,0,800,200                        # ... or on screen
lx monitors                                      # numbering and coordinates
```

Any app command also works through it (`lx region`, `lx record`), sent to the running LawyerX.

Default hotkeys: `PrintScreen` region, `Alt+PrintScreen` active window, `Ctrl+PrintScreen` all
screens, `Shift+PrintScreen` record, `Ctrl+Shift+PrintScreen` GIF, `Alt+Shift+Space` command palette. They are set in `settings.json` (see [docs/architecture.md](docs/architecture.md) for where
that lives).

## Documentation

| File | What it holds |
|---|---|
| [docs/guide.md](docs/guide.md) | Every feature and key, for users |
| [docs/handtest.md](docs/handtest.md) | The 10-minute hand test for what automation cannot reach |
| [docs/architecture.md](docs/architecture.md) | Crates, threads, the hotkey path, where things live |
| [docs/decisions.md](docs/decisions.md) | Why each significant choice was made, with the evidence |
| [docs/benchmarks.md](docs/benchmarks.md) | Targets, method, and every measured number |
| [docs/design-system.md](docs/design-system.md) | Colour, type, spacing, components, interaction rules |
| [docs/roadmap.md](docs/roadmap.md) | Done, in progress, planned, and known gaps |
| [docs/platforms.md](docs/platforms.md) | What each OS allows, and what is verified where |
| [docs/research.md](docs/research.md) | What competing tools do well and badly |

## Licence

MIT. No code is copied from ShareX, Flameshot, Greenshot, Spectacle or ksnip, which are GPL.
