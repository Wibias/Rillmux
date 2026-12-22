#!/usr/bin/env node
/**
 * Local mirror of the CI jobs (frontend, React Doctor, rust).
 * Used by `npm run ci` and the pre-push git hook.
 */
import { spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const tauri = path.join(root, "src-tauri");
const rune = path.join(root, "rune-app");

function run(cmd, args, cwd = root) {
  console.log(`\n> ${cmd} ${args.join(" ")}`);
  const r = spawnSync(cmd, args, {
    cwd,
    stdio: "inherit",
    shell: process.platform === "win32",
    env: process.env,
  });
  if (r.status !== 0) {
    process.exit(r.status ?? 1);
  }
}

run("npm", ["test"]);
run("npm", ["run", "build"]);
run("npm", ["run", "doctor"]);
run("node", ["scripts/audit-gate.mjs"]);
run("cargo", ["fmt", "--check"], tauri);
run("cargo", ["clippy", "--all-targets", "--", "-D", "warnings"], tauri);
run("cargo", ["test"], tauri);
run("cargo", ["fmt", "--check"], rune);
run("cargo", ["clippy", "--all-targets", "--", "-D", "warnings"], rune);
run("cargo", ["test"], rune);
console.log("\nci-local: all CI checks passed.");
