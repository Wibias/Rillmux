import { QueryClient } from "@tanstack/react-query";
import { describe, expect, it, vi } from "vitest";
import { invoke } from "../tauri";
import { getGameViewerCounts, getTopGames } from "../twitch/helix";
import {
  gameViewerQueries,
  nextCursor,
  streamUserQueries,
  topStreamsQuery,
  uniquePageItems,
} from "./browseQueries";

vi.mock("../tauri", () => ({ invoke: vi.fn() }));

describe("browse pagination", () => {
  it("stops at missing, empty or repeated cursors, including longer cycles", () => {
    const next = (cursor?: string) =>
      nextCursor({ data: [], pagination: { cursor } }, [], "b", [undefined, "a", "b"]);
    expect(next()).toBeUndefined();
    expect(next("")).toBeUndefined();
    expect(next("b")).toBeUndefined();
    expect(next("a")).toBeUndefined();
    expect(next("c")).toBe("c");
  });

  it("keeps the first result and its order when neighbouring live pages overlap", () => {
    const first = { id: "1", name: "original" };
    const second = { id: "2", name: "other" };
    expect(uniquePageItems([
      { data: [first] },
      { data: [{ ...first, name: "duplicate" }, second] },
    ])).toEqual([first, second]);
  });

  it("reuses a warm language-specific prefetch and isolates a different language", async () => {
    const client = new QueryClient();
    const fetch = vi.mocked(invoke).mockReset().mockResolvedValue({ data: [] });
    await client.prefetchInfiniteQuery(topStreamsQuery(["de", "en"]));
    await client.fetchInfiniteQuery(topStreamsQuery(["en", "de"]));
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(fetch).toHaveBeenCalledWith("helix_fetch", {
      path: "streams",
      query: [["first", "25"], ["language", "de"], ["language", "en"]],
    });
    await client.fetchInfiniteQuery(topStreamsQuery([]));
    expect(fetch).toHaveBeenCalledTimes(2);
    client.clear();
  });

  it("only requests new profiles when appending pages, including overlapping logins", async () => {
    const client = new QueryClient();
    const fetch = vi.mocked(invoke).mockReset().mockResolvedValue({ data: [] });
    const pages = [{ data: [{ user_login: "First" }, { user_login: "SECOND" }] }];
    const load = () => Promise.all(streamUserQueries(pages).map((query) => client.fetchQuery(query)));
    await load();
    pages.push({ data: [{ user_login: "first" }, { user_login: "Third" }] });
    await load();
    expect(fetch).toHaveBeenCalledTimes(2);
    expect(fetch).toHaveBeenLastCalledWith("helix_fetch", {
      path: "users", query: [["login", "third"]],
    });
    client.clear();
  });
});

describe("category discovery", () => {
  it("requests each category once when rankings overlap or repeat across pages", async () => {
    const fetch = vi.mocked(invoke).mockReset().mockResolvedValue({ data: [] });
    const client = new QueryClient();
    const art = { id: "33", name: "Art", box_art_url: "art" };
    const chess = { id: "34", name: "Chess", box_art_url: "chess" };
    const queries = gameViewerQueries([
      { data: [art] },
      { data: [art, chess, chess] },
      { data: [art, chess] },
    ]);
    await Promise.all(queries.map((query) => client.fetchQuery(query)));
    expect(queries).toHaveLength(2);
    expect(fetch).toHaveBeenCalledTimes(2);
    expect(fetch).toHaveBeenLastCalledWith("helix_fetch", {
      path: "streams", query: [["game_id", "34"], ["first", "100"]],
    });
    client.clear();
  });

  it("can show the categories before requesting optional viewer totals", async () => {
    const categories = { data: [{ id: "33", name: "Art", box_art_url: "art" }] };
    const fetch = vi.mocked(invoke).mockReset()
      .mockResolvedValueOnce(categories)
      .mockRejectedValueOnce("viewer data unavailable");
    await expect(getTopGames()).resolves.toEqual(categories);
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(fetch).toHaveBeenCalledWith("helix_fetch", {
      path: "games/top", query: [["first", "25"]],
    });
  });

  it("marks partial counts and never invents zero for missing categories", async () => {
    vi.mocked(invoke).mockReset().mockResolvedValue({
      data: [
        { game_id: "33", viewer_count: 7 },
        { game_id: "33", viewer_count: 3 },
        { game_id: "15", viewer_count: 0 },
      ],
      pagination: { cursor: "more" },
    });
    await expect(getGameViewerCounts(["33", "15", "44"])).resolves.toEqual({
      "33": { count: 10, partial: true },
      "15": { count: 0, partial: true },
    });
  });

  it("reports an exact sum when all returned sessions fit on the page", async () => {
    const fetch = vi.mocked(invoke).mockReset().mockResolvedValue({
      data: [{ game_id: "4", viewer_count: 11 }],
    });
    await expect(getGameViewerCounts([])).resolves.toEqual({});
    await expect(getGameViewerCounts(["4"])).resolves.toEqual({
      "4": { count: 11, partial: false },
    });
    expect(fetch).toHaveBeenCalledTimes(1);
  });
});
