import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { BrowseError } from "../../components/BrowseError";
import { LoadingGrid } from "../../components/LoadingGrid";
import { PageRefreshButton } from "../../components/PageRefreshButton";
import { PinnedFavourites } from "../../components/PinnedFavourites";
import { StreamGrid } from "../../components/StreamGrid";
import { StreamList } from "../../components/StreamList";
import { PageSubbar } from "../../components/AppShell";
import { useAuthStore } from "../../lib/auth/store";
import { useWatchingStore } from "../../lib/streaming/store";
import {
  FilterIcon,
  GridViewIcon,
  ListViewIcon,
  SearchIcon,
} from "../../components/FollowedIcons";
import { useStreamUsers } from "../../lib/browse/browseQueries";
import { matchesHotkey, normalizeHotkey } from "../../lib/hotkeys";
import { useSettingsStore } from "../../lib/settings/store";
import { useFollowedLiveStreams } from "../../lib/browse/useFollowedLive";
import {
  filterFollowedStreams,
  followedVisibleCount,
  paginateItems,
  partitionPinned,
  sortFollowedStreams,
  togglePinnedLogin,
  type FollowedSort,
  type FollowedView,
} from "../../lib/browse/followedList";
import "../FollowedPage.css";

const SEARCH_SHORTCUT = "Ctrl+F";

function useSearchShortcut(searchRef: React.RefObject<HTMLInputElement | null>) {
  const taken = useSettingsStore((s) =>
    Object.values(s.settings.hotkeys).some((key) => normalizeHotkey(key) === SEARCH_SHORTCUT),
  );
  useEffect(() => {
    if (taken) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing || !searchRef.current) return;
      if (!matchesHotkey(event, SEARCH_SHORTCUT)) return;
      event.preventDefault();
      searchRef.current.select();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [searchRef, taken]);
  return !taken;
}

function useDismissFilters(
  filtersOpen: boolean,
  filtersRef: React.RefObject<HTMLDivElement | null>,
  closeFilters: () => void,
) {
  useEffect(() => {
    if (!filtersOpen) return;
    const onOutside = (event: Event) => {
      if (!filtersRef.current?.contains(event.target as Node)) {
        closeFilters();
      }
    };
    const onEscape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      closeFilters();
      filtersRef.current?.querySelector("button")?.focus();
    };
    document.addEventListener("pointerdown", onOutside);
    document.addEventListener("focusin", onOutside);
    document.addEventListener("keydown", onEscape);
    return () => {
      document.removeEventListener("pointerdown", onOutside);
      document.removeEventListener("focusin", onOutside);
      document.removeEventListener("keydown", onEscape);
    };
  }, [filtersOpen, filtersRef, closeFilters]);
}

function useFollowedFitSize({
  fitRef,
  view,
  pinsCollapsed,
  pinnedCount,
  loggedIn,
  restCount,
}: {
  fitRef: React.RefObject<HTMLDivElement | null>;
  view: FollowedView;
  pinsCollapsed: boolean;
  pinnedCount: number;
  loggedIn: boolean;
  restCount: number;
}) {
  const [fitSize, setFitSize] = useState(0);

  useLayoutEffect(() => {
    const node = fitRef.current;
    if (!node) return;
    const apply = () => {
      const rect = node.getBoundingClientRect();
      if (rect.width < 80 || rect.height < 80) return;
      const next = followedVisibleCount({
        view,
        width: rect.width,
        height: rect.height,
      });
      setFitSize((current) => (current === next ? current : next));
    };
    apply();
    const observer = new ResizeObserver(apply);
    observer.observe(node);
    return () => observer.disconnect();
  }, [fitRef, view, pinsCollapsed, pinnedCount, loggedIn, restCount]);

  return fitSize;
}

function pageButtonNumbers(page: number, pageCount: number) {
  if (pageCount <= 9) {
    return Array.from({ length: pageCount }, (_, index) => index + 1);
  }
  const start = Math.max(1, Math.min(page - 3, pageCount - 8));
  return Array.from({ length: 9 }, (_, index) => start + index);
}

