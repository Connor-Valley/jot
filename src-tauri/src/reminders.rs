//! The morning digest and exact-time alarms.

use std::{fs, path::Path, path::PathBuf, thread, time::Duration};

use rusqlite::{Connection, params};
use serde::Serialize;
use tauri::{App, AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::{
    capture,
    db::Db,
    items::{self, Result},
    tray,
};

/// Local time, HH:MM. Making it configurable comes with the settings screen.
const DIGEST_TIME: &str = "09:00";
/// Alarm notifications use their item's id, which starts at 1.
const DIGEST_ID: i32 = 0;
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
}

#[derive(Debug, Default, PartialEq)]
struct Due {
    digest: bool,
    alarms: Vec<Alarm>,
}

/// Sends the main window to Today, with an item to select or a message to show.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ShowToday {
    item_id: Option<i64>,
    notice: Option<String>,
}

pub fn setup(app: &App) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    app.notification().on_action(move |action| {
        let id = action.notification().map_or(DIGEST_ID, |n| n.id());
        open(&handle, id);
    })?;

    let file = app.path().app_data_dir()?.join(LAST_CHECK_FILE);
    let handle = app.handle().clone();
    thread::spawn(move || {
        loop {
            if let Err(e) = check(&handle, &file) {
                eprintln!("couldn't check reminders: {e}");
            }
            thread::sleep(Duration::from_secs(20));
        }
    });
    Ok(())
}

/// Shows the digest right away, whatever the time. macOS doesn't say whether a
/// notification appeared, so Jot also opens with the digest and what to check.
pub fn show_digest(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        let notice = match today_count(&app) {
            Ok(count) => {
                let text = digest_text(count);
                notify(&app, DIGEST_ID, "Jot", &text);
                if cfg!(debug_assertions) {
                    format!("{text} This is the dev version, which doesn't send notifications.")
                } else {
                    // macOS hides notifications from the app in front, so give this one time.
                    thread::sleep(Duration::from_secs(5));
                    format!(
                        "{text} If you didn't see a notification, click the clock in the menu \
                         bar. A Focus such as Do Not Disturb holds it there. If it isn't \
                         there either, allow Jot in System Settings > Notifications."
                    )
                }
            }
            Err(e) => format!("Couldn't show the digest: {e}"),
        };
        show_today(&app, None, Some(notice));
    });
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

    if due.digest {
        let count = today_count(app)?;
        if count > 0 {
            notify(app, DIGEST_ID, "Jot", &digest_text(count));
        }
    }
    for alarm in due.alarms {
        notify(app, alarm.id as i32, &alarm.title, "Alarm");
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

/// What came due after `last`, up to and including `now`.
fn due_between(conn: &Connection, last: &str, now: &str) -> Result<Due> {
    let digest_at = format!("{}T{DIGEST_TIME}", &now[..10]);
    let mut stmt = conn
        .prepare(
            "SELECT id, title FROM items
             WHERE status = 'open'
               AND show_on || 'T' || alarm_time > ?1
               AND show_on || 'T' || alarm_time <= ?2
             ORDER BY show_on, alarm_time, id",
        )
        .map_err(|e| e.to_string())?;
    let alarms = stmt
        .query_map(params![last, now], |row| {
            Ok(Alarm {
                id: row.get(0)?,
                title: row.get(1)?,
            })
        })
        .and_then(|rows| rows.collect())
        .map_err(|e| e.to_string())?;
    Ok(Due {
        digest: last < digest_at.as_str() && digest_at.as_str() <= now,
        alarms,
    })
}

fn today_count(app: &AppHandle) -> Result<i64> {
    let db = app.state::<Db>();
    let conn = db.lock().map_err(|e| e.to_string())?;
    Ok(items::counts(&conn)?.today)
}

fn digest_text(count: i64) -> String {
    match count {
        0 => "You have nothing today.".into(),
        1 => "You have 1 thing today.".into(),
        n => format!("You have {n} things today."),
    }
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

/// Opens Today, with the alarm's item selected if there is one.
fn open(app: &AppHandle, id: i32) {
    show_today(app, (id != DIGEST_ID).then_some(i64::from(id)), None);
}

fn show_today(app: &AppHandle, item_id: Option<i64>, notice: Option<String>) {
    capture::report(tray::show_main(app));
    capture::report(app.emit_to("main", "show-today", ShowToday { item_id, notice }));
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
            "INSERT INTO items (title, show_on, alarm_time, status) VALUES
                ('due', '2026-12-30', '15:00', 'open'),
                ('done', '2026-12-30', '15:00', 'done'),
                ('tomorrow', '2026-12-31', '15:00', 'open'),
                ('no alarm', '2026-12-30', NULL, 'open'),
                ('no date', NULL, '15:00', 'open');",
        )
        .unwrap();
        let titles = |last, now| -> Vec<String> {
            let due = due_between(&conn, last, now).unwrap();
            due.alarms.into_iter().map(|a| a.title).collect()
        };
        assert!(titles("2026-12-30T14:58", "2026-12-30T14:59").is_empty());
        assert_eq!(titles("2026-12-30T14:59", "2026-12-30T15:00"), ["due"]);
        assert!(titles("2026-12-30T15:00", "2026-12-30T15:01").is_empty());
        assert_eq!(
            titles("2026-12-30T12:00", "2027-01-02T08:00"),
            ["due", "tomorrow"]
        );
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
