use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};

/// Today's local calendar date, as stored in `show_on`.
const TODAY: &str = "date('now', 'localtime')";
const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

pub type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    id: i64,
    title: String,
    notes: String,
    kind: String,
    status: String,
    show_on: Option<String>,
    alarm_time: Option<String>,
    overdue: bool,
    waiting: bool,
    waiting_on: Option<String>,
    later: bool,
    created_at: String,
    updated_at: String,
    completed_at: Option<String>,
}

/// Everything the editor can change. Completing goes through `set_done`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemEdit {
    title: String,
    notes: String,
    kind: String,
    show_on: Option<String>,
    alarm_time: Option<String>,
    waiting: bool,
    waiting_on: Option<String>,
    later: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    Digest,
    Inbox,
    Today,
    Upcoming,
    Waiting,
    Later,
    Notes,
    Done,
}

/// The days quick capture can pick.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Day {
    Today,
    Tomorrow,
}

impl Day {
    /// A modifier for SQLite's `date()`.
    fn offset(self) -> &'static str {
        match self {
            Day::Today => "+0 days",
            Day::Tomorrow => "+1 day",
        }
    }
}

/// What the scheduling shortcuts can do to an item.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reschedule {
    Today,
    Tomorrow,
    Later,
    ToggleWaiting,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct ViewCounts {
    inbox: i64,
    pub today: i64,
    upcoming: i64,
    waiting: i64,
    later: i64,
    notes: i64,
    done: i64,
}

impl View {
    fn filter(self) -> String {
        match self {
            View::Digest => {
                format!("status = 'open' AND (ifnull(show_on <= {TODAY}, 0) OR waiting)")
            }
            // Notes can't be completed, so they'd never leave the inbox.
            View::Inbox => "status = 'open' AND kind = 'task' AND show_on IS NULL \
                 AND NOT waiting AND NOT later"
                .into(),
            View::Today => format!("status = 'open' AND show_on <= {TODAY}"),
            View::Upcoming => format!("status = 'open' AND show_on > {TODAY}"),
            View::Waiting => "status = 'open' AND waiting".into(),
            View::Later => "status = 'open' AND later".into(),
            View::Notes => "kind = 'note'".into(),
            View::Done => "status = 'done'".into(),
        }
    }

    fn order(self) -> &'static str {
        match self {
            // Overdue, then today, then whatever else is waiting.
            View::Digest => {
                "CASE WHEN overdue THEN 0 WHEN show_on <= date('now', 'localtime') THEN 1 ELSE 2 END,
                 ifnull(show_on, '9999'), id"
            }
            View::Today | View::Upcoming => "show_on, id",
            View::Done => "completed_at DESC, id DESC",
            _ => "id DESC",
        }
    }
}

fn err(e: rusqlite::Error) -> String {
    match e {
        rusqlite::Error::QueryReturnedNoRows => "That item no longer exists.".into(),
        e => e.to_string(),
    }
}

fn select() -> String {
    format!(
        "SELECT id, title, notes, kind, status, show_on, alarm_time, waiting, waiting_on, later,
                created_at, updated_at, completed_at,
                status = 'open' AND ifnull(show_on < {TODAY}, 0) AS overdue
         FROM items"
    )
}

fn from_row(row: &Row) -> rusqlite::Result<Item> {
    Ok(Item {
        id: row.get("id")?,
        title: row.get("title")?,
        notes: row.get("notes")?,
        kind: row.get("kind")?,
        status: row.get("status")?,
        show_on: row.get("show_on")?,
        alarm_time: row.get("alarm_time")?,
        overdue: row.get("overdue")?,
        waiting: row.get("waiting")?,
        waiting_on: row.get("waiting_on")?,
        later: row.get("later")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        completed_at: row.get("completed_at")?,
    })
}

fn get(conn: &Connection, id: i64) -> Result<Item> {
    conn.query_row(&format!("{} WHERE id = ?1", select()), [id], from_row)
        .map_err(err)
}

fn clean_title(title: &str) -> Result<&str> {
    match title.trim() {
        "" => Err("An item needs a title.".into()),
        title => Ok(title),
    }
}

pub fn list(conn: &Connection, view: View) -> Result<Vec<Item>> {
    let sql = format!(
        "{} WHERE {} ORDER BY {}",
        select(),
        view.filter(),
        view.order()
    );
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    stmt.query_map([], from_row)
        .and_then(|rows| rows.collect())
        .map_err(err)
}

