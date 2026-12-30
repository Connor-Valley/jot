# Progress

**Goal for now:** first usable build, which is milestones 1–3 plus basic today/tomorrow `show_on` dates.

## Milestones

- [x] 1. Scaffold: app runs, SQLite set up with the first migration (tag `milestone-1`)
- [x] 2. Items and views: create, edit, complete and delete items; all sidebar views except tags (tag `milestone-2`)
- [ ] 3. Capture ← next
- [ ] Basic today/tomorrow `show_on` dates (completes the first usable build)
- [ ] 4. Scheduling (the rest)
- [ ] 5. Editor
- [ ] 6. Tags, links, search
- [ ] 7. Polish

## Notes

- Typing in a view creates the item there: Today dates it today, Upcoming tomorrow, and Later, Waiting and Notes set their own flag or type.
- The item editor has plain fields for the date, waiting and later. The today/tomorrow buttons, keyboard shortcuts and digest are still to come.
- A date and "later" replace each other. Undated notes show only in Notes, not Inbox, because they can't be completed.
- The `items` table has every field in the spec except tags and the exact-time alarm. Those get their own migrations in milestones 6 and 4, as do item links and full-text search in 6.

## Open decisions

- None.
