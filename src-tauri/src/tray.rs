//! The menu bar icon, with today's open count next to it.

use std::{thread, time::Duration};

use tauri::{
    App, AppHandle, Manager,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{
    capture,
    db::Db,
    items::{self, View},
    reminders,
};

const ID: &str = "main";

pub fn setup(app: &App) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", "Open Jot", true, None::<&str>)?,
            &MenuItem::with_id(app, "capture", "Quick Capture", true, None::<&str>)?,
            &MenuItem::with_id(app, "digest", "Show Digest Now", true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", "Quit Jot", true, None::<&str>)?,
        ],
    )?;
    TrayIconBuilder::with_id(ID)
        .icon_templated(tauri::include_image!("./icons/tray.png"))
        .tooltip("Jot")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => capture::report(show_main(app)),
            "capture" => capture::report(capture::show(app)),
            "digest" => reminders::show_digest(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                capture::report(show_main(tray.app_handle()));
            }
        })
        .build(app)?;
    refresh(app.handle());

    // Tomorrow's items become today's at midnight without anything being edited.
    let handle = app.handle().clone();
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(60));
            refresh(&handle);
        }
    });
    Ok(())
}

pub fn show_main(app: &AppHandle) -> tauri::Result<()> {
    if let Some(main) = app.get_webview_window("main") {
        main.unminimize()?;
        capture::focus(app, &main)?;
    }
    Ok(())
}

/// Updates the count. Call it after any change to items, without holding the database lock.
pub fn refresh(app: &AppHandle) {
    let count = match app.state::<Db>().lock() {
        Ok(conn) => items::count(&conn, View::Today),
        Err(e) => Err(e.to_string()),
    };
    let title = match count {
        // Tells the dev icon apart from the installed app's.
        Ok(count) if cfg!(debug_assertions) => Some(format!("dev {count}")),
        Ok(count) if count > 0 => Some(count.to_string()),
        Ok(_) => None,
        Err(e) => return eprintln!("couldn't count today's items: {e}"),
    };
    if let Some(tray) = app.tray_by_id(ID) {
        capture::report(tray.set_title(title));
    }
}
