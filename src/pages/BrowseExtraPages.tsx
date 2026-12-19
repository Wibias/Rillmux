import { useEffect, useMemo, useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { useTranslation } from "react-i18next";
import { useInfiniteQuery, useQuery, useQueryClient, type UseQueryResult } from "@tanstack/react-query";
import { ChannelResults } from "../components/ChannelResults";
import { GameGrid } from "../components/GameGrid";
import { BrowseError } from "../components/BrowseError";
import { BrowseResults } from "../components/BrowseResults";
import { LoadingGrid } from "../components/LoadingGrid";
import { LanguageFilter } from "../components/LanguageFilter";
import { PageRefreshButton } from "../components/PageRefreshButton";
import { StreamGrid } from "../components/StreamGrid";
import { PageSubbar } from "../components/AppShell";
import { SearchIcon } from "../components/FollowedIcons";
import { TeamsIcon } from "../components/NavIcons";
import { useAuthStore } from "../lib/auth/store";
import { useWatchingStore } from "../lib/streaming/store";
import { useSettingsStore } from "../lib/settings/store";
import {
  getChannelStreams,
  getChannelTeams,
  getStreamsByGame,
  getStreamsByUserIds,
  getTeamByName,
  getUsersByLogin,
  LIVE_STREAM_QUERY,
  searchCategories,
  searchChannels,
  type HelixStream,
  type HelixTeam,
  type HelixTeamMember,
  type HelixUser,
} from "../lib/twitch/helix";
import { languagesQueryKey } from "../lib/twitch/languages";
import { nextCursor, topGamesQuery, uniquePageItems, useGameViewers } from "../lib/browse/browseQueries";
import { toggleMutedFollowed } from "../lib/notifications/followedLive";
import "../pages/SettingsPage.css";

function useLoggedIn() {
  const session = useAuthStore((s) => s.session);
  return Boolean(session?.loggedIn);
}

function canQuery(loggedIn: boolean, value: string) {
  return loggedIn && Boolean(value);
}

export function GamesPage() {
  const { t } = useTranslation(["routes", "common"]);
  const loggedIn = useLoggedIn();
  const query = useInfiniteQuery({ ...topGamesQuery, enabled: loggedIn });
  const client = useQueryClient();
  const games = uniquePageItems(query.data?.pages);
  const viewers = useGameViewers(loggedIn ? query.data?.pages ?? [] : []);

  function refreshCategories() {
    void query.refetch();
    void client.invalidateQueries({ queryKey: ["game-viewers"] });
  }

  return (
    <section className="page">
      <PageSubbar
        title={t("routes:gamesTitle")}
        lede={t("routes:gamesLede")}
        actions={
          loggedIn ? (
            <PageRefreshButton
              refreshing={query.isRefetching}
              disabled={query.isFetching}
              onRefresh={refreshCategories}
            />
          ) : undefined
        }
      />
      <BrowseResults
        query={query}
        errorMessage={t("routes:gamesError")}
        emptyMessage={t("routes:gamesEmpty")}
      >
        {games.length ? <GameGrid games={games} viewers={viewers} /> : null}
      </BrowseResults>
    </section>
  );
}

export function GameStreamsPage() {
  const { t } = useTranslation(["routes", "common"]);
  const { gameId = "" } = useParams();
  const loggedIn = useLoggedIn();
  const watchStream = useWatchingStore((s) => s.watchStream);
  const streamLanguages = useSettingsStore(
    (s) => s.settings.streaming.streamLanguages,
  );
  const langKey = languagesQueryKey(streamLanguages);
  const hydrated = useSettingsStore((s) => s.hydrated);
  const enabled = hydrated && canQuery(loggedIn, gameId);

  const query = useInfiniteQuery({
    queryKey: ["game-streams", gameId, langKey],
    enabled,
    initialPageParam: undefined as string | undefined,
    queryFn: ({ pageParam }) =>
      getStreamsByGame(gameId, pageParam, streamLanguages),
    getNextPageParam: nextCursor,
    ...LIVE_STREAM_QUERY,
  });

  const streams = uniquePageItems(query.data?.pages);

  return (
    <section className="page">
      <p>
        <Link to="/games">{t("routes:gamesTitle")}</Link>
      </p>
      <PageSubbar
        title={t("routes:gameStreamsTitle")}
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
        emptyMessage={t(streamLanguages.length ? "routes:streamsLanguageEmpty" : "routes:gameStreamsEmpty")}
      >
        {streams.length ? (
          <StreamGrid
            streams={streams}
            onWatch={(stream) => void watchStream(stream)}
          />
        ) : null}
      </BrowseResults>
    </section>
  );
}

function SearchForm({
  q,
  setQ,
  loggedIn,
  onSubmit,
}: {
  q: string;
  setQ: (value: string) => void;
  loggedIn: boolean;
  onSubmit: () => void;
}) {
  const { t } = useTranslation(["routes", "common"]);
  return (
    <form
      className="search-hero"
      onSubmit={(event) => {
        event.preventDefault();
        onSubmit();
      }}
    >
      <input
        type="search"
        className="search-hero__input"
        value={q}
        onChange={(event) => setQ(event.target.value)}
        placeholder={t("routes:searchPlaceholder")}
        aria-label={t("common:search")}
        // Search is this page's primary control; focusing it is the landing action.
        // react-doctor-disable-next-line react-doctor/no-autofocus
        autoFocus
      />
      <button type="submit" disabled={!loggedIn || !q.trim()}>
        {t("common:search")}
      </button>
    </form>
  );
}

function SearchIdleState() {
  const { t } = useTranslation("routes");
  return (
    <div className="empty-panel empty-panel--hero">
      <span className="empty-panel__icon" aria-hidden>
        <SearchIcon size={48} />
      </span>
      <div>
        <strong>{t("searchIdleTitle")}</strong>
        <p className="muted">{t("searchIdleBody")}</p>
      </div>
    </div>
  );
}

function SearchPanel({
  title,
  query,
  errorMessage,
  children,
}: {
  title: string;
  query: UseQueryResult;
  errorMessage: string;
  children: React.ReactNode;
}) {
  const { t } = useTranslation(["routes", "common"]);
  return (
    <section className="search-panel" aria-busy={query.isFetching}>
      <div className="search-panel__head">
        <h2>{title}</h2>
        {query.isFetching ? <span className="muted">{t("common:loading")}</span> : null}
      </div>
      {query.isError ? (
        <BrowseError
          message={errorMessage}
          busy={query.isFetching}
          onRetry={() => void query.refetch()}
        />
      ) : null}
      {query.isLoading ? <LoadingGrid count={4} /> : children}
      {!children && query.isSuccess ? <p className="muted">{t("routes:searchEmpty")}</p> : null}
    </section>
  );
}

export function SearchPage() {
  const { t } = useTranslation("routes");
  const loggedIn = useLoggedIn();
  const [q, setQ] = useState("");
  const [submitted, setSubmitted] = useState("");

  const channels = useQuery({
    queryKey: ["search-channels", submitted],
    enabled: loggedIn && submitted.length > 0,
    queryFn: () => searchChannels(submitted),
  });
  const categories = useQuery({
    queryKey: ["search-categories", submitted],
    enabled: loggedIn && submitted.length > 0,
    queryFn: () => searchCategories(submitted),
  });
  function submit() {
    if (submitted !== q.trim()) {
      setSubmitted(q.trim());
      return;
    }
    if (channels.isError && !channels.isFetching) void channels.refetch();
    if (categories.isError && !categories.isFetching) void categories.refetch();
  }

  return (
    <section className="page">
      <PageSubbar title={t("searchTitle")} lede={t("searchLede")} />
      <SearchForm
        q={q}
        setQ={(value) => {
          setQ(value);
          if (!value.trim()) setSubmitted("");
        }}
        loggedIn={loggedIn}
        onSubmit={submit}
      />
      {!loggedIn ? <p className="muted">{t("browseLoginRequired")}</p> : null}
      {!submitted && loggedIn ? <SearchIdleState /> : null}
      {submitted && loggedIn ? (
        <div className="search-layout">
          <SearchPanel title={t("searchChannels")} query={channels} errorMessage={t("searchChannelsError")}>
            {channels.data?.data.length ? <ChannelResults channels={channels.data.data} /> : null}
          </SearchPanel>
          <SearchPanel title={t("searchCategories")} query={categories} errorMessage={t("searchCategoriesError")}>
            {categories.data?.data.length ? <GameGrid games={categories.data.data} /> : null}
          </SearchPanel>
        </div>
      ) : null}
    </section>
  );
}

export function TeamsSearchPage() {
  const { t } = useTranslation(["routes", "common"]);
  const loggedIn = useLoggedIn();
  const navigate = useNavigate();
  const [q, setQ] = useState("");
  const [submitted, setSubmitted] = useState("");
  const [lookupError, setLookupError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function lookup(name: string) {
    const trimmed = name.trim();
    if (!trimmed || !loggedIn) return;
    setSubmitted(trimmed);
    setLookupError(null);
    setBusy(true);
    try {
      const team = await getTeamByName(trimmed);
      if (!team) {
        setLookupError(t("routes:teamsNotFound"));
        return;
      }
      void navigate(`/team/${encodeURIComponent(team.team_name)}`);
    } catch (err) {
      setLookupError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="page">
      <PageSubbar
        title={t("routes:teamsTitle")}
        lede={t("routes:teamsLede")}
      />

      <form
        className="search-hero"
        onSubmit={(e) => {
          e.preventDefault();
          void lookup(q);
        }}
      >
        <label className="search-hero__field">
          <span className="search-hero__icon">
            <SearchIcon />
          </span>
          <input
            type="search"
            className="search-hero__input"
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder={t("routes:teamsPlaceholder")}
            aria-label={t("routes:teamsTitle")}
            // Search is this page's primary control; focusing it is the landing action.
            // react-doctor-disable-next-line react-doctor/no-autofocus
            autoFocus
          />
        </label>
        <button type="submit" disabled={!loggedIn || !q.trim() || busy}>
          {busy ? t("common:loading") : t("common:search")}
        </button>
      </form>

      {!loggedIn ? (
        <p className="muted">{t("routes:followedLoginRequired")}</p>
      ) : null}

      {!submitted && loggedIn ? (
        <div className="empty-panel empty-panel--hero empty-panel--dashed">
          <span
            className="empty-panel__icon empty-panel__icon--circle"
            aria-hidden
          >
            <TeamsIcon size={22} />
          </span>
          <div>
            <strong>{t("routes:teamsIdleTitle")}</strong>
            <p className="muted">{t("routes:teamsIdleBody")}</p>
          </div>
        </div>
      ) : null}

      {lookupError ? <p className="muted">{lookupError}</p> : null}
    </section>
  );
}

function ChannelHeader({
  user,
  live,
  onWatch,
}: {
  user?: HelixUser;
  live?: HelixStream;
  onWatch: (stream: HelixStream) => void;
}) {
  const { t } = useTranslation(["routes", "common"]);
  if (!user) return null;

  return (
    <div className="channel-header">
      <img
        src={user.profile_image_url}
        alt=""
        width={72}
        height={72}
        className="channel-header__avatar"
      />
      <div>
        <p className="muted">@{user.login}</p>
        {live ? (
          <>
            <p>{live.title}</p>
            <p className="muted">
              {live.game_name} · {live.viewer_count}
            </p>
            <div className="channel-header__actions">
              <button type="button" onClick={() => onWatch(live)}>
                {t("common:watch")}
              </button>
            </div>
          </>
        ) : (
          <p className="muted">{t("routes:channelOffline")}</p>
        )}
      </div>
    </div>
  );
}

function ChannelNotificationSettings({ login }: { login: string }) {
  const { t } = useTranslation(["routes", "settings"]);
  const setSettings = useSettingsStore((s) => s.setSettings);
  const notifications = useSettingsStore((s) => s.settings.notifications);
  if (!login) return null;

  const loginKey = login.toLowerCase();
  const notifyWhenLive = !notifications.mutedFollowed.some(
    (muted) => muted.toLowerCase() === loginKey,
  );

  return (
    <fieldset className="settings__group">
      <legend>{t("routes:channelNotifyTitle")}</legend>
      <label className="settings__row settings__row--check">
        <input
          type="checkbox"
          checked={notifyWhenLive}
          disabled={!notifications.followedOnline}
          onChange={(event) =>
            setSettings({
              notifications: {
                ...notifications,
                mutedFollowed: toggleMutedFollowed(
                  notifications.mutedFollowed,
                  loginKey,
                  event.target.checked,
                ),
              },
            })
          }
        />
        <span className="settings__check-text">
          {t("routes:channelNotifyLive")}
          {!notifications.followedOnline ? (
            <small className="muted">
              {t("routes:channelNotifyGlobalOff")}
            </small>
          ) : null}
        </span>
      </label>
    </fieldset>
  );
}

function ChannelQualitySettings({
  login,
  overrideQuality,
  setOverrideQuality,
}: {
  login: string;
  overrideQuality: string;
  setOverrideQuality: (quality: string) => void;
}) {
  const { t } = useTranslation(["routes", "settings"]);
  const setChannelOverride = useSettingsStore((s) => s.setChannelOverride);
  const globalQuality = useSettingsStore((s) => s.settings.streaming.quality);
  if (!login) return null;

  return (
    <fieldset className="settings__group">
      <legend>{t("routes:channelOverrideTitle")}</legend>
      <div className="settings__row">
        <div className="settings__label">
          <span>{t("routes:channelOverrideQuality")}</span>
          <small className="muted">
            {t("settings:useGlobal")}: {globalQuality}
          </small>
        </div>
        <div className="settings__control settings__control--row">
          <input
            className="input"
            value={overrideQuality}
            placeholder={globalQuality}
            onChange={(event) => setOverrideQuality(event.target.value)}
          />
          <button
            type="button"
            className="button-secondary"
            onClick={() =>
              setChannelOverride(login, {
                quality: overrideQuality.trim() || undefined,
              })
            }
          >
            {t("routes:channelOverrideSave")}
          </button>
          <button
            type="button"
            className="button-secondary"
            onClick={() => {
              setChannelOverride(login, null);
              setOverrideQuality("");
            }}
          >
            {t("routes:channelOverrideClear")}
          </button>
        </div>
      </div>
    </fieldset>
  );
}

function ChannelTeams({ teams }: { teams?: HelixTeam[] }) {
  const { t } = useTranslation("routes");
  if (!teams?.length) return null;

  return (
    <>
      <h2>{t("channelTeams")}</h2>
      <ul className="team-list">
        {teams.map((team) => (
          <li key={team.id}>
            <Link to={`/team/${team.team_name}`}>{team.team_display_name}</Link>
          </li>
        ))}
      </ul>
    </>
  );
}

export function ChannelPage() {
  const { t } = useTranslation(["routes", "common", "settings"]);
  const { login = "" } = useParams();
  const loggedIn = useLoggedIn();
  const watchStream = useWatchingStore((s) => s.watchStream);
  const channels = useSettingsStore((s) => s.settings.channels);
  const loginKey = login.toLowerCase();
  const [overrideQuality, setOverrideQuality] = useState(
    () => channels[loginKey]?.quality ?? "",
  );

  useEffect(() => {
    setOverrideQuality(channels[loginKey]?.quality ?? "");
  }, [channels, loginKey]);

  const userQuery = useQuery({
    queryKey: ["channel-user", login],
    enabled: canQuery(loggedIn, login),
    queryFn: () => getUsersByLogin([login]),
  });
  const user = userQuery.data?.data[0];

  const streamQuery = useQuery({
    queryKey: ["channel-stream", login],
    enabled: canQuery(loggedIn, login),
    queryFn: () => getChannelStreams(login),
    ...LIVE_STREAM_QUERY,
  });
  const live = streamQuery.data?.data[0] as HelixStream | undefined;

  const teamsQuery = useQuery({
    queryKey: ["channel-teams", user?.id],
    enabled: Boolean(user?.id),
    queryFn: () => getChannelTeams(user!.id),
  });

  const title = useMemo(
    () => user?.display_name ?? login,
    [user?.display_name, login],
  );

  return (
    <section className="page">
      <PageSubbar title={title} />
      {!loggedIn ? (
        <p className="muted">{t("routes:followedLoginRequired")}</p>
      ) : null}
      <ChannelHeader
        user={user}
        live={live}
        onWatch={(stream) => void watchStream(stream)}
      />
      <ChannelNotificationSettings login={login} />
      <ChannelQualitySettings
        login={login}
        overrideQuality={overrideQuality}
        setOverrideQuality={setOverrideQuality}
      />
      <ChannelTeams teams={teamsQuery.data?.data} />
    </section>
  );
}

function TeamStatus({
  loggedIn,
  isLoading,
  error,
  found,
}: {
  loggedIn: boolean;
  isLoading: boolean;
  error: Error | null;
  found: boolean;
}) {
  const { t } = useTranslation("routes");
  return (
    <>
      {!loggedIn ? (
        <p className="muted">{t("followedLoginRequired")}</p>
      ) : null}
      {isLoading ? <LoadingGrid count={4} /> : null}
      {error ? <p className="muted">{error.message}</p> : null}
      {!isLoading && !error && loggedIn && !found ? (
        <div className="empty-panel">
          <strong>{t("teamEmpty")}</strong>
        </div>
      ) : null}
    </>
  );
}

function TeamLiveStreams({
  streams,
  onWatch,
}: {
  streams: HelixStream[];
  onWatch: (stream: HelixStream) => void;
}) {
  const { t } = useTranslation("routes");
  if (!streams.length) return null;

  return (
    <>
      <h2>{t("teamLive")}</h2>
      <StreamGrid streams={streams} onWatch={onWatch} />
    </>
  );
}

function TeamMembers({
  members,
  liveByLogin,
}: {
  members?: HelixTeamMember[];
  liveByLogin: Map<string, HelixStream>;
}) {
  const { t } = useTranslation("routes");
  if (!members?.length) return null;

  return (
    <>
      <h2>{t("teamMembers")}</h2>
      <ul className="team-member-list">
        {members.map((member) => {
          const live = liveByLogin.get(member.user_login.toLowerCase());
          return (
            <li key={member.user_id} className="team-member">
              <Link to={`/channel/${member.user_login}`}>{member.user_name}</Link>
              {live ? (
                <span className="badge badge--live">{t("liveBadge")}</span>
              ) : (
                <span className="muted">{t("teamOffline")}</span>
              )}
            </li>
          );
        })}
      </ul>
    </>
  );
}

export function TeamPage() {
  const { t } = useTranslation(["routes", "common"]);
  const { teamName = "" } = useParams();
  const loggedIn = useLoggedIn();
  const watchStream = useWatchingStore((s) => s.watchStream);

  const teamQuery = useQuery({
    queryKey: ["team", teamName],
    enabled: canQuery(loggedIn, teamName),
    queryFn: () => getTeamByName(teamName),
  });

  const members = teamQuery.data?.users;
  const memberIds = members?.map((member) => member.user_id) ?? [];

  const liveQuery = useQuery({
    queryKey: ["team-live", teamName, memberIds.join(",")],
    enabled: loggedIn && memberIds.length > 0,
    queryFn: () => getStreamsByUserIds(memberIds),
    ...LIVE_STREAM_QUERY,
  });

  const liveByLogin = useMemo(() => {
    const map = new Map<string, HelixStream>();
    for (const stream of liveQuery.data ?? []) {
      map.set(stream.user_login.toLowerCase(), stream);
    }
    return map;
  }, [liveQuery.data]);

  const liveStreams = useMemo(
    () =>
      (members ?? []).flatMap((member) => {
        const stream = liveByLogin.get(member.user_login.toLowerCase());
        return stream ? [stream] : [];
      }),
    [members, liveByLogin],
  );

  const title =
    teamQuery.data?.team_display_name ??
    t("routes:teamTitle", { team: teamName });

  return (
    <section className="page">
      <PageSubbar title={title} lede={teamQuery.data?.info ?? undefined} />
      <TeamStatus
        loggedIn={loggedIn}
        isLoading={teamQuery.isLoading}
        error={teamQuery.isError ? (teamQuery.error as Error) : null}
        found={Boolean(teamQuery.data)}
      />
      <TeamLiveStreams
        streams={liveStreams}
        onWatch={(stream) => void watchStream(stream)}
      />
      <TeamMembers members={members} liveByLogin={liveByLogin} />
    </section>
  );
}
