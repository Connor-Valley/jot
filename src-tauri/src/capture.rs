//! The quick capture window: a small floating box opened by a global hotkey.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

use tauri::{
    App, AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::reminders;

const LABEL: &str = "capture";
// The box with room for its ears and shadow. Capture.vue makes the window taller
// for the notes field and the menu.
const WIDTH: f64 = 608.0;
const HEIGHT: f64 = 194.0;

/// The hotkeys are these plus a letter. Dev builds add Option so they can run
/// next to the installed app: Cmd+Shift+J installed, Cmd+Option+Shift+J in dev.
const HOTKEY_MODIFIERS: Modifiers = if cfg!(debug_assertions) {
    Modifiers::SUPER.union(Modifiers::SHIFT).union(Modifiers::ALT)
} else {
    Modifiers::SUPER.union(Modifiers::SHIFT)
};
const CAPTURE_KEY: Code = Code::KeyJ;
const DIGEST_KEY: Code = Code::KeyU;

/// Whether the main window had focus when capture opened, so closing capture
/// can give focus back to whatever the user was in.
#[derive(Default)]
struct OpenedFromMain(AtomicBool);

pub fn setup(app: &App) -> tauri::Result<()> {
    app.manage(OpenedFromMain::default());

    // Created hidden at launch so the hotkey opens it instantly.
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::default())
        .title("Jot Quick Capture")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        // Drawn in style.css instead, so it follows the ears and the menu.
        .shadow(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .visible(false)
        .build()?;

    let capture_key = Shortcut::new(Some(HOTKEY_MODIFIERS), CAPTURE_KEY);
    let digest_key = Shortcut::new(Some(HOTKEY_MODIFIERS), DIGEST_KEY);
    app.handle().plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(move |app, key, event| {
                if event.state() != ShortcutState::Pressed {
                    return;
                }
                if *key == digest_key {
                    reminders::show_digest(app);
                } else {
                    report(toggle(app));
                }
            })
            .build(),
    )?;
    // The menu bar icon can still open both if another app owns a hotkey.
    for key in [capture_key, digest_key] {
        if let Err(e) = app.global_shortcut().register(key) {
            eprintln!("couldn't register the hotkey {key}: {e}");
        }
    }
    Ok(())
}

pub fn report(result: tauri::Result<()>) {
    if let Err(e) = result {
        eprintln!("window error: {e}");
    }
}

fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(LABEL)
        .ok_or(tauri::Error::WindowNotFound)
}

pub fn is_open(app: &AppHandle) -> tauri::Result<bool> {
    window(app)?.is_visible()
}

/// Hides the window when Jot itself is about to come forward.
pub fn put_away(app: &AppHandle) -> tauri::Result<()> {
    window(app)?.hide()
}

/// The hotkey also puts capture away. Its draft stays for next time.
fn toggle(app: &AppHandle) -> tauri::Result<()> {
    if window(app)?.is_focused()? {
        hide(app)
    } else {
        show(app)
    }
}

pub fn show(app: &AppHandle) -> tauri::Result<()> {
    let window = window(app)?;
    if !window.is_visible()? {
        let from_main = match app.get_webview_window("main") {
            Some(main) => main.is_focused()?,
            None => false,
        };
        app.state::<OpenedFromMain>()
            .0
            .store(from_main, Ordering::Relaxed);
        move_to_active_screen(app, &window)?;
    }
    focus(app, &window)
}

/// Shows a window and gives it the keyboard, even if the app is hidden (Cmd+H).
pub fn focus(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<()> {
    #[cfg(target_os = "macos")]
    app.show()?;
    window.show()?;
    window.set_focus()?;

    // macOS unhides an app in its own time, and ignores focus requests until then.
    let window = window.clone();
    thread::spawn(move || {
        for _ in 0..10 {
            thread::sleep(Duration::from_millis(30));
            if !matches!(window.is_focused(), Ok(false)) {
                break;
            }
            report(window.set_focus());
        }
    });
    Ok(())
}

pub fn hide(app: &AppHandle) -> tauri::Result<()> {
    window(app)?.hide()?;
    if app.state::<OpenedFromMain>().0.load(Ordering::Relaxed) {
        if let Some(main) = app.get_webview_window("main") {
            main.set_focus()?;
        }
        return Ok(());
    }
    // Hiding the app hands focus back to the previous one. Showing it again
    // doesn't take focus, and keeps an open main window on screen. The hide has
    // to finish first, or it undoes the show.
    #[cfg(target_os = "macos")]
    {
        app.hide()?;
        let app = app.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            report(app.show());
        });
    }
    Ok(())
}

/// Centers the window in the upper part of the screen the pointer is on.
fn move_to_active_screen(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<()> {
    let cursor = app.cursor_position()?;
    let Some(monitor) = app.monitor_from_point(cursor.x, cursor.y)? else {
        return window.center();
    };
    let area = monitor.work_area();
    let width = (WIDTH * monitor.scale_factor()) as i32;
    window.set_position(PhysicalPosition::new(
        area.position.x + (area.size.width as i32 - width) / 2,
        area.position.y + area.size.height as i32 / 5,
    ))
}
