//! The morning digest and exact-time alarms.

use std::{fs, path::Path, path::PathBuf, thread, time::Duration};

use rusqlite::{Connection, params};
use tauri::{App, AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::{
    capture,
    db::Db,
    items::{self, Result},
    profiles::{self, OPEN},
    tray,
};

/// Local time, HH:MM. Making it configurable comes with the settings screen.
const DIGEST_TIME: &str = "09:00";
/// When reminders were last checked, so anything missed while Jot was closed or
/// the Mac was asleep is shown once, late.
const LAST_CHECK_FILE: &str = if cfg!(debug_assertions) {
    "last-check-dev"
} else {
    "last-check"
};

#[derive(Debug, PartialEq)]
struct Alarm {
    id: i64,
    title: String,
    /// Its profile's name, if that isn't the open one.
    elsewhere: Option<String>,
}

impl Alarm {
    fn label(self) -> String {
        match self.elsewhere {
            Some(profile) => format!("{} (in {profile})", self.title),
            None => self.title,
        }
    }
}

#[derive(Debug, Default, PartialEq)]
struct Due {
    digest: bool,
    alarms: Vec<Alarm>,
}

pub fn setup(app: &App) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    app.notification().on_action(move |action| {
        // An alarm's notification has its item's id.
        let id = action.notification().map(|n| n.id());
        capture::report(tray::show_main(&handle));
        capture::report(handle.emit_to("main", "alarm-clicked", id));
    })?;

    let file = app.path().app_data_dir()?.join(LAST_CHECK_FILE);
    let handle = app.handle().clone();
    thread::spawn(move || {
        // Lets the main window load, so it hears about anything missed.
        thread::sleep(Duration::from_secs(3));
        loop {
            if let Err(e) = check(&handle, &file) {
                eprintln!("couldn't check reminders: {e}");
            }
            thread::sleep(Duration::from_secs(20));
        }
    });
    Ok(())
}

/// Opens Jot on the digest from anywhere. An open capture box is put away with its draft.
pub fn show_digest(app: &AppHandle) {
    capture::report(capture::put_away(app));
    open_digest(app);
}

fn check(app: &AppHandle, file: &PathBuf) -> Result<()> {
    let (due, now) = {
        let db = app.state::<Db>();
        let conn = db.lock().map_err(|e| e.to_string())?;
        let now = local_now(&conn)?;
        let last = last_check(&conn, file, &now)?;
        if last.as_deref() == Some(now.as_str()) {
            return Ok(());
        }
        // Without a last check there is nothing to catch up on.
        let due = match last {
            Some(last) => due_between(&conn, &last, &now)?,
            None => Due::default(),
        };
        (due, now)
    };
    // Saved first, so a failure can't repeat the same reminders every few seconds.
    fs::write(file, now).map_err(|e| e.to_string())?;

    for alarm in &due.alarms {
        let body = match &alarm.elsewhere {
            Some(profile) => format!("Alarm in {profile}"),
            None => "Alarm".into(),
        };
        notify(app, alarm.id as i32, &alarm.title, &body);
    }
    if due.digest && anything_today(app)? {
        let app = app.clone();
        thread::spawn(move || {
            // Never interrupts a capture in progress.
            while matches!(capture::is_open(&app), Ok(true)) {
                thread::sleep(Duration::from_secs(1));
            }
            open_digest(&app);
        });
    }
    if !due.alarms.is_empty() {
        // macOS hides notifications from the app in front, so Jot shows alarms itself too.
        let titles: Vec<_> = due.alarms.into_iter().map(Alarm::label).collect();
        capture::report(app.emit_to("main", "alarms-rang", titles));
    }
    Ok(())
}

/// The current local minute, as YYYY-MM-DDTHH:MM. Values compare as text.
fn local_now(conn: &Connection) -> Result<String> {
    conn.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M', 'now', 'localtime')",
        [],
        |row| row.get(0),
    )
    .map_err(|e| e.to_string())
}

/// A missing or damaged file counts as no last check. So does one over a day
/// ahead, which means the clock was wrong and would otherwise mute reminders.
fn last_check(conn: &Connection, file: &Path, now: &str) -> Result<Option<String>> {
    let Ok(last) = fs::read_to_string(file) else {
        return Ok(None);
    };
    let usable: bool = conn
        .query_row(
            "SELECT ifnull(strftime('%Y-%m-%dT%H:%M', ?1) = ?1
                AND ?1 <= strftime('%Y-%m-%dT%H:%M', ?2, '+1 day'), 0)",
            [last.as_str(), now],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    Ok(usable.then_some(last))
}

/// What came due after `last`, up to and including `now`, in every profile.
fn due_between(conn: &Connection, last: &str, now: &str) -> Result<Due> {
    let digest_at = format!("{}T{DIGEST_TIME}", &now[..10]);
    let mut stmt = conn
        .prepare(&format!(
            "SELECT id, title,
                    (SELECT name FROM profiles
                     WHERE profiles.id = items.profile_id AND profiles.id <> {OPEN})
             FROM items
             WHERE {}
               AND show_on || 'T' || alarm_time > ?1
               AND show_on || 'T' || alarm_time <= ?2
             ORDER BY show_on, alarm_time, id",
            items::live()
        ))
        .map_err(|e| e.to_string())?;
    let alarms = stmt
        .query_map(params![last, now], |row| {
            Ok(Alarm {
                id: row.get(0)?,
                title: row.get(1)?,
                elsewhere: row.get(2)?,
            })
        })
        .and_then(|rows| rows.collect())
        .map_err(|e| e.to_string())?;
    Ok(Due {
        digest: last < digest_at.as_str() && digest_at.as_str() <= now,
        alarms,
    })
}

