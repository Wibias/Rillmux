#!/usr/bin/env node
/**
 * Local mirror of the CI jobs (scripts, app).
 * Used by `npm run ci` and the pre-push git hook.
 */
import { execFileSync, spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const app = path.join(root, "app");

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
run("node", ["scripts/audit-gate.mjs"]);
// `cargo fmt` does not look into files that `include!` pulls in.
const sources = execFileSync("git", ["ls-files", "*.rs"], { cwd: app, encoding: "utf8" });
run("rustfmt", ["--edition", "2021", "--check", ...sources.trim().split("\n")], app);
run("cargo", ["clippy", "--all-targets", "--locked", "--", "-D", "warnings"], app);
run("cargo", ["test", "--locked"], app);
console.log("\nci-local: all CI checks passed.");
