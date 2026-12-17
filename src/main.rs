use std::env;
use std::error::Error;
use std::time::Duration;

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use qrshare::qr::qr_image_for_text;
use qrshare::{Overlay, QrShareTray};
use slint::{ComponentHandle, Timer, TimerMode};

const DEFAULT_HOTKEY: &str = "ctrl+shift+q";
const HOTKEY_POLL_INTERVAL: Duration = Duration::from_millis(50);

struct Config {
    hotkey: String,
    show_on_start: bool,
    once: bool,
}

impl Config {
    fn from_args() -> Result<Option<Self>, String> {
        let mut config = Self {
            hotkey: env::var("QRSHARE_HOTKEY").unwrap_or_else(|_| DEFAULT_HOTKEY.into()),
            show_on_start: false,
            once: false,
        };

        let mut args = env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-h" | "--help" => {
                    println!("{}", usage());
                    return Ok(None);
                }
                "-V" | "--version" => {
                    println!("QR Share {}", env!("CARGO_PKG_VERSION"));
                    return Ok(None);
                }
                "--show" => config.show_on_start = true,
                "--once" => {
                    config.once = true;
                    config.show_on_start = true;
                }
                "--hotkey" => {
                    let value = args
                        .next()
                        .ok_or_else(|| "--hotkey requires a shortcut, for example ctrl+shift+q".to_string())?;
                    if value.starts_with('-') {
                        return Err("--hotkey requires a shortcut, for example ctrl+shift+q".into());
                    }
                    config.hotkey = value;
                }
                _ => {
                    if let Some(value) = arg.strip_prefix("--hotkey=") {
                        if value.is_empty() {
                            return Err("--hotkey requires a shortcut".into());
                        }
                        config.hotkey = value.into();
                    } else {
                        return Err(format!("unknown argument: {arg}"));
                    }
                }
            }
        }

        Ok(Some(config))
    }
}

fn usage() -> String {
    format!(
        "QR Share {version}

Show clipboard text as a full-screen QR code.

Usage: qrshare [OPTIONS]

Options:
      --hotkey <SHORTCUT>  Global shortcut (default: {DEFAULT_HOTKEY})
                           Examples: ctrl+shift+q, ctrl+alt+q, ctrl+shift+KeyQ
      --show               Show a QR code on startup and keep running in the tray
      --once               Show a QR code, then exit when the overlay is dismissed
      --hotkey=<SHORTCUT>  Same as --hotkey <SHORTCUT>
  -h, --help               Print this help
  -V, --version            Print the version

The QRSHARE_HOTKEY environment variable can also set the default shortcut.",
        version = env!("CARGO_PKG_VERSION")
    )
}

fn main() {
    let config = match Config::from_args() {
        Ok(Some(config)) => config,
        Ok(None) => return,
        Err(error) => {
            eprintln!("QR Share: {error}\n\n{}", usage());
            std::process::exit(2);
        }
    };

    if let Err(error) = run(config) {
        eprintln!("QR Share: {error}");
        std::process::exit(1);
    }
}

fn run(config: Config) -> Result<(), Box<dyn Error>> {
    let hotkey: HotKey = config
        .hotkey
        .parse()
        .map_err(|error| format!("invalid shortcut '{}': {error}", config.hotkey))?;

    let overlay = Overlay::new()?;
    wire_overlay_callbacks(&overlay, config.once);

    if config.once {
        show_qr_from_clipboard(&overlay, &config.hotkey);
        slint::run_event_loop()?;
        return Ok(());
    }

    let tray = QrShareTray::new()?;
    tray.set_shortcut(config.hotkey.clone().into());
    wire_tray_callbacks(&tray, &overlay, &config.hotkey);
    tray.show()?;

    let hotkey_manager = GlobalHotKeyManager::new()
        .map_err(|error| format!("could not initialize global shortcuts: {error}"))?;
    hotkey_manager
        .register(hotkey)
        .map_err(|error| format!("could not register '{}': {error}", config.hotkey))?;

    #[cfg(target_os = "linux")]
    if env::var("XDG_SESSION_TYPE").is_ok_and(|session| session.eq_ignore_ascii_case("wayland")) {
        eprintln!(
            "QR Share: global shortcuts use X11 and may not work while a native Wayland window is focused. \
             Use --once with a desktop-environment shortcut as a Wayland-friendly alternative."
        );
    }

    if config.show_on_start {
        show_qr_from_clipboard(&overlay, &config.hotkey);
    }

    // Keep the manager and timer alive for as long as the event loop runs.
    let _hotkey_manager = hotkey_manager;
    let _hotkey_timer = install_hotkey_polling(hotkey, &overlay, &config.hotkey);

    slint::run_event_loop()?;
    Ok(())
}

