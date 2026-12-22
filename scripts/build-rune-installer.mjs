/**
 * Builds the Rune app's installer from an already built release program, and
 * signs it for the updater when TAURI_SIGNING_PRIVATE_KEY is set.
 *
 * Usage:
 *   npm run streamlink:fetch
 *   cargo build --release --locked   (in rune-app)
 *   npm run rune:installer
 *
 * NSIS comes from `tauri build`, which downloads its own copy; a system-wide
 * NSIS and $MAKENSIS work too. WINDOWS_CERTIFICATE_THUMBPRINT adds an
 * Authenticode signature, as in the Tauri build.
 */
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { parseCargoPackageVersion } from "./resolve-release-tag.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const rune = path.join(root, "rune-app");
const release = path.join(rune, "target", "release");
const app = path.join(release, "rillmux-rune.exe");
const streamlink = path.join(root, "src-tauri", "resources", "streamlink");
const bundle = path.join(release, "bundle", "nsis");

function fail(message) {
  console.error(message);
  process.exit(1);
}

function run(command, args) {
  const { status, error } = spawnSync(command, args, { cwd: root, stdio: "inherit" });
  if (error || status !== 0) {
    fail(`${path.basename(command)} failed${error ? `: ${error.message}` : ""}`);
  }
}

function findMakensis() {
  const places = [
    process.env.MAKENSIS,
    path.join(process.env.LOCALAPPDATA ?? "", "tauri", "NSIS", "makensis.exe"),
    path.join(process.env["ProgramFiles(x86)"] ?? "", "NSIS", "makensis.exe"),
  ];
  return places.find((place) => place && existsSync(place)) ?? fail("NSIS not found; run `tauri build` once or install it");
}

function findSigntool() {
  const kits = path.join(process.env["ProgramFiles(x86)"] ?? "", "Windows Kits", "10", "bin");
  const versions = existsSync(kits) ? readdirSync(kits).filter((name) => /^10\./.test(name)) : [];
  const tools = versions
    .sort((a, b) => b.localeCompare(a, "en", { numeric: true }))
    .map((version) => path.join(kits, version, "x64", "signtool.exe"));
  return tools.find((tool) => existsSync(tool)) ?? fail("signtool.exe not found in the Windows SDK");
}

function authenticode(file) {
  const thumbprint = process.env.WINDOWS_CERTIFICATE_THUMBPRINT?.replace(/\s/g, "");
  if (!thumbprint) return;
  run(findSigntool(), [
    "sign", "/sha1", thumbprint, "/fd", "sha256",
    "/tr", "http://timestamp.digicert.com", "/td", "sha256", file,
  ]);
}

if (!existsSync(app)) fail(`${app} is missing; build the Rune app in release mode first`);
if (!existsSync(path.join(streamlink, "bin", "streamlinkw.exe"))) {
  fail("The bundled Streamlink is missing; run `npm run streamlink:fetch` first");
}

const version = parseCargoPackageVersion(readFileSync(path.join(rune, "Cargo.toml"), "utf8"));
const installer = path.join(bundle, `Rillmux-Rune_${version}_x64-setup.exe`);
// The updater manifest takes whatever signature it finds here.
rmSync(bundle, { recursive: true, force: true });
mkdirSync(bundle, { recursive: true });

authenticode(app);
const defines = {
  VERSION: version,
  APP: app,
  STREAMLINK: streamlink,
  ICON: path.join(root, "src-tauri", "icons", "icon.ico"),
  OUTPUT: installer,
};
run(findMakensis(), [
  "/V2",
  "/WX",
  ...Object.entries(defines).map(([name, value]) => `/D${name}=${value}`),
  path.join(rune, "installer", "rillmux-rune.nsi"),
]);
authenticode(installer);
if (process.env.TAURI_SIGNING_PRIVATE_KEY) {
  // Reads the key and its password from the environment.
  run(process.execPath, [path.join(root, "node_modules", "@tauri-apps", "cli", "tauri.js"), "signer", "sign", installer]);
}
console.log(`Installer written to ${installer}`);
