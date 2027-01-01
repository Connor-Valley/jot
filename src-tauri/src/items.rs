use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter, types::Value};
use serde::{Deserialize, Serialize};

use crate::profiles::OPEN;

/// Today's local calendar date, as stored in `show_on`.
const TODAY: &str = "date('now', 'localtime')";
/// The day an item gets onto Today: its `show_on` day, or its due date if that's sooner.
const LIST_DAY: &str = "min(ifnull(show_on, due_on), ifnull(due_on, show_on))";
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
    /// How it was finished, or nothing while it's open.
    closed_as: Option<String>,
    show_on: Option<String>,
    alarm_time: Option<String>,
    due_on: Option<String>,
    /// The day it gets onto Today, from `show_on` and `due_on`.
    list_day: Option<String>,
    /// Still to do, with a due date that has gone by.
    past_due: bool,
    waiting: bool,
    waiting_on: Option<String>,
    later: bool,
    /// One of the user's own lists.
    list_id: Option<i64>,
    profile_id: i64,
    /// Where its pull request is, if it has one.
    pr_state: Option<String>,
    pr_link: Option<String>,
    /// Its PR is open, so there's nothing to do for now.
    in_review: bool,
    created_at: String,
    updated_at: String,
    completed_at: Option<String>,
}

#[cfg(test)]
impl Item {
    pub fn id(&self) -> i64 {
        self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }
}

/// Everything the editor can change. Finishing goes through `set_closed`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemEdit {
    title: String,
    notes: String,
    kind: String,
    show_on: Option<String>,
    alarm_time: Option<String>,
    due_on: Option<String>,
    waiting: bool,
    waiting_on: Option<String>,
    later: bool,
    list_id: Option<i64>,
    pr_link: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    Digest,
    Inbox,
    Today,
    /// Only with PR tracking on.
    Review,
    Waiting,
    Later,
    Notes,
    Done,
    /// One of the user's own lists, by its id.
    List(i64),
}

/// The days quick capture can pick.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Day {
    Today,
    Tomorrow,
    Monday,
}

impl Day {
    /// The local date, in SQL.
    fn sql(self) -> &'static str {
        match self {
            Day::Today => TODAY,
            Day::Tomorrow => "date('now', 'localtime', '+1 day')",
            // The next one, so a week away on a Monday.
            Day::Monday => "date('now', 'localtime', '+1 day', 'weekday 1')",
        }
    }
}

/// The date to save for a day that may not be picked.
fn day_sql(day: Option<Day>) -> &'static str {
    day.map_or("NULL", Day::sql)
}

/// What the scheduling shortcuts can do to an item.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reschedule {
    Today,
    Tomorrow,
    Monday,
    Later,
    ToggleWaiting,
}

/// The ways to finish an item.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClosedAs {
    Completed,
    NotPlanned,
}

impl ClosedAs {
    /// As stored in `closed_as`.
    fn name(self) -> &'static str {
        match self {
            ClosedAs::Completed => "completed",
            ClosedAs::NotPlanned => "notPlanned",
        }
    }
}

/// The steps of a pull request that can be set by hand. Completing an item in review
/// is what marks it merged.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PrState {
    Open,
    ChangesRequested,
}

/// Items with an open PR. With PR tracking off in their profile, they're like any other open item.
const IN_REVIEW: &str = "(status = 'open' AND pr_state IS 'open'
    AND (SELECT enabled FROM extras
         WHERE name = 'prTracking' AND extras.profile_id = items.profile_id))";

/// Open items there's something to do for, so not the ones in review.
pub fn live() -> String {
    format!("(status = 'open' AND NOT {IN_REVIEW})")
}

/// Open items that belong on Today. Unfinished ones stay until they're handled.
pub fn on_today() -> String {
    format!("({} AND ifnull({LIST_DAY} <= {TODAY}, 0))", live())
}

/// The order of Today. Items that got there by themselves overnight have no
/// position yet, and come last.
fn today_order() -> String {
    format!("position IS NULL, position, {LIST_DAY} NULLS LAST, id")
}

impl View {
    /// What the view counts. Today also lists what was finished today.
    fn filter(self) -> String {
        let (on_today, live) = (on_today(), live());
        match self {
            View::Digest => format!("{on_today} OR {IN_REVIEW} OR ({live} AND waiting)"),
            // Notes can't be completed, so they'd never leave the inbox.
            View::Inbox => format!(
                "{live} AND kind = 'task' AND {LIST_DAY} IS NULL \
                 AND NOT waiting AND NOT later AND list_id IS NULL"
            ),
            View::Today => on_today,
            View::Review => IN_REVIEW.into(),
            View::Waiting => format!("{live} AND waiting"),
            // A due date brings an item back even if it was put off.
            View::Later => {
                format!("{live} AND (later OR {LIST_DAY} IS NOT NULL) AND NOT {on_today}")
            }
            View::Notes => "kind = 'note'".into(),
            View::Done => "status = 'done'".into(),
            View::List(id) => format!("{live} AND list_id = {id}"),
        }
    }

    fn order(self) -> String {
        match self {
            // Missed due dates, the rest of today, open PRs, then whatever else is waiting.
            View::Digest => format!(
                "CASE WHEN past_due THEN 0 WHEN {} THEN 1 WHEN in_review THEN 2 ELSE 3 END,
                 iif(in_review, completed_at, NULL) DESC, {}",
                on_today(),
                today_order()
            ),
            // `completed_at` only counts for what's crossed off.
            View::Today => format!(
                "status = 'done' OR in_review,
                 iif(status = 'done' OR in_review, completed_at, NULL) DESC, {}",
                today_order()
            ),
            // Future days first, then what has no date.
            View::Later => {
                format!("{LIST_DAY} NULLS LAST, iif({LIST_DAY} IS NULL, -id, id)")
            }
            View::Review | View::Done => "completed_at DESC, id DESC".into(),
            _ => "id DESC".into(),
        }
    }
}

pub fn err(e: rusqlite::Error) -> String {
    match e {
        rusqlite::Error::QueryReturnedNoRows => "That item no longer exists.".into(),
        rusqlite::Error::SqliteFailure(e, _)
            if e.extended_code.get() == rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY =>
        {
            "That list or profile no longer exists.".into()
        }
        e => e.to_string(),
    }
}