pub fn counts(conn: &Connection) -> Result<ViewCounts> {
    let count = |view: View| {
        let sql = format!("SELECT count(*) FROM items WHERE {}", view.filter());
        conn.query_row(&sql, [], |row| row.get(0)).map_err(err)
    };
    Ok(ViewCounts {
        inbox: count(View::Inbox)?,
        today: count(View::Today)?,
        upcoming: count(View::Upcoming)?,
        waiting: count(View::Waiting)?,
        later: count(View::Later)?,
        notes: count(View::Notes)?,
        done: count(View::Done)?,
    })
}

/// Creates an item that belongs in `view`, so it shows up where it was typed.
pub fn create(conn: &Connection, title: &str, view: View) -> Result<Item> {
    let title = clean_title(title)?;
    let kind = if view == View::Notes { "note" } else { "task" };
    let day = match view {
        View::Today => Some(Day::Today),
        View::Upcoming => Some(Day::Tomorrow),
        _ => None,
    };
    // date() with a NULL modifier is NULL, which is what an undated item needs.
    conn.execute(
        "INSERT INTO items (title, kind, show_on, waiting, later)
         VALUES (?1, ?2, date('now', 'localtime', ?3), ?4, ?5)",
        params![
            title,
            kind,
            day.map(Day::offset),
            view == View::Waiting,
            view == View::Later
        ],
    )
    .map_err(err)?;
    get(conn, conn.last_insert_rowid())
}

/// Creates a task from quick capture. Without a day it lands in the inbox.
pub fn capture(conn: &Connection, title: &str, notes: &str, day: Option<Day>) -> Result<Item> {
    let title = clean_title(title)?;
    let notes = if notes.trim().is_empty() { "" } else { notes };
    conn.execute(
        "INSERT INTO items (title, notes, show_on)
         VALUES (?1, ?2, date('now', 'localtime', ?3))",
        params![title, notes, day.map(Day::offset)],
    )
    .map_err(err)?;
    get(conn, conn.last_insert_rowid())
}

pub fn update(conn: &Connection, id: i64, edit: ItemEdit) -> Result<Item> {
    let title = clean_title(&edit.title)?;
    let old = get(conn, id)?;

    let mut show_on = edit.show_on.filter(|d| !d.is_empty());
    let mut later = edit.later;
    if let Some(date) = &show_on {
        let valid: bool = conn
            .query_row("SELECT ifnull(date(?1) = ?1, 0)", [date], |row| row.get(0))
            .map_err(err)?;
        if !valid {
            return Err(format!("{date} isn't a valid date."));
        }
    }
    // An item is either scheduled or put off, so the newer choice wins.
    if later && !old.later {
        show_on = None;
    } else if show_on.is_some() {
        later = false;
    }

    // An alarm rings on the item's day, so it needs one.
    let alarm_time = edit
        .alarm_time
        .filter(|t| !t.is_empty() && show_on.is_some());
    if let Some(time) = &alarm_time {
        let valid: bool = conn
            .query_row(
                "SELECT ifnull(strftime('%H:%M', ?1) = ?1, 0)",
                [time],
                |r| r.get(0),
            )
            .map_err(err)?;
        if !valid {
            return Err(format!("{time} isn't a valid time."));
        }
    }

    // Notes have no done state.
    let reopen = edit.kind == "note";
    conn.execute(
        &format!(
            "UPDATE items SET title = ?2, notes = ?3, kind = ?4, show_on = ?5, waiting = ?6,
                    waiting_on = ?7, later = ?8, alarm_time = ?10,
                    status = CASE WHEN ?9 THEN 'open' ELSE status END,
                    completed_at = CASE WHEN ?9 THEN NULL ELSE completed_at END,
                    updated_at = {NOW}
             WHERE id = ?1"
        ),
        params![
            id,
            title,
            edit.notes,
            edit.kind,
            show_on,
            edit.waiting,
            edit.waiting_on.filter(|w| !w.trim().is_empty()),
            later,
            reopen,
            alarm_time
        ],
    )
    .map_err(err)?;
    get(conn, id)
}

pub fn reschedule(conn: &Connection, id: i64, change: Reschedule) -> Result<Item> {
    let set = match change {
        Reschedule::Today => format!("show_on = {TODAY}, later = 0"),
        Reschedule::Tomorrow => "show_on = date('now', 'localtime', '+1 day'), later = 0".into(),
        Reschedule::Later => "show_on = NULL, alarm_time = NULL, later = 1".into(),
        Reschedule::ToggleWaiting => "waiting = NOT waiting".into(),
    };
    conn.execute(
        &format!("UPDATE items SET {set}, updated_at = {NOW} WHERE id = ?1"),
        [id],
    )
    .map_err(err)?;
    get(conn, id)
}

