# Progress

**Goal for now:** first usable build, which is milestones 1–3 plus basic today/tomorrow `show_on` dates.

## Milestones

- [x] 1. Scaffold: app runs, SQLite set up with the first migration (tag `milestone-1`)
- [x] 2. Items and views: create, edit, complete and delete items; all sidebar views except tags (tag `milestone-2`)
- [x] 3. Capture: global hotkey, floating capture window, menu bar icon (tag `milestone-3`)
- [x] Basic today/tomorrow `show_on` dates (completes the first usable build)
- [x] Installable app: `pnpm build:app`, steps in [INSTALL.md](INSTALL.md)
- [ ] 4. Scheduling (the rest) ← next
- [ ] 5. Editor
- [ ] 6. Tags, links, search
- [ ] 7. Polish

## Notes

- Typing in a view creates the item there: Today dates it today, Upcoming tomorrow, and Later, Waiting and Notes set their own flag or type.
- The item editor has plain fields for the date, waiting and later. It also has today/tomorrow buttons. Keyboard shortcuts and the digest are still to come.
- Quick capture is `Cmd+Shift+J` (`Cmd+Option+Shift+J` in dev builds), set in `src-tauri/src/capture.rs`. Making it configurable comes with the settings screen in milestone 7. In the window, `Enter` saves, `Shift+Enter` opens notes (then adds lines), `Cmd+1/2/3` picks inbox/today/tomorrow, `Escape` discards, and the hotkey puts it away but keeps the draft.
- Closing a window only hides it, so the hotkey and menu bar icon keep working. `Cmd+Q` quits.
- Known limitation, accepted by Connor: the capture window doesn't appear over full-screen apps. A fix would probably need an NSPanel, which means a new dependency.
- Not tested automatically: the physical hotkeys, the menu bar icon, and opening Jot from Applications.
- A date and "later" replace each other. Undated notes show only in Notes, not Inbox, because they can't be completed.
- The `items` table has every field in the spec except tags and the exact-time alarm. Those get their own migrations in milestones 6 and 4, as do item links and full-text search in 6.
- The app icon's source is `src-tauri/app-icon.svg`; its four colors are at the top of the file. To change it, export it to `src-tauri/app-icon.png` (1024×1024, transparent) and run `pnpm tauri icon src-tauri/app-icon.png`, then delete the generated `android` and `ios` folders.

## Later ideas

- Color schemes to pick from, with an app icon that matches. After the core features are done.

## Open decisions

- None.
