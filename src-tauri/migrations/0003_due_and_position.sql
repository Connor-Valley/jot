-- Optional due date: local calendar date, YYYY-MM-DD.
ALTER TABLE items ADD COLUMN due_on TEXT;
-- Place in Today, counting up. Empty until the item is on Today and something changes.
ALTER TABLE items ADD COLUMN position INTEGER;