pub fn set_done(conn: &Connection, id: i64, done: bool) -> Result<Item> {
    if get(conn, id)?.kind == "note" {
        return Err("Notes can't be completed.".into());
    }
    conn.execute(
        &format!(
            "UPDATE items SET status = CASE WHEN ?2 THEN 'done' ELSE 'open' END,
                    completed_at = CASE WHEN ?2 THEN {NOW} END,
                    updated_at = {NOW}
             WHERE id = ?1"
        ),
        params![id, done],
    )
    .map_err(err)?;
    get(conn, id)
}

pub fn delete(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM items WHERE id = ?1", [id])
        .map(|_| ())
        .map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn db() -> Connection {
        crate::db::open(Path::new(":memory:")).unwrap()
    }

    fn day(conn: &Connection, offset: &str) -> String {
        conn.query_row("SELECT date('now', 'localtime', ?1)", [offset], |r| {
            r.get(0)
        })
        .unwrap()
    }

    fn edit(item: &Item) -> ItemEdit {
        ItemEdit {
            title: item.title.clone(),
            notes: item.notes.clone(),
            kind: item.kind.clone(),
            show_on: item.show_on.clone(),
            alarm_time: item.alarm_time.clone(),
            waiting: item.waiting,
            waiting_on: item.waiting_on.clone(),
            later: item.later,
        }
    }

    fn titles(conn: &Connection, view: View) -> Vec<String> {
        list(conn, view)
            .unwrap()
            .into_iter()
            .map(|i| i.title)
            .collect()
    }

    #[test]
    fn new_items_land_in_the_view_they_were_typed_in() {
        let conn = db();
        for view in [
            View::Inbox,
            View::Today,
            View::Upcoming,
            View::Waiting,
            View::Later,
            View::Notes,
        ] {
            create(&conn, &format!(" {view:?} "), view).unwrap();
        }
        for view in [
            View::Inbox,
            View::Today,
            View::Upcoming,
            View::Waiting,
            View::Later,
            View::Notes,
        ] {
            assert_eq!(titles(&conn, view), [format!("{view:?}")]);
        }
        assert_eq!(
            counts(&conn).unwrap(),
            ViewCounts {
                inbox: 1,
                today: 1,
                upcoming: 1,
                waiting: 1,
                later: 1,
                notes: 1,
                done: 0
            }
        );
    }

    #[test]
    fn captures_land_on_the_chosen_day_with_notes_untouched() {
        let conn = db();
        let json = "{\n  \"a\": 1\n}\n";
        let item = capture(&conn, " inbox ", json, None).unwrap();
        assert_eq!((item.title.as_str(), item.notes.as_str()), ("inbox", json));
        assert_eq!(
            capture(&conn, "now", " \n", Some(Day::Today))
                .unwrap()
                .notes,
            ""
        );
        capture(&conn, "next", "", Some(Day::Tomorrow)).unwrap();

        assert_eq!(titles(&conn, View::Inbox), ["inbox"]);
        assert_eq!(titles(&conn, View::Today), ["now"]);
        let next = list(&conn, View::Upcoming).unwrap().remove(0);
        assert_eq!(next.show_on, Some(day(&conn, "+1 day")));
        assert!(capture(&conn, " ", "notes only", None).is_err());
    }

    #[test]
    fn overdue_items_stay_in_today_first() {
        let conn = db();
        create(&conn, "today", View::Today).unwrap();
        let late = create(&conn, "late", View::Inbox).unwrap();
        let late = update(
            &conn,
            late.id,
            ItemEdit {
                show_on: Some(day(&conn, "-3 days")),
                ..edit(&late)
            },
        )
        .unwrap();
        assert!(late.overdue);
        assert_eq!(titles(&conn, View::Today), ["late", "today"]);
        assert!(!set_done(&conn, late.id, true).unwrap().overdue);
    }

    #[test]
    fn digest_lists_overdue_then_today_then_waiting() {
        let conn = db();
        let add = |title: &str, show_on: Option<String>, waiting: bool| {
            let item = create(&conn, title, View::Inbox).unwrap();
            let edit = ItemEdit {
                show_on,
                waiting,
                ..edit(&item)
            };
            update(&conn, item.id, edit).unwrap()
        };
        add("waiting", None, true);
        add("waiting later", Some(day(&conn, "+3 days")), true);
        add("today and waiting", Some(day(&conn, "+0 days")), true);
        add("today", Some(day(&conn, "+0 days")), false);
        add("overdue", Some(day(&conn, "-1 day")), false);
        add("inbox", None, false);
        add("upcoming", Some(day(&conn, "+1 day")), false);
        let done = add("done", None, true);
        set_done(&conn, done.id, true).unwrap();

        assert_eq!(
            titles(&conn, View::Digest),
            [
                "overdue",
                "today and waiting",
                "today",
                "waiting later",
                "waiting"
            ]
        );
    }

    #[test]
    fn completing_and_reopening() {
        let conn = db();
        let item = create(&conn, "task", View::Today).unwrap();
        let done = set_done(&conn, item.id, true).unwrap();
        assert!(done.completed_at.is_some());
        assert_eq!(titles(&conn, View::Done), ["task"]);
        assert!(titles(&conn, View::Today).is_empty());

        assert!(
            set_done(&conn, item.id, false)
                .unwrap()
                .completed_at
                .is_none()
        );
        assert_eq!(titles(&conn, View::Today), ["task"]);
    }

    #[test]
    fn a_done_task_turned_into_a_note_reopens() {
        let conn = db();
        let item = create(&conn, "x", View::Inbox).unwrap();
        let item = set_done(&conn, item.id, true).unwrap();
        let note = update(
            &conn,
            item.id,
            ItemEdit {
                kind: "note".into(),
                ..edit(&item)
            },
        )
        .unwrap();
        assert_eq!(note.status, "open");
        assert!(titles(&conn, View::Done).is_empty());
        assert!(set_done(&conn, note.id, true).is_err());
    }

    #[test]
    fn a_date_and_later_replace_each_other() {
        let conn = db();
        let item = create(&conn, "x", View::Today).unwrap();
        let item = update(
            &conn,
            item.id,
            ItemEdit {
                later: true,
                ..edit(&item)
            },
        )
        .unwrap();
        assert!(item.later && item.show_on.is_none());

        let date = day(&conn, "+2 days");
        let item = update(
            &conn,
            item.id,
            ItemEdit {
                show_on: Some(date.clone()),
                ..edit(&item)
            },
        )
        .unwrap();
        assert!(!item.later);
        assert_eq!(item.show_on, Some(date));
    }

    #[test]
    fn rescheduling_changes_only_the_schedule() {
        let conn = db();
        let id = capture(&conn, "x", "notes", None).unwrap().id;
        let to = |change| reschedule(&conn, id, change).unwrap();

        assert_eq!(to(Reschedule::Today).show_on, Some(day(&conn, "+0 days")));
        let later = to(Reschedule::Later);
        assert!(later.later && later.show_on.is_none());
        let tomorrow = to(Reschedule::Tomorrow);
        assert!(!tomorrow.later);
        assert_eq!(tomorrow.show_on, Some(day(&conn, "+1 day")));

        let waiting = to(Reschedule::ToggleWaiting);
        assert!(waiting.waiting);
        assert_eq!(waiting.show_on, tomorrow.show_on);
        assert!(!to(Reschedule::ToggleWaiting).waiting);
        assert_eq!((waiting.title, waiting.notes), ("x".into(), "notes".into()));
        assert!(reschedule(&conn, id + 1, Reschedule::Today).is_err());
    }

    #[test]
    fn an_alarm_follows_the_date_and_goes_when_it_does() {
        let conn = db();
        let item = create(&conn, "x", View::Today).unwrap();
        let with_alarm = |item: &Item, time: &str| ItemEdit {
            alarm_time: Some(time.into()),
            ..edit(item)
        };
        for bad in ["9:00", "25:00", "soon"] {
            assert!(update(&conn, item.id, with_alarm(&item, bad)).is_err());
        }
        let item = update(&conn, item.id, with_alarm(&item, "15:00")).unwrap();
        let item = reschedule(&conn, item.id, Reschedule::Tomorrow).unwrap();
        assert_eq!(item.alarm_time.as_deref(), Some("15:00"));
        let undated = ItemEdit {
            show_on: None,
            ..edit(&item)
        };
        assert_eq!(update(&conn, item.id, undated).unwrap().alarm_time, None);
    }

    #[test]
    fn rejects_bad_input_and_missing_items() {
        let conn = db();
        assert!(create(&conn, "  ", View::Inbox).is_err());
        let item = create(&conn, "x", View::Inbox).unwrap();
        for date in ["tomorrow", "2026-02-31", "2026-1-5"] {
            let bad = ItemEdit {
                show_on: Some(date.into()),
                ..edit(&item)
            };
            assert!(update(&conn, item.id, bad).is_err(), "{date}");
        }
        delete(&conn, item.id).unwrap();
        assert!(update(&conn, item.id, edit(&item)).is_err());
        assert!(set_done(&conn, item.id, true).is_err());
    }
}
