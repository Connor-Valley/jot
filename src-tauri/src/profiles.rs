//! Profiles, such as Work and Personal. One is open at a time, and everything Jot
//! shows, adds and counts is about that one unless it says otherwise.

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::items::{self, Result, err};

/// The open profile's id, as SQL.
pub const OPEN: &str = "(SELECT id FROM profiles ORDER BY opened DESC LIMIT 1)";

/// The colors in theme.css, in the order new profiles get them.
const COLORS: [&str; 5] = ["pink", "blue", "green", "violet", "amber"];

#[derive(Debug, Serialize)]
pub struct Profile {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub open: bool,
    /// How many items are on its Today.
    pub today: i64,
    /// How many items it has in all, finished ones too.
    pub items: i64,
}

/// Every profile, oldest first.
pub fn all(conn: &Connection) -> Result<Vec<Profile>> {
    let sql = format!(
        "SELECT id, name, color, id = {OPEN},
                (SELECT count(*) FROM items WHERE items.profile_id = profiles.id AND {}),
                (SELECT count(*) FROM items WHERE items.profile_id = profiles.id)
         FROM profiles ORDER BY id",
        items::on_today()
    );
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    stmt.query_map([], |r| {
        Ok(Profile {
            id: r.get(0)?,
            name: r.get(1)?,
            color: r.get(2)?,
            open: r.get(3)?,
            today: r.get(4)?,
            items: r.get(5)?,
        })
    })
    .and_then(|rows| rows.collect())
    .map_err(err)
}

/// A profile's name, without spaces around it. Two profiles can't share one.
fn clean_name(conn: &Connection, name: &str, own_id: Option<i64>) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("A profile needs a name.".into());
    }
    let taken = all(conn)?
        .iter()
        .any(|p| Some(p.id) != own_id && p.name.to_lowercase() == name.to_lowercase());
    if taken {
        return Err(format!("You already have a profile called “{name}”."));
    }
    Ok(name.into())
}

/// Makes a profile with the usual sidebar and no extras, and returns its id.
/// It isn't open yet.
pub fn create(conn: &Connection, name: &str) -> Result<i64> {
    let name = clean_name(conn, name, None)?;
    let profiles = all(conn)?;
    let uses = |color: &str| profiles.iter().filter(|p| p.color == color).count();
    // The first of the ones used least.
    let color = COLORS.into_iter().min_by_key(|c| uses(c)).unwrap_or("pink");
    let tx = conn.unchecked_transaction().map_err(err)?;
    conn.execute(
        "INSERT INTO profiles (name, color, opened) VALUES (?1, ?2, 0)",
        [name.as_str(), color],
    )
    .map_err(err)?;
    let id = conn.last_insert_rowid();
    // What the first profile started with.
    conn.execute(
        "INSERT INTO sidebar_views (profile_id, view, shown, position) VALUES
             (?1, 'review', 1, 0), (?1, 'waiting', 1, 1), (?1, 'later', 1, 2),
             (?1, 'notes', NULL, 3), (?1, 'done', 1, 4)",
        [id],
    )
    .map_err(err)?;
    conn.execute(
        "INSERT INTO extras (profile_id, name, enabled) VALUES (?1, 'prTracking', 0)",
        [id],
    )
    .map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(id)
}

fn changed(rows: usize) -> Result<()> {
    match rows {
        0 => Err("That profile no longer exists.".into()),
        _ => Ok(()),
    }
}

pub fn open(conn: &Connection, id: i64) -> Result<()> {
    let sql = "UPDATE profiles SET opened = (SELECT max(opened) + 1 FROM profiles) WHERE id = ?1";
    changed(conn.execute(sql, [id]).map_err(err)?)
}

pub fn rename(conn: &Connection, id: i64, name: &str) -> Result<()> {
    let name = clean_name(conn, name, Some(id))?;
    let sql = "UPDATE profiles SET name = ?2 WHERE id = ?1";
    changed(conn.execute(sql, (id, name)).map_err(err)?)
}