function useFollowedPageModel() {
  const { t } = useTranslation(["routes", "common"]);
  const authLoading = useAuthStore((s) => s.loading);
  const watchStream = useWatchingStore((s) => s.watchStream);
  const settings = useSettingsStore((s) => s.settings);
  const setSettings = useSettingsStore((s) => s.setSettings);
  const [search, setSearchValue] = useState("");
  const [page, setPage] = useState(1);
  const [pinsCollapsed, setPinsCollapsed] = useState(false);
  const [filtersOpen, setFiltersOpen] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);
  const filtersRef = useRef<HTMLDivElement>(null);
  const fitRef = useRef<HTMLDivElement>(null);
  const { query, streams, loggedIn, partial, failed, retry } = useFollowedLiveStreams();

  const showShortcut = useSearchShortcut(searchRef);
  useDismissFilters(filtersOpen, filtersRef, () => setFiltersOpen(false));

  const refreshing = query.isFetching && !query.isFetchingNextPage;
  const filtered = useMemo(
    () =>
      filterFollowedStreams(streams, {
        query: search,
        hideMature: settings.gui.hideMatureFollowed,
      }),
    [streams, search, settings.gui.hideMatureFollowed],
  );
  const sorted = useMemo(
    () => sortFollowedStreams(filtered, settings.gui.followedSort),
    [filtered, settings.gui.followedSort],
  );
  const { pinned, rest } = useMemo(
    () => partitionPinned(sorted, settings.gui.pinnedFollowed),
    [sorted, settings.gui.pinnedFollowed],
  );
  const fitSize = useFollowedFitSize({
    fitRef,
    view: settings.gui.followedView,
    pinsCollapsed,
    pinnedCount: pinned.length,
    loggedIn,
    restCount: rest.length,
  });
  const paged = useMemo(
    () => paginateItems(rest, page, fitSize || 1),
    [rest, page, fitSize],
  );
  const usersByLogin = useStreamUsers([
    { data: pinsCollapsed ? [] : pinned },
    { data: fitSize ? paged.pageItems : [] },
  ]);

  function setSearch(value: string) {
    setSearchValue(value);
    setPage(1);
  }

  function patchGui(
    patch: Partial<{
      followedView: FollowedView;
      followedSort: FollowedSort;
      hideMatureFollowed: boolean;
      pinnedFollowed: string[];
    }>,
  ) {
    if (!patch.pinnedFollowed) setPage(1);
    setSettings({ gui: { ...settings.gui, ...patch } });
  }

  const onWatch = (stream: (typeof streams)[number]) => {
    void watchStream(stream);
  };
  const onTogglePin = (login: string) => {
    patchGui({
      pinnedFollowed: togglePinnedLogin(settings.gui.pinnedFollowed, login),
    });
  };

  return {
    t,
    loggedIn,
    authLoading,
    partial,
    failed,
    retry,
    showShortcut,
    search,
    setSearch,
    searchRef,
    filtersRef,
    filtersOpen,
    setFiltersOpen,
    settings,
    patchGui,
    refreshing,
    query,
    streams,
    pinned,
    pinsCollapsed,
    setPinsCollapsed,
    onWatch,
    onTogglePin,
    usersByLogin,
    fitRef,
    paged,
    rest,
    pageButtons: pageButtonNumbers(paged.page, paged.pageCount),
    setPage,
  };
}

type FollowedPageModel = ReturnType<typeof useFollowedPageModel>;