fn select() -> String {
    format!(
        "SELECT id, title, notes, kind, status, closed_as, show_on, alarm_time, due_on, waiting, waiting_on,
                later, list_id, profile_id, pr_state, pr_link, created_at, updated_at, completed_at,
                {LIST_DAY} AS list_day, {IN_REVIEW} AS in_review,
                {} AND ifnull(due_on < {TODAY}, 0) AS past_due
         FROM items",
        live()
    )
}

fn from_row(row: &Row) -> rusqlite::Result<Item> {
    Ok(Item {
        id: row.get("id")?,
        title: row.get("title")?,
        notes: row.get("notes")?,
        kind: row.get("kind")?,
        status: row.get("status")?,
        closed_as: row.get("closed_as")?,
        show_on: row.get("show_on")?,
        alarm_time: row.get("alarm_time")?,
        due_on: row.get("due_on")?,
        list_day: row.get("list_day")?,
        past_due: row.get("past_due")?,
        waiting: row.get("waiting")?,
        waiting_on: row.get("waiting_on")?,
        later: row.get("later")?,
        list_id: row.get("list_id")?,
        profile_id: row.get("profile_id")?,
        pr_state: row.get("pr_state")?,
        pr_link: row.get("pr_link")?,
        in_review: row.get("in_review")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        completed_at: row.get("completed_at")?,
    })
}

pub fn get(conn: &Connection, id: i64) -> Result<Item> {
    conn.query_row(&format!("{} WHERE id = ?1", select()), [id], from_row)
        .map_err(err)
}

fn clean_title(title: &str) -> Result<&str> {
    match title.trim() {
        "" => Err("An item needs a title.".into()),
        title => Ok(title),
    }
}

/// An item can only be in a list of its own profile.
fn check_list(conn: &Connection, list_id: Option<i64>, profile: i64) -> Result<()> {
    let Some(id) = list_id else {
        return Ok(());
    };
    let sql = "SELECT count(*) FROM lists WHERE id = ?1 AND profile_id = ?2";
    let found: i64 = conn
        .query_row(sql, [id, profile], |row| row.get(0))
        .map_err(err)?;
    match found {
        0 => Err("That list no longer exists.".into()),
        _ => Ok(()),
    }
}

/// An optional date from the editor, where an empty field means none.
fn clean_date(conn: &Connection, date: Option<String>) -> Result<Option<String>> {
    let Some(date) = date.filter(|d| !d.is_empty()) else {
        return Ok(None);
    };
    let valid: bool = conn
        .query_row("SELECT ifnull(date(?1) = ?1, 0)", [&date], |row| row.get(0))
        .map_err(err)?;
    if valid {
        Ok(Some(date))
    } else {
        Err(format!("{date} isn't a valid date."))
    }
}

/// Gives every item on Today a fixed position, with new arrivals at the end. Positions
/// only mean something within a profile, but this does all of them at once.
/// Open items that left lose theirs. Crossed off ones keep it, for reopening.
fn settle(conn: &Connection) -> Result<()> {
    let on_today = on_today();
    conn.execute(
        &format!(
            "UPDATE items SET position = NULL
             WHERE position IS NOT NULL AND {} AND NOT {on_today}",
            live()
        ),
        [],
    )
    .map_err(err)?;
    conn.execute(
        &format!(
            "WITH arrived AS (
                 SELECT id AS arrived_id,
                        (SELECT ifnull(max(position), 0) FROM items)
                            + row_number() OVER (ORDER BY {LIST_DAY}, id) AS place
                 FROM items WHERE {on_today} AND position IS NULL
             )
             UPDATE items SET position = place FROM arrived WHERE id = arrived_id"
        ),
        [],
    )
    .map_err(err)?;
    Ok(())
}

/// Makes a change without disturbing the order of Today. It all happens, or none of it.
fn arranged<T>(conn: &Connection, work: impl FnOnce() -> Result<T>) -> Result<T> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    settle(conn)?;
    let result = work()?;
    settle(conn)?;
    tx.commit().map_err(err)?;
    Ok(result)
}

/// Moves an item on Today to just above another, or to the end.
pub fn move_today(conn: &Connection, id: i64, before: Option<i64>) -> Result<()> {
    arranged(conn, || {
        let sql = format!(
            "SELECT id FROM items WHERE profile_id = {OPEN} AND {} ORDER BY {}",
            on_today(),
            today_order()
        );
        let mut ids: Vec<i64> = conn
            .prepare(&sql)
            .and_then(|mut stmt| stmt.query_map([], |row| row.get(0))?.collect())
            .map_err(err)?;
        let Some(from) = ids.iter().position(|&i| i == id) else {
            return Err("That item isn't on Today anymore.".into());
        };
        if before == Some(id) {
            return Ok(());
        }
        ids.remove(from);
        let to = ids.iter().position(|&i| Some(i) == before);
        ids.insert(to.unwrap_or(ids.len()), id);
        for (place, id) in (1i64..).zip(ids) {
            conn.execute(
                "UPDATE items SET position = ?2 WHERE id = ?1",
                params![id, place],
            )
            .map_err(err)?;
        }
        Ok(())
    })
}

pub fn list(conn: &Connection, view: View) -> Result<Vec<Item>> {
    let mut filter = view.filter();
    if view == View::Today {
        filter += &format!(
            " OR ((status = 'done' OR {IN_REVIEW})
                  AND ifnull(date(completed_at, 'localtime') = {TODAY}, 0))"
        );
    }
    let sql = format!(
        "{} WHERE profile_id = {OPEN} AND ({filter}) ORDER BY {}",
        select(),
        view.order()
    );
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    stmt.query_map([], from_row)
        .and_then(|rows| rows.collect())
        .map_err(err)
}

pub fn count(conn: &Connection, view: View) -> Result<i64> {
    let sql = format!(
        "SELECT count(*) FROM items WHERE profile_id = {OPEN} AND ({})",
        view.filter()
    );
    conn.query_row(&sql, [], |row| row.get(0)).map_err(err)
}

