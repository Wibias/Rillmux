import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { useInfiniteQuery } from "@tanstack/react-query";
import { BrowseResults } from "../../components/BrowseResults";
import { PageRefreshButton } from "../../components/PageRefreshButton";
import { StreamGrid } from "../../components/StreamGrid";
import { PageSubbar } from "../../components/AppShell";
import { useAuthStore } from "../../lib/auth/store";
import { useWatchingStore } from "../../lib/streaming/store";
import { LanguageFilter } from "../../components/LanguageFilter";
import { topStreamsQuery, uniquePageItems, useStreamUsers } from "../../lib/browse/browseQueries";
import { useSettingsStore } from "../../lib/settings/store";

export function StreamsPage() {
  const { t } = useTranslation(["routes", "common"]);
  const session = useAuthStore((s) => s.session);
  const hydrated = useSettingsStore((s) => s.hydrated);
  const watchStream = useWatchingStore((s) => s.watchStream);
  const loggedIn = Boolean(session?.loggedIn);
  const streamLanguages = useSettingsStore(
    (s) => s.settings.streaming.streamLanguages,
  );
  const enabled = loggedIn && hydrated;
  const query = useInfiniteQuery({
    ...topStreamsQuery(streamLanguages),
    enabled,
  });

  const pages = query.data?.pages;
  const streams = useMemo(() => uniquePageItems(pages), [pages]);
  const usersByLogin = useStreamUsers(enabled && pages ? pages : []);

  return (
    <section className="page">
      <PageSubbar
        title={t("routes:streamsTitle")}
        lede={t("routes:streamsLede")}
        actions={
          enabled ? (
            <>
              <LanguageFilter />
              <PageRefreshButton
                refreshing={query.isRefetching}
                disabled={query.isFetching}
                onRefresh={() => void query.refetch()}
              />
            </>
          ) : undefined
        }
      />
      <BrowseResults
        query={query}
        errorMessage={t("routes:streamsError")}
        emptyMessage={t(streamLanguages.length ? "routes:streamsLanguageEmpty" : "routes:streamsEmpty")}
      >
        {streams.length ? (
          <StreamGrid
            streams={streams}
            onWatch={(stream) => void watchStream(stream)}
            usersByLogin={usersByLogin}
          />
        ) : null}
      </BrowseResults>
    </section>
  );
}

