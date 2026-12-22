/**
 * Generates the updater manifest (latest.json) from the signed installer that
 * scripts/build-installer.mjs leaves behind.
 *
 * Installed copies ask for releases/latest/download/latest.json, so the release
 * workflow must attach this file to every published release. The format is that
 * of Tauri's updater: 0.5.x was a Tauri app, and those installs read it too.
 *
 * Usage: node scripts/generate-updater-manifest.mjs <tag> [owner/repo]
 *   tag        e.g. v0.1.0 (or 0.1.0)
 *   owner/repo defaults to $GITHUB_REPOSITORY, then Wibias/Rillmux
 */
import { readdir, readFile, writeFile, mkdir } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const bundleDir = path.join(root, "app", "target", "release", "bundle");

const tag = args[0];
if (!tag) {
  console.error("Usage: node scripts/generate-updater-manifest.mjs <tag> [owner/repo]");
  process.exit(1);
}
const version = tag.replace(/^v/, "");
const repo =
  args[1] ?? process.env.GITHUB_REPOSITORY ?? "Wibias/Rillmux";

/**
 * Extract the CHANGELOG.md section for this release (Keep a Changelog
 * format). Falls back to a release-page link when the section is missing so
 * the dialog still has something to show.
 */
async function releaseNotesFor(version) {
  const changelogPath = path.join(root, "CHANGELOG.md");
  try {
    const changelog = await readFile(changelogPath, "utf8");
    const escaped = version.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const heading = new RegExp(`^## \\[${escaped}\\][^\\n]*`, "m");
    const match = heading.exec(changelog);
    if (!match) {
      return `See https://github.com/${repo}/releases/tag/${tag}`;
    }
    const sectionStart = match.index + match[0].length;
    const next = /^## /gm;
    next.lastIndex = sectionStart;
    const nextMatch = next.exec(changelog);
    const sectionEnd = nextMatch ? nextMatch.index : changelog.length;
    return changelog.slice(sectionStart, sectionEnd).trim();
  } catch {
    return `See https://github.com/${repo}/releases/tag/${tag}`;
  }
}

const notes = await releaseNotesFor(version);

const nsis = path.join(bundleDir, "nsis");
const sig = (await readdir(nsis).catch(() => [])).find((name) => name.endsWith(".exe.sig"));
if (!sig) {
  console.error(`No updater signature found in ${nsis} (*.exe.sig).`);
  console.error("Did `npm run installer` run with TAURI_SIGNING_PRIVATE_KEY set?");
  process.exit(1);
}
const assetName = sig.slice(0, -".sig".length);
const signature = (await readFile(path.join(nsis, sig), "utf8")).trim();

// GitHub sanitizes uploaded asset names (spaces and other specials become
// dots — observed historically: "Streamlink Twitch GUI_…exe" → "Streamlink.Twitch.GUI_…exe").
// Rillmux installers should not need that, but the sanitizer stays because GitHub
// still rewrites anything outside [A-Za-z0-9._-].
// The download URL must use the sanitized name, otherwise it 404s.
const sanitizedAsset = assetName.replace(/[^A-Za-z0-9._-]+/g, ".");

const manifest = {
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": {
      signature,
      url: `https://github.com/${repo}/releases/download/${tag}/${encodeURIComponent(sanitizedAsset)}`,
    },
  },
};

const out = path.join(bundleDir, "latest.json");
await mkdir(bundleDir, { recursive: true });
await writeFile(out, JSON.stringify(manifest, null, 2) + "\n", "utf8");
console.log(`Updater manifest written to ${out}`);
console.log(`  version: ${version}`);
console.log(`  asset:   ${assetName}`);
