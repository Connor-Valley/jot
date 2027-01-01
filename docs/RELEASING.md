# Making a release

Pushing a version tag such as `v0.1.1` makes GitHub build Jot for every Mac (Apple Silicon and Intel) and **publish it straight away**, with the notes written for that version. If anything fails, nothing is published. Ordinary pushes and `milestone-*` tags don't start a build.

Only push a version tag once Connor has read the notes and said to release it.

## Steps

1. Update the [README](../README.md) for what's new or changed since the last release: features, shortcuts, "Good to know" and "What's next". Retake the screenshots in `docs/images` (the main window and quick capture, each in light and dark) with made-up sample data, never real notes.
2. Write the release notes in `docs/releases`, in a file named after the tag, such as `v0.1.1.md`. They're published exactly as written, so include the install steps at the end under `## Install or update`, like the earlier ones. Jot shows everything above that heading in its update window. The build stops if the file is missing.
3. Commit everything, then pick the new version. This updates `package.json`, commits it and makes the tag:

   ```bash
   pnpm version patch -m "Release v%s"
   ```

   Use `patch` for fixes (0.1.0 → 0.1.1) and `minor` for new features (0.1.0 → 0.2.0).

4. Push the commit and its tag. This is the step that releases it:

   ```bash
   git push origin main "v$(node -p "require('./package.json').version")"
   ```

5. The build takes about 15 minutes. Follow it on the [Actions page](https://github.com/Connor-Valley/jot/actions), then check the [release](https://github.com/Connor-Valley/jot/releases/latest) and its download.

The link to share is always <https://github.com/Connor-Valley/jot/releases/latest>. Install steps for whoever downloads it: [DOWNLOAD.md](DOWNLOAD.md).

## Good to know

- The version lives only in `package.json`. The app reads it from there, and the build stops if the tag doesn't match.
- If a build fails, no release is made. Fix the problem and release the next version up.
- The app isn't notarized, because that needs a paid Apple Developer account. That's why macOS blocks it the first time.
- From the first version with the updater, Jot finds new releases by itself and offers to install them. People on 0.3.0 or older have to download that version by hand once.

## The signing key

Jot only installs updates signed with Connor's key. Its public half is in `tauri.conf.json`. The private half is at `~/.tauri/jot.key`, and GitHub has it and its password as the secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

Keep a copy of the key and its password somewhere safe, such as a password manager. Without them, no installed Jot can update itself again, and everyone has to reinstall by hand. Never commit the key or share it: whoever has it can sign updates that Jot would install.
- Notes stay on each person's Mac and are never part of a release. A database change must always be a new migration, because people have notes from older versions.
