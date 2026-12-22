import { readFileSync } from "node:fs";
import { describe, expect, test } from "vitest";

const read = (path: string) =>
  readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

const DOCK_SHARDS = [
  "geometry",
  "config",
  "session",
  "win32_monitors",
  "grip_thread",
  "grip_api",
  "grip_model",
  "grip_proc",
  "grip_windows",
  "grip_sync",
];

const readDock = () =>
  DOCK_SHARDS.map((shard) => read(`app/src/backend/dock/${shard}.rs`)).join(
    "\n",
  );

describe("full-review regression gates", () => {
  test("CodeQL does not reference matrix in the job-level if", () => {
    const workflow = read(".github/workflows/codeql.yml");
    const analyzeHeader = workflow.slice(
      workflow.indexOf("  analyze:"),
      workflow.indexOf("    runs-on:", workflow.indexOf("  analyze:")),
    );
    const analyzeIf = /^    if:[^\r\n]*(?:\r?\n {6,}\S[^\r\n]*)*/m.exec(analyzeHeader)?.[0];
    expect(analyzeIf).toBeDefined();
    expect(analyzeIf).not.toMatch(/\bmatrix\b/);
    expect(workflow).toContain("fromJSON(needs.changes.outputs.languages)");
  });

  test("CI rustfmt-checks every source file, include shards too", () => {
    expect(read(".github/workflows/ci.yml")).toContain(
      "git ls-files '*.rs' | xargs rustfmt --edition 2021 --check",
    );
  });

  test("dock divider keeps an easy hit target at rest and while hovered", () => {
    const source = readDock();
    expect(source).toContain("pub const DIVIDER_REST_THICK: i32 = 8;");
    expect(source).toContain("pub const DIVIDER_HOVER_THICK: i32 = 8;");
    expect(source).toContain("fn divider_thickness(hover: bool)");
    expect(source).toContain("resize_divider_hwnd");
    expect(source).toContain("WM_MOUSELEAVE if divider_kind(kind)");
    expect(source).toContain("r.width().max(DIVIDER_REST_THICK)");
    expect(source).not.toContain("const BASE_DIVIDER_THICK: i32 = 8;");
    expect(source).not.toContain("const DIVIDER_WIDTH_PERCENT: i32 = 80;");
  });

  test("diagnostics bounds the always-on log", () => {
    const source = read("app/src/backend/diagnostics.rs");
    expect(source).toContain("MAX_LOG_BYTES");
    expect(source).toContain("rotate_log_if_needed");
    expect(source).toContain("bounded_log_line");
  });
});
