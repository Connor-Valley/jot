// Writes latest.json, which installed copies of Jot read to find a new version.
// Usage: node scripts/update-manifest.mjs <tag> <Jot.app.tar.gz> <tauri.conf.json> <out>
// Stops if the update isn't signed with the key that Jot expects, because then nobody could install it.
import { readFileSync, writeFileSync } from "node:fs";
import { basename } from "node:path";

const [tag, archive, config, out] = process.argv.slice(2);
const signature = readFileSync(`${archive}.sig`, "utf8").trim();
const { pubkey } = JSON.parse(readFileSync(config, "utf8")).plugins.updater;

/** Both are base64 of a text file whose second line is base64 again, with the key's id in bytes 2 to 10. */
const keyId = (text) =>
  Buffer.from(Buffer.from(text, "base64").toString().split("\n")[1], "base64").subarray(2, 10).toString("hex");
if (keyId(signature) !== keyId(pubkey)) {
  console.error("::error::The update is signed with a different key than the one in tauri.conf.json");
  process.exit(1);
}

const url = `https://github.com/Connor-Valley/jot/releases/download/${tag}/${basename(archive)}`;
writeFileSync(
  out,
  JSON.stringify({
    version: tag.slice(1),
    notes: readFileSync(`docs/releases/${tag}.md`, "utf8"),
    pub_date: new Date().toISOString(),
    // The same app runs on both.
    platforms: { "darwin-aarch64": { url, signature }, "darwin-x86_64": { url, signature } },
  }),
);