function FollowedToolbar({ model }: { model: FollowedPageModel }) {
  const {
    t,
    search,
    showShortcut,
    setSearch,
    searchRef,
    filtersRef,
    filtersOpen,
    setFiltersOpen,
    settings,
    patchGui,
    refreshing,
    query,
  } = model;

  return (
    <div className="followed-toolbar">
      <label className="followed-search">
        <span className="followed-search__icon">
          <SearchIcon />
        </span>
        <input
          ref={searchRef}
          type="search"
          className="input"
          value={search}
          onChange={(event) => setSearch(event.target.value)}
          placeholder={t("routes:followedSearch")}
          title={t("routes:followedSearchHint")}
          aria-label={t("routes:followedSearchHint")}
          aria-keyshortcuts={showShortcut ? "Control+F" : undefined}
        />
        {showShortcut && !search ? (
          <span className="followed-search__hint" aria-hidden>{SEARCH_SHORTCUT}</span>
        ) : null}
      </label>
      <div className="followed-filters" ref={filtersRef}>
        <button
          type="button"
          className="button-secondary followed-toolbar__action"
          aria-label={settings.gui.hideMatureFollowed ? t("routes:followedFiltersActive") : undefined}
          aria-expanded={filtersOpen}
          onClick={() => setFiltersOpen((value) => !value)}
        >
          <FilterIcon />
          {t("routes:followedFilters")}
          {settings.gui.hideMatureFollowed ? <span className="followed-filters__count">1</span> : null}
        </button>
        {filtersOpen ? (
          <div className="followed-filters__panel">
            <label>
              <input
                type="checkbox"
                checked={settings.gui.hideMatureFollowed}
                onChange={(event) =>
                  patchGui({ hideMatureFollowed: event.target.checked })
                }
              />
              {t("routes:followedHideMature")}
            </label>
          </div>
        ) : null}
      </div>
      <select
        className="followed-toolbar__sort"
        value={settings.gui.followedSort}
        onChange={(event) =>
          patchGui({ followedSort: event.target.value as FollowedSort })
        }
        aria-label={t("routes:followedSort")}
      >
        <option value="viewers-desc">{t("routes:followedSortViewersDesc")}</option>
        <option value="viewers-asc">{t("routes:followedSortViewersAsc")}</option>
        <option value="uptime-desc">{t("routes:followedSortUptime")}</option>
        <option value="name">{t("routes:followedSortName")}</option>
      </select>
      <div
        className="followed-views"
        role="group"
        aria-label={t("routes:followedView")}
      >
        <button
          type="button"
          className={settings.gui.followedView === "list" ? "is-active" : ""}
          aria-pressed={settings.gui.followedView === "list"}
          aria-label={t("routes:followedViewList")}
          title={t("routes:followedViewList")}
          onClick={() => patchGui({ followedView: "list" })}
        >
          <ListViewIcon />
        </button>
        <button
          type="button"
          className={settings.gui.followedView === "grid" ? "is-active" : ""}
          aria-pressed={settings.gui.followedView === "grid"}
          aria-label={t("routes:followedViewGrid")}
          title={t("routes:followedViewGrid")}
          onClick={() => patchGui({ followedView: "grid" })}
        >
          <GridViewIcon />
        </button>
      </div>
      <PageRefreshButton
        iconOnly
        refreshing={refreshing}
        disabled={query.isFetching}
        onRefresh={() => void query.refetch()}
      />
    </div>
  );
}

function FollowedStreams({ model }: { model: FollowedPageModel }) {
  const {
    settings,
    pinned,
    pinsCollapsed,
    setPinsCollapsed,
    onWatch,
    onTogglePin,
    usersByLogin,
    fitRef,
    paged,
  } = model;

  return (
    <>
      <PinnedFavourites
        streams={pinned}
        view={settings.gui.followedView}
        collapsed={pinsCollapsed}
        onToggleCollapsed={() => setPinsCollapsed((value) => !value)}
        onWatch={onWatch}
        onTogglePin={onTogglePin}
        usersByLogin={usersByLogin}
      />
      <div className="followed-fit" ref={fitRef} hidden={!paged.pageItems.length}>
        {settings.gui.followedView === "list" ? (
          <StreamList
            streams={paged.pageItems}
            startIndex={paged.start || 1}
            sort={settings.gui.followedSort}
            onWatch={onWatch}
            pinnedLogins={settings.gui.pinnedFollowed}
            onTogglePin={onTogglePin}
            usersByLogin={usersByLogin}
          />
        ) : (
          <StreamGrid
            streams={paged.pageItems}
            onWatch={onWatch}
            pinnedLogins={settings.gui.pinnedFollowed}
            onTogglePin={onTogglePin}
            usersByLogin={usersByLogin}
          />
        )}
      </div>
    </>
  );
}

