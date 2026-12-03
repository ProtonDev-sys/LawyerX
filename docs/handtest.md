# Hand test (about 15 minutes)

These are the parts no automated test here could reach, because they need a person at the mouse
and keyboard. Do them when the machine is free. Quit ShareX first, so Print Screen comes to
LawyerX. Run `target\release\lawyerx.exe` (or the packaged one).

Note anything that is not as described, with its number. At the end, send the log
(`%APPDATA%\LawyerX\logs\lawyerx.log`, or Debug > Debug log... in the main window): the lines
listed under "Numbers from the log" turn this session into measurements.

## Capture

1. Press `PrtSc` with the pointer on the left monitor. The overlay appears on all three at once,
   and the left one has the keyboard: `Esc` closes it.
2. Press `PrtSc`, drag from the left monitor across to the middle one, and release. Paste into
   Paint: the image spans both monitors with no gap or shift at the seam. Also paste once into a
   browser or Word (the image is put on the clipboard as a promise and made real a moment later).
3. Press `PrtSc` and click a window without dragging. Exactly that window is copied, without its
   shadow.
4. Press `PrtSc`, hover a word, and nudge with the arrow keys. The round magnifier moves one pixel
   per press. Press `C`, then paste into a text field: a hex colour. Press `F1`: the hotkey list
   appears top-left.
5. Press `PrtSc`, start a drag and wiggle the mouse quickly for a few seconds: the selection
   follows without lag. Press `Esc` once (the selection drops), then again (the overlay closes).
6. Press `Alt+PrtSc` and `Ctrl+PrtSc`. Paste each: the active window, then all screens.

## Toast, editor, pins

7. After a capture, the toast (the image itself) appears bottom-right and has not taken the
   keyboard: keep typing in your app. Hovering shows the file path along its top. It goes away on
   its own after about 5 s, but stays while the pointer is over it. Right click closes it.
8. Drag the toast into a Discord message box, or into a folder. The image arrives as a file.
9. Click the toast: the editor opens. Draw an arrow (`A`), a box (`R`) and text (`T`), blur
   something (`B`), then press `Enter`. Paste into Paint: what you drew is there, sharp.
10. In the editor, press `Ctrl+R` on a capture that shows an email address. It is outlined;
    click it, and it is covered.
11. In the editor, Image > Rotate 90° clockwise: the image and the annotations turn together.
    `Ctrl+Z`: back to before, with the annotations editable again.
12. Press `PrtSc`, hover a window, and press `P`. The pin sits exactly where that window was.
    Drag it to move it, and scroll to zoom. Right-click it: ShareX's pin menu with icons; OCR shows
    the text in the corner, Original size undoes the zoom. `Esc` closes it.

## Recording

13. Press `Shift+PrtSc`, drag an area, and play some audio. The blue frame and the time bar
    appear. Press `Shift+PrtSc` again after 5 s. Paste into a chat: an MP4. Play it: it shows
    the area, no frame or bar is visible, and if system audio is on in settings you hear the
    sound.
14. Do the same with `Ctrl+Shift+PrtSc`: a GIF. Its colours match the screen.

## Main window, tray, tools

15. Double-click the tray icon: the main window opens (a single click alone captures a region,
    after a short pause). Right-click the tray icon: ShareX's menu, with icons.
16. Press `Alt+Shift+Space`. Type part of a word that was visible in an earlier capture. That
    capture is listed; `Enter` copies it, and `Ctrl+E` opens it in the editor.
17. Open Hotkey settings, click Add, name it "Grab text", tick only Recognize text (OCR), and click
    its hotkey button to give it a shortcut. Press the shortcut and select some text on screen;
    the text, not the image, is on the clipboard.
18. Capture > Monitor > 1 captures that monitor. Tools > Screen color picker: click a pixel, then
    paste: a hex colour. Tools > Ruler: drag, read the label, press Enter, paste: the measurement.
19. Tools > OCR on some text: the toast shows the text. Copy a URL, then Tools > QR code from
    clipboard text; point a phone at the pinned code; then Tools > Scan QR code over it: the URL
    comes back.
20. Task settings > Capture: set the format to JPEG and the pattern to `%y-%mo-%d_%pn`. Take a
    capture: the file in the screenshots folder has that name and is a `.jpg`. In the main window,
    right-click it > Edit image...: it opens. Set the format back to PNG.

## Scrolling capture

21. Open a long web page. Capture > Scrolling capture, click the page. Keep your hands off the
    mouse until it stops (or move it to stop). Paste into Paint: one tall image, no repeated or
    missing lines, the site's sticky header only at the top.

## Explorer

22. Application settings > Integration: tick the Explorer option. Right-click a PNG in Explorer
    (Show more options on Windows 11): Edit with LawyerX opens it in the editor, Pin with LawyerX
    pins it. Untick the option: the entries are gone.

22a. If a monitor can be turned to portrait (Settings > Display > Display orientation), turn it,
    then capture a region on it: the overlay and the saved image are upright, text reads normally.
    The log has no "using GDI" line for that monitor. Turn it back.

## Install

22b. Run `target\release\lawyerx.exe --install`: a message says where it went; LawyerX is in the Start
    menu and in Settings > Apps > Installed apps, and is running from the new folder. Uninstall it
    from Settings > Apps: the shortcut and the folder are gone, `%APPDATA%\LawyerX` is still there.

## Benchmark

23. With LawyerX and ShareX both quit, run `.\bench\compare.ps1 -Run` and leave the machine alone
    for about four minutes. The report lands in `bench\results\`.

## Numbers from the log

| Log line | Measures |
|---|---|
| `overlay: prep ... monitors shown at [...] ms` | Hotkey (command arrival) to each monitor's overlay, steps 1-6 |
| `overlay closed after ... frames drawn (.../s ...), mean ..., slowest ...` | Frame pacing while dragging, step 5 |
| `selection WxH read back in ... ms` and `clipboard: image promised in ... ms` | Release to clipboard, by stage, step 2 |
| `captured WxH ... on clipboard ... ms after selection` | Release to clipboard, total |
| `saved ... (... ms)` | Encode and write |
| `GIF made from N frames in ... ms` and `decoding ...: NV12 ...` | GIF conversion and its colour matrix, step 14 |
| `scrolling capture: N frames stitched into WxH in ... s` | Step 21 |
| `editor opened in ... ms` | Capture to editor, step 9 |
