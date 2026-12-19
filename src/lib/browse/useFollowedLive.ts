import { useEffect, useMemo } from "react";
import { useInfiniteQuery } from "@tanstack/react-query";
import { useAuthStore } from "../auth/store";
import { followedStreamsQueryKey } from "../notifications/followedLive";
import { getFollowedStreams, LIVE_STREAM_QUERY } from "../twitch/helix";
import { hasRemainingCursor, nextCursor, uniquePageItems } from "./browseQueries";

export function useFollowedLiveStreams() {
  const session = useAuthStore((s) => s.session);
  const loggedIn = Boolean(session?.loggedIn && session.userId);

  const query = useInfiniteQuery({
    queryKey: followedStreamsQueryKey(session?.userId),
    enabled: loggedIn,
    initialPageParam: undefined as string | undefined,
    queryFn: ({ pageParam }) =>
      getFollowedStreams(session!.userId!, pageParam),
    getNextPageParam: nextCursor,
    ...LIVE_STREAM_QUERY,
  });

  const { isSuccess, isFetching, hasNextPage, fetchNextPage } = query;
  useEffect(() => {
    // The shell, tray and current route all observe this query. Share in-flight
    // work and leave an exhausted retry to the user or the next normal refresh.
    if (loggedIn && isSuccess && hasNextPage && !isFetching) {
      void fetchNextPage({ cancelRefetch: false });
    }
  }, [loggedIn, isSuccess, hasNextPage, isFetching, fetchNextPage]);

  const streams = useMemo(
    () => loggedIn ? uniquePageItems(query.data?.pages) : [],
    [loggedIn, query.data],
  );

  const partial = hasRemainingCursor(query.data?.pages);
  const complete = loggedIn && isSuccess && !isFetching && !partial;
  const failed = query.isError || (partial && !hasNextPage);
  function retry() {
    if (query.isFetchNextPageError) {
      void fetchNextPage({ cancelRefetch: false });
    } else {
      void query.refetch({ cancelRefetch: false });
    }
  }

  return { query, streams, loggedIn, partial, complete, failed, retry };
}