fn open_profile(conn: &Connection) -> Result<i64> {
    conn.query_row(&format!("SELECT {OPEN}"), [], |row| row.get(0))
        .map_err(err)
}

/// Creates an item that belongs in `view`, so it shows up where it was typed.
pub fn create(conn: &Connection, title: &str, view: View) -> Result<Item> {
    let title = clean_title(title)?;
    let kind = if view == View::Notes { "note" } else { "task" };
    let day = (view == View::Today).then_some(Day::Today);
    let list_id = match view {
        View::List(id) => Some(id),
        _ => None,
    };
    let profile = open_profile(conn)?;
    check_list(conn, list_id, profile)?;
    arranged(conn, || {
        conn.execute(
            &format!(
                "INSERT INTO items (title, kind, show_on, waiting, later, list_id, profile_id)
                 VALUES (?1, ?2, {}, ?3, ?4, ?5, ?6)",
                day_sql(day)
            ),
            params![
                title,
                kind,
                view == View::Waiting,
                view == View::Later,
                list_id,
                profile
            ],
        )
        .map_err(err)?;
        get(conn, conn.last_insert_rowid())
    })
}

/// Creates a task from quick capture. Without a day or a list it lands in the inbox.
pub fn capture(
    conn: &Connection,
    title: &str,
    notes: &str,
    day: Option<Day>,
    list_id: Option<i64>,
    profile: i64,
) -> Result<Item> {
    let title = clean_title(title)?;
    let notes = if notes.trim().is_empty() { "" } else { notes };
    check_list(conn, list_id, profile)?;
    arranged(conn, || {
        conn.execute(
            &format!(
                "INSERT INTO items (title, notes, show_on, list_id, profile_id)
                 VALUES (?1, ?2, {}, ?3, ?4)",
                day_sql(day)
            ),
            params![title, notes, list_id, profile],
        )
        .map_err(err)?;
        get(conn, conn.last_insert_rowid())
    })
}

pub fn update(conn: &Connection, id: i64, edit: ItemEdit) -> Result<Item> {
    let title = clean_title(&edit.title)?;
    let old = get(conn, id)?;
    check_list(conn, edit.list_id, old.profile_id)?;

    let mut show_on = clean_date(conn, edit.show_on)?;
    let due_on = clean_date(conn, edit.due_on)?;
    let mut later = edit.later;
    // An item is either scheduled or put off, so the newer choice wins.
    if later && !old.later {
        show_on = None;
    } else if show_on.is_some() {
        later = false;
    }
    // In a list, an item without a day already waits there.
    if edit.list_id.is_some() {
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
    arranged(conn, || {
        conn.execute(
            &format!(
                "UPDATE items SET title = ?2, notes = ?3, kind = ?4, show_on = ?5, waiting = ?6,
                    waiting_on = ?7, later = ?8, alarm_time = ?10, due_on = ?11, list_id = ?12, pr_link = ?13,
                    status = CASE WHEN ?9 THEN 'open' ELSE status END,
                    completed_at = CASE WHEN ?9 THEN NULL ELSE completed_at END,
                    closed_as = CASE WHEN ?9 THEN NULL ELSE closed_as END,
                    pr_state = CASE WHEN ?9 THEN NULL ELSE pr_state END,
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
                alarm_time,
                due_on,
                edit.list_id,
                edit.pr_link.as_deref().map(str::trim).filter(|l| !l.is_empty())
            ],
        )
        .map_err(err)?;
        get(conn, id)
    })
}

pub fn reschedule(conn: &Connection, id: i64, change: Reschedule) -> Result<Item> {
    let set = match change {
        // One that's already there keeps the day it was put on the list.
        Reschedule::Today => format!("show_on = min(ifnull(show_on, {TODAY}), {TODAY}), later = 0"),
        Reschedule::Tomorrow => format!("show_on = {}, later = 0", Day::Tomorrow.sql()),
        Reschedule::Monday => format!("show_on = {}, later = 0", Day::Monday.sql()),
        // One in a list goes back to just being there.
        Reschedule::Later => "show_on = NULL, alarm_time = NULL, later = list_id IS NULL".into(),
        // Waiting takes it off Today. A later day stays, to bring it back.
        Reschedule::ToggleWaiting => format!(
            "alarm_time = CASE WHEN NOT waiting AND show_on <= {TODAY} THEN NULL ELSE alarm_time END,
             show_on = CASE WHEN NOT waiting AND show_on <= {TODAY} THEN NULL ELSE show_on END,
             waiting = NOT waiting"
        ),
    };
    arranged(conn, || {
        conn.execute(
            &format!("UPDATE items SET {set}, updated_at = {NOW} WHERE id = ?1"),
            [id],
        )
        .map_err(err)?;
        get(conn, id)
    })
}

/// Moves an item to another profile. Its list stays behind, and it joins the end of Today
/// if it's on there.
pub fn set_profile(conn: &Connection, id: i64, profile: i64) -> Result<Item> {
    arranged(conn, || {
        conn.execute(
            &format!(
                "UPDATE items SET profile_id = ?2, list_id = NULL, position = NULL, updated_at = {NOW}
                 WHERE id = ?1 AND profile_id <> ?2"
            ),
            [id, profile],
        )
        .map_err(err)?;
        get(conn, id)
    })
}

/// Marks an item's PR open, which crosses it off and puts it in In review, or puts it
/// back on Today because changes were requested.
pub fn set_pr(conn: &Connection, id: i64, state: PrState) -> Result<Item> {
    if !crate::sidebar::pr_tracking(conn)? {
        return Err("PR tracking is off.".into());
    }
    let item = get(conn, id)?;
    if item.kind == "note" || item.status != "open" {
        return Err("Only an open task can have an open PR.".into());
    }
    let set = match state {
        // Its day stays, so undoing this puts it back where it was.
        PrState::Open => format!("pr_state = 'open', completed_at = {NOW}"),
        PrState::ChangesRequested => format!(
            "pr_state = 'changesRequested', completed_at = NULL, show_on = {TODAY},
             alarm_time = NULL, waiting = 0, later = 0, position = NULL"
        ),
    };
    arranged(conn, || {
        conn.execute(
            &format!("UPDATE items SET {set}, updated_at = {NOW} WHERE id = ?1"),
            [id],
        )
        .map_err(err)?;
        get(conn, id)
    })
}

/// Changes the day the PR of an item in review was opened, for one that was added later.
pub fn set_pr_opened(conn: &Connection, id: i64, date: &str) -> Result<Item> {
    if !get(conn, id)?.in_review {
        return Err("That item has no open PR.".into());
    }
    let Some(date) = clean_date(conn, Some(date.into()))? else {
        return Err("Pick the day the PR was opened.".into());
    };
    arranged(conn, || {
        // The time of day stays, and so does the order of ones from the same day.
        let changed = conn
            .execute(
                &format!(
                    "UPDATE items SET updated_at = {NOW}, completed_at = strftime('%Y-%m-%dT%H:%M:%fZ',
                         ?2 || strftime(' %H:%M:%f', completed_at, 'localtime'), 'utc')
                     WHERE id = ?1 AND ?2 <= {TODAY}"
                ),
                params![id, date],
            )
            .map_err(err)?;
        match changed {
            0 => Err("A PR can't have been opened in the future.".into()),
            _ => get(conn, id),
        }
    })
}

