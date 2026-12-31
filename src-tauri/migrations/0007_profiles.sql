-- Profiles, such as Work and Personal. Each has its own items, lists, sidebar and extras.
CREATE TABLE profiles (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL,
    -- One of the colors in theme.css.
    color      TEXT NOT NULL,
    -- Goes up each time one is opened, so the highest is the open one.
    opened     INTEGER NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
-- Everything from before goes in here.
INSERT INTO profiles (id, name, color, opened) VALUES (1, 'Work', 'pink', 1);

-- SQLite can't add these as NOT NULL, so the triggers make sure of it.
ALTER TABLE items ADD COLUMN profile_id INTEGER REFERENCES profiles (id) ON DELETE CASCADE;
ALTER TABLE lists ADD COLUMN profile_id INTEGER REFERENCES profiles (id) ON DELETE CASCADE;
UPDATE items SET profile_id = 1;
UPDATE lists SET profile_id = 1;
CREATE INDEX idx_items_profile ON items (profile_id);
CREATE INDEX idx_lists_profile ON lists (profile_id);
CREATE TRIGGER items_need_a_profile BEFORE INSERT ON items WHEN NEW.profile_id IS NULL
BEGIN SELECT RAISE(ABORT, 'An item needs a profile.'); END;
CREATE TRIGGER lists_need_a_profile BEFORE INSERT ON lists WHEN NEW.profile_id IS NULL
BEGIN SELECT RAISE(ABORT, 'A list needs a profile.'); END;

-- The same two tables as before, with a row for each profile.
ALTER TABLE sidebar_views RENAME TO old_sidebar_views;
CREATE TABLE sidebar_views (
    profile_id INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    view       TEXT NOT NULL,
    -- Your own name for it. Empty means the usual one.
    name       TEXT,
    -- Empty means it hasn't been chosen, and shows once it has items.
    shown      INTEGER CHECK (shown IN (0, 1)),
    position   INTEGER NOT NULL,
    PRIMARY KEY (profile_id, view)
);
INSERT INTO sidebar_views (profile_id, view, name, shown, position)
    SELECT 1, view, name, shown, position FROM old_sidebar_views;
DROP TABLE old_sidebar_views;

ALTER TABLE extras RENAME TO old_extras;
CREATE TABLE extras (
    profile_id INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    name       TEXT NOT NULL,
    enabled    INTEGER NOT NULL CHECK (enabled IN (0, 1)),
    PRIMARY KEY (profile_id, name)
);
INSERT INTO extras (profile_id, name, enabled) SELECT 1, name, enabled FROM old_extras;
DROP TABLE old_extras;