function FollowedEmpty({ model }: { model: FollowedPageModel }) {
  const { t, search, streams, setSearch, searchRef, filtersRef, setFiltersOpen } = model;
  const searching = Boolean(search.trim());
  if (!streams.length) {
    return <div className="empty-panel" role="status"><strong>{t("routes:followedEmpty")}</strong></div>;
  }

  function editFilters() {
    filtersRef.current?.querySelector("button")?.focus();
    setFiltersOpen(true);
  }

  return (
    <div className="empty-panel empty-panel--hero">
      <span className="empty-panel__icon" aria-hidden>
        {searching ? <SearchIcon size={32} /> : <FilterIcon />}
      </span>
      <div>
        <strong role="status">
          {t(searching ? "routes:followedNoMatch" : "routes:followedFiltered")}
        </strong>
        {searching && model.settings.gui.hideMatureFollowed ? (
          <p className="muted">{t("routes:followedMatureHidden")}</p>
        ) : null}
        <div className="empty-panel__actions">
          {searching ? (
            <button
              type="button"
              className="button-secondary"
              onClick={() => {
                setSearch("");
                searchRef.current?.focus();
              }}
            >
              {t("routes:followedClearSearch")}
            </button>
          ) : null}
          {model.settings.gui.hideMatureFollowed ? (
            <button type="button" className="button-secondary" onClick={editFilters}>
              {t("routes:followedEditFilters")}
            </button>
          ) : null}
        </div>
      </div>
    </div>
  );
}

function FollowedBody({ model }: { model: FollowedPageModel }) {
  const { t, loggedIn, authLoading, query, partial, failed, retry, pinned, rest } = model;
  const hasResults = pinned.length + rest.length > 0;
  return (
    <div className="followed-body">
      {!loggedIn && !authLoading ? (
        <p className="muted">{t("routes:followedLoginRequired")}</p>
      ) : null}
      {loggedIn && failed ? (
        <BrowseError
          message={t(partial ? "routes:followedPartial" : "routes:followedError")}
          onRetry={retry}
          busy={query.isFetching}
        />
      ) : null}
      {hasResults ? (
        <FollowedStreams model={model} />
      ) : loggedIn && query.isSuccess && !partial ? (
        <FollowedEmpty model={model} />
      ) : !failed && (authLoading || loggedIn) ? (
        <LoadingGrid />
      ) : null}
    </div>
  );
}

function FollowedPager({ model }: { model: FollowedPageModel }) {
  const { t, rest, paged, pageButtons, setPage, pinned, partial } = model;
  if (!rest.length) return null;
  const range = pinned.length
    ? partial ? "routes:followedLoadedUnpinned" : "routes:followedShowingUnpinned"
    : partial ? "routes:followedLoaded" : "routes:followedShowing";

  return (
    <div className="followed-pager">
      <p className="muted" role="status">
        {t(range, {
          start: paged.start,
          end: paged.end,
          total: rest.length,
        })}
      </p>
      <div className="followed-pager__pages">
        <button
          type="button"
          className="button-secondary"
          disabled={paged.page <= 1}
          onClick={() => setPage(1)}
          aria-label={t("routes:followedPageFirst")}
        >
          «
        </button>
        <button
          type="button"
          className="button-secondary"
          disabled={paged.page <= 1}
          onClick={() => setPage(paged.page - 1)}
          aria-label={t("routes:followedPagePrev")}
        >
          ‹
        </button>
        {pageButtons.map((number) => (
          <button
            key={number}
            type="button"
            className={number === paged.page ? "is-active" : ""}
            aria-current={number === paged.page ? "page" : undefined}
            onClick={() => setPage(number)}
          >
            {number}
          </button>
        ))}
        <button
          type="button"
          className="button-secondary"
          disabled={paged.page >= paged.pageCount}
          onClick={() => setPage(paged.page + 1)}
          aria-label={t("routes:followedPageNext")}
        >
          ›
        </button>
        <button
          type="button"
          className="button-secondary"
          disabled={paged.page >= paged.pageCount}
          onClick={() => setPage(paged.pageCount)}
          aria-label={t("routes:followedPageLast")}
        >
          »
        </button>
      </div>
    </div>
  );
}

function FollowedPageView({ model }: { model: FollowedPageModel }) {
  const { t, loggedIn } = model;
  return (
    <section className="page page--followed">
      <PageSubbar
        title={t("routes:followedTitle")}
        lede={t("routes:followedLede")}
        actions={loggedIn ? <FollowedToolbar model={model} /> : undefined}
      />
      <FollowedBody model={model} />
      <FollowedPager model={model} />
    </section>
  );
}

export function FollowedPage() {
  const model = useFollowedPageModel();
  return <FollowedPageView model={model} />;
}