/// Finishes an item, or reopens it with `None`. Reopening one in review means its PR
/// isn't open after all. Its link always stays.
pub fn set_closed(conn: &Connection, id: i64, closed_as: Option<ClosedAs>) -> Result<Item> {
    if get(conn, id)?.kind == "note" {
        return Err("Notes can't be finished.".into());
    }
    arranged(conn, || {
        // One finished on an earlier day starts over on Today's list when reopened.
        conn.execute(
            &format!(
                "UPDATE items SET show_on = CASE
                        WHEN ?2 IS NULL AND date(completed_at, 'localtime') < {TODAY}
                        AND show_on < {TODAY} THEN {TODAY} ELSE show_on END,
                    status = CASE WHEN ?2 IS NULL THEN 'open' ELSE 'done' END,
                    completed_at = CASE WHEN ?2 IS NOT NULL THEN {NOW} END,
                    closed_as = ?2,
                    pr_state = CASE WHEN ?2 = 'completed' AND {IN_REVIEW} THEN 'merged' END,
                    updated_at = {NOW}
             WHERE id = ?1"
            ),
            params![id, closed_as.map(ClosedAs::name)],
        )
        .map_err(err)?;
        get(conn, id)
    })
}

/// A deleted item, with every column it had, so undoing brings back all of it.
pub struct Deleted(Vec<(String, Value)>);

/// Deletes an item for good, unless what this returns is given to `restore`.
pub fn delete(conn: &Connection, id: i64) -> Result<Option<Deleted>> {
    arranged(conn, || {
        let mut stmt = conn
            .prepare("SELECT * FROM items WHERE id = ?1")
            .map_err(err)?;
        let columns: Vec<String> = stmt.column_names().into_iter().map(String::from).collect();
        let deleted = stmt
            .query_row([id], |row| {
                let values = columns.iter().enumerate();
                values
                    .map(|(i, name)| Ok((name.clone(), row.get(i)?)))
                    .collect::<rusqlite::Result<_>>()
            })
            .optional()
            .map_err(err)?;
        conn.execute("DELETE FROM items WHERE id = ?1", [id])
            .map_err(err)?;
        Ok(deleted.map(Deleted))
    })
}

