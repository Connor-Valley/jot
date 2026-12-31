# Installing Jot

## Build

In the project folder:

```bash
pnpm build:app
```

This takes a minute or so and leaves the app at `release/Jot.app`. It replaces any earlier build there. It never touches `/Applications` or your notes.

## Install

1. Show the app in Finder: `open release`
2. Drag `Jot.app` into Applications.
3. Open Jot from Applications.

## Update

1. Run `pnpm build:app` again.
2. Quit the installed Jot: `Cmd+Q`, or right-click its menu bar icon and choose Quit Jot. Closing the window isn't enough.
3. Drag the new `release/Jot.app` into Applications and choose Replace.
4. Open Jot.

Your notes are kept. They live outside the app, in `~/Library/Application Support/com.connor.jot/jot.db`.

## Installed app and dev version

They can run at the same time and share nothing.

| | Installed | `pnpm tauri dev` |
|---|---|---|
| Quick capture | `Cmd+Shift+J` | `Cmd+Option+Shift+J` |
| Open the digest | `Cmd+Shift+U` | `Cmd+Option+Shift+U` |
| Notes | `jot.db` | `jot-dev.db` |
| Menu bar | checkmark and count | checkmark and "dev" with the count |
| Top of the sidebar | Jot | Jot (dev) |
