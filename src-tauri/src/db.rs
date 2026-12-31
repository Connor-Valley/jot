use std::{error::Error, fs, path::Path, sync::Mutex};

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
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_items.sql"),
    include_str!("../migrations/0002_alarm_time.sql"),
    include_str!("../migrations/0003_due_and_position.sql"),
    include_str!("../migrations/0004_closed_as.sql"),
    include_str!("../migrations/0005_lists_and_sidebar.sql"),
    include_str!("../migrations/0006_pr_tracking.sql"),
    include_str!("../migrations/0007_profiles.sql"),
];

pub fn open(path: &Path) -> Result<Connection, Box<dyn Error>> {
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", true)?;
    back_up_before_migrating(&conn, path)?;
    migrate(&mut conn)?;
    Ok(conn)
}

/// Copies the database next to itself before an update changes it, such as to
/// `jot-backup-v2.db`. Without a copy, nothing is migrated.
fn back_up_before_migrating(conn: &Connection, path: &Path) -> Result<(), Box<dyn Error>> {
    let version = schema_version(conn)?;
    let (Some(folder), Some(name)) = (path.parent(), path.file_stem()) else {
        return Ok(());
    };
    // A new database has nothing to lose.
    if version == 0 || version >= MIGRATIONS.len() as i64 {
        return Ok(());
    }
    let name = name.to_string_lossy();
    let unfinished = folder.join(format!("{name}-backup-unfinished.db"));
    if unfinished.exists() {
        fs::remove_file(&unfinished)?;
    }
    // Unlike copying the file, this includes changes still in the write-ahead log.
    conn.execute("VACUUM INTO ?1", [unfinished.to_string_lossy()])?;
    fs::rename(
        unfinished,
        folder.join(format!("{name}-backup-v{version}.db")),
    )?;
    Ok(())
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
        conn.execute(
            "INSERT INTO items (title, profile_id) VALUES ('hello', 1)",
            [],
        )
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
    fn upgrading_keeps_existing_items() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(MIGRATIONS[0]).unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
        conn.execute_batch(
            "INSERT INTO items (title, notes, show_on, waiting, waiting_on)
             VALUES ('one', 'a\nb', '2026-12-30', 1, 'a reply'), ('two', '', NULL, 0, NULL);",
        )
        .unwrap();
        let rows = |conn: &Connection| -> Vec<String> {
            let sql = "SELECT id || title || notes || ifnull(show_on, '-') || waiting
                || ifnull(waiting_on, '-') || created_at || updated_at FROM items ORDER BY id";
            let mut stmt = conn.prepare(sql).unwrap();
            let rows = stmt.query_map([], |r| r.get(0)).unwrap();
            rows.collect::<rusqlite::Result<_>>().unwrap()
        };
        let before = rows(&conn);
        migrate(&mut conn).unwrap();
        assert_eq!(rows(&conn), before);
        assert_eq!(before.len(), 2);
        assert_eq!(schema_version(&conn).unwrap(), MIGRATIONS.len() as i64);
    }

    #[test]
    fn items_finished_before_not_planned_existed_count_as_completed() {
        let mut conn = Connection::open_in_memory().unwrap();
        for sql in &MIGRATIONS[..3] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 3).unwrap();
        conn.execute_batch(
            "INSERT INTO items (title, status, completed_at, updated_at)
             VALUES ('done', 'done', 'then', 'then'), ('open', 'open', NULL, 'then');",
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        let mut stmt = conn
            .prepare("SELECT title, closed_as, completed_at, updated_at FROM items ORDER BY id")
            .unwrap();
        let rows: Vec<(String, Option<String>, Option<String>, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let then = || "then".to_string();
        assert_eq!(
            rows,
            [
                (
                    "done".into(),
                    Some("completed".into()),
                    Some(then()),
                    then()
                ),
                ("open".into(), None, None, then())
            ]
        );
    }

    #[test]
    fn existing_items_are_in_no_list() {
        let mut conn = Connection::open_in_memory().unwrap();
        for sql in &MIGRATIONS[..4] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 4).unwrap();
        conn.execute_batch(
            "INSERT INTO items (title, notes, show_on, due_on, position, updated_at)
             VALUES ('one', 'a\nb', '2026-12-30', '2027-01-02', 3, 'then')",
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        let row: (String, Option<i64>) = conn
            .query_row(
                "SELECT title || notes || show_on || due_on || position || updated_at, list_id
                 FROM items",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(row, ("onea\nb2026-12-302027-01-023then".into(), None));
    }

    #[test]
    fn pr_tracking_starts_off_and_leaves_items_alone() {
        let mut conn = Connection::open_in_memory().unwrap();
        for sql in &MIGRATIONS[..5] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 5).unwrap();
        conn.execute_batch(
            "INSERT INTO lists (name, position) VALUES ('Ideas', 1);
             INSERT INTO items (title, notes, show_on, position, list_id, updated_at)
             VALUES ('one', 'a\nb', '2026-12-30', 3, 1, 'then');
             UPDATE sidebar_views SET name = 'On hold', shown = 0 WHERE view = 'waiting';",
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        let row: (String, Option<String>, Option<String>) = conn
            .query_row(
                "SELECT title || notes || show_on || position || list_id || updated_at, pr_state, pr_link
                 FROM items",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(row, ("onea\nb2026-12-3031then".into(), None, None));
        let kept: String = conn
            .query_row(
                "SELECT name || shown || position || (SELECT enabled FROM extras)
                 FROM sidebar_views WHERE view = 'waiting'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(kept, "On hold010");
    }

    #[test]
    fn everything_from_before_profiles_goes_into_the_first_one() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        for sql in &MIGRATIONS[..6] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 6).unwrap();
        conn.execute_batch(
            "INSERT INTO lists (name, shown, position) VALUES ('Ideas', 1, 2), ('Hidden', 0, 1);
             INSERT INTO items (title, notes, kind, status, closed_as, show_on, alarm_time, due_on,
                                position, waiting, waiting_on, later, list_id, pr_state, pr_link,
                                updated_at, completed_at)
             VALUES ('all', 'a\nb', 'task', 'open', NULL, '2026-12-30', '15:00', '2027-01-02', 3,
                     1, 'a reply', 0, 2, 'open', 'example.com', 'then', 'then'),
                    ('done', '', 'task', 'done', 'notPlanned', NULL, NULL, NULL, NULL, 0, NULL, 0,
                     NULL, NULL, NULL, 'then', 'then'),
                    ('note', 'x', 'note', 'open', NULL, NULL, NULL, NULL, NULL, 0, NULL, 1,
                     NULL, NULL, NULL, 'then', NULL);
             UPDATE sidebar_views SET name = 'On hold', shown = 0, position = 9 WHERE view = 'waiting';
             UPDATE extras SET enabled = 1;",
        )
        .unwrap();
        // Every value of every row, with the columns there were.
        let dump = |conn: &Connection, table: &str, columns: &str| -> Vec<String> {
            let quoted: Vec<_> = columns.split(", ").map(|c| format!("quote({c})")).collect();
            let sql = format!(
                "SELECT {} FROM {table} ORDER BY 1",
                quoted.join(" || '|' || ")
            );
            let mut stmt = conn.prepare(&sql).unwrap();
            let rows = stmt.query_map([], |r| r.get(0)).unwrap();
            rows.collect::<rusqlite::Result<_>>().unwrap()
        };
        let tables: Vec<(&str, String)> = ["items", "lists", "sidebar_views", "extras"]
            .into_iter()
            .map(|table| {
                let stmt = conn.prepare(&format!("SELECT * FROM {table}")).unwrap();
                (table, stmt.column_names().collect::<Vec<_>>().join(", "))
            })
            .collect();
        let all = |conn: &Connection| -> Vec<Vec<String>> {
            tables.iter().map(|(t, c)| dump(conn, t, c)).collect()
        };
        let before = all(&conn);
        assert_eq!(
            before.iter().map(Vec::len).collect::<Vec<_>>(),
            [3, 2, 5, 1]
        );

        migrate(&mut conn).unwrap();
        assert_eq!(all(&conn), before);
        for (table, _) in &tables {
            assert!(
                dump(&conn, table, "profile_id").iter().all(|id| id == "1"),
                "{table}"
            );
        }
        assert_eq!(
            dump(&conn, "profiles", "id, name, color"),
            ["1|'Work'|'pink'"]
        );
        let broken: i64 = conn
            .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(broken, 0);
        // Nothing can be saved where no profile would show it.
        assert!(
            conn.execute("INSERT INTO items (title) VALUES ('lost')", [])
                .is_err()
        );
    }

    #[test]
    fn backs_up_an_existing_database_once_before_migrating() {
        let folder = std::env::temp_dir().join(format!("jot-backup-test-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("jot.db");
        let backup = folder.join("jot-backup-v2.db");
        let old = Connection::open(&path).unwrap();
        old.pragma_update(None, "journal_mode", "WAL").unwrap();
        old.execute_batch(MIGRATIONS[0]).unwrap();
        old.execute_batch(MIGRATIONS[1]).unwrap();
        old.pragma_update(None, "user_version", 2).unwrap();
        old.execute("INSERT INTO items (id, title) VALUES (7, 'kept')", [])
            .unwrap();

        // The old connection stays open, so its changes are still in the log.
        let conn = open(&path).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), MIGRATIONS.len() as i64);
        let copy = Connection::open(&backup).unwrap();
        assert_eq!(schema_version(&copy).unwrap(), 2);
        for db in [&conn, &copy] {
            let row: (i64, String) = db
                .query_row("SELECT id, title FROM items", [], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .unwrap();
            assert_eq!(row, (7, "kept".into()));
        }

        drop(copy);
        fs::remove_file(&backup).unwrap();
        open(&path).unwrap();
        assert!(!backup.exists());
        open(&folder.join("new.db")).unwrap();
        assert!(!folder.join("new-backup-v0.db").exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn refuses_a_newer_schema() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", 999).unwrap();
        assert!(migrate(&mut conn).is_err());
    }
}
