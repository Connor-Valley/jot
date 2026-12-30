mod db;

use std::sync::Mutex;

use serde::Serialize;
use tauri::{Manager, State};

use db::Db;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DbStatus {
    schema_version: i64,
    item_count: i64,
}

#[tauri::command]
fn db_status(db: State<'_, Db>) -> Result<DbStatus, String> {
    let conn = db.lock().map_err(|e| e.to_string())?;
    let item_count = conn
        .query_row("SELECT count(*) FROM items", [], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    Ok(DbStatus {
        schema_version: db::schema_version(&conn).map_err(|e| e.to_string())?,
        item_count,
    })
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
        .invoke_handler(tauri::generate_handler![db_status])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
