# Jot

A fast, personal capture-and-follow-up app for macOS: dump quick notes and to-dos during meetings with a global hotkey, and have them come back on the right day. Local only, single user.

- **Spec:** [docs/PROPOSAL.md](docs/PROPOSAL.md). Read it before starting work.
- **Status:** [docs/PROGRESS.md](docs/PROGRESS.md). What's done, what's next, open decisions.

## Stack

- Tauri 2, Rust core (`src-tauri/`), Vue 3 + TypeScript + Vite frontend (`src/`), pnpm
- SQLite through `rusqlite` (bundled). Item notes use CodeMirror 6 (`src/editor.ts`).
- Rust owns all data and business logic. The frontend only calls Tauri commands.
- Migrations live in `src-tauri/migrations/` and are listed in `src-tauri/src/db.rs`. Never edit one that has been committed; add a new one.
- Debug builds use `jot-dev.db` and release builds use `jot.db`, both in `~/Library/Application Support/com.connor.jot/`. Never touch `jot.db` during development.

## Commands

- `pnpm tauri dev`: run the app
- `pnpm build:app`: build the installable app to `release/Jot.app` (steps in [docs/INSTALL.md](docs/INSTALL.md)). Connor drags it into Applications personally; never touch `/Applications`.
- Releases: pushing a `v*` tag builds a draft GitHub release ([docs/RELEASING.md](docs/RELEASING.md)). Never push a version tag or publish a release without Connor's OK.
- `pnpm build`: type-check and build the frontend
- `cargo test` (in `src-tauri/`): Rust tests

If `cargo` isn't found, run `. ~/.cargo/env` first.

## Workflow

- One milestone per thread, in order. Stop at the end of the milestone; the next starts only when Connor says so.
- Small commits with short messages, straight to local `main`. No pull requests.
- **Never push until Connor has tried the milestone and OKs the push.**
- If work has to overlap, each agent uses its own branch and worktree, brings in the latest `main`, checks the app still runs, then merges into local `main`. Only raise conflicts that need a decision.
- Leave uncommitted changes you didn't make alone, and ask about them.
- Don't test with anything that triggers macOS permission prompts (screen recording, accessibility, controlling other apps). Use `cargo test`, a scripted run inside the app against a separate test database, or the frontend in a browser with sample data. Whatever that can't cover goes on Connor's list of things to try, marked as untested.
- Check the current Tauri 2 docs before using a plugin or API.
- Ask before adding dependencies outside the stack or changing the data model.
- To finish a milestone: verify with `pnpm tauri dev`, update `docs/PROGRESS.md`, commit, tag it locally (`milestone-1`, `milestone-2`, ...), and give Connor a short list of things to try.
