# Making a release

Pushing a version tag such as `v0.1.1` makes GitHub build Jot for every Mac (Apple Silicon and Intel) and attach it to a draft release. Nobody else can see it until you publish it. Ordinary pushes and `milestone-*` tags don't start a build.

## Steps

1. Update the [README](../README.md) for what's new or changed since the last release: features, shortcuts, "Good to know" and "What's next". Retake the screenshots in `docs/images` (the main window and quick capture, each in light and dark) with made-up sample data, never real notes.
2. Commit everything, then pick the new version. This updates `package.json`, commits it and makes the tag:

   ```bash
   pnpm version patch -m "Release v%s"
   ```

   Use `patch` for fixes (0.1.0 → 0.1.1) and `minor` for new features (0.1.0 → 0.2.0).

3. Push the commit and its tag:

   ```bash
   git push origin main "v$(node -p "require('./package.json').version")"
   ```

4. Wait for the build on the [Actions page](https://github.com/Connor-Valley/jot/actions).
5. Open the draft on the [Releases page](https://github.com/Connor-Valley/jot/releases), fill in what's new, and click **Publish release**.

The link to share is always <https://github.com/Connor-Valley/jot/releases/latest>. Install steps for whoever downloads it: [DOWNLOAD.md](DOWNLOAD.md).

## Good to know

- The version lives only in `package.json`. The app reads it from there, and the build stops if the tag doesn't match.
- If a build fails, no release is made. Fix the problem and release the next version up.
- The app isn't notarized, because that needs a paid Apple Developer account. That's why macOS blocks it the first time.
- Jot doesn't update itself. People download each new version from the Releases page.
- Notes stay on each person's Mac and are never part of a release. A database change must always be a new migration, because people have notes from older versions.