/// The digest also says how many items the other profiles have, so any of them will do.
fn anything_today(app: &AppHandle) -> Result<bool> {
    let db = app.state::<Db>();
    let conn = db.lock().map_err(|e| e.to_string())?;
    Ok(profiles::all(&conn)?.iter().any(|p| p.today > 0))
}

fn notify(app: &AppHandle, id: i32, title: &str, body: &str) {
    // In dev the plugin sends as Terminal, which could make macOS ask for permission.
    if cfg!(debug_assertions) {
        return println!("notification {id}: {title}: {body}");
    }
    let shown = app
        .notification()
        .builder()
        .id(id)
        .title(title)
        .body(body)
        .show();
    if let Err(e) = shown {
        eprintln!("couldn't show a notification: {e}");
    }
}

fn open_digest(app: &AppHandle) {
    capture::report(tray::show_main(app));
    capture::report(app.emit_to("main", "show-digest", ()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        crate::db::open(Path::new(":memory:")).unwrap()
    }

    fn digest(last: &str, now: &str) -> bool {
        due_between(&db(), last, now).unwrap().digest
    }

    #[test]
    fn digest_comes_once_each_morning() {
        assert!(!digest("2026-12-30T08:58", "2026-12-30T08:59"));
        assert!(digest("2026-12-30T08:59", "2026-12-30T09:00"));
        assert!(!digest("2026-12-30T09:00", "2026-12-30T09:01"));
    }

    #[test]
    fn a_missed_digest_comes_late_but_not_from_another_day() {
        assert!(digest("2026-12-29T18:00", "2026-12-30T10:15"));
        assert!(!digest("2026-12-28T08:00", "2026-12-30T08:00"));
        // Flying west repeats the hour, but not the digest.
        assert!(!digest("2026-12-30T10:00", "2026-12-30T09:00"));
    }

    #[test]
    fn alarms_come_once_for_open_items() {
        let conn = db();
        conn.execute_batch(
            "INSERT INTO items (title, show_on, alarm_time, status, profile_id) VALUES
                ('due', '2026-12-30', '15:00', 'open', 1),
                ('done', '2026-12-30', '15:00', 'done', 1),
                ('tomorrow', '2026-12-31', '15:00', 'open', 1),
                ('no alarm', '2026-12-30', NULL, 'open', 1),
                ('no date', NULL, '15:00', 'open', 1);",
        )
        .unwrap();
        let titles = |last, now| -> Vec<String> {
            let due = due_between(&conn, last, now).unwrap();
            due.alarms.into_iter().map(|a| a.title).collect()
        };
        conn.execute_batch(
            "UPDATE extras SET enabled = 1;
             INSERT INTO items (title, show_on, alarm_time, pr_state, profile_id)
                 VALUES ('in review', '2026-12-30', '15:00', 'open', 1);",
        )
        .unwrap();
        assert!(titles("2026-12-30T14:58", "2026-12-30T14:59").is_empty());
        assert_eq!(titles("2026-12-30T14:59", "2026-12-30T15:00"), ["due"]);
        assert!(titles("2026-12-30T15:00", "2026-12-30T15:01").is_empty());
        assert_eq!(
            titles("2026-12-30T12:00", "2027-01-02T08:00"),
            ["due", "tomorrow"]
        );
    }

    #[test]
    fn alarms_ring_in_every_profile() {
        let conn = db();
        let personal = profiles::create(&conn, "Personal").unwrap();
        // PR tracking is only on in the other one, so this isn't in review.
        conn.execute(
            "INSERT INTO items (title, show_on, alarm_time, pr_state, profile_id)
             VALUES ('dentist', '2026-12-30', '15:00', 'open', ?1)",
            [personal],
        )
        .unwrap();
        crate::sidebar::set_pr_tracking(&conn, true).unwrap();
        let label = || {
            let due = due_between(&conn, "2026-12-30T14:59", "2026-12-30T15:00").unwrap();
            due.alarms.into_iter().map(Alarm::label).collect::<Vec<_>>()
        };
        assert_eq!(label(), ["dentist (in Personal)"]);
        profiles::open(&conn, personal).unwrap();
        assert_eq!(label(), ["dentist"]);
    }

    #[test]
    fn ignores_an_unusable_last_check() {
        let conn = db();
        let file = std::env::temp_dir().join(format!("jot-last-check-{}", std::process::id()));
        let now = "2026-12-30T09:00";
        let read = |text: &str| {
            fs::write(&file, text).unwrap();
            last_check(&conn, &file, now).unwrap()
        };
        assert_eq!(read("2026-12-29T18:00"), Some("2026-12-29T18:00".into()));
        assert_eq!(read("2026-12-30T12:00"), Some("2026-12-30T12:00".into()));
        for bad in ["", "2026-12-", "2027-06-01T09:00"] {
            assert_eq!(read(bad), None, "{bad}");
        }
        fs::remove_file(&file).unwrap();
        assert_eq!(last_check(&conn, &file, now).unwrap(), None);
    }
}
