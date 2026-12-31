-- Lists you make. New ones go to the end of the sidebar.
CREATE TABLE lists (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL,
    shown      INTEGER NOT NULL DEFAULT 1 CHECK (shown IN (0, 1)),
    position   INTEGER NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

-- The list an item is in, if any. Deleting a list keeps its items.
ALTER TABLE items ADD COLUMN list_id INTEGER REFERENCES lists (id) ON DELETE SET NULL;
CREATE INDEX idx_items_list ON items (list_id);

-- The built-in views that can be changed. Inbox and Today always come first.
CREATE TABLE sidebar_views (
    view     TEXT PRIMARY KEY,
    -- Your own name for it. Empty means the usual one.
    name     TEXT,
    -- Empty means it hasn't been chosen, and shows once it has items.
    shown    INTEGER CHECK (shown IN (0, 1)),
    position INTEGER NOT NULL
);
INSERT INTO sidebar_views (view, shown, position) VALUES
    ('waiting', 1, 1),
    ('later', 1, 2),
    ('notes', NULL, 3),
    ('done', 1, 4);
