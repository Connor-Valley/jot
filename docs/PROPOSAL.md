# Jot — Project Proposal

A fast, personal capture-and-follow-up app for macOS. Jot replaces a mix of Obsidian daily notes and a Slack self-DM with one place to dump quick notes during meetings and have them come back on the right day.

## Why this exists

What hasn't worked so far:

- **Slack self-DM:** fast to type into during meetings, but things get buried and nothing can be checked off.
- **Obsidian:** not at hand during meetings, notes end up scattered across daily notes, the master to-do list gets cluttered, and it feels clunky to write in.
- **Existing apps (Things 3, TickTick, Todoist):** either too expensive or not quite the right shape.

How I actually work (observed from a couple weeks of notes):

- Most captures happen **during meetings** and at the **end of the day** to plan tomorrow.
- Most items are **a task plus context**: a one-line to-do with sub-bullets explaining why, what a coworker suggested, how it might be implemented.
- Some items aren't tasks at all. They're **notes to remember** for an upcoming ticket.
- Many items are **waiting on something**: "once a coworker is back," "once the backfill completes," "once this can be merged."
- I set "reminders" for **9am on a day** just so the item shows up that morning. I don't actually want an alarm. I want it to **appear on that day**.
- A single master list doesn't work because it mixes now, later, waiting, and reference items.
- I sometimes paste **JSON blobs or code** I need to keep briefly.
- I tag work items with **PR status** (e.g. `#pr/review`, `#pr/awaiting-review`) and link today's notes back to an item from a previous day.

## Core principles

1. **Capture beats everything.** One keystroke from any app, type, hit Enter, gone. It must be faster than switching to Slack.
2. **Things come back on their day.** Items have a "show on" date, not an alarm.
3. **Separate now from later.** Today only shows what's relevant today.
4. **Context lives with the item.** Every item has a markdown notes field.
5. **Small and fast.** No projects, boards, habits, or calendars.

## v1 features

### Quick capture
- Global hotkey (default `Cmd+Shift+J`, configurable) opens a small floating capture window over any app.
- First line is the title. `Shift+Enter` expands a notes field. `Enter` saves and closes.
- Lightweight inline tokens (nice-to-have in v1, required by v1.1):
  - Dates: `today`, `tomorrow`, weekday names (`fri`), `12/30`
  - `#tag` for tags
  - `#waiting` marks the item as waiting
- New items with no date land in **Inbox**.
- Menu bar icon showing today's open count; clicking it opens the main window.

### Items
- Fields: title, notes (markdown), kind (`task` or `note`), status (`open`/`done`), `show_on` date (optional), waiting flag plus optional "waiting on" text, `later` flag, tags, created/updated/completed timestamps.
- `note` items have no checkbox. They're for context to remember, such as a coworker's thoughts on an upcoming ticket.
- Checklists inside an item's notes using markdown `- [ ]` (no nested item hierarchy in v1).
- Optional exact-time alarm on an item (rarely used; off by default).

### Views (sidebar)
- **Inbox:** captured items with no date and no waiting or later flag.
- **Today:** open items with `show_on` on or before today. Overdue items stay here until handled, visually marked.
- **Upcoming:** items with a future `show_on`, grouped by date.
- **Waiting:** items flagged waiting, showing what they're waiting on.
- **Later:** someday items, out of sight until moved.
- **Notes:** all `note` items.
- **Done:** completed items, most recent first.
- **Tag views:** click a tag to filter (e.g. all `#pr/*`).

### Scheduling shortcuts (main window, item selected)
- `T` today, `M` tomorrow (for end-of-day planning), `D` pick a date, `W` toggle waiting, `L` move to later, `Cmd+Enter` complete.

### Daily digest
- One notification each morning at a configurable time (default 9:00): "You have N things today," which opens Today when clicked.
- No per-item notifications unless an item has an exact-time alarm.

### Editor
- Markdown notes with live formatting.
- Fenced code blocks with syntax highlighting (JSON especially).
- Paste JSON and it stays exactly as pasted.

### Linking
- `[[` opens autocomplete over item titles to link to another item.
- Each item shows **backlinks** (items that link to it).

### Search
- Full-text search across titles, notes, and tags (`Cmd+K`).

### Data
- Local only. A single SQLite database in the app data directory.
- Export everything to JSON and markdown (backup and escape hatch).

## Out of scope for v1
- iPhone or iPad app (planned later; Tauri supports iOS)
- Sync across devices
- Sharing or collaboration
- Calendar integration
- AI features
- Recurring items

## Tech stack
- **App shell:** Tauri 2
- **Core:** Rust (data access, scheduling, digest, global shortcut, notifications, export)
- **Frontend:** Vue 3 + TypeScript + Vite
- **Editor:** CodeMirror 6 with markdown and code-highlighting support
- **Database:** SQLite (via `rusqlite` or `sqlx`), with migrations and FTS5 for search
- **Tauri plugins:** global-shortcut, notification, autostart (launch at login); tray/menu bar via Tauri's built-in tray API

### Architecture
- Rust owns all data and business logic. The frontend calls Rust through Tauri commands (`create_item`, `list_view`, `update_item`, `search`, etc.).
- A Rust background task handles the morning digest and any exact-time alarms.
- Two windows: the main window and the capture window (small, frameless, always on top, hidden until the hotkey fires).

## Milestones
1. **Scaffold:** Tauri + Vue + TS app runs; SQLite set up with a first migration.
2. **Items and views:** create, edit, complete, and delete items; sidebar views working.
3. **Capture:** global hotkey, floating capture window, menu bar icon.
4. **Scheduling:** `show_on` dates, waiting and later flags, keyboard shortcuts, morning digest.
5. **Editor:** CodeMirror markdown notes with code blocks.
6. **Tags, links, search:** tag filters, `[[` links with backlinks, `Cmd+K` search.
7. **Polish:** inline capture tokens, export, launch at login, settings screen.

## Notes for the AI building this
- Priority is a **usable app fast**, not polish. The first usable build is milestones 1–3 plus a basic `show_on` date (pick today/tomorrow), so I can start capturing at work right away. Everything else layers on after.
- Keep explanations short; just build.
- Work one milestone at a time, in small steps I can run.
- Ask before making big decisions that aren't covered here (adding dependencies beyond the stack above, changing the data model, adding features).
- Check current Tauri 2 docs and plugin APIs rather than relying on memory, since they change.
