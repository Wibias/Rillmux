import {
  composeMpvPlayerArgs,
  defaultMpvPresets,
  type MpvPresetSettings,
} from "./mpv";
import {
  DEFAULT_MULTISTREAM_LAYOUT,
  DEFAULT_UNEVEN_MAIN_SIDE,
  type MultistreamLayout,
  type UnevenMainSide,
} from "../streaming/layout";
import type {
  FollowedPageSize,
  FollowedSort,
  FollowedView,
} from "../browse/followedList";

export type { MpvPresetSettings } from "./mpv";
export type { MultistreamLayout } from "../streaming/layout";
export type { UnevenMainSide } from "../streaming/layout";

export type ThemeMode = "system" | "dark" | "light";

export type StreamlinkSource = "bundled" | "system" | "custom";

export type StreamOpenMode = "independent" | "seamless" | "multistream";

export function isStreamOpenMode(value: unknown): value is StreamOpenMode {
  return (
    value === "independent" || value === "seamless" || value === "multistream"
  );
}

export type ChatProvider =
  | "embedded"
  | "chatterino"
  | "browser"
  | "chrome"
  | "custom";

export type PlayerId = "mpv" | "vlc" | "mpc" | "potplayer" | "custom";

/** How Streamlink feeds the player. Passthrough is intentionally omitted. */
export type PlayerInput = "default" | "fifo" | "http";

export interface DebugCategories {
  windows: boolean;
  pointsCredit: boolean;
  pointsClaim: boolean;
  rewards: boolean;
  polls: boolean;
  raids: boolean;
}

export interface ChannelOverride {
  chatEnabled?: boolean;
  quality?: string;
  lowLatency?: boolean;
  disableAds?: boolean;
  playerId?: PlayerId;
  playerCustomArgs?: string;
}

export interface HotkeySettings {
  refresh: string;
  focusSearch: string;
  stopAll: string;
  openSettings: string;
  quit: string;
  /** Move linked dock (mpv + Chatterino) to the next monitor. */
  cycleDockMonitor: string;
}

export interface AppSettings {
  schemaVersion: number;
  theme: ThemeMode;
  streamlink: {
    source: StreamlinkSource;
    customPath: string;
  };
  player: {
    id: PlayerId;
    customPath: string;
    /** Extra player args appended after mpv presets (or full args for non-mpv). */
    customArgs: string;
    input: PlayerInput;
    mpv: MpvPresetSettings;
  };
  chat: {
    enabled: boolean;
    provider: ChatProvider;
    customPath: string;
    customArgs: string;
  };
  streaming: {
    quality: string;
    lowLatency: boolean;
    disableAds: boolean;
    /** Send undocumented Twitch viewer-presence telemetry for ready sessions. */
    channelPoints: boolean;
    /** Show Channel Points polls and predictions. Opt-in. */
    channelPointsPolls: boolean;
    /**
     * Channel Points chip on each mpv window. Opt-in; requires presence
     * (`channelPoints`) and website auth. Does not enable presence.
     */
    channelPointsHud: boolean;
    /**
     * Chip top-left as a fraction of the player inner size, or null for
     * the default top-right inset. One offset for every stream.
     */
    channelPointsHudOffset: { x: number; y: number } | null;
    /** How a newly opened stream interacts with already running streams. */
    streamOpenMode: StreamOpenMode;
    /**
     * @deprecated Compatibility mirror for older views. False only when
     * `streamOpenMode` is `multistream`; runtime launch behavior must not use it.
     */
    seamlessSwitch: boolean;
    /** Multistream grid used only when streamOpenMode is multistream. */
    multistreamLayout: MultistreamLayout;
    /** Where the large pane sits for 2+1 / 3+1 layouts. */
    unevenMainSide: UnevenMainSide;
    /**
     * In Multistream mode, show grips to resize chat↔video / tiles and move
     * the dock between monitors. Opt-out.
     */
    linkedDock: boolean;
    /**
     * When a watched channel raids out, show a countdown and follow that
     * slot to the raid target (EventSub). Opt-out.
     */
    followRaids: boolean;
    /**
     * Broadcast language codes for Top/category stream lists (Helix `language`).
     * Empty = all languages.
     */
    streamLanguages: string[];
    /** Fraction of work-area width reserved for Chatterino (0.12–0.45). */
    chatWidthFraction: number;
    webbrowser: boolean;
    webbrowserHeadless: boolean;
    webbrowserExecutable: string;
    retryStreams: number;
    retryMax: number;
    playerNoClose: boolean;
  };
  gui: {
    closeToTray: boolean;
    minimizeOnWatch: boolean;
    /** False until the first-run setup wizard is finished or skipped. */
    onboardingDone: boolean;
    /** Allow stg://watch/<login> deep links to start streams (off = navigate only). */
    deepLinkAutoWatch: boolean;
    followedView: FollowedView;
    followedSort: FollowedSort;
    followedPageSize: FollowedPageSize;
    /** Lowercase logins pinned to the top of Followed. */
    pinnedFollowed: string[];
    hideMatureFollowed: boolean;
    /** Extra logging, a debug console, and local crash files. */
    debugMode: boolean;
    /** Category filters for local debug output. Retained while debug mode is off. */
    debugCategories: DebugCategories;
    /** Last app version whose changelog was acknowledged after an update. */
    lastSeenChangelogVersion: string | null;
  };
  notifications: {
    followedOnline: boolean;
    /** Lowercase logins that should not trigger go-live notifications. */
    mutedFollowed: string[];
  };
  hotkeys: HotkeySettings;
  /** Per-channel launch overrides, keyed by lowercase login. */
  channels: Record<string, ChannelOverride>;
  sentryEnabled: boolean;
  /** @deprecated use streaming.quality */
  quality?: string;
  /** @deprecated use gui.closeToTray */
  closeToTray?: boolean;
}

