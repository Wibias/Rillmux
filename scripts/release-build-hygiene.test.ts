import { readFile } from "node:fs/promises";
import { describe, expect, it } from "vitest";

async function readRepo(path: string): Promise<string> {
  return readFile(new URL(`../${path}`, import.meta.url), "utf8");
}

describe("release build hygiene", () => {
  it("fails CI on release-profile compiler warnings", async () => {
    const source = await readRepo(".github/workflows/ci.yml");

    expect(source).toContain("Cargo check release warnings");
    expect(source).toContain("RUSTFLAGS: -D warnings");
    expect(source).toContain("cargo check --release");
  });

  it("gates merges on every CI job", async () => {
    const source = await readRepo(".github/workflows/ci.yml");
    const gate = source.slice(source.indexOf("\n  ci:"));

    expect(gate).toContain("needs: [changes, scripts, app]");
  });

  it("keeps the actual release build warning-fatal", async () => {
    const source = await readRepo(".github/workflows/release.yml");
    const buildStep = source.slice(source.indexOf("- name: Build Rillmux"));

    expect(buildStep).toContain("RUSTFLAGS: -D warnings");
  });

  it("does not reference secrets in workflow if conditions", async () => {
    const source = await readRepo(".github/workflows/release.yml");

    expect(source).toContain("name: Release");
    expect(source).not.toMatch(/if:.*secrets\./);
    expect(source).toContain(
      "Authenticode secrets not configured; building unsigned installers",
    );
    // Without the certificate, a thumbprint would make signtool fail.
    const build = source.slice(source.indexOf("- name: Build the installer"));
    expect(build).toContain("steps.authenticode.outputs.thumbprint");
    expect(build).not.toContain("secrets.WINDOWS_CERTIFICATE_THUMBPRINT");
  });

  // Copies up to 0.5.31 know only this file name and this program name.
  it("keeps the update path of installed Tauri copies", async () => {
    const release = await readRepo(".github/workflows/release.yml");
    const installer = await readRepo("app/installer/rillmux.nsi");

    expect(release).toContain("app/target/release/bundle/latest.json");
    expect(release).toContain("installers/**/latest.json");
    expect(installer).toContain('!define NAME "Rillmux"');
    expect(installer).toContain('!define EXE "${NAME}.exe"');
    expect(installer).toContain('InstallDirRegKey HKCU "${INSTALL_KEY}" ""');
    expect(installer).toContain('!define APP_ID "com.wibias.rillmux"');
  });

  it("attaches the installer from the nested bundle artifact", async () => {
    const source = await readRepo(".github/workflows/release.yml");
    const publishStep = source.slice(source.indexOf("- name: Publish GitHub Release"));

    // The artifact keeps the nsis/ folder, so a flat installers/*.exe glob
    // ships a release with only latest.json.
    expect(publishStep).toContain("installers/**/*.exe");
    expect(publishStep).toContain("installers/**/*.sig");
    expect(source).toContain(
      "Release payload incomplete; refusing to publish without installers",
    );
  });
});
