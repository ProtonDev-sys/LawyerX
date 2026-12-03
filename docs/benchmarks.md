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

From the app's own log (`settings home/logs/lawyerx.log`). These start when the command reaches
the app, so they exclude keyboard-to-app delivery. Release build, **one monitor only** (the other
two were excluded with `LAWYERX_MONITORS=DISPLAY1` because the machine was in use).

| Metric | Result | Runs |
|---|---|---|
| Cold start to ready | 105 ms (devices 49, renderer 5, overlay window 28, hotkeys and tray 16) | 1 |
| Command to overlay presented | 18-27 ms, median 20 ms | 8 |
| Overlay teardown | 5.4-7.4 ms | 8 |
| Idle working set, 3 s after start | 52.5 MB (34.5 MB private) | 1 |
| Working set after 8 overlays and 5 s idle | 59.0 MB (56.6 MB private) | 1 |
| CPU time for start plus 8 overlays | 0.28 s total; none while idle | 1 |

Against target: start and overlay are inside target on one monitor. **Idle memory misses the
40 MB target** and grows after use; see roadmap.

## Not measured yet

- **Head-to-head with ShareX 22.5.0.** The harness (`bench/latency`) is written: it presses the
  hotkey with SendInput and takes "overlay visible" from the compositor's own present timestamp,
  so both apps are timed by Windows, not by themselves. It has to flash every screen and move the
  pointer, so it waits for a moment when the machine is free. Until it runs, LawyerX makes no
  claim against ShareX.
- Hotkey to overlay with all three monitors, externally timed.
- Selection release to clipboard, externally timed.
- Selection frame pacing while dragging.
- PNG encode throughput by effort level; one sample so far: 2560x1440 encode plus write 51 ms.
- HDR, mixed DPI, rotated monitors, monitors on two GPUs: none available on the reference machine
  in its current setup.
