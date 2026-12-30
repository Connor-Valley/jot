mod db;
mod items;

use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;
use tauri::{Manager, State};

use db::Db;
use items::{Item, ItemEdit, Result, View, ViewCounts};

fn lock<'a>(db: &'a State<'_, Db>) -> Result<MutexGuard<'a, Connection>> {
    db.lock().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_view(db: State<'_, Db>, view: View) -> Result<Vec<Item>> {
    items::list(&*lock(&db)?, view)
}

#[tauri::command]
fn view_counts(db: State<'_, Db>) -> Result<ViewCounts> {
    items::counts(&*lock(&db)?)
}

#[tauri::command]
fn create_item(db: State<'_, Db>, title: String, view: View) -> Result<Item> {
    items::create(&*lock(&db)?, &title, view)
}

#[tauri::command]
fn update_item(db: State<'_, Db>, id: i64, edit: ItemEdit) -> Result<Item> {
    items::update(&*lock(&db)?, id, edit)
}

#[tauri::command]
fn set_item_done(db: State<'_, Db>, id: i64, done: bool) -> Result<Item> {
    items::set_done(&*lock(&db)?, id, done)
}

#[tauri::command]
fn delete_item(db: State<'_, Db>, id: i64) -> Result<()> {
    items::delete(&*lock(&db)?, id)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            app.manage::<Db>(Mutex::new(db::open(&dir.join(db::DB_FILE))?));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_view,
            view_counts,
            create_item,
            update_item,
            set_item_done,
            delete_item
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
