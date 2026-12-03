# Hand test (about 10 minutes)

These are the parts no automated test here could reach, because they need a person at the mouse
and keyboard. Do them when the machine is free. Quit ShareX first, so Print Screen comes to
LawyerX. Run `target\release\lawyerx.exe` (or the packaged one).

Note anything that is not as described, with the line number.

## Capture

1. Press `PrtSc` with the pointer on the left monitor. The overlay appears on all three at once,
   and the left one has the keyboard: `Esc` closes it.
2. Press `PrtSc`, drag from the left monitor across to the middle one, and release. Paste into
   Paint: the image spans both monitors with no gap or shift at the seam. (The image is put on
   the clipboard as a promise and built on paste; also paste once into a browser or Word.)
3. Press `PrtSc` and click a window without dragging. Exactly that window is copied, without its
   shadow.
4. Press `PrtSc`, hover a word, and nudge with the arrow keys. The round magnifier moves one pixel
   per press. Press `C`, then paste into a text field: a hex colour. Press `F1`: the hotkey list
   appears top-left.
5. Press `PrtSc`, start a drag, and press `Esc` once (the selection drops), then again (the
   overlay closes).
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
11. Press `PrtSc`, hover a window, and press `P`. The pin sits exactly where that window was.
    Drag it to move it, and scroll to zoom. `Esc` closes it.

## Recording

12. Press `Shift+PrtSc`, drag an area, and play some audio. The blue frame and the time bar
    appear. Press `Shift+PrtSc` again after 5 s. Paste into a chat: an MP4. Play it: it shows
    the area, no frame or bar is visible, and if system audio is on in settings you hear the
    sound.
13. Do the same with `Ctrl+Shift+PrtSc`: a GIF.

## Palette and main window

14. Press `Alt+Shift+Space`. Type part of a word that was visible in an earlier capture. That
    capture is listed; `Enter` copies it, and `Ctrl+E` opens it in the editor.
15. Double-click the tray icon: the main window opens. Open Hotkey settings, click Add, name it
    "Grab text", tick only Recognize text (OCR), and click its hotkey button to give it a shortcut.
    Press the shortcut and select some text on screen; the text, not the image, is on the clipboard.
16. Right-click the tray icon: ShareX's menu, with icons. Capture > Monitor > 1 captures that monitor.
    Tools > Screen color picker: click a pixel, then paste: a hex colour. Tools > Ruler: drag, read
    the label, press Enter, paste: the measurement. Tools > OCR on some text: the toast shows the
    text. Copy a URL, then Tools > QR code from clipboard text; point a phone at the pinned code;
    then Tools > Scan QR code over it: the URL comes back.

## Explorer

16c. Application settings > Integration: tick the Explorer option. Right-click a PNG in Explorer
    (Show more options on Windows 11): Edit with LawyerX opens it in the editor, Pin with LawyerX
    pins it. Untick the option: the entries are gone.

## Scrolling capture

16b. Open a long web page. Capture > Scrolling capture, click the page. Keep your hands off the
    mouse until it stops (or move it to stop). Paste into Paint: one tall image, no repeated or
    missing lines, the site's sticky header only at the top. Note the log line `scrolling capture:`.

## Benchmark

17. With LawyerX and ShareX both quit, run `.\bench\compare.ps1 -Run` and leave the machine alone
    for about four minutes. The report lands in `bench\results\`.