/// Puts a deleted item back as it was, in the same place on Today.
pub fn restore(conn: &Connection, deleted: &Deleted) -> Result<Item> {
    let (names, mut values): (Vec<_>, Vec<_>) = deleted.0.iter().cloned().unzip();
    if let Some(list) = names.iter().position(|name| name == "list_id") {
        // Its list may have been deleted since, which leaves items without one.
        values[list] = conn
            .query_row("SELECT id FROM lists WHERE id = ?1", [&values[list]], |r| {
                r.get(0)
            })
            .optional()
            .map_err(err)?
            .unwrap_or(Value::Null);
    }
    if let Some(profile) = names.iter().position(|name| name == "profile_id") {
        // So may its profile. The open one is where it was just undone.
        values[profile] = conn
            .query_row(
                &format!("SELECT ifnull((SELECT id FROM profiles WHERE id = ?1), {OPEN})"),
                [&values[profile]],
                |r| r.get(0),
            )
            .map_err(err)?;
    }
    arranged(conn, || {
        let marks = vec!["?"; names.len()].join(", ");
        conn.execute(
            &format!("INSERT INTO items ({}) VALUES ({marks})", names.join(", ")),
            params_from_iter(values),
        )
        .map_err(err)?;
        get(conn, conn.last_insert_rowid())
    })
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
            due_on: item.due_on.clone(),
            waiting: item.waiting,
            waiting_on: item.waiting_on.clone(),
            later: item.later,
            list_id: item.list_id,
            pr_link: item.pr_link.clone(),
        }
    }

    fn set_done(conn: &Connection, id: i64, done: bool) -> Result<Item> {
        set_closed(conn, id, done.then_some(ClosedAs::Completed))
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
            View::Waiting,
            View::Later,
            View::Notes,
        ] {
            create(&conn, &format!(" {view:?} "), view).unwrap();
        }
        for view in [
            View::Inbox,
            View::Today,
            View::Waiting,
            View::Later,
            View::Notes,
        ] {
            assert_eq!(titles(&conn, view), [format!("{view:?}")]);
        }
    }

    #[test]
    fn captures_land_on_the_chosen_day_with_notes_untouched() {
        let conn = db();
        let json = "{\n  \"a\": 1\n}\n";
        let item = capture(&conn, " inbox ", json, None, None, 1).unwrap();
        assert_eq!((item.title.as_str(), item.notes.as_str()), ("inbox", json));
        assert_eq!(
            capture(&conn, "now", " \n", Some(Day::Today), None, 1)
                .unwrap()
                .notes,
            ""
        );
        capture(&conn, "next", "", Some(Day::Tomorrow), None, 1).unwrap();

        assert_eq!(titles(&conn, View::Inbox), ["inbox"]);
        assert_eq!(titles(&conn, View::Today), ["now"]);
        let next = list(&conn, View::Later).unwrap().remove(0);
        assert_eq!(next.show_on, Some(day(&conn, "+1 day")));
        assert!(capture(&conn, " ", "notes only", None, None, 1).is_err());
    }

    #[test]
    fn monday_is_always_the_coming_one() {
        let conn = db();
        let monday: String = conn
            .query_row(
                "SELECT date('now', 'localtime', '+' || CASE strftime('%w', 'now', 'localtime')
                     WHEN '0' THEN 1 ELSE 8 - strftime('%w', 'now', 'localtime') END || ' days')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        // The same sum, on each day of a week that starts on a Monday.
        for (day, expected) in [
            ("04", "11"),
            ("05", "11"),
            ("09", "11"),
            ("10", "11"),
            ("11", "18"),
        ] {
            let sql = Day::Monday
                .sql()
                .replace("'now', 'localtime'", &format!("'2027-01-{day}'"));
            let found: String = conn
                .query_row(&format!("SELECT {sql}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(found, format!("2027-01-{expected}"));
        }

        let captured = capture(&conn, "captured", "", Some(Day::Monday), None, 1).unwrap();
        let moved = create(&conn, "moved", View::Today).unwrap();
        let moved = reschedule(&conn, moved.id, Reschedule::Monday).unwrap();
        assert_eq!(captured.show_on.as_ref(), Some(&monday));
        assert_eq!(moved.show_on.as_ref(), Some(&monday));
        assert_eq!(titles(&conn, View::Later), ["captured", "moved"]);

        // That morning, both are back.
        conn.execute_batch("UPDATE items SET show_on = date('now', 'localtime')")
            .unwrap();
        assert_eq!(titles(&conn, View::Today), ["captured", "moved"]);
        assert_eq!(titles(&conn, View::Digest), ["captured", "moved"]);
    }

    #[test]
    fn the_day_a_pr_was_opened_can_be_changed() {
        let conn = db();
        crate::sidebar::set_pr_tracking(&conn, true).unwrap();
        let item = create(&conn, "task", View::Today).unwrap();
        assert!(set_pr_opened(&conn, item.id, &day(&conn, "-3 days")).is_err());

        let item = set_pr(&conn, item.id, PrState::Open).unwrap();
        assert_eq!(titles(&conn, View::Today), ["task"]);
        let moved = set_pr_opened(&conn, item.id, &day(&conn, "-3 days")).unwrap();
        let local = |at: &Option<String>, format: &str| -> String {
            conn.query_row(
                "SELECT strftime(?1, ?2, 'localtime')",
                params![format, at],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!(
            local(&moved.completed_at, "%Y-%m-%d"),
            day(&conn, "-3 days")
        );
        assert_eq!(
            local(&moved.completed_at, "%H:%M:%f"),
            local(&item.completed_at, "%H:%M:%f")
        );
        assert!(moved.in_review);
        // It wasn't crossed off today after all.
        assert!(titles(&conn, View::Today).is_empty());
        assert_eq!(titles(&conn, View::Review), ["task"]);

        for wrong in [day(&conn, "+1 day"), "nonsense".into(), String::new()] {
            assert!(set_pr_opened(&conn, item.id, &wrong).is_err());
        }
        // Back to today, as often as it takes.
        set_pr_opened(&conn, item.id, &day(&conn, "+0 days")).unwrap();
        assert_eq!(titles(&conn, View::Today), ["task"]);
    }

    /// An item on Today since `show_on` days from now, due `due_on` days from now.
    fn dated(conn: &Connection, title: &str, show_on: Option<&str>, due_on: Option<&str>) -> Item {
        let item = create(conn, title, View::Inbox).unwrap();
        let edit = ItemEdit {
            show_on: show_on.map(|d| day(conn, d)),
            due_on: due_on.map(|d| day(conn, d)),
            ..edit(&item)
        };
        update(conn, item.id, edit).unwrap()
    }

    /// Makes it tomorrow, by moving everything else back a day.
    fn sleep(conn: &Connection) {
        conn.execute_batch(
            "UPDATE items SET show_on = date(show_on, '-1 day'), due_on = date(due_on, '-1 day'),
                 completed_at = strftime('%Y-%m-%dT%H:%M:%fZ', completed_at, '-1 day')",
        )
        .unwrap();
    }

    #[test]
    fn unfinished_items_carry_over_in_order() {
        let conn = db();
        dated(&conn, "tomorrow", Some("+1 day"), None);
        let a = create(&conn, "a", View::Today).unwrap();
        let b = create(&conn, "b", View::Today).unwrap();
        create(&conn, "c", View::Today).unwrap();
        move_today(&conn, b.id, Some(a.id)).unwrap();
        assert_eq!(titles(&conn, View::Today), ["b", "a", "c"]);

        sleep(&conn);
        // What was planned for the new day comes after what's left, before anything added.
        assert_eq!(titles(&conn, View::Today), ["b", "a", "c", "tomorrow"]);
        create(&conn, "new", View::Today).unwrap();
        let today = ["b", "a", "c", "tomorrow", "new"];
        assert_eq!(titles(&conn, View::Today), today);
        assert!(
            list(&conn, View::Today)
                .unwrap()
                .iter()
                .all(|i| !i.past_due)
        );
        assert_eq!(count(&conn, View::Today).unwrap(), 5);

        sleep(&conn);
        assert_eq!(titles(&conn, View::Today), today);
    }

    #[test]
    fn items_from_before_positions_keep_their_order() {
        let conn = db();
        conn.execute_batch(
            "INSERT INTO items (title, show_on, profile_id) VALUES
                 ('today', date('now', 'localtime'), 1), ('old', '2020-01-02', 1),
                 ('older', '2020-01-01', 1)",
        )
        .unwrap();
        assert_eq!(titles(&conn, View::Today), ["older", "old", "today"]);
        create(&conn, "new", View::Today).unwrap();
        assert_eq!(titles(&conn, View::Today), ["older", "old", "today", "new"]);
    }

    #[test]
    fn reordering_today() {
        let conn = db();
        let id = |title| create(&conn, title, View::Today).unwrap().id;
        let (a, b, c) = (id("a"), id("b"), id("c"));
        move_today(&conn, a, None).unwrap();
        assert_eq!(titles(&conn, View::Today), ["b", "c", "a"]);
        move_today(&conn, a, Some(c)).unwrap();
        assert_eq!(titles(&conn, View::Today), ["b", "a", "c"]);
        move_today(&conn, a, Some(a)).unwrap();
        assert_eq!(titles(&conn, View::Today), ["b", "a", "c"]);

        // Editing and finishing by mistake don't move anything.
        let item = get(&conn, b).unwrap();
        update(&conn, b, edit(&item)).unwrap();
        reschedule(&conn, b, Reschedule::Today).unwrap();
        set_done(&conn, b, true).unwrap();
        set_done(&conn, b, false).unwrap();
        assert_eq!(titles(&conn, View::Today), ["b", "a", "c"]);

        // Leaving and coming back does.
        reschedule(&conn, b, Reschedule::Tomorrow).unwrap();
        assert!(move_today(&conn, b, None).is_err());
        reschedule(&conn, b, Reschedule::Today).unwrap();
        assert_eq!(titles(&conn, View::Today), ["a", "c", "b"]);
    }

    #[test]
    fn finished_items_stay_crossed_off_until_the_next_day() {
        let conn = db();
        let a = create(&conn, "a", View::Today).unwrap();
        create(&conn, "b", View::Today).unwrap();
        let inbox = create(&conn, "inbox", View::Inbox).unwrap();
        set_done(&conn, a.id, true).unwrap();
        set_done(&conn, inbox.id, true).unwrap();
        let today = titles(&conn, View::Today);
        assert_eq!(today[0], "b");
        assert_eq!(today.len(), 3);
        assert_eq!(count(&conn, View::Today).unwrap(), 1);
        assert_eq!(titles(&conn, View::Digest), ["b"]);

        sleep(&conn);
        assert_eq!(titles(&conn, View::Today), ["b"]);
        assert_eq!(count(&conn, View::Done).unwrap(), 2);
        // Reopened, it's on the list from today, not from when it was first added.
        let a = set_done(&conn, a.id, false).unwrap();
        assert_eq!(a.show_on, Some(day(&conn, "+0 days")));
    }

    #[test]
    fn putting_an_item_on_today_again_keeps_its_day() {
        let conn = db();
        let old = dated(&conn, "old", Some("-3 days"), None);
        let old = reschedule(&conn, old.id, Reschedule::Today).unwrap();
        assert_eq!(old.show_on, Some(day(&conn, "-3 days")));
    }

    #[test]
    fn a_due_date_brings_an_item_to_today() {
        let conn = db();
        let missed = dated(&conn, "missed", None, Some("-1 day"));
        let due = dated(&conn, "due", Some("+4 days"), Some("+0 days"));
        dated(&conn, "carried", Some("-2 days"), Some("+2 days"));
        let friday = dated(&conn, "due later", None, Some("+2 days"));
        assert!(missed.past_due && !due.past_due);
        assert_eq!(titles(&conn, View::Today), ["missed", "due", "carried"]);
        assert_eq!(titles(&conn, View::Later), ["due later"]);
        assert!(titles(&conn, View::Inbox).is_empty());
        assert_eq!(friday.list_day, Some(day(&conn, "+2 days")));
        assert!(!set_done(&conn, missed.id, true).unwrap().past_due);

        // Putting it off works until the due date, which stays.
        reschedule(&conn, friday.id, Reschedule::Later).unwrap();
        assert_eq!(titles(&conn, View::Later), ["due later"]);
        sleep(&conn);
        sleep(&conn);
        assert!(titles(&conn, View::Later).is_empty());
        assert!(titles(&conn, View::Today).contains(&"due later".into()));
    }

    #[test]
    fn later_has_future_days_first_then_what_has_no_date() {
        let conn = db();
        create(&conn, "someday", View::Later).unwrap();
        dated(&conn, "friday", Some("+3 days"), None);
        dated(&conn, "tomorrow", Some("+1 day"), None);
        dated(&conn, "today", Some("+0 days"), None);
        create(&conn, "someday too", View::Later).unwrap();
        create(&conn, "inbox", View::Inbox).unwrap();
        assert_eq!(
            titles(&conn, View::Later),
            ["tomorrow", "friday", "someday too", "someday"]
        );
    }

    #[test]
    fn list_items_stay_in_their_list_and_visit_today() {
        let conn = db();
        let id = crate::sidebar::create_list(&conn, "Ideas").unwrap();
        let list = View::List(id);
        let item = create(&conn, "x", list).unwrap();
        capture(&conn, "captured", "", None, Some(id), 1).unwrap();
        assert_eq!(titles(&conn, list), ["captured", "x"]);
        assert!(titles(&conn, View::Inbox).is_empty());
        assert!(titles(&conn, View::Today).is_empty());

        let item = reschedule(&conn, item.id, Reschedule::Today).unwrap();
        assert_eq!(item.list_id, Some(id));
        assert_eq!(titles(&conn, View::Today), ["x"]);
        assert_eq!(count(&conn, list).unwrap(), 2);

        // Later means back to the list, from the shortcut and from the editor.
        let back = reschedule(&conn, item.id, Reschedule::Later).unwrap();
        assert!(!back.later && back.show_on.is_none());
        reschedule(&conn, item.id, Reschedule::Today).unwrap();
        let later = ItemEdit {
            later: true,
            ..edit(&item)
        };
        let back = update(&conn, item.id, later).unwrap();
        assert!(!back.later && back.show_on.is_none());
        assert!(titles(&conn, View::Later).is_empty());

        // Finished, it's in Done and not in the list.
        set_done(&conn, item.id, true).unwrap();
        assert_eq!(titles(&conn, list), ["captured"]);
        assert_eq!(titles(&conn, View::Done), ["x"]);
    }

    #[test]
    fn putting_a_later_item_in_a_list_takes_it_out_of_later() {
        let conn = db();
        let id = crate::sidebar::create_list(&conn, "Ideas").unwrap();
        let item = create(&conn, "x", View::Later).unwrap();
        let listed = ItemEdit {
            list_id: Some(id),
            ..edit(&item)
        };
        let item = update(&conn, item.id, listed).unwrap();
        assert!(!item.later);
        assert!(titles(&conn, View::Later).is_empty());
        let missing = ItemEdit {
            list_id: Some(99),
            ..edit(&item)
        };
        assert!(update(&conn, item.id, missing).is_err());
    }

    #[test]
    fn digest_lists_missed_due_dates_then_today_then_waiting() {
        let conn = db();
        let wait = |item: Item| reschedule(&conn, item.id, Reschedule::ToggleWaiting).unwrap();
        let back_today = |item: Item| reschedule(&conn, item.id, Reschedule::Today).unwrap();
        wait(dated(&conn, "waiting", None, None));
        wait(dated(&conn, "waiting later", Some("+3 days"), None));
        back_today(wait(dated(&conn, "today and waiting", None, None)));
        dated(&conn, "today", Some("+0 days"), None);
        dated(&conn, "carried over", Some("-1 day"), None);
        dated(&conn, "missed", Some("+0 days"), Some("-1 day"));
        dated(&conn, "inbox", None, None);
        dated(&conn, "upcoming", Some("+1 day"), None);
        let done = wait(dated(&conn, "done", None, None));
        set_done(&conn, done.id, true).unwrap();

        assert_eq!(
            titles(&conn, View::Digest),
            [
                "missed",
                "today and waiting",
                "today",
                "carried over",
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
        assert_eq!(count(&conn, View::Today).unwrap(), 0);

        assert!(
            set_done(&conn, item.id, false)
                .unwrap()
                .completed_at
                .is_none()
        );
        assert_eq!(titles(&conn, View::Today), ["task"]);
    }

    #[test]
    fn not_planned_items_are_finished_but_told_apart() {
        let conn = db();
        let a = create(&conn, "a", View::Today).unwrap();
        let b = create(&conn, "b", View::Today).unwrap();
        assert_eq!(a.closed_as, None);
        let a = set_closed(&conn, a.id, Some(ClosedAs::NotPlanned)).unwrap();
        assert_eq!(a.closed_as.as_deref(), Some("notPlanned"));
        assert!(a.status == "done" && a.completed_at.is_some());
        let b = set_done(&conn, b.id, true).unwrap();
        assert_eq!(b.closed_as.as_deref(), Some("completed"));
        assert_eq!(count(&conn, View::Today).unwrap(), 0);
        assert_eq!(list(&conn, View::Done).unwrap().len(), 2);
        assert_eq!(list(&conn, View::Today).unwrap().len(), 2);

        // Editing keeps the label, and reopening clears it.
        let a = update(&conn, a.id, edit(&a)).unwrap();
        assert_eq!(a.closed_as.as_deref(), Some("notPlanned"));
        let a = set_closed(&conn, a.id, None).unwrap();
        assert!(a.status == "open" && a.closed_as.is_none() && a.completed_at.is_none());
        assert_eq!(count(&conn, View::Today).unwrap(), 1);

        let note = create(&conn, "note", View::Notes).unwrap();
        assert!(set_closed(&conn, note.id, Some(ClosedAs::NotPlanned)).is_err());
    }

    #[test]
    fn waiting_takes_an_item_off_today_until_it_gets_a_day() {
        let conn = db();
        let to = |id, change| reschedule(&conn, id, change).unwrap();
        for since in ["+0 days", "-3 days"] {
            let item = dated(&conn, "x", Some(since), None);
            let with_alarm = ItemEdit {
                alarm_time: Some("15:00".into()),
                ..edit(&item)
            };
            update(&conn, item.id, with_alarm).unwrap();
            let item = to(item.id, Reschedule::ToggleWaiting);
            assert!(item.waiting && item.show_on.is_none() && item.alarm_time.is_none());
            assert!(titles(&conn, View::Today).is_empty());
            assert_eq!(titles(&conn, View::Waiting), ["x"]);

            // Given a day, it comes back and is still waiting.
            assert!(to(item.id, Reschedule::Today).waiting);
            assert_eq!(titles(&conn, View::Today), ["x"]);
            // No longer waiting, it stays where it is.
            assert!(to(item.id, Reschedule::ToggleWaiting).show_on.is_some());
            delete(&conn, item.id).unwrap();
        }

        // A due date still counts.
        let due = dated(&conn, "due", Some("+0 days"), Some("+0 days"));
        to(due.id, Reschedule::ToggleWaiting);
        assert_eq!(titles(&conn, View::Today), ["due"]);
    }

    fn tracked() -> Connection {
        let conn = db();
        crate::sidebar::set_pr_tracking(&conn, true).unwrap();
        conn
    }

    #[test]
    fn an_open_pr_is_crossed_off_today_and_waits_in_review() {
        let conn = tracked();
        let a = create(&conn, "a", View::Today).unwrap();
        create(&conn, "b", View::Today).unwrap();
        let link = ItemEdit {
            pr_link: Some(" https://example.com/pull/1 ".into()),
            ..edit(&a)
        };
        update(&conn, a.id, link).unwrap();
        let a = set_pr(&conn, a.id, PrState::Open).unwrap();
        assert!(a.in_review && a.status == "open");
        assert_eq!(a.pr_link.as_deref(), Some("https://example.com/pull/1"));
        assert_eq!(titles(&conn, View::Review), ["a"]);
        assert_eq!(titles(&conn, View::Today), ["b", "a"]);
        assert_eq!(count(&conn, View::Today).unwrap(), 1);
        assert_eq!(titles(&conn, View::Digest), ["b", "a"]);
        assert!(titles(&conn, View::Done).is_empty());

        // Not open after all, it's back in its place.
        let a = set_done(&conn, a.id, false).unwrap();
        assert!(!a.in_review && a.pr_state.is_none() && a.pr_link.is_some());
        assert_eq!(titles(&conn, View::Today), ["a", "b"]);

        // The next day it's only in In review.
        set_pr(&conn, a.id, PrState::Open).unwrap();
        sleep(&conn);
        assert_eq!(titles(&conn, View::Today), ["b"]);
        assert_eq!(titles(&conn, View::Review), ["a"]);

        // Changes requested puts it on Today, as something new.
        let a = set_pr(&conn, a.id, PrState::ChangesRequested).unwrap();
        assert_eq!(a.show_on, Some(day(&conn, "+0 days")));
        assert_eq!(titles(&conn, View::Today), ["b", "a"]);
        assert!(titles(&conn, View::Review).is_empty());

        set_pr(&conn, a.id, PrState::Open).unwrap();
        let a = set_done(&conn, a.id, true).unwrap();
        assert_eq!(a.pr_state.as_deref(), Some("merged"));
        assert_eq!(titles(&conn, View::Done), ["a"]);
        assert!(titles(&conn, View::Review).is_empty());
        assert!(set_pr(&conn, a.id, PrState::Open).is_err());
        let a = set_done(&conn, a.id, false).unwrap();
        assert!(a.pr_state.is_none() && a.pr_link.is_some());
    }

    #[test]
    fn items_in_review_are_in_no_other_view() {
        let conn = tracked();
        let list = View::List(crate::sidebar::create_list(&conn, "Ideas").unwrap());
        for view in [View::Inbox, View::Waiting, View::Later, list] {
            let item = create(&conn, "x", view).unwrap();
            set_pr(&conn, item.id, PrState::Open).unwrap();
            assert!(titles(&conn, view).is_empty(), "{view:?}");
        }
        assert_eq!(count(&conn, View::Review).unwrap(), 4);

        // Not even with a missed due date.
        let due = dated(&conn, "due", None, Some("-1 day"));
        let due = set_pr(&conn, due.id, PrState::Open).unwrap();
        assert!(!due.past_due);
        assert_eq!(count(&conn, View::Today).unwrap(), 0);

        let note = create(&conn, "note", View::Notes).unwrap();
        assert!(set_pr(&conn, note.id, PrState::Open).is_err());
    }

    #[test]
    fn switching_pr_tracking_off_makes_them_normal_tasks_again() {
        let conn = tracked();
        let a = create(&conn, "a", View::Today).unwrap();
        create(&conn, "b", View::Today).unwrap();
        let inbox = create(&conn, "inbox", View::Inbox).unwrap();
        let link = ItemEdit {
            pr_link: Some("example.com".into()),
            ..edit(&a)
        };
        update(&conn, a.id, link).unwrap();
        set_pr(&conn, a.id, PrState::Open).unwrap();
        set_pr(&conn, inbox.id, PrState::Open).unwrap();

        crate::sidebar::set_pr_tracking(&conn, false).unwrap();
        assert!(titles(&conn, View::Review).is_empty());
        assert_eq!(titles(&conn, View::Today), ["a", "b"]);
        assert_eq!(count(&conn, View::Today).unwrap(), 2);
        assert_eq!(titles(&conn, View::Inbox), ["inbox"]);
        assert_eq!(
            get(&conn, a.id).unwrap().pr_link.as_deref(),
            Some("example.com")
        );
        assert!(set_pr(&conn, a.id, PrState::Open).is_err());

        // Switched on again, they're back in review, except what was finished meanwhile.
        let done = set_done(&conn, inbox.id, true).unwrap();
        assert_eq!(done.pr_state, None);
        crate::sidebar::set_pr_tracking(&conn, true).unwrap();
        assert_eq!(titles(&conn, View::Review), ["a"]);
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
        assert_eq!(note.closed_as, None);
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
        let id = capture(&conn, "x", "notes", None, None, 1).unwrap().id;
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
    fn undoing_a_delete_brings_back_everything() {
        let conn = tracked();
        let list = crate::sidebar::create_list(&conn, "Ideas").unwrap();
        let a = create(&conn, "a", View::Today).unwrap();
        let full = create(&conn, "full", View::Today).unwrap();
        create(&conn, "c", View::Today).unwrap();
        let edited = ItemEdit {
            notes: "- one\n- two".into(),
            alarm_time: Some("15:00".into()),
            due_on: Some(day(&conn, "+3 days")),
            waiting: true,
            waiting_on: Some("a reply".into()),
            list_id: Some(list),
            pr_link: Some("https://example.com/pull/1".into()),
            ..edit(&full)
        };
        update(&conn, full.id, edited).unwrap();
        let row = |id: i64| -> Vec<Value> {
            conn.query_row("SELECT * FROM items WHERE id = ?1", [id], |r| {
                (0..r.as_ref().column_count()).map(|i| r.get(i)).collect()
            })
            .unwrap()
        };
        let undo = |id| {
            let before = row(id);
            let deleted = delete(&conn, id).unwrap().unwrap();
            assert!(get(&conn, id).is_err());
            assert_eq!(restore(&conn, &deleted).unwrap().id, id);
            assert_eq!(row(id), before);
        };
        undo(full.id);
        assert_eq!(titles(&conn, View::Today), ["a", "full", "c"]);
        set_pr(&conn, full.id, PrState::Open).unwrap();
        undo(full.id);
        assert_eq!(titles(&conn, View::Review), ["full"]);
        set_closed(&conn, a.id, Some(ClosedAs::NotPlanned)).unwrap();
        undo(a.id);

        // The last one on Today keeps its place, even with something new after it.
        let last = create(&conn, "last", View::Today).unwrap();
        let deleted = delete(&conn, last.id).unwrap().unwrap();
        create(&conn, "new", View::Today).unwrap();
        restore(&conn, &deleted).unwrap();
        assert_eq!(titles(&conn, View::Today)[..3], ["c", "last", "new"]);

        // Without its list, it comes back outside of it.
        let deleted = delete(&conn, full.id).unwrap().unwrap();
        crate::sidebar::delete_list(&conn, list).unwrap();
        assert_eq!(restore(&conn, &deleted).unwrap().list_id, None);
        assert!(delete(&conn, 999).unwrap().is_none());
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
            let bad = ItemEdit {
                due_on: Some(date.into()),
                ..edit(&item)
            };
            assert!(update(&conn, item.id, bad).is_err(), "{date}");
        }
        delete(&conn, item.id).unwrap();
        assert!(update(&conn, item.id, edit(&item)).is_err());
        assert!(set_done(&conn, item.id, true).is_err());
    }
}
