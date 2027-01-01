//! Finds new versions of Jot and installs them, with Tauri's updater plugin.
//!
//! Where to look and the key that updates have to be signed with are under
//! `plugins.updater` in the Tauri config. Without that, Jot never checks.

use std::{fs, path::PathBuf, sync::Mutex, thread, time::Duration};

use tauri::{App, AppHandle, Emitter, Manager, State, async_runtime};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{capture, items::Result, tray};

const FIRST_CHECK: Duration = Duration::from_secs(5);
const CHECK_EVERY: Duration = Duration::from_secs(3 * 60 * 60);
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// Left next to the database by an update, so the new version comes to the front.
/// Restarting opens it behind other windows.
const UPDATED_FILE: &str = "just-updated";

/// An update that's downloaded and has the right signature.
struct Ready {
    update: Update,
    bytes: Vec<u8>,
}

#[derive(Default)]
pub struct Updates(Mutex<Option<Ready>>);

pub fn setup(app: &App) -> std::result::Result<(), Box<dyn std::error::Error>> {
    app.manage(Updates::default());
    if fs::remove_file(updated_file(app.handle())?).is_ok() {
        capture::report(tray::show_main(app.handle()));
    }
    // A dev build isn't an app that could be replaced.
    if cfg!(debug_assertions) || !app.config().plugins.0.contains_key("updater") {
        return Ok(());
    }
    app.handle()
        .plugin(tauri_plugin_updater::Builder::new().build())?;

    let handle = app.handle().clone();
    thread::spawn(move || {
        thread::sleep(FIRST_CHECK);
        loop {
            // Being offline is normal, so this only goes to the log.
            if let Err(e) = async_runtime::block_on(check(&handle)) {
                eprintln!("couldn't check for updates: {e}");
            }
            thread::sleep(CHECK_EVERY);
        }
    });
    Ok(())
}

fn updated_file(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_data_dir()?.join(UPDATED_FILE))
}

/// Downloads a new version if there is one, and then tells the main window.
async fn check(app: &AppHandle) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let updater = app.updater_builder().timeout(CHECK_TIMEOUT).build()?;
    let Some(mut update) = updater.check().await? else {
        return Ok(());
    };
    if ready_version(app)?.as_ref() == Some(&update.version) {
        return Ok(());
    }
    update.timeout = Some(DOWNLOAD_TIMEOUT);
    let bytes = update.download(|_, _| {}, || {}).await?;
    let version = update.version.clone();
    *app.state::<Updates>().0.lock().map_err(|e| e.to_string())? = Some(Ready { update, bytes });
    app.emit_to("main", "update-ready", version)?;
    Ok(())
}

fn ready_version(app: &AppHandle) -> Result<Option<String>> {
    let updates = app.state::<Updates>();
    let ready = updates.0.lock().map_err(|e| e.to_string())?;
    Ok(ready.as_ref().map(|r| r.update.version.clone()))
}

/// The version that's ready to install, if any.
#[tauri::command]
pub fn ready_update(app: AppHandle) -> Result<Option<String>> {
    ready_version(&app)
}

/// Replaces Jot with the new version and restarts it. If that fails, Jot stays as it was.
// Async, so it's off the main thread: the plugin needs that one to ask for a password
// when the user can't change Applications.
#[tauri::command]
pub async fn install_update(app: AppHandle, updates: State<'_, Updates>) -> Result<()> {
    {
        let ready = updates.0.lock().map_err(|e| e.to_string())?;
        let Some(Ready { update, bytes }) = ready.as_ref() else {
            return Err("There's no update to install.".into());
        };
        update
            .install(bytes)
            .map_err(|e| format!("Couldn't update Jot: {e}"))?;
    }
    // Without it, the new version only opens behind other windows.
    if let Err(e) = updated_file(&app).and_then(|file| Ok(fs::write(file, "")?)) {
        eprintln!("couldn't leave a note for the new version: {e}");
    }
    app.request_restart();
    Ok(())
}
