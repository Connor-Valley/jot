//! What the sidebar shows: the built-in views, then the user's own lists.

use rusqlite::Connection;
use serde::Serialize;

use crate::items::{self, Result, View, err};

#[derive(Debug, PartialEq, Serialize)]
pub struct Entry {
    view: View,
    /// A list's name, or the user's own name for a built-in view.
    name: Option<String>,
    shown: bool,
    count: i64,
}

/// Where a view's place and name are kept: its table, and which row.
/// Inbox and Today have none, because they always stay as they are.
fn row(view: View) -> Result<String> {
    let name = match view {
        View::Review => "review",
        View::Waiting => "waiting",
        View::Later => "later",
        View::Notes => "notes",
        View::Done => "done",
        View::List(id) => return Ok(format!("lists SET {{}} WHERE id = {id}")),
        View::Inbox | View::Today | View::Digest => {
            return Err("Inbox and Today always stay as they are.".into());
        }
    };
    Ok(format!("sidebar_views SET {{}} WHERE view = '{name}'"))
}

/// Changes one column for a view. `value` is the SQL for it, with `?1` for `param`.
fn set(conn: &Connection, view: View, value: &str, param: impl rusqlite::ToSql) -> Result<()> {
    let sql = format!("UPDATE {}", row(view)?.replace("{}", value));
    match conn.execute(&sql, [param]).map_err(err)? {
        0 => Err("That list no longer exists.".into()),
        _ => Ok(()),
    }
}

pub fn entries(conn: &Connection) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for view in [View::Inbox, View::Today] {
        let count = items::count(conn, view)?;
        entries.push(Entry {
            view,
            name: None,
            shown: true,
            count,
        });
    }

    let mut stmt = conn
        .prepare("SELECT view, name, shown FROM sidebar_views ORDER BY position, view")
        .map_err(err)?;
    let views: Vec<(String, Option<String>, Option<bool>)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .and_then(|rows| rows.collect())
        .map_err(err)?;
    let pr_tracking = pr_tracking(conn)?;
    for (view, name, shown) in views {
        let view = match view.as_str() {
            "review" if pr_tracking => View::Review,
            "waiting" => View::Waiting,
            "later" => View::Later,
            "notes" => View::Notes,
            "done" => View::Done,
            _ => continue,
        };
        let count = items::count(conn, view)?;
        entries.push(Entry {
            view,
            name,
            shown: shown.unwrap_or(count > 0),
            count,
        });
    }

    let mut stmt = conn
        .prepare("SELECT id, name, shown FROM lists ORDER BY position, id")
        .map_err(err)?;
    let lists: Vec<(i64, String, bool)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .and_then(|rows| rows.collect())
        .map_err(err)?;
    for (id, name, shown) in lists {
        let view = View::List(id);
        entries.push(Entry {
            view,
            name: Some(name),
            shown,
            count: items::count(conn, view)?,
        });
    }
    Ok(entries)
}

/// A list's name, without spaces around it. Two lists can't share one.
fn clean_name(conn: &Connection, name: &str, own_id: Option<i64>) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("A list needs a name.".into());
    }
    // SQLite only ignores case for plain letters, so this compares in Rust.
    let mut stmt = conn.prepare("SELECT id, name FROM lists").map_err(err)?;
    let lists: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .and_then(|rows| rows.collect())
        .map_err(err)?;
    let taken = lists
        .iter()
        .any(|(id, other)| Some(*id) != own_id && other.to_lowercase() == name.to_lowercase());
    if taken {
        return Err(format!("You already have a list called “{name}”."));
    }
    Ok(name.into())
}