fn wire_overlay_callbacks(overlay: &Overlay, quit_when_dismissed: bool) {
    let overlay_weak = overlay.as_weak();
    overlay.on_dismiss(move || {
        if let Some(overlay) = overlay_weak.upgrade() {
            if let Err(error) = overlay.hide() {
                eprintln!("QR Share: could not hide overlay: {error}");
            }
        }

        if quit_when_dismissed {
            let _ = slint::quit_event_loop();
        }
    });

    }

fn wire_tray_callbacks(tray: &QrShareTray, overlay: &Overlay, hotkey: &str) {
    let overlay_weak = overlay.as_weak();
    let tray_hotkey = hotkey.to_string();
    tray.on_show_qr(move || {
        if let Some(overlay) = overlay_weak.upgrade() {
            show_qr_from_clipboard(&overlay, &tray_hotkey);
        }
    });

    tray.on_quit(|| {
        let _ = slint::quit_event_loop();
    });
}

fn install_hotkey_polling(hotkey: HotKey, overlay: &Overlay, hotkey_label: &str) -> Timer {
    let hotkey_id = hotkey.id();
    let overlay_weak = overlay.as_weak();
    let hotkey_label = hotkey_label.to_string();

    let timer = Timer::default();
    timer.start(TimerMode::Repeated, HOTKEY_POLL_INTERVAL, move || {
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.id == hotkey_id && event.state == HotKeyState::Pressed {
                if let Some(overlay) = overlay_weak.upgrade() {
                    show_qr_from_clipboard(&overlay, &hotkey_label);
                }
            }
        }
    });
    timer
}

fn show_qr_from_clipboard(overlay: &Overlay, hotkey_label: &str) {
    match read_clipboard_text().and_then(|text| {
        let image = qr_image_for_text(&text)?;
        Ok((text, image))
    }) {
        Ok((text, image)) => {
            let character_count = text.chars().count();
            let plural = if character_count == 1 { "" } else { "s" };

            overlay.set_qr_image(image);
            overlay.set_has_qr(true);
            overlay.set_status_text(
                format!(
                    "Scan with your phone • {character_count} character{plural} • {hotkey_label} to refresh"
                )
                .into(),
            );
        }
        Err(error) => {
            overlay.set_has_qr(false);
            overlay.set_status_text(format!("Could not create a QR code: {error}").into());
        }
    }

    if let Err(error) = overlay.show() {
        eprintln!("QR Share: could not show overlay: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use global_hotkey::hotkey::{Code, Modifiers};

    #[test]
    fn default_hotkey_has_the_expected_keys() {
        let hotkey: HotKey = DEFAULT_HOTKEY.parse().expect("default shortcut should parse");

        assert_eq!(hotkey.key, Code::KeyQ);
        assert!(hotkey.mods.contains(Modifiers::CONTROL));
        assert!(hotkey.mods.contains(Modifiers::SHIFT));
    }

    #[test]
    #[ignore = "requires a running desktop session"]
    fn registers_a_hotkey_on_this_desktop() {
        let manager = GlobalHotKeyManager::new().expect("hotkey manager should initialize");
        let hotkey: HotKey = "ctrl+shift+q".parse().unwrap();

        manager
            .register(hotkey)
            .expect("the test shortcut should register");
    }
}

fn read_clipboard_text() -> Result<String, String> {
    let mut clipboard = arboard::Clipboard::new()
        .map_err(|error| format!("could not access the clipboard: {error}"))?;

    match clipboard.get_text() {
        Ok(text) if text.is_empty() => Err("the clipboard is empty".into()),
        Ok(text) => Ok(text),
        Err(arboard::Error::ContentNotAvailable) => {
            Err("the clipboard is empty or does not contain text".into())
        }
        Err(error) => Err(format!("could not read the clipboard: {error}")),
    }
}
