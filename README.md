<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="128" alt="Jot's icon, a black cat on pink">

# Jot

**Jot things down mid-meeting. Get them back on the right day.**

A small, fast notes and to-do app for macOS.

[![Downloads](https://img.shields.io/github/downloads/Connor-Valley/jot/total?label=downloads)](https://github.com/Connor-Valley/jot/releases)

[Download](https://github.com/Connor-Valley/jot/releases/latest) · [Features](#features) · [Install](#install) · [Shortcuts](#keyboard-shortcuts)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/main-dark.png">
  <img src="docs/images/main-light.png" alt="Jot's main window: views on the left, today's items in the middle, and the selected item's notes on the right">
</picture>

## Features

- **Quick capture:** press `Cmd+Shift+J` in almost any app, type, and press Enter. You're back to what you were doing.
- **Things come back on their day:** give an item a date and it waits in Later until then.
- **A Today list that rolls:** whatever you don't finish is there tomorrow, in the order you put it. Add a due date only when something really has one.
- **Morning digest:** at 9:00, Jot opens a summary of any missed due dates, what's for today, open PRs and what you're waiting on.
- **Your own lists:** for anything that isn't for today, such as hackathon ideas. They stay out of Inbox and Today until you want them there.
- **Profiles:** keep work and personal things apart. Each profile has its own items, lists, sidebar and color, and quick capture can save to any of them.
- **PR tracking, if you want it:** mark a task "PR open" and it waits in In review until it's merged or needs changes. It's off until you turn it on in Settings, and you set it by hand: Jot never looks at your PRs.
- **A place for everything else:** Waiting for things that depend on someone else, Later for someday, and Notes for things that aren't tasks.
- **A sidebar you can change:** hide, rename and reorder what's in it, or collapse it to just icons.
- **Markdown notes on every item:** headings, lists and checkboxes are formatted as you type, and code blocks are highlighted. Click a link to open it, or paste one over selected text to turn that text into the link.
- **Quick delete, with Undo:** one key or the trash icon, and no "are you sure?". Undo brings it back.
- **Optional alarms:** for the few things that need an exact time.
- **A cat in the menu bar:** shows how many items are left today.
- **Updates itself:** when a new version is ready, Jot shows what's new and installs it when you say so.
- **Private:** no account and no sync. Your notes stay on your Mac, and Jot only goes online to look for new versions.

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/capture-dark.png">
  <img src="docs/images/capture-light.png" width="560" alt="The quick capture window, with a title, two lines of notes, and menus for the profile and where it goes">
</picture>
</div>

## Install

Jot runs on Macs with Apple or Intel chips. You don't need a GitHub account.

1. Download the `.dmg` file from the [latest release](https://github.com/Connor-Valley/jot/releases/latest).
2. Open it and drag Jot onto the Applications folder.
3. Open Jot from Applications. **Your Mac will block it the first time**, because Jot isn't registered with Apple. Click **Done**.
4. Go to **System Settings → Privacy & Security**, scroll down to **Security**, and click **Open Anyway** next to the message about Jot.

The [install guide](docs/DOWNLOAD.md) explains each step in more detail, and how to update. From 0.4.0 on, Jot finds new versions and offers to install them. If you have 0.3.0 or older, download the new version by hand once.

## Keyboard shortcuts

From any app:

| Keys | What it does |
|---|---|
| `Cmd+Shift+J` | Open or hide quick capture |
| `Cmd+Shift+U` | Open the digest |

In quick capture:

| Keys | What it does |
|---|---|
| `Enter` | Save |
| `Shift+Enter` | Add notes, then new lines |
| `Cmd+1` to `Cmd+4` | Choose Inbox / Today / Tomorrow / Monday |
| `Cmd+5` to `Cmd+9` | Choose one of your lists |
| `Cmd+P` | Switch to the next profile, for this note only |
| `Escape` | Discard |

In the main window:

| Keys | What it does |
|---|---|
| `Cmd+N` | New item |
| `Cmd+,` | Open or close Settings |
| `Ctrl+Cmd+S` | Collapse or expand the sidebar |
| `Cmd+Z` | Bring back what you deleted last (until you quit Jot) |

With an item selected:

| Keys | What it does |
|---|---|
| `Up` / `Down` | Move through the list |
| `Option+Up` / `Option+Down` | Reorder Today (or drag) |
| `T` / `M` / `N` | Move to today / tomorrow / next Monday |
| `D` | Pick a date |
| `W` | Mark as waiting, or stop waiting |
| `L` | Move to Later, or back to its list |
| `P` | Mark its PR open, or back on Today for changes (with PR tracking on) |
| `X` | Close as not planned |
| `Delete` | Delete it |
| `Cmd+Enter` | Complete or reopen |
| `Cmd+Shift+F` | Expand the item to fill the window, or go back |
| `Escape` | Leave a text field, so the single-letter keys work again |

## Your data

Everything is in one SQLite database on your Mac, at `~/Library/Application Support/com.connor.jot/jot.db`. To back it up, quit Jot and copy that folder. Updating or deleting the app leaves it alone.

When a new version changes how notes are stored, Jot saves a copy of them in that folder first. Older versions can't open the notes after that.

## Good to know

- Closing the window keeps Jot running, so the shortcuts and reminders still work. `Cmd+Q` quits it.
- Quick capture doesn't appear over full-screen apps.
- The shortcuts and the digest time can't be changed yet.

## What's next

- Links between items, and search
- Changing the shortcuts and digest time, launch at login, and export

## Build from source

You need a Mac with [Rust](https://rustup.rs), [Node](https://nodejs.org), [pnpm](https://pnpm.io/installation) and Xcode's command line tools.

```bash
git clone https://github.com/Connor-Valley/jot.git
cd jot
pnpm install
pnpm tauri dev
```

The dev version keeps its own notes and adds Option to the two global shortcuts, so it can run next to the installed app. `pnpm build:app` builds the app itself ([more](docs/INSTALL.md)).

Jot is made with [Tauri 2](https://tauri.app), Rust, Vue 3, CodeMirror and SQLite. The [spec](docs/PROPOSAL.md), [progress](docs/PROGRESS.md) and [release steps](docs/RELEASING.md) are in `docs`.

## License

[MIT](LICENSE)
