//! The menu bar icon, with the open profile's count for today next to it.

use std::{thread, time::Duration};

use tauri::{
    App, AppHandle, Manager,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{
    capture,
    db::Db,
    profiles::{self, Profile},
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

/// Updates the count. Call it after any change to items or profiles, without holding the database lock.
pub fn refresh(app: &AppHandle) {
    let profiles = match app.state::<Db>().lock() {
        Ok(conn) => profiles::all(&conn),
        Err(e) => Err(e.to_string()),
    };
    let profiles = match profiles {
        Ok(profiles) => profiles,
        Err(e) => return eprintln!("couldn't count today's items: {e}"),
    };
    let count = profiles.iter().find(|p| p.open).map_or(0, |p| p.today);
    let title = match count {
        // Tells the dev icon apart from the installed app's.
        count if cfg!(debug_assertions) => Some(format!("dev {count}")),
        0 => None,
        count => Some(count.to_string()),
    };
    if let Some(tray) = app.tray_by_id(ID) {
        capture::report(tray.set_title(title));
        capture::report(tray.set_tooltip(Some(tooltip(&profiles))));
    }
}

/// Says what the other profiles have for today, since the count is only the open one's.
fn tooltip(profiles: &[Profile]) -> String {
    let others = profiles.iter().filter(|p| !p.open && p.today > 0);
    let lines = others.map(|p| format!("\n{} for today in {}", p.today, p.name));
    format!("Jot{}", lines.collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tooltip_only_mentions_other_profiles_with_something_today() {
        let profile = |name: &str, open, today| Profile {
            id: 0,
            name: name.into(),
            color: String::new(),
            open,
            today,
            items: 0,
        };
        let work = || profile("Work", true, 3);
        assert_eq!(tooltip(&[work()]), "Jot");
        let all = [
            work(),
            profile("Personal", false, 2),
            profile("House", false, 0),
        ];
        assert_eq!(tooltip(&all), "Jot\n2 for today in Personal");
    }
}
