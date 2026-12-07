# App icon

Place the Windows icon here as **`icon.ico`**.

`build.rs` embeds it into `mac2list.exe`, so it shows up in Explorer, the
taskbar, and the window title bar.

- Multi-size icons look best: 16, 24, 32, 48, 64, 128 and 256 px.
- If the file is missing, the build still succeeds without an icon.
- Rebuild after replacing the file; `build.rs` re-runs when it changes.
