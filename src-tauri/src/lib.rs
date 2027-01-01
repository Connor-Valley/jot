mod capture;
mod db;
mod frame;
mod items;
#[cfg(target_os = "macos")]
mod panel;
mod profiles;
mod reminders;
mod sidebar;
mod tray;
mod updates;

use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

use db::Db;
use items::{ClosedAs, Day, Item, ItemEdit, PrState, Reschedule, Result, View};

/// What was deleted since Jot was opened, latest last, so it can be undone.
type Trash = Mutex<Vec<items::Deleted>>;

fn lock<'a>(db: &'a State<'_, Db>) -> Result<MutexGuard<'a, Connection>> {
    db.lock().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_view(db: State<'_, Db>, view: View) -> Result<Vec<Item>> {
    items::list(&*lock(&db)?, view)
}

#[tauri::command]
fn sidebar(db: State<'_, Db>) -> Result<Vec<sidebar::Entry>> {
    sidebar::entries(&*lock(&db)?)
}

#[tauri::command]
fn profiles(db: State<'_, Db>) -> Result<Vec<profiles::Profile>> {
    profiles::all(&*lock(&db)?)
}

/// Returns the new profile's id. It isn't open yet.
#[tauri::command]
fn create_profile(db: State<'_, Db>, name: String) -> Result<i64> {
    profiles::create(&*lock(&db)?, &name)
}

#[tauri::command]
fn open_profile(app: AppHandle, db: State<'_, Db>, id: i64) -> Result<()> {
    profiles::open(&*lock(&db)?, id)?;
    tray::refresh(&app);
    Ok(())
}

#[tauri::command]
fn rename_profile(app: AppHandle, db: State<'_, Db>, id: i64, name: String) -> Result<()> {
    profiles::rename(&*lock(&db)?, id, &name)?;
    tray::refresh(&app);
    Ok(())
}

/// Deletes a profile and everything in it. `name` has to be its name.
#[tauri::command]
fn delete_profile(app: AppHandle, db: State<'_, Db>, id: i64, name: String) -> Result<()> {
    profiles::delete(&*lock(&db)?, id, &name)?;
    tray::refresh(&app);
    Ok(())
}

/// The lists quick capture offers for a profile.
#[tauri::command]
fn profile_lists(db: State<'_, Db>, profile: i64) -> Result<Vec<sidebar::List>> {
    sidebar::shown_lists(&*lock(&db)?, profile)
}

#[tauri::command]
fn create_list(db: State<'_, Db>, name: String) -> Result<i64> {
    sidebar::create_list(&*lock(&db)?, &name)
}

/// Can put its items back in Inbox, but never on or off Today, so the count stays.
#[tauri::command]
fn delete_list(db: State<'_, Db>, id: i64) -> Result<()> {
    sidebar::delete_list(&*lock(&db)?, id)
}

#[tauri::command]
fn rename_view(db: State<'_, Db>, view: View, name: String) -> Result<()> {
    sidebar::rename(&*lock(&db)?, view, &name)
}

#[tauri::command]
fn show_view(db: State<'_, Db>, view: View, shown: bool) -> Result<()> {
    sidebar::set_shown(&*lock(&db)?, view, shown)
}

#[tauri::command]
fn arrange_views(db: State<'_, Db>, views: Vec<View>) -> Result<()> {
    sidebar::arrange(&*lock(&db)?, &views)
}

#[tauri::command]
fn set_pr_tracking(app: AppHandle, db: State<'_, Db>, on: bool) -> Result<()> {
    sidebar::set_pr_tracking(&*lock(&db)?, on)?;
    // What's in review can go back to Today.
    tray::refresh(&app);
    Ok(())
}

#[tauri::command]
fn create_item(app: AppHandle, db: State<'_, Db>, title: String, view: View) -> Result<Item> {
    let item = items::create(&*lock(&db)?, &title, view)?;
    tray::refresh(&app);
    Ok(item)
}

#[tauri::command]
fn get_item(db: State<'_, Db>, id: i64) -> Result<Item> {
    items::get(&*lock(&db)?, id)
}

#[tauri::command]
fn update_item(app: AppHandle, db: State<'_, Db>, id: i64, edit: ItemEdit) -> Result<Item> {
    let item = items::update(&*lock(&db)?, id, edit)?;
    tray::refresh(&app);
    Ok(item)
}

#[tauri::command]
fn reschedule_item(app: AppHandle, db: State<'_, Db>, id: i64, change: Reschedule) -> Result<Item> {
    let item = items::reschedule(&*lock(&db)?, id, change)?;
    tray::refresh(&app);
    Ok(item)
}

#[tauri::command]
fn move_today_item(db: State<'_, Db>, id: i64, before: Option<i64>) -> Result<()> {
    items::move_today(&*lock(&db)?, id, before)
}

#[tauri::command]
fn set_item_profile(app: AppHandle, db: State<'_, Db>, id: i64, profile: i64) -> Result<Item> {
    let item = items::set_profile(&*lock(&db)?, id, profile)?;
    tray::refresh(&app);
    Ok(item)
}

#[tauri::command]
fn set_item_pr(app: AppHandle, db: State<'_, Db>, id: i64, state: PrState) -> Result<Item> {
    let item = items::set_pr(&*lock(&db)?, id, state)?;
    tray::refresh(&app);
    Ok(item)
}

/// `date` is a local one, YYYY-MM-DD.
#[tauri::command]
fn set_pr_opened(db: State<'_, Db>, id: i64, date: String) -> Result<Item> {
    items::set_pr_opened(&*lock(&db)?, id, &date)
}

#[tauri::command]
fn close_item(
    app: AppHandle,
    db: State<'_, Db>,
    id: i64,
    closed_as: Option<ClosedAs>,
) -> Result<Item> {
    let item = items::set_closed(&*lock(&db)?, id, closed_as)?;
    tray::refresh(&app);
    Ok(item)
}

#[tauri::command]
fn delete_item(
    app: AppHandle,
    db: State<'_, Db>,
    trash: State<'_, Trash>,
    id: i64,
    undoable: bool,
) -> Result<()> {
    let deleted = items::delete(&*lock(&db)?, id)?;
    if undoable {
        trash.lock().map_err(|e| e.to_string())?.extend(deleted);
    }
    tray::refresh(&app);
    Ok(())
}

/// Brings back the item deleted last, or nothing if there's none left.
#[tauri::command]
fn undo_delete(app: AppHandle, db: State<'_, Db>, trash: State<'_, Trash>) -> Result<Option<Item>> {
    let item = {
        let mut trash = trash.lock().map_err(|e| e.to_string())?;
        let Some(deleted) = trash.last() else {
            return Ok(None);
        };
        // If this fails, it can still be tried again.
        let item = items::restore(&*lock(&db)?, deleted)?;
        trash.pop();
        item
    };
    tray::refresh(&app);
    Ok(Some(item))
}

#[tauri::command]
fn capture_item(
    app: AppHandle,
    db: State<'_, Db>,
    title: String,
    notes: String,
    day: Option<Day>,
    list_id: Option<i64>,
    profile: i64,
) -> Result<()> {
    items::capture(&*lock(&db)?, &title, &notes, day, list_id, profile)?;
    tray::refresh(&app);
    // The item is saved either way, and the main window also reloads on focus.
    capture::report(app.emit_to("main", "items-changed", ()));
    Ok(())
}

#[tauri::command]
fn hide_capture(app: AppHandle) -> Result<()> {
    capture::hide(&app).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            app.manage::<Db>(Mutex::new(db::open(&dir.join(db::DB_FILE))?));
            app.manage(Trash::default());
            frame::setup(app)?;
            capture::setup(app)?;
            tray::setup(app)?;
            reminders::setup(app)?;
            updates::setup(app)?;
            if cfg!(debug_assertions) {
                if let Some(main) = app.get_webview_window("main") {
                    main.set_title("Jot (dev)")?;
                }
            }
            Ok(())
        })
        // Closing a window only puts it away, so the hotkey and menu bar icon keep working.
        .on_window_event(|window, event| {
            if window.label() == "main"
                && matches!(
                    event,
                    WindowEvent::Focused(false) | WindowEvent::CloseRequested { .. }
                )
            {
                capture::report(frame::save(window.app_handle()));
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                capture::report(match window.label() {
                    "main" => window.hide(),
                    _ => capture::hide(window.app_handle()),
                });
            }
        })
        .invoke_handler(tauri::generate_handler![
            list_view,
            sidebar,
            profiles,
            create_profile,
            open_profile,
            rename_profile,
            delete_profile,
            profile_lists,
            create_list,
            delete_list,
            rename_view,
            show_view,
            arrange_views,
            set_pr_tracking,
            create_item,
            get_item,
            update_item,
            reschedule_item,
            move_today_item,
            set_item_pr,
            set_pr_opened,
            set_item_profile,
            close_item,
            delete_item,
            undo_delete,
            capture_item,
            hide_capture,
            updates::ready_update,
            updates::check_for_update,
            updates::install_update
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            tauri::RunEvent::Exit => capture::report(frame::save(app)),
            // Clicking the Dock icon brings a closed main window back.
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } => capture::report(tray::show_main(app)),
            _ => {}
        });
}
