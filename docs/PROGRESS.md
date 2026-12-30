# Progress

**Goal for now:** first usable build, which is milestones 1–3 plus basic today/tomorrow `show_on` dates.

## Milestones

- [x] 1. Scaffold: app runs, SQLite set up with the first migration (tag `milestone-1`)
- [ ] 2. Items and views ← next
- [ ] 3. Capture
- [ ] Basic today/tomorrow `show_on` dates (completes the first usable build)
- [ ] 4. Scheduling (the rest)
- [ ] 5. Editor
- [ ] 6. Tags, links, search
- [ ] 7. Polish

## Notes

- The app only shows a database status line so far. Milestone 2 replaces it, along with the `db_status` command.
- The `items` table has every field in the spec except tags and the exact-time alarm. Those get their own migrations in milestones 6 and 4, as do item links and full-text search in 6.

## Open decisions

- None.
