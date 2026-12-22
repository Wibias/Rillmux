import { readFile } from "node:fs/promises";
import { describe, expect, it } from "vitest";

async function readRepo(path: string): Promise<string> {
  return readFile(new URL(`../${path}`, import.meta.url), "utf8");
}

describe("release build hygiene", () => {
  it("does not require unconditional mutable Tauri context in release builds", async () => {
    const source = await readRepo("src-tauri/src/app/run.rs");

    expect(source).not.toContain("let mut ctx = tauri::generate_context!();");
    expect(source).toContain("let ctx = tauri::generate_context!();");
    expect(source).toMatch(/#\[cfg\(all\(windows, debug_assertions\)\)\][\s\S]*let mut ctx = ctx;/);
  });

  it("fails CI on release-profile compiler warnings", async () => {
    const source = await readRepo(".github/workflows/ci.yml");

    expect(source).toContain("Cargo check release warnings");
    expect(source).toContain("RUSTFLAGS: -D warnings");
    expect(source).toContain("cargo check --release");
  });

  it("runs React Doctor as a CI gate on frontend changes", async () => {
    const source = await readRepo(".github/workflows/ci.yml");
    const pkg = await readRepo("package.json");

    expect(pkg).toContain("react-doctor@0.9.18");
    expect(pkg).toContain("--scope full");
    expect(pkg).toContain("--blocking warning");
    expect(source).toContain("run: npm run doctor");
    const gate = source.slice(source.indexOf("  ci:"));
    expect(gate).toContain("needs: [changes, frontend, rust, rune, react-doctor, verifier]");
  });

  it("runs every verifier regression file in the Windows verifier job", async () => {
    const source = await readRepo(".github/workflows/ci.yml");
    const verifierStart = source.indexOf("\n  verifier:");
    const frontendStart = source.indexOf("\n  frontend:", verifierStart);
    expect(verifierStart).toBeGreaterThan(-1);
    expect(frontendStart).toBeGreaterThan(verifierStart);
    const verifierJob = source.slice(
      verifierStart,
      frontendStart,
    );

    for (const file of [
      "control-rillmux.test.mjs",
      "native-isolation.test.mjs",
      "native-ownership.test.mjs",
      "web-snapshot.test.mjs",
      "native-cdp.test.mjs",
      "receipt-resources.test.mjs",
    ]) {
      expect(verifierJob).toContain(file);
    }
  });

  it("keeps the actual Tauri release build warning-fatal", async () => {
    const source = await readRepo(".github/workflows/release.yml");

    const buildStep = source.slice(source.indexOf("- name: Build Tauri (NSIS + MSI)"));
    expect(buildStep).toContain("RUSTFLAGS: -D warnings");
  });

  it("does not reference secrets in workflow if conditions", async () => {
    const source = await readRepo(".github/workflows/release.yml");

    expect(source).toContain("name: Release");
    expect(source).not.toMatch(/if:.*secrets\./);
    expect(source).toContain(
      "Authenticode secrets not configured; building unsigned installers",
    );
  });

  it("publishes only updater JSON that Tauri actually produces", async () => {
    const source = await readRepo(".github/workflows/release.yml");

    expect(source).not.toContain("src-tauri/target/release/bundle/nsis/*.json");
    expect(source).not.toContain("src-tauri/target/release/bundle/msi/*.json");
    expect(source).toContain("src-tauri/target/release/bundle/latest.json");
  });

  it("releases the Rune app with its own installer and update manifest", async () => {
    const source = await readRepo(".github/workflows/release.yml");

    expect(source).toContain("run: npm run rune:installer");
    expect(source).toContain('generate-updater-manifest.mjs --rune "$TAG"');
    expect(source).toContain("rune-app/target/release/bundle/latest-rune.json");
    expect(source.slice(source.indexOf("- name: Publish GitHub Release"))).toContain(
      "installers/**/latest*.json",
    );
  });

  it("attaches the installers from the nested bundle artifact", async () => {
    const source = await readRepo(".github/workflows/release.yml");
    const publishStep = source.slice(source.indexOf("- name: Publish GitHub Release"));

    // The artifact keeps the nsis/ and msi/ folders, so a flat
    // installers/*.exe glob ships a release with only latest.json.
    expect(publishStep).toContain("installers/**/*.exe");
    expect(publishStep).toContain("installers/**/*.msi");
    expect(publishStep).toContain("installers/**/*.sig");
    expect(source).toContain("- name: Verify installer payload");
    expect(source).toContain(
      "Release payload incomplete; refusing to publish without installers",
    );
  });
});
