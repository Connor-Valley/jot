# Progress

**Goal for now:** the redesign agreed on 2026-12-30 ([plan](https://claude.ai/artifact/5cxPHjbvmPo3Xbr32sFoxQ), [mockups](https://claude.ai/artifact/3EMPmMuWK4AFWKtiqJkp9k)), before milestones 6 and 7. The spec has been updated to match.

**Where things stand (2026-12-30):** milestones 1–5 are done, tried and approved by Connor. Redesign steps 1 and 2 and the new look are done and approved too. Each step gets its own thread and waits for Connor's go-ahead. The 9:00 digest opening has only been tested with a simulated missed 9:00, so ask whether it opened.

## Milestones

- [x] 1. Scaffold: app runs, SQLite set up with the first migration (tag `milestone-1`)
- [x] 2. Items and views: create, edit, complete and delete items; all sidebar views except tags (tag `milestone-2`)
- [x] 3. Capture: global hotkey, floating capture window, menu bar icon (tag `milestone-3`)
- [x] Basic today/tomorrow `show_on` dates (completes the first usable build)
- [x] Installable app: `pnpm build:app`, steps in [INSTALL.md](INSTALL.md)
- [x] 4. Scheduling: keyboard shortcuts, morning digest, optional alarms (tag `milestone-4`)
- [x] 5. Editor: live markdown, highlighted code blocks (tag `milestone-5`)
- [ ] Downloadable releases: a version tag makes GitHub build a draft release, steps in [RELEASING.md](RELEASING.md). Set up, but the first release hasn't been built yet
- [x] Quick fixes after the first day of use: clickable links, add bar opens the notes, markdown in quick capture, indenting. Tried and approved by Connor on 2026-12-30, not in a release yet
- [x] Redesign 1. Rolling Today: no overdue, your own order, Completed today, optional due dates (tag `redesign-1`). Tried and approved by Connor on 2026-12-30, not in a release yet
- [x] Redesign 2. Adding and finishing: New button, Not planned, tidier item buttons, `W` takes an item off Today (tag `redesign-2`). Tried and approved by Connor on 2026-12-30, not in a release yet
- [x] New look, "Cat" ([mockups](https://claude.ai/artifact/39dYe77mFpUfGaG3qjbF9e), picked by Connor on 2026-12-30): pink sidebar, rounded cards, one floating bar per item, cat ears on quick capture. Tried and approved by Connor on 2026-12-30, not in a release yet
- [ ] Redesign 3. Lists and sidebar: own lists, hide, rename and reorder, Later absorbs Upcoming, lists in quick capture ← next
- [ ] Redesign 4. PR tracking: extras in Settings, PR open, In review, the new digest
- [ ] Redesign 5. Profiles: switcher, picker in quick capture, digest line for other profiles
- [ ] 6. Links between items, search (tags dropped for now)
- [ ] 7. Polish

## Notes

- An item is on Today from its `show_on` day or its due date, whichever is sooner (`listDay`). `show_on` is also the day in "On your list since", so `T` on an item that's already there leaves it alone.
- `position` is Today's order. Every change to items first gives positions to whatever is on Today (`arranged` in `items.rs`), so items that arrive overnight or are added go to the end. Leaving Today clears it. `Option+Up/Down` or dragging moves an item.
- A due date keeps an item on Today, even with `M` or `L`, and Jot says so. With only a future due date, it's in Upcoming under that day. With Later on as well, it's in Later until then.
- Anything finished today shows under "Completed today", including items that weren't on Today. The counts leave those out.
- Setting an alarm on a carried-over item puts it on today's date, because alarms ring on the `show_on` day.
- Before a migration, Jot saves a copy such as `jot-backup-v2.db` next to the database (`db.rs`). If that fails, nothing is migrated.
- Marking an item as waiting clears a `show_on` of today or earlier, and its alarm, so it leaves Today. A later day stays and brings it back, and `T` puts a waiting item on Today. A due date that has come keeps it there, and Jot says so. Items already waiting on Today before this change stay until they're moved.
- New (`Cmd+N`) opens a blank item for the view: Today dates it today, Upcoming tomorrow, and Later, Waiting and Notes set their own flag or type. From Done it goes to Inbox, and from the digest to Today.
- With nothing selected, the right side is a blank item for the view, the same page New opens. It doesn't take the keyboard, and clicking into it starts the item. On the digest it adds to Today without leaving the digest. Done shows a message instead.
- A blank item is only in the editor (id 0 in `App.vue`) until it has a title or notes. From then on it saves as you type. Erasing all of it removes it again, and `Escape` drops a blank one. Notes without a title get the title "New item".
- `closed_as` says how an item was finished: `completed` or `notPlanned` (`X`). Both have the status `done`, so both are in Done and under "Completed today", where Not planned ones are labelled. Items finished before this count as completed.
- Every color is in `src/theme.css`, so a color scheme only has to replace those. The app icon keeps its own colors.
- An open item has one floating bar: Done, a calendar menu (today, tomorrow, later, pick a date, no date) and a "..." menu for the rest. Its day is written under the title, and due date, alarm and waiting fields show only when used. The mockup's list button, profile name and In review are left out until those features exist.
- `PopMenu.vue` is the menu for the bar and quick capture. It handles the arrows, `Tab` and `Escape` itself; other shortcut keys still work while it's open.
- The main window has no title bar (`titleBarStyle: Overlay`). The sidebar, the heading and a strip along the top move it (`data-tauri-drag-region`).
- The quick capture window is bigger than its box, to fit the ears and a shadow drawn in CSS. Its starting size is in both `capture.rs` and `Capture.vue`, and it grows for notes and the menu.
- With an item selected: `T` today, `M` tomorrow, `D` date, `L` later, `W` waiting, `X` not planned, `Cmd+Enter` complete or reopen. Up and Down move through the list, and `Escape` leaves a text field so the letters work again. An item that leaves the view hands the selection to the next one, except after `W`, which asks what it's waiting on. A line above the list says where it went, with a button to follow it. Changing the date, later, waiting or type in the editor instead switches to the item's new view and keeps it open.
- The digest is its own screen, not a notification (Connor's change from the spec): missed due dates, the rest of today, anything else waiting, and how many Inbox items have no date. It opens at 9:00 (`DIGEST_TIME` in `src-tauri/src/reminders.rs`; configurable with the settings screen in milestone 7) unless Today is empty, and waits if quick capture is open. `Cmd+Shift+U` (`Cmd+Option+Shift+U` in dev builds; `DIGEST_KEY` in `src-tauri/src/capture.rs`) or "Show Digest Now" in the menu bar icon's right-click menu opens it at any time.
- Only alarms send notifications. macOS hides those while Jot is in front, so Jot also shows the alarm above the list.
- An alarm is a time on the item's `show_on` day (`alarm_time`), so it moves with the date. It's saved with the Set alarm button, not as you type.
- Jot must be running for both. `last-check` next to the database holds when reminders were last checked, so ones missed while Jot was closed or the Mac slept come once, late.
- Dev builds print notifications to the terminal instead of sending them, because the plugin would send them as Terminal and could trigger a permission prompt.
- The notes editor (`src/editor.ts`) only styles text, and nothing rewrites a note on open or save. Markdown symbols are hidden except where the cursor is, like Obsidian (Connor's choice). `- [ ]` shows a checkbox, and clicking it changes that one character. `Enter` continues a list without ever adding a blank line, `Shift+Enter` adds a line to the same item, `Escape` leaves.
- `Tab` and `Shift+Tab` move a list item one level, along with everything inside it, and renumber. A list's first item can't be indented, because there's nothing to put it under. Wrapped lines start under the item's text; `editor.ts` measures that, since the font isn't monospaced.
- A plain click on a link opens it (`http`, `https`, `mailto` and `www.` only). To edit one, click beside it or move in with the arrow keys. Pasting an address over selected text makes that text the link.
- Enter in an item's title goes on to its notes. In quick capture it saves.
- Code blocks without a language are highlighted as JSON. JSON pasted outside a block is shown as code too, so no symbol inside it is hidden. Pasted Windows line endings become plain ones, as in any text field.
- `Cmd+Shift+F` or the Expand button makes the open item fill Jot's window (not macOS full screen). `Escape` leaves the text first, then goes back. While expanded, moving or completing the item keeps it open, and the arrows don't change items.
- Indented lines, `---` under a line, and HTML are left as plain text on purpose, so quick notes don't turn into code or headings.
- Quick capture's notes use the same editor. `Enter` saves there, so `Shift+Enter` does what `Enter` does in the main window, such as continuing a list.
- Quick capture is `Cmd+Shift+J` (`Cmd+Option+Shift+J` in dev builds), set in `src-tauri/src/capture.rs`. Making it configurable comes with the settings screen in milestone 7. In the window, `Enter` saves, `Shift+Enter` opens notes (then adds lines), `Cmd+1/2/3` picks inbox/today/tomorrow, `Escape` discards, and the hotkey puts it away but keeps the draft.
- Closing a window only hides it, so the hotkey and menu bar icon keep working. `Cmd+Q` quits.
- Known limitation, accepted by Connor: the capture window doesn't appear over full-screen apps. A fix would probably need an NSPanel, which means a new dependency.
- A Focus such as Do Not Disturb or Sleep hides Jot's banners unless Jot is allowed in that Focus. The notification still lands in Notification Center.
- Not tested automatically: the physical hotkeys, the menu bar icon, real notifications and clicking them, the date picker popup, a clicked link reaching the browser, and opening Jot from Applications.
- A date and "later" replace each other. Undated notes show only in Notes, not Inbox, because they can't be completed.
- The `items` table has every field in the spec except tags. Item links and full-text search get their own migration in milestone 6.
- The app icon's source is `src-tauri/app-icon.svg`; its four colors are at the top of the file. To change it, export it to `src-tauri/app-icon.png` (1024×1024, transparent) and run `pnpm tauri icon src-tauri/app-icon.png`, then delete the generated `android` and `ios` folders.
- The version is only in `package.json`. `tauri.conf.json` points to it, and the one in `Cargo.toml` isn't used.
- Releases are ad-hoc signed and not notarized (Connor chose not to pay for an Apple Developer account), so macOS blocks the first launch. [DOWNLOAD.md](DOWNLOAD.md) has the steps for people installing it.

## Later ideas

- Color schemes to pick from, with an app icon that matches. After the core features are done.

## Open decisions

- None.
