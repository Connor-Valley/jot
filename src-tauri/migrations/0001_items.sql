CREATE TABLE items (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    title        TEXT NOT NULL,
    notes        TEXT NOT NULL DEFAULT '',
    kind         TEXT NOT NULL DEFAULT 'task' CHECK (kind IN ('task', 'note')),
    status       TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'done')),
    -- Local calendar date, YYYY-MM-DD.
    show_on      TEXT,
    waiting      INTEGER NOT NULL DEFAULT 0 CHECK (waiting IN (0, 1)),
    waiting_on   TEXT,
    later        INTEGER NOT NULL DEFAULT 0 CHECK (later IN (0, 1)),
    -- Timestamps are UTC, ISO 8601.
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    completed_at TEXT
);

CREATE INDEX idx_items_status_show_on ON items (status, show_on);
