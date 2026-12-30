use std::{error::Error, path::Path, sync::Mutex};

use rusqlite::Connection;

/// Managed Tauri state. Commands take `State<'_, Db>`.
pub type Db = Mutex<Connection>;

/// Dev builds get their own file so development never touches real notes.
pub const DB_FILE: &str = if cfg!(debug_assertions) {
    "jot-dev.db"
} else {
    "jot.db"
};

/// Applied in order. `PRAGMA user_version` stores how many have run, so only
/// ever append to this list.
const MIGRATIONS: &[&str] = &[include_str!("../migrations/0001_items.sql")];

pub fn open(path: &Path) -> Result<Connection, Box<dyn Error>> {
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", true)?;
    migrate(&mut conn)?;
    Ok(conn)
}

pub fn schema_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("PRAGMA user_version", [], |row| row.get(0))
}

fn migrate(conn: &mut Connection) -> Result<(), Box<dyn Error>> {
    let current = usize::try_from(schema_version(conn)?)?;
    if current > MIGRATIONS.len() {
        return Err(format!(
            "database schema is version {current}, but this build only knows up to {}",
            MIGRATIONS.len()
        )
        .into());
    }

    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_once_and_applies_defaults() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        conn.execute("INSERT INTO items (title) VALUES ('hello')", [])
            .unwrap();
        migrate(&mut conn).unwrap();

        assert_eq!(schema_version(&conn).unwrap(), MIGRATIONS.len() as i64);
        let row: (String, String, String) = conn
            .query_row("SELECT title, kind, status FROM items", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap();
        assert_eq!(row, ("hello".into(), "task".into(), "open".into()));
    }

    #[test]
    fn refuses_a_newer_schema() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", 999).unwrap();
        assert!(migrate(&mut conn).is_err());
    }
}