/// Adds a list to the end of the sidebar and returns its id.
pub fn create_list(conn: &Connection, name: &str) -> Result<i64> {
    let name = clean_name(conn, name, None)?;
    conn.execute(
        "INSERT INTO lists (name, position)
         VALUES (?1, (SELECT ifnull(max(position), 0) + 1 FROM lists))",
        [name],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

/// Its items stay, without a list.
pub fn delete_list(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM lists WHERE id = ?1", [id])
        .map(|_| ())
        .map_err(err)
}

/// An empty name gives a built-in view its usual one back.
pub fn rename(conn: &Connection, view: View, name: &str) -> Result<()> {
    let name = match view {
        View::List(id) => Some(clean_name(conn, name, Some(id))?),
        _ => Some(name.trim().to_string()).filter(|n| !n.is_empty()),
    };
    set(conn, view, "name = ?1", name)
}

pub fn set_shown(conn: &Connection, view: View, shown: bool) -> Result<()> {
    set(conn, view, "shown = ?1", shown)
}

/// Puts views in this order. It's for either the built-in ones or the lists, all of them.
pub fn arrange(conn: &Connection, views: &[View]) -> Result<()> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    for (place, &view) in (1i64..).zip(views) {
        set(conn, view, "position = ?1", place)?;
    }
    tx.commit().map_err(err)
}

/// Whether items can be marked "PR open". In review is only an entry while it's on.
pub fn pr_tracking(conn: &Connection) -> Result<bool> {
    let sql = "SELECT enabled FROM extras WHERE name = 'prTracking'";
    conn.query_row(sql, [], |row| row.get(0)).map_err(err)
}

/// Switching it off changes no items, so switching it on again brings In review back.
pub fn set_pr_tracking(conn: &Connection, on: bool) -> Result<()> {
    let sql = "UPDATE extras SET enabled = ?1 WHERE name = 'prTracking'";
    conn.execute(sql, [on]).map_err(err)?;
    if on {
        // Even if it was hidden before, or nothing would seem to happen.
        set_shown(conn, View::Review, true)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn db() -> Connection {
        crate::db::open(Path::new(":memory:")).unwrap()
    }

    fn shown(conn: &Connection) -> Vec<View> {
        let entries = entries(conn).unwrap();
        entries
            .into_iter()
            .filter(|e| e.shown)
            .map(|e| e.view)
            .collect()
    }

    #[test]
    fn starts_small_and_shows_notes_once_there_are_some() {
        let conn = db();
        let start = [
            View::Inbox,
            View::Today,
            View::Waiting,
            View::Later,
            View::Done,
        ];
        assert_eq!(shown(&conn), start);
        items::create(&conn, "a note", View::Notes).unwrap();
        assert!(shown(&conn).contains(&View::Notes));
        // Hidden by hand, it stays hidden.
        set_shown(&conn, View::Notes, false).unwrap();
        assert_eq!(shown(&conn), start);
    }

    #[test]
    fn views_and_lists_can_be_arranged_hidden_and_renamed() {
        let conn = db();
        let a = View::List(create_list(&conn, " Hackathon ideas ").unwrap());
        let b = View::List(create_list(&conn, "Questions for 1:1").unwrap());
        arrange(
            &conn,
            &[View::Done, View::Later, View::Notes, View::Waiting],
        )
        .unwrap();
        arrange(&conn, &[b, a]).unwrap();
        set_shown(&conn, View::Later, false).unwrap();
        assert_eq!(
            shown(&conn),
            [View::Inbox, View::Today, View::Done, View::Waiting, b, a]
        );

        let name = |view| {
            let entries = entries(&conn).unwrap();
            entries.into_iter().find(|e| e.view == view).unwrap().name
        };
        assert_eq!(name(a).as_deref(), Some("Hackathon ideas"));
        rename(&conn, View::Waiting, " On hold ").unwrap();
        assert_eq!(name(View::Waiting).as_deref(), Some("On hold"));
        rename(&conn, View::Waiting, " ").unwrap();
        assert_eq!(name(View::Waiting), None);
        rename(&conn, a, "hackathon IDEAS").unwrap();
        assert_eq!(name(a).as_deref(), Some("hackathon IDEAS"));

        assert!(rename(&conn, a, " ").is_err());
        assert!(rename(&conn, a, "questions for 1:1").is_err());
        assert!(create_list(&conn, "Hackathon ideas").is_err());
        assert!(rename(&conn, View::List(99), "x").is_err());
        for view in [View::Inbox, View::Today] {
            assert!(rename(&conn, view, "x").is_err());
            assert!(set_shown(&conn, view, false).is_err());
            assert!(arrange(&conn, &[View::Done, view]).is_err());
        }
    }

    #[test]
    fn in_review_comes_with_pr_tracking() {
        let conn = db();
        assert!(!shown(&conn).contains(&View::Review));
        set_pr_tracking(&conn, true).unwrap();
        assert_eq!(shown(&conn)[..3], [View::Inbox, View::Today, View::Review]);
        rename(&conn, View::Review, "PRs").unwrap();
        set_shown(&conn, View::Review, false).unwrap();
        set_pr_tracking(&conn, false).unwrap();
        assert!(
            entries(&conn)
                .unwrap()
                .iter()
                .all(|e| e.view != View::Review)
        );
        set_pr_tracking(&conn, true).unwrap();
        assert!(shown(&conn).contains(&View::Review));
    }

    #[test]
    fn deleting_a_list_keeps_its_items() {
        let conn = db();
        let id = create_list(&conn, "Ideas").unwrap();
        items::create(&conn, "x", View::List(id)).unwrap();
        assert_eq!(items::count(&conn, View::List(id)).unwrap(), 1);
        assert_eq!(items::count(&conn, View::Inbox).unwrap(), 0);
        delete_list(&conn, id).unwrap();
        assert_eq!(items::count(&conn, View::Inbox).unwrap(), 1);
        assert!(items::create(&conn, "y", View::List(id)).is_err());
    }
}