/// Deletes a profile with everything in it, for good. It can't be the open one, so
/// there's always one left, and it takes the profile's name to be sure.
pub fn delete(conn: &Connection, id: i64, name: &str) -> Result<()> {
    let profile: Option<(String, bool)> = conn
        .query_row(
            &format!("SELECT name, id = {OPEN} FROM profiles WHERE id = ?1"),
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(err)?;
    let Some((actual, open)) = profile else {
        return Err("That profile no longer exists.".into());
    };
    if open {
        return Err("Open another profile before deleting this one.".into());
    }
    if name.trim().to_lowercase() != actual.to_lowercase() {
        return Err(format!("Type “{actual}” to delete it."));
    }
    conn.execute("DELETE FROM profiles WHERE id = ?1", [id])
        .map(|_| ())
        .map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        items::{Day, Reschedule, View},
        sidebar,
    };
    use std::path::Path;

    fn db() -> Connection {
        crate::db::open(Path::new(":memory:")).unwrap()
    }

    /// Work, which is open, and Personal.
    fn two() -> (Connection, i64, i64) {
        let conn = db();
        let personal = create(&conn, " Personal ").unwrap();
        (conn, 1, personal)
    }

    fn titles(conn: &Connection, view: View) -> Vec<String> {
        let items = items::list(conn, view).unwrap();
        items.iter().map(|i| i.title().to_string()).collect()
    }

    #[test]
    fn starts_with_one_and_new_ones_get_their_own_color() {
        let (conn, ..) = two();
        for name in ["House", "Garden", "Band", "Sixth"] {
            create(&conn, name).unwrap();
        }
        let profiles = all(&conn).unwrap();
        let colors: Vec<_> = profiles.iter().map(|p| p.color.as_str()).collect();
        assert_eq!(colors, ["pink", "blue", "green", "violet", "amber", "pink"]);
        assert_eq!(
            (profiles[0].name.as_str(), profiles[0].open),
            ("Work", true)
        );
        assert_eq!(profiles[1].name, "Personal");
        assert!(profiles[1..].iter().all(|p| !p.open));
        for bad in ["", "  ", "work", "PERSONAL"] {
            assert!(create(&conn, bad).is_err(), "{bad}");
        }
        assert!(rename(&conn, 1, "personal").is_err());
        rename(&conn, 1, " WORK ").unwrap();
        assert_eq!(all(&conn).unwrap()[0].name, "WORK");
        assert!(rename(&conn, 99, "x").is_err());
        assert!(open(&conn, 99).is_err());
    }

    #[test]
    fn every_view_only_has_the_open_profiles_items() {
        let (conn, work, personal) = two();
        let views = [
            View::Inbox,
            View::Today,
            View::Waiting,
            View::Later,
            View::Notes,
            View::Digest,
        ];
        for (profile, name) in [(work, "w"), (personal, "p")] {
            open(&conn, profile).unwrap();
            for view in &views[..5] {
                items::create(&conn, name, *view).unwrap();
            }
            let done = items::create(&conn, name, View::Today).unwrap();
            items::set_closed(&conn, done.id(), Some(items::ClosedAs::Completed)).unwrap();
        }
        for (profile, name) in [(work, "w"), (personal, "p")] {
            open(&conn, profile).unwrap();
            for view in views.into_iter().chain([View::Done]) {
                let titles = titles(&conn, view);
                assert!(!titles.is_empty(), "{view:?}");
                assert!(titles.iter().all(|t| t == name), "{view:?}: {titles:?}");
            }
            assert_eq!(items::count(&conn, View::Today).unwrap(), 1);
        }
        let counts: Vec<_> = all(&conn)
            .unwrap()
            .iter()
            .map(|p| (p.today, p.items))
            .collect();
        assert_eq!(counts, [(1, 6), (1, 6)]);
    }

    #[test]
    fn sidebar_lists_and_extras_are_separate() {
        let (conn, work, personal) = two();
        let ideas = sidebar::create_list(&conn, "Ideas").unwrap();
        sidebar::set_pr_tracking(&conn, true).unwrap();
        sidebar::rename(&conn, View::Waiting, "On hold").unwrap();
        sidebar::set_shown(&conn, View::Later, false).unwrap();
        let sidebar = || serde_json::to_string(&sidebar::entries(&conn).unwrap()).unwrap();
        let before = sidebar();

        open(&conn, personal).unwrap();
        let fresh = db();
        assert_eq!(
            sidebar(),
            serde_json::to_string(&sidebar::entries(&fresh).unwrap()).unwrap()
        );
        // The same name is fine in another profile, but the list itself isn't there.
        let own = sidebar::create_list(&conn, "Ideas").unwrap();
        assert!(items::create(&conn, "x", View::List(ideas)).is_err());
        assert!(sidebar::set_shown(&conn, View::List(ideas), false).is_err());
        let names = |profile| -> Vec<i64> {
            let lists = sidebar::shown_lists(&conn, profile).unwrap();
            lists.iter().map(|l| l.id).collect()
        };
        assert_eq!((names(work), names(personal)), (vec![ideas], vec![own]));
        sidebar::arrange(&conn, &[View::Done, View::Later]).unwrap();

        open(&conn, work).unwrap();
        assert_eq!(sidebar(), before);
    }

    #[test]
    fn captures_go_to_the_chosen_profile() {
        let (conn, work, personal) = two();
        let ideas = sidebar::create_list(&conn, "Ideas").unwrap();
        items::capture(&conn, "dentist", "", Some(Day::Today), None, personal).unwrap();
        items::capture(&conn, "idea", "", None, Some(ideas), work).unwrap();
        assert!(items::capture(&conn, "x", "", None, Some(ideas), personal).is_err());
        assert!(items::capture(&conn, "x", "", None, None, 99).is_err());
        assert!(titles(&conn, View::Today).is_empty());
        assert_eq!(titles(&conn, View::List(ideas)), ["idea"]);
        assert_eq!(all(&conn).unwrap()[1].today, 1);
        open(&conn, personal).unwrap();
        assert_eq!(titles(&conn, View::Today), ["dentist"]);
    }

    #[test]
    fn moving_an_item_leaves_its_list_and_joins_the_end_of_today() {
        let (conn, _, personal) = two();
        let ideas = sidebar::create_list(&conn, "Ideas").unwrap();
        items::capture(&conn, "first", "", Some(Day::Today), None, personal).unwrap();
        let item = items::create(&conn, "moved", View::List(ideas)).unwrap();
        items::reschedule(&conn, item.id(), Reschedule::Today).unwrap();
        sidebar::set_pr_tracking(&conn, true).unwrap();
        items::set_pr(&conn, item.id(), items::PrState::Open).unwrap();

        items::set_profile(&conn, item.id(), personal).unwrap();
        assert!(titles(&conn, View::Review).is_empty());
        open(&conn, personal).unwrap();
        // PR tracking is off here, so it's a normal task.
        assert_eq!(titles(&conn, View::Today), ["first", "moved"]);
        assert!(items::set_profile(&conn, item.id(), 99).is_err());
    }

    #[test]
    fn deleting_takes_its_name_and_never_the_open_one() {
        let (conn, work, personal) = two();
        items::create(&conn, "kept", View::Today).unwrap();
        sidebar::create_list(&conn, "Kept").unwrap();
        open(&conn, personal).unwrap();
        let list = sidebar::create_list(&conn, "Places").unwrap();
        items::create(&conn, "gone", View::List(list)).unwrap();
        let undo = items::create(&conn, "undone", View::List(list)).unwrap();
        let undo = items::delete(&conn, undo.id()).unwrap().unwrap();
        assert!(delete(&conn, personal, "Personal").is_err());

        open(&conn, work).unwrap();
        for wrong in ["", "Work", "Persona"] {
            assert!(delete(&conn, personal, wrong).is_err(), "{wrong}");
        }
        assert_eq!(all(&conn).unwrap()[1].items, 1);
        delete(&conn, personal, " personal ").unwrap();
        assert!(delete(&conn, personal, "Personal").is_err());
        assert_eq!(all(&conn).unwrap().len(), 1);
        for table in ["items", "lists", "extras"] {
            let left: i64 = conn
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(left, 1, "{table}");
        }
        assert_eq!(titles(&conn, View::Today), ["kept"]);

        // Undoing a delete from it still brings the item back, in the open profile.
        items::restore(&conn, &undo).unwrap();
        assert_eq!(titles(&conn, View::Inbox), ["undone"]);
        assert!(delete(&conn, work, "Work").is_err());
    }
}
