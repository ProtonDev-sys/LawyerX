# Benchmarks

Rule: no speed claim without a number in this file, and no number without the command that
produced it.

## Reference machine

Intel Core i5-14600K (14 cores), 32 GB RAM, AMD Radeon RX 6750 XT driving three 2560x1440
monitors at 125% scale (left, centre primary, right; 165 Hz), Windows 11 build 26300. The Intel
iGPU has no monitors attached. HDR off. All monitors share one scale factor, so mixed-DPI
behaviour is not exercised here.

## Targets

Set before measuring.

| Metric | Target | Stretch |
|---|---|---|
| Hotkey to overlay visible (p95) | 50 ms | 33 ms |
| Selection released to image on clipboard | 20 ms | 10 ms |
| Capture to editor window visible | 100 ms | 50 ms |
| Cold start to ready | 150 ms | 100 ms |
| Idle memory (working set) | 40 MB | 25 MB |
| Idle CPU | 0% | |

## Capture paths (`bench/capture-probe`)

`cargo run --release -p capture-probe -- all`. Raw output: `bench/results/`.

| Path | Result |
|---|---|
| GDI BitBlt, all three monitors in one call | 70 ms median (61-78) |
| GDI BitBlt, one monitor | 26-29 ms median |
| D3D11 device creation | 99 ms first, 57 ms second |
| Desktop Duplication: valid frame, all three monitors in parallel | 16.7 ms median, 34 ms p95 (13-38) |
| Desktop Duplication: valid frame, one monitor | 9.8-16.7 ms median |
| Windows.Graphics.Capture cold one-shot, one monitor | 74-82 ms median |
| GPU to CPU readback, full 2560x1440 | 5.1-5.7 ms median |
| GPU to CPU readback, 1280x720 region | 1.4-1.8 ms median |

"Valid frame" means a frame whose `LastPresentTime` is non-zero. The first frame of every new
duplication is empty; the probe's `valid` command measures until a real one arrives. The centre
monitor was showing DRM-protected video during the `valid` run, which duplicates as black by
design and does not affect timing.

## LawyerX, in-app timings

From the app's own log (`<settings home>/logs/lawyerx.log`). The timings start when the command
reaches the app, so they leave out the time for the key press to reach it. Release build,
**one monitor only**: the other two were excluded with `LAWYERX_MONITORS=DISPLAY1` because the
machine was in use. Measured 2026-12-03 with `tools/dev.ps1 -Release`.

| Metric | Result | Runs |
|---|---|---|
| Cold start to ready | 105-120 ms (devices 49-58, renderer 6, overlay window 29, hotkeys and tray 16) | 4 |
| Command to overlay presented | 16-32 ms, median 24 ms | 18 |
| Overlay teardown | 5-7 ms | 18 |
| Region released to image on clipboard (full monitor) | 16-31 ms | 8 |
| Command palette shown | 16.5 ms first time, 0.8 ms after | 2 |
| Editor window opened and drawn | 22-30 ms | 4 |
| PNG encode and write, 2560x1440 | 28-76 ms (off the interface thread) | 8 |
| Text recognition of a 2560x1440 capture | 111-216 ms (off the interface thread) | 6 |
| Upload to a local server, 650 KB | 21 ms | 1 |
| Recording finalised after stop | 41-55 ms | 2 |
| GIF conversion, 2.4 s of 800x450 at 15 fps | 471 ms, 349 KB | 1 |
| Recording CPU, 1280x720 at 60 fps, hardware H.264 | 6.8% of one core, 0 dropped frames | 1 |

Memory (working set / private bytes):

| State | Result |
|---|---|
| Idle, 4-6 s after start | 44 MB / 29 MB |
| After 5 overlays | 52 MB / 52 MB |
| After a capture, card closed | 72 MB / 58 MB |
| Editor open on a 2560x1440 capture | 103 MB / 106 MB |
| CPU while idle (10 s, after use) | 0.000 s |

The idle figure meets the 40 MB private-memory target; the working set does not (44 MB). Memory
after use stays raised. The GPU driver keeps freed allocations in its pools, and the post-capture
card's window is kept for reuse. See roadmap.
## Not measured yet

- **Head-to-head with ShareX 22.5.0.** The harness (`bench/latency`) is written: it presses the
  hotkey with SendInput and takes "overlay visible" from the compositor's own present timestamp,
  so both apps are timed by Windows, not by themselves. It has to flash every screen and move the
  pointer, so it waits for a moment when the machine is free. Until it runs, LawyerX makes no
  claim against ShareX.
- Hotkey to overlay with all three monitors, externally timed.
- Selection release to clipboard, externally timed.
- Selection frame pacing while dragging.
- HDR, mixed DPI, rotated monitors, monitors on two GPUs: none available on the reference machine
  in its current setup.
