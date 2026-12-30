-- Optional exact-time alarm: local time of day, HH:MM, on the item's show_on date.
ALTER TABLE items ADD COLUMN alarm_time TEXT;
