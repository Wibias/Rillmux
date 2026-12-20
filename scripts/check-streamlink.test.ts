import { expect, it, vi } from "vitest";
import { checkUpdate } from "./check-streamlink.mjs";

const repo = "example/app";
const release = (tag: string) => ({
  tag_name: tag,
  assets: [{ name: `streamlink-${tag}-py315-x86_64.zip` }],
});

it("does not touch issues for a current or older release", async () => {
  for (const tag of ["8.6.3-1", "8.5.9-10"]) {
    const api = vi.fn().mockResolvedValue(release(tag));
    await checkUpdate(api, repo, "8.6.3-1");
    expect(api).toHaveBeenCalledTimes(1);
  }
});

it("compares numeric build revisions and only updates its own open issue", async () => {
  const next = release("8.6.3-10");
  const api = vi.fn().mockResolvedValueOnce(next).mockResolvedValueOnce([]);
  await checkUpdate(api, repo, "8.6.3-2");
  const [path, method, issue] = api.mock.calls[2];
  expect([path, method]).toEqual(["repos/example/app/issues", "POST"]);
  expect(issue.body).toContain(next.assets[0].name);
  const bot = { ...issue, number: 7, user: { login: "github-actions[bot]" } };
  const human = { ...bot, number: 8, user: { login: "contributor" } };
  for (const version of ["8.6.3-10", "8.10.0-1"]) {
    const run = vi.fn().mockResolvedValueOnce(release(version)).mockResolvedValueOnce([human, bot]);
    await checkUpdate(run, repo, "8.6.3-2");
    if (version === "8.6.3-10") expect(run).toHaveBeenCalledTimes(2);
    else expect(run).toHaveBeenCalledWith("repos/example/app/issues/7", "PATCH",
      expect.objectContaining({ title: expect.stringContaining(version) }));
  }
});

it("rejects releases without a matching portable Windows archive", async () => {
  const api = vi.fn().mockResolvedValue({ ...release("9.0.0-1"), assets: [] });
  await expect(checkUpdate(api, repo, "8.6.3-1")).rejects.toThrow(/archive/);
  expect(api).toHaveBeenCalledTimes(1);
});
