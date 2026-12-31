-- Features that are off until you switch them on in the settings.
CREATE TABLE extras (
    name    TEXT PRIMARY KEY,
    enabled INTEGER NOT NULL CHECK (enabled IN (0, 1))
);
INSERT INTO extras (name, enabled) VALUES ('prTracking', 0);

-- Where an item's pull request is, set by hand. While it's 'open', the item is in
-- In review instead of Today, and completed_at is when it was crossed off for that.
ALTER TABLE items ADD COLUMN pr_state TEXT CHECK (pr_state IN ('open', 'changesRequested', 'merged'));
ALTER TABLE items ADD COLUMN pr_link TEXT;

-- Only in the sidebar with PR tracking on. It starts right under Today.
INSERT INTO sidebar_views (view, shown, position) VALUES ('review', 1, 0);