export const SETTINGS_SCHEMA_VERSION = 25;

export const defaultDebugCategories = (): DebugCategories => ({
  windows: true,
  pointsCredit: true,
  pointsClaim: true,
  rewards: true,
  polls: true,
  raids: true,
});

export const defaultHotkeys = (): HotkeySettings => ({
  refresh: "F5",
  focusSearch: "Ctrl+K",
  stopAll: "Ctrl+Shift+S",
  openSettings: "Ctrl+,",
  quit: "Ctrl+Q",
  cycleDockMonitor: "Ctrl+Shift+M",
});

export const defaultSettings = (): AppSettings => ({
  schemaVersion: SETTINGS_SCHEMA_VERSION,
  theme: "system",
  streamlink: {
    source: "bundled",
    customPath: "",
  },
  player: {
    id: "mpv",
    customPath: "",
    customArgs: "",
    input: "default",
    mpv: defaultMpvPresets(),
  },
  chat: {
    enabled: true,
    provider: "embedded",
    customPath: "",
    customArgs: "",
  },
  streaming: {
    quality: "best",
    lowLatency: false,
    disableAds: false,
    channelPoints: false,
    channelPointsPolls: false,
    channelPointsHud: false,
    channelPointsHudOffset: null,
    // Keep the pre-v21 fresh-install behavior: one stream replaces the current one.
    streamOpenMode: "seamless",
    seamlessSwitch: true,
    multistreamLayout: DEFAULT_MULTISTREAM_LAYOUT,
    unevenMainSide: DEFAULT_UNEVEN_MAIN_SIDE,
    linkedDock: false,
    followRaids: true,
    streamLanguages: [],
    chatWidthFraction: 0.18,
    webbrowser: false,
    webbrowserHeadless: true,
    webbrowserExecutable: "",
    retryStreams: 1,
    retryMax: 3,
    playerNoClose: false,
  },
  gui: {
    closeToTray: true,
    minimizeOnWatch: false,
    onboardingDone: false,
    deepLinkAutoWatch: false,
    followedView: "grid",
    followedSort: "viewers-desc",
    followedPageSize: 24,
    pinnedFollowed: [],
    hideMatureFollowed: false,
    debugMode: false,
    debugCategories: defaultDebugCategories(),
    lastSeenChangelogVersion: null,
  },
  notifications: {
    followedOnline: true,
    mutedFollowed: [],
  },
  hotkeys: defaultHotkeys(),
  channels: {},
  // Crash reports are opt-IN: the onboarding wizard and Settings offer the
  // toggle, but nothing is sent until the user explicitly enables it.
  sentryEnabled: false,
});

export function chatEnabled(settings: AppSettings, login: string): boolean {
  return settings.channels[login.trim().toLowerCase()]?.chatEnabled ?? settings.chat.enabled;
}

export function wantsChatterino(settings: AppSettings, login: string): boolean {
  return settings.chat.provider === "chatterino" && chatEnabled(settings, login);
}

export function resolveChannelLaunch(
  settings: AppSettings,
  login: string,
  meta?: { title?: string; game?: string },
  opts?: { geometry?: string; sideBySideChat?: boolean; deferLayout?: boolean },
): {
  quality: string;
  lowLatency: boolean;
  disableAds: boolean;
  playerId: PlayerId;
  playerCustomArgs: string;
} {
  const override = settings.channels[login.toLowerCase()] ?? {};
  const playerId = override.playerId ?? settings.player.id;
  const channel = login.toLowerCase();
  const title = meta?.title || channel;
  const game = meta?.game || "";
  const sideBySideChat =
    opts?.sideBySideChat ?? wantsChatterino(settings, login);
  const playerCustomArgs =
    override.playerCustomArgs ??
    (playerId === "mpv"
      ? composeMpvPlayerArgs(
          settings.player.mpv,
          settings.player.customArgs,
          {
            channel,
            title,
            game,
          },
          {
            sideBySideChat,
            geometry: opts?.geometry,
            deferLayout: opts?.deferLayout,
          },
        )
      : settings.player.customArgs);
  return {
    quality: override.quality || settings.streaming.quality,
    lowLatency: override.lowLatency ?? settings.streaming.lowLatency,
    disableAds: override.disableAds ?? settings.streaming.disableAds,
    playerId,
    playerCustomArgs,
  };
}
