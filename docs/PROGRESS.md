# Progress

**Goal for now:** the redesign agreed on 2026-12-30 ([plan](https://claude.ai/artifact/5cxPHjbvmPo3Xbr32sFoxQ), [mockups](https://claude.ai/artifact/3EMPmMuWK4AFWKtiqJkp9k)), before milestones 6 and 7. The spec has been updated to match.

**Where things stand (2026-12-31):** milestones 1–5 are done, tried and approved by Connor. The redesign (steps 1 to 5 and the new look) is done and approved too, and released in 0.3.0 with everything else marked approved below. Each step gets its own thread and waits for Connor's go-ahead. The 9:00 digest opening has only been tested with a simulated missed 9:00, so ask whether it opened.

## Milestones

- [x] 1. Scaffold: app runs, SQLite set up with the first migration (tag `milestone-1`)
- [x] 2. Items and views: create, edit, complete and delete items; all sidebar views except tags (tag `milestone-2`)
- [x] 3. Capture: global hotkey, floating capture window, menu bar icon (tag `milestone-3`)
- [x] Basic today/tomorrow `show_on` dates (completes the first usable build)
- [x] Installable app: `pnpm build:app`, steps in [INSTALL.md](INSTALL.md)
- [x] 4. Scheduling: keyboard shortcuts, morning digest, optional alarms (tag `milestone-4`)
- [x] 5. Editor: live markdown, highlighted code blocks (tag `milestone-5`)
- [x] Downloadable releases: a version tag makes GitHub build and publish a release, steps in [RELEASING.md](RELEASING.md)
- [x] Quick fixes after the first day of use: clickable links, add bar opens the notes, markdown in quick capture, indenting. Tried and approved by Connor on 2026-12-30
- [x] Redesign 1. Rolling Today: no overdue, your own order, Completed today, optional due dates (tag `redesign-1`). Tried and approved by Connor on 2026-12-30
- [x] Redesign 2. Adding and finishing: New button, Not planned, tidier item buttons, `W` takes an item off Today (tag `redesign-2`). Tried and approved by Connor on 2026-12-30
- [x] New look, "Cat" ([mockups](https://claude.ai/artifact/39dYe77mFpUfGaG3qjbF9e), picked by Connor on 2026-12-30): pink sidebar, rounded cards, one floating bar per item, cat ears on quick capture. Tried and approved by Connor on 2026-12-30
- [x] Redesign 3. Lists and sidebar: own lists, hide, rename and reorder, Later absorbs Upcoming, lists in quick capture, draggable dividers, the window reopens where it was (tag `redesign-3`)
- [x] Redesign 4. PR tracking: extras in Settings, PR open, In review, the new digest (tag `redesign-4`). Tried and approved by Connor on 2026-12-30
- [x] Quick delete with undo: a key or a trash icon, no confirm. Tried and approved by Connor on 2026-12-30
- [x] The page itself no longer scrolls, and finished items are crossed off with when they were finished. Tried and approved by Connor on 2026-12-30
- [x] Redesign 5. Profiles: switcher, picker in quick capture, digest line for other profiles, and Settings at the full width (tag `redesign-5`). Tried and approved by Connor on 2026-12-31
- [x] A finished item no longer shows "Waiting on". Tried and approved by Connor on 2026-12-31
- [x] Everyday fixes: window dragging, quick capture on its own, calmer notes, the cursor and checkboxes in notes, "Completed today" folds, Monday, the day a PR was opened. Tried and approved by Connor on 2027-01-01
- [ ] Self-updating: Jot downloads a new version and offers "Update ready" by the settings icon. A test app updated itself in Applications on 2027-01-01. Connor tried the update window on 2027-01-01 and approved it. The real signing key is made, and GitHub has it. 0.4.0 is the first release with it, which everyone installs by hand. Next: see an installed 0.4.0 update itself to the version after it
- [ ] 6. Links between items, search (tags dropped for now)
- [ ] 7. Polish

## Notes

- An item is on Today from its `show_on` day or its due date, whichever is sooner (`listDay`). `show_on` is also the day in "On your list since", so `T` on an item that's already there leaves it alone.
- `position` is Today's order. Every change to items first gives positions to whatever is on Today (`arranged` in `items.rs`), so items that arrive overnight or are added go to the end. Leaving Today clears it. `Option+Up/Down` or dragging moves an item.
- A due date keeps an item on Today, even with `M` or `L`, and Jot says so. With a future due date, it's in Later under that day.
- Anything finished today shows under "Completed today", including items that weren't on Today. The counts leave those out.
- Setting an alarm on a carried-over item puts it on today's date, because alarms ring on the `show_on` day.
- Before a migration, Jot saves a copy such as `jot-backup-v2.db` next to the database (`db.rs`). If that fails, nothing is migrated.
- Marking an item as waiting clears a `show_on` of today or earlier, and its alarm, so it leaves Today. A later day stays and brings it back, and `T` puts a waiting item on Today. A due date that has come keeps it there, and Jot says so. Items already waiting on Today before this change stay until they're moved.
- New (`Cmd+N`) opens a blank item for the view: Today dates it today, Later, Waiting and Notes set their own flag or type, and a list puts it in that list. From Done and In review it goes to Inbox, from the digest to Today, and from Settings to the view that was open before.
- With nothing selected, the right side is a blank item for the view, the same page New opens. It doesn't take the keyboard, and clicking into it starts the item. On the digest it adds to Today without leaving the digest. Done and In review show a message instead.
- A blank item is only in the editor (id 0 in `App.vue`) until it has a title or notes. From then on it saves as you type. Erasing all of it removes it again, and `Escape` drops a blank one. Notes without a title get the title "New item".
- `closed_as` says how an item was finished: `completed` or `notPlanned` (`X`). Both have the status `done`, so both are in Done and under "Completed today", where Not planned ones are labelled. Items finished before this count as completed.
- A finished item is crossed off everywhere. In Done its row says which day ("Completed yesterday"), and the open item says the time too, from `completed_at`. Reopening clears that time.
- Every color is in `src/theme.css`, so a color scheme only has to replace those. The app icon keeps its own colors.
- An open item has one floating bar: Done, a calendar menu (today, tomorrow, later, pick a date, no date) and a "..." menu for the rest. Its day is written under the title, and due date, alarm and waiting fields show only when used. The list button puts it in a list or makes a new one. With two or more profiles, "Move to Personal" is in the "..." menu.
- An item is in one list at most (`list_id`). It stays out of Inbox but can be on Today, in Later (with a date) or in Waiting at the same time, with its list's name on it. A list replaces the `later` flag, so `L` on a list item means "Back to list".
- `Delete` (Backspace) or the trash icon on a row deletes an item without asking, and the "..." menu's Delete does too. A line under the list offers Undo for 8 seconds. `Cmd+Z` outside a text field undoes deletes one at a time, latest first, until Jot quits.
- Undo needs no table: the app keeps each deleted row, with every column, in memory (`Trash` in `lib.rs`), and `restore` in `items.rs` puts it back. New columns come along by themselves. Erasing all the text of a new item isn't something to undo.
- Deleting a list in Settings still asks first, and can't be undone.
- PR tracking is a row in the `extras` table, off at first. While it's on, the `sidebar` command includes In review, and that's how the frontend knows. Switching it on always shows In review again.
- `P` marks a task PR open (`pr_state` `open`) and puts the cursor in the link field. It's crossed off under "Completed today", then only in In review and the digest, not in Inbox, Waiting, Later or its list. Its alarm doesn't ring and a due date doesn't bring it back. The status stays `open`, and `completed_at` holds when it was crossed off.
- `P` again means changes requested: back on Today as of today, at the end, with waiting and the alarm cleared. `Cmd+Enter` or Merged completes it, labelled "PR merged". Unticking it under "Completed today" undoes PR open and puts it back in its place. `T`, `M`, `N`, `L`, `D` and `W` do nothing in review, and Jot says so.
- A task with a PR has a small PR icon at the right end of its row: amber with changes requested, in every view, and grey under "Completed today" while the PR is open. In review rows have the icon instead of a checkbox already. Clicking it opens the PR without selecting the task, or puts the cursor in the link field if there's no link to open. Connor didn't want a colored tag.
- In review, the bar's Done button says Merged, and the calendar menu becomes a menu of the PR's steps, so there are no extra buttons.
- Switching PR tracking off changes no items (`IN_REVIEW` in `items.rs` checks the setting), so they're back where they were, and switching it on again puts them back in review. Links always stay.
- PR tracking never contacts GitHub. The link is only text, with a button that opens it in the browser.
- What an item was waiting on is hidden once it's finished or in review, but kept, so it's back after Reopen.
- Everything belongs to a profile (`profile_id` on items and lists, and part of the key of `sidebar_views` and `extras`). Migration 7 put everything from before into the first one, named Work. The open profile is the one with the highest `profiles.opened` (`OPEN` in `profiles.rs`), and every view, count and list is for that one.
- With one profile, Jot looks as it did before, apart from a Profiles section in Settings. With two or more, the heading at the top of the sidebar is the switcher, or the profile's initial when the sidebar is collapsed. Switching goes to that profile's Today.
- A new profile gets the color the fewest others have: pink, blue, green, violet or amber (`src/theme.css`, chosen by `data-color`). Picking colors comes later, with color schemes.
- Quick capture starts on the open profile. Its profile menu or `Cmd+P` changes it for that note only.
- The digest and the menu bar icon's tooltip add "2 for today in Personal" for other profiles that have something. The number in the menu bar is the open profile's. Alarms ring for every profile, and clicking one opens its profile. The 9:00 digest opens if any profile has something for today.
- Deleting a profile deletes its items and lists, with no undo. The open one can't be deleted, and one with items in it asks for its name.
- Database version 7 can't be opened by older builds. The copy from before is `jot-backup-v6.db`.
- The digest's title is a greeting for the time of day. Open PRs come before what's waiting.
- Deleting a list keeps its items (`ON DELETE SET NULL`), so ones without a date go back to Inbox.
- The sidebar comes from the `sidebar` command (`sidebar.rs`): Inbox and Today, which never change, then `sidebar_views`, then `lists`. Views and lists are ordered separately, because the Cat look has lists under their own heading. Notes has no choice stored at first (`shown` is empty), so it appears once there's a note.
- A hidden view or list still works. It's in the sidebar while it's open, such as after "Show" on a moved item. Hidden lists aren't offered in the item's list menu or in quick capture.
- Settings (`Cmd+,` or the icon at the bottom of the sidebar) opens in place of the list and the open item, at the full width. Each section is a card: two columns when there's room, one in a narrow window, and at most 1040 points wide. New sections (shortcuts, digest time, themes) go in the right column of `SidebarSettings.vue`. The divider's place is kept for when Settings closes.
- The digest isn't in the sidebar. It opens at 9:00, with `Cmd+Shift+U`, from the icon next to the date on Today and from the menu bar icon.
- The dividers' limits and usual widths are at the top of `src/columns.ts`. The sidebar is kept in points and the open item as a share of the rest, in the webview's `localStorage`. Double-clicking a divider resets it, and the arrow keys move a focused one. `Ctrl+Cmd+S`, the button next to Settings, or dragging it narrow collapses the sidebar to icons; lists show their first letter or emoji.
- `frame.rs` saves the main window's place and size to a small `window` file (`window-dev` in dev builds) next to the database when the window loses focus or closes, and when Jot quits. A window that would be off every screen opens centered on the first one. It isn't saved in full screen. The window starts hidden (`visible: false`) so it doesn't jump.
- `PopMenu.vue` is the menu for the bar and quick capture. It handles the arrows, `Tab` and `Escape` itself; other shortcut keys still work while it's open.
- The main window has no title bar (`titleBarStyle: Overlay`). The sidebar, the heading and a strip along the top move it (`data-tauri-drag-region`).
- `src/cursor.ts` takes the cursor out of text fields while a window is inactive, and puts it back after. macOS 27 otherwise attaches Siri's writing panel to the field about a second after the window is left, and that panel gets the keyboard the next time Jot comes forward. Turning off Writing Tools on the webview (`writingToolsBehavior`) doesn't prevent it. To see it happen: Console, category `CampoLightweightUI`.
- The quick capture window is bigger than its box, to fit the ears and a shadow drawn in CSS. Its starting size is in both `capture.rs` and `Capture.vue`, and it grows for notes and the menu, which gets longer with more lists.
- The colored line around the popup and its ears is see-through, so it's faint but the ears still show over dark apps. Save has the same color. `--edge-strength` in `src/style.css` sets how strong both are.
- Connor found the first bright pink (`#ff6480`) too bold, so pink is a dusty one now, and New has the quiet `--accent-soft` in every color. The app icon still has the bright pink.
- With an item selected: `T` today, `M` tomorrow, `N` the coming Monday (a week away on a Monday), `D` date, `L` later, `W` waiting, `P` PR open (with PR tracking on), `X` not planned, `Cmd+Enter` complete or reopen. Up and Down move through the list, and `Escape` leaves a text field so the letters work again. An item that leaves the view hands the selection to the next one, except after `W`, which asks what it's waiting on. A line above the list says where it went, with a button to follow it. Changing the date, later, waiting or type in the editor instead switches to the item's new view and keeps it open.
- The digest is its own screen, not a notification (Connor's change from the spec): missed due dates, the rest of today, open PRs, anything else waiting, and how many Inbox items have no date. It opens at 9:00 (`DIGEST_TIME` in `src-tauri/src/reminders.rs`; configurable with the settings screen in milestone 7) unless Today is empty, and waits if quick capture is open. `Cmd+Shift+U` (`Cmd+Option+Shift+U` in dev builds; `DIGEST_KEY` in `src-tauri/src/capture.rs`) or "Show Digest Now" in the menu bar icon's right-click menu opens it at any time.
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
- Quick capture is `Cmd+Shift+J` (`Cmd+Option+Shift+J` in dev builds), set in `src-tauri/src/capture.rs`. Making it configurable comes with the settings screen in milestone 7. In the window, `Enter` saves, `Shift+Enter` opens notes (then adds lines), `Cmd+1` to `Cmd+4` picks inbox, today, tomorrow or Monday and `Cmd+5` to `Cmd+9` your lists, `Escape` discards, and the hotkey puts it away but keeps the draft.
- Closing a window only hides it, so the hotkey and menu bar icon keep working. `Cmd+Q` quits.
- Quick capture is a macOS panel that takes the keyboard without making Jot the active app, so the main window stays where it is and the app in front stays in front. `src-tauri/src/panel.rs` converts the window through the Objective-C runtime, which needs no new dependency. One of its calls (`_setPreventsActivation:`) isn't public, and is skipped if macOS drops it.
- Known limitation, accepted by Connor: the capture window doesn't appear over full-screen apps. Now that it's a panel it might, but that hasn't been tried.
- Space between lines in notes comes only from CSS padding, by what each line is (`cm-item`, `cm-heading`, `cm-blank`). Nested list items start under the text of the one they're in, whatever their spaces. `editor.ts` draws its own cursor, because the browser's is as tall as the line.
- "Completed today" is folded at first, and the choice is kept in `localStorage` (`completedShown`). The arrow keys skip it while it's folded.
- Clicking "PR opened today" opens a calendar right there, from a see-through date field over the text, and it closes once a day is picked (Connor didn't want a separate field for it). The day is the date part of `completed_at`. A PR from an earlier day isn't under "Completed today".
- Only text fields, notes and error messages can be selected, so moving the window never highlights a heading.
- A Focus such as Do Not Disturb or Sleep hides Jot's banners unless Jot is allowed in that Focus. The notification still lands in Notification Center.
- Not tested automatically: the physical hotkeys, the menu bar icon, real notifications and clicking them, the date picker popup, a clicked link (or the PR's button) reaching the browser, `Cmd+Z` from a real keyboard, opening Jot from Applications, and the window reopening after `Cmd+Q` or on a second screen.
- A date and "later" replace each other. Undated notes show only in Notes, not Inbox, because they can't be completed.
- The `items` table has every field in the spec except tags. Item links and full-text search get their own migration in milestone 6.
- The app icon's source is `src-tauri/app-icon.svg`; its four colors are at the top of the file. To change it, export it to `src-tauri/app-icon.png` (1024×1024, transparent) and run `pnpm tauri icon src-tauri/app-icon.png`, then delete the generated `android` and `ios` folders.
- The menu bar icon's source is `src-tauri/tray-icon.svg` (a slit-eyed cat with shoulders, picked by Connor). To change it, export it to `src-tauri/icons/tray.png` at 44×44, in black on transparent, and macOS colors it for the menu bar.
- Updates (`src-tauri/src/updates.rs`) are looked for at launch and every 3 hours, and only offered once downloaded with the right signature. Dev builds never check. macOS lets Jot replace itself in Applications without Apple signing.
- The version is only in `package.json`. `tauri.conf.json` points to it, and the one in `Cargo.toml` isn't used.
- Releases are ad-hoc signed and not notarized (Connor chose not to pay for an Apple Developer account), so macOS blocks the first launch. [DOWNLOAD.md](DOWNLOAD.md) has the steps for people installing it.

## Later ideas

- Color schemes to pick from, with an app icon that matches. After the core features are done.
- A calendar that matches the app's look, from a good library, instead of the Mac's own date picker (Connor's idea).

## Open decisions

- None.
