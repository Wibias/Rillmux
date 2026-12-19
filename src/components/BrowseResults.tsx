import { useEffect, useRef, type ReactNode } from "react";
import type { InfiniteData, UseInfiniteQueryResult } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useAuthStore } from "../lib/auth/store";
import { hasRemainingCursor } from "../lib/browse/browseQueries";
import type { HelixPage } from "../lib/twitch/helix";
import { BrowseError } from "./BrowseError";
import { LoadingGrid } from "./LoadingGrid";

type BrowseResultsProps = {
  query: UseInfiniteQueryResult<InfiniteData<HelixPage<unknown>>>;
  errorMessage: string;
  emptyMessage: string;
  children: ReactNode;
};

export function BrowseResults({
  query,
  errorMessage,
  emptyMessage,
  children,
}: BrowseResultsProps) {
  const { t } = useTranslation("routes");
  const loggedIn = useAuthStore((s) => s.session?.loggedIn);
  const restoring = useAuthStore((s) => s.loading);
  if (!loggedIn && !restoring) return <p className="muted">{t("browseLoginRequired")}</p>;
  if (!loggedIn || query.isPending) return <LoadingGrid />;

  if (query.isError && !query.isFetchNextPageError) {
    return (
      <>
        <BrowseError
          message={errorMessage}
          busy={query.isFetching}
          onRetry={() => void query.refetch({ cancelRefetch: false })}
        />
        {children}
      </>
    );
  }

  const more = hasRemainingCursor(query.data?.pages);
  if (!children && !more) {
    return (
      <div className="empty-panel" role="status">
        <strong>{emptyMessage}</strong>
      </div>
    );
  }
  return (
    <>
      {children}
      {more ? <BrowsePagination query={query} /> : null}
    </>
  );
}

function BrowsePagination({ query }: Pick<BrowseResultsProps, "query">) {
  const { t } = useTranslation("routes");
  if (query.hasNextPage && query.isSuccess) return <LoadMore query={query} />;

  // A repeated cursor leaves no safe next page. Refresh from the start in that case.
  return (
    <BrowseError
      message={t("browseMoreError")}
      busy={query.isFetching}
      onRetry={() => {
        if (query.hasNextPage) void query.fetchNextPage({ cancelRefetch: false });
        else void query.refetch({ cancelRefetch: false });
      }}
    />
  );
}

/** IntersectionObserver sentinel + fallback button for cursor pagination. */
function LoadMore({ query }: { query: UseInfiniteQueryResult }) {
  const { t } = useTranslation("common");
  const ref = useRef<HTMLDivElement>(null);
  const { isFetching, fetchNextPage } = query;

  useEffect(() => {
    if (isFetching) return;
    const node = ref.current;
    if (!node) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          void fetchNextPage({ cancelRefetch: false });
        }
      },
      { rootMargin: "240px" },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [isFetching, fetchNextPage]);

  return (
    <div className="load-more" ref={ref}>
      <button
        type="button"
        className="button-secondary"
        disabled={isFetching}
        onClick={() => void fetchNextPage({ cancelRefetch: false })}
      >
        {isFetching ? t("loading") : t("loadMore")}
      </button>
    </div>
  );
}
