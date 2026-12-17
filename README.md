# QR Share

QR Share is a small desktop app that turns clipboard text into a QR code. Press a global shortcut, scan the code with a phone, then click the dark backdrop or press **Esc** to dismiss it.

## Features

- Global **Ctrl+Shift+Q** shortcut while the app is running.
- Reads plain text from the clipboard and encodes it locally.
- Full-screen overlay with a centered QR code.
- Custom shortcuts through the command line or `QRSHARE_HOTKEY`.
- System tray menu with **Show QR from clipboard** and **Quit**.
- `--show` for displaying a QR code at startup.
- `--once` for a one-shot QR window that exits when dismissed.

## Requirements

- Rust 1.95 or newer.
- Windows, macOS, or Linux.

## Run

The helper script keeps Cargo's registry/cache and build artifacts inside the project:

```bash
./run.sh
```

Use a custom shortcut:

```bash
./run.sh --hotkey ctrl+alt+q
./run.sh --hotkey ctrl+shift+KeyQ
```

Or use an environment variable:

```bash
QRSHARE_HOTKEY=ctrl+alt+q ./run.sh
```

Show a QR code immediately on startup:

```bash
./run.sh --show
```

Show one QR window and exit when it is dismissed:

```bash
./run.sh --once
```

## Build a release binary

```bash
CARGO_HOME="$PWD/.cargo-home" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" \
    cargo build --release
```

The binary is written to `target/release/qrshare`.

## Platform notes

### Windows and macOS

The global shortcut works while QR Share is running. Use the tray icon to quit.

### Linux / X11

The global shortcut works while QR Share is running. A StatusNotifierItem/AppIndicator-compatible tray is recommended so you can quit the background app.

### Linux / Wayland

`global-hotkey` currently supports Linux through **X11 only**. On Wayland, the shortcut may not fire while a native Wayland window is focused, and QR Share prints a warning about this at startup.

For a compositor-level shortcut that works on Wayland:

1. Build the release binary.
2. Open the desktop environment's keyboard/custom-shortcut settings.
3. Bind **Ctrl+Shift+Q** to `/full/path/to/qrshare/target/release/qrshare --once`, replacing the path with the actual project path.

## Project layout

```text
src/main.rs        Desktop entry point: CLI, tray, global shortcut, clipboard
src/lib.rs         Shared Slint UI module
src/qr.rs          Cross-platform QR encoding and pixel rendering
ui/app.slint       Overlay and tray UI
assets/            Tray icon
vendor/            Vendored winit with the Wayland fullscreen fix
build.rs           Slint compile-time UI build
.cargo/config.toml Project-local build configuration
```

The QR encoding and Slint UI are separated from the desktop entry point so they can be reused by a future mobile front end. Mobile platforms will need their own clipboard, shortcut, and entry-point integration.

## Vendored Wayland fullscreen fix

`vendor/winit-0.30.13` is a local copy of winit with a small Wayland-only patch. COSMIC honors `set_fullscreen` but does not include `XDG_TOPLEVEL_STATE_FULLSCREEN` in the configure state. Stock winit therefore reports that the window is not fullscreen, and Slint responds by calling `unset_fullscreen`, producing a small window before the final fullscreen state.

The patch remembers explicitly requested fullscreen and keeps reporting it until fullscreen is explicitly cleared or a compositor that did report the state reports a real exit. Slint's normal fullscreen path then maps a full-screen first frame without the two-step transition. The patch only affects Wayland; Windows, macOS, and X11 behavior is unchanged.

Re-test before removing the vendored patch or upgrading winit/Slint.

## Privacy

Clipboard text is read only when the shortcut is pressed and is encoded locally in memory. It is not written to disk, logged, or sent over the network. QR codes can be scanned by anyone who can see the screen, so dismiss the overlay after use.
