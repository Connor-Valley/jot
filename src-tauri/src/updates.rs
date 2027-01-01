//! Finds new versions of Jot and installs them, with Tauri's updater plugin.
//!
//! Where to look and the key that updates have to be signed with are under
//! `plugins.updater` in the Tauri config. Without that, Jot never checks.

use std::{fs, path::PathBuf, sync::Mutex, thread, time::Duration};

use serde::Serialize;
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

impl Ready {
    fn version(&self) -> NewVersion {
        NewVersion {
            version: self.update.version.clone(),
            current: self.update.current_version.clone(),
            notes: self.update.body.clone(),
        }
    }
}

#[derive(Clone, Serialize)]
pub struct NewVersion {
    version: String,
    current: String,
    notes: Option<String>,
}

#[derive(Default)]
pub struct Updates {
    ready: Mutex<Option<Ready>>,
    /// Held during a check, so the same version isn't downloaded twice at once.
    checking: async_runtime::Mutex<()>,
}

fn enabled(app: &AppHandle) -> bool {
    // A dev build isn't an app that could be replaced.
    !cfg!(debug_assertions) && app.config().plugins.0.contains_key("updater")
}

pub fn setup(app: &App) -> std::result::Result<(), Box<dyn std::error::Error>> {
    app.manage(Updates::default());
    if fs::remove_file(updated_file(app.handle())?).is_ok() {
        capture::report(tray::show_main(app.handle()));
    }
    if !enabled(app.handle()) {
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
async fn check(
    app: &AppHandle,
) -> std::result::Result<Option<NewVersion>, Box<dyn std::error::Error + Send + Sync>> {
    let updates = app.state::<Updates>();
    let _checking = updates.checking.lock().await;
    let updater = app.updater_builder().timeout(CHECK_TIMEOUT).build()?;
    let Some(mut update) = updater.check().await? else {
        return Ok(None);
    };
    if let Some(ready) = ready_version(app)?.filter(|r| r.version == update.version) {
        return Ok(Some(ready));
    }
    update.timeout = Some(DOWNLOAD_TIMEOUT);
    let bytes = update.download(|_, _| {}, || {}).await?;
    let ready = Ready { update, bytes };
    let version = ready.version();
    *updates.ready.lock().map_err(|e| e.to_string())? = Some(ready);
    app.emit_to("main", "update-ready", &version)?;
    Ok(Some(version))
}

fn ready_version(app: &AppHandle) -> Result<Option<NewVersion>> {
    let updates = app.state::<Updates>();
    let ready = updates.ready.lock().map_err(|e| e.to_string())?;
    Ok(ready.as_ref().map(Ready::version))
}

/// The version that's ready to install, if any.
#[tauri::command]
pub fn ready_update(app: AppHandle) -> Result<Option<NewVersion>> {
    ready_version(&app)
}

/// Looks for a new version right away, and downloads it.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<Option<NewVersion>> {
    if !enabled(&app) {
        return Err("This build of Jot doesn't update itself.".into());
    }
    check(&app).await.map_err(|e| {
        eprintln!("couldn't check for updates: {e}");
        "Couldn't check for updates. Are you online?".into()
    })
}

/// Replaces Jot with the new version and restarts it. If that fails, Jot stays as it was.
// Async, so it's off the main thread: the plugin needs that one to ask for a password
// when the user can't change Applications.
#[tauri::command]
pub async fn install_update(app: AppHandle, updates: State<'_, Updates>) -> Result<()> {
    {
        let ready = updates.ready.lock().map_err(|e| e.to_string())?;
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
