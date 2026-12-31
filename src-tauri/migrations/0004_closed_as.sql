-- How a finished item was closed. Empty while it's open.
ALTER TABLE items ADD COLUMN closed_as TEXT CHECK (closed_as IN ('completed', 'notPlanned'));
UPDATE items SET closed_as = 'completed' WHERE status = 'done';
