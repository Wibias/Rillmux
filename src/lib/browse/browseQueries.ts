import { infiniteQueryOptions, queryOptions, useQueries } from "@tanstack/react-query";
import {
  getGameViewerCounts,
  getTopGames,
  getTopStreams,
  getUsersByLogin,
  LIVE_STREAM_QUERY,
  type GameViewerCount,
  type HelixGame,
  type HelixPage,
  type HelixUser,
} from "../twitch/helix";
import { languagesQueryKey } from "../twitch/languages";

/** Never follow a cursor back to a page we already fetched. */
export function nextCursor(
  last: HelixPage<unknown>,
  _pages: HelixPage<unknown>[],
  _current: string | undefined,
  cursors: (string | undefined)[],
): string | undefined {
  const cursor = last.pagination?.cursor;
  return cursor && !cursors.includes(cursor) ? cursor : undefined;
}

export function hasRemainingCursor(pages?: HelixPage<unknown>[]) {
  return Boolean(pages?.[pages.length - 1]?.pagination?.cursor);
}

/** Live rankings can change between requests, moving the same item onto two pages. */
export function uniquePageItems<T extends { id: string }>(pages?: HelixPage<T>[]): T[] {
  const seen = new Set<string>();
  const items: T[] = [];
  for (const page of pages ?? []) {
    for (const item of page.data) {
      if (seen.has(item.id)) continue;
      seen.add(item.id);
      items.push(item);
    }
  }
  return items;
}

export function topStreamsQuery(languages: string[]) {
  return infiniteQueryOptions({
    queryKey: ["top-streams", languagesQueryKey(languages)],
    initialPageParam: undefined as string | undefined,
    queryFn: ({ pageParam }) => getTopStreams(pageParam, languages),
    getNextPageParam: nextCursor,
    ...LIVE_STREAM_QUERY,
  });
}

export const topGamesQuery = infiniteQueryOptions({
  queryKey: ["top-games"],
  initialPageParam: undefined as string | undefined,
  queryFn: ({ pageParam }) => getTopGames(pageParam),
  getNextPageParam: nextCursor,
  staleTime: 60_000,
});

function combineViewerCounts(results: { data?: Record<string, GameViewerCount> }[]) {
  const counts: Record<string, GameViewerCount> = Object.create(null);
  for (const result of results) Object.assign(counts, result.data);
  return counts;
}

/** Keep cache keys stable as pages arrive. Overlaps belong to their first batch. */
function lookupBatches<T>(pages: HelixPage<T>[], key: (item: T) => string) {
  const seen = new Set<string>();
  const batches: string[][] = [];
  for (const page of pages) {
    const batch: string[] = [];
    for (const item of page.data) {
      const id = key(item);
      if (!id || seen.has(id)) continue;
      seen.add(id);
      batch.push(id);
    }
    if (batch.length) batches.push(batch.sort());
  }
  return batches;
}

export function gameViewerQueries(pages: HelixPage<HelixGame>[]) {
  return lookupBatches(pages, (game) => game.id).map((ids) =>
    queryOptions({
      queryKey: ["game-viewers", ids],
      queryFn: () => getGameViewerCounts(ids),
      staleTime: 60_000,
    }),
  );
}

/** Counts are optional. Fetch them only while browsing categories. */
export function useGameViewers(pages: HelixPage<HelixGame>[]) {
  return useQueries({ queries: gameViewerQueries(pages), combine: combineViewerCounts });
}

type StreamPage = HelixPage<{ user_login: string }>;

export function streamUserQueries(pages: StreamPage[]) {
  const batches = lookupBatches(pages, (stream) => stream.user_login.trim().toLowerCase());
  return batches.map((logins) =>
    queryOptions({
      queryKey: ["stream-users", logins],
      queryFn: () => getUsersByLogin(logins),
      staleTime: 5 * 60_000,
    }),
  );
}

function profilesByLogin(results: { data?: HelixPage<HelixUser> }[]) {
  const profiles: Record<string, HelixUser> = Object.create(null);
  for (const result of results) {
    for (const user of result.data?.data ?? []) {
      profiles[user.login.toLowerCase()] = user;
    }
  }
  return profiles;
}

export function useStreamUsers(pages: StreamPage[]) {
  return useQueries({ queries: streamUserQueries(pages), combine: profilesByLogin });
}
