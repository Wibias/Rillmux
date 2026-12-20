import { describe, expect, it } from "vitest";
import {
  chatEnabled,
  defaultSettings,
  resolveChannelLaunch,
  SETTINGS_SCHEMA_VERSION,
} from "./types";
import { migrateSettings, useSettingsStore } from "./store";
import {
  composeMpvPlayerArgs,
  defaultMpvPresets,
} from "./mpv";
import { matchesHotkey, normalizeHotkey } from "../hotkeys";
import { isStreamlinkMissingError } from "../doctor";

describe("migrateSettings", () => {
  it("returns defaults for empty input", () => {
    const result = migrateSettings(null);
    expect(result.schemaVersion).toBe(SETTINGS_SCHEMA_VERSION);
    expect(result.chat.provider).toBe("embedded");
    expect(result.streaming.multistreamLayout).toBe("2x2");
    expect(result.streaming.linkedDock).toBe(false);
    expect(result.streaming.chatWidthFraction).toBe(0.18);
    expect(result.streaming.lowLatency).toBe(false);
    expect(result.streaming.disableAds).toBe(false);
    expect(result.streaming.channelPoints).toBe(false);
    expect(result.streaming.channelPointsPolls).toBe(false);
    expect(result.streaming.channelPointsHud).toBe(false);
    expect(result.streaming.channelPointsHudOffset).toBeNull();
    expect(result.streaming.streamOpenMode).toBe("seamless");
    expect(result.streaming.followRaids).toBe(true);
    expect(result.streaming.streamLanguages).toEqual([]);
    expect(result.gui.onboardingDone).toBe(false);
    expect(result.gui.debugMode).toBe(false);
    expect(result.gui.debugCategories).toEqual({
      windows: true,
      pointsCredit: true,
      pointsClaim: true,
      rewards: true,
      polls: true,
      raids: true,
    });
    expect(result.player.input).toBe("default");
    expect(result.player.mpv).toEqual(defaultMpvPresets());
    expect(result.hotkeys.refresh).toBe("F5");
    expect(result.channels).toEqual({});
  });

  it("migrates v1 flat quality/closeToTray fields", () => {
    const result = migrateSettings({
      schemaVersion: 1,
      theme: "light",
      quality: "720p",
      closeToTray: false,
    });
    expect(result.theme).toBe("light");
    expect(result.streaming.quality).toBe("720p");
    expect(result.gui.closeToTray).toBe(false);
    expect(result.gui.onboardingDone).toBe(false);
    expect(result.schemaVersion).toBe(SETTINGS_SCHEMA_VERSION);
    expect(result.player.id).toBe(defaultSettings().player.id);
    expect(result.player.mpv.cacheRewind).toBe(true);
  });

  it("fills disableAds, player input, hotkeys when migrating from v2", () => {
    const result = migrateSettings({
      schemaVersion: 2,
      theme: "dark",
      streaming: {
        quality: "best",
        lowLatency: true,
        webbrowser: true,
        webbrowserHeadless: true,
        webbrowserExecutable: "",
        retryStreams: 1,
        retryMax: 3,
        playerNoClose: false,
      },
      player: {
        id: "mpv",
        customPath: "",
        customArgs: "",
      },
    });
    expect(result.streaming.disableAds).toBe(false);
    expect(result.streaming.channelPoints).toBe(false);
    expect(result.streaming.streamOpenMode).toBe("seamless");
    expect(result.streaming.webbrowser).toBe(false);
    expect(result.player.input).toBe("default");
    expect(result.player.mpv.noBorder).toBe(true);
    expect(result.hotkeys.focusSearch).toBe("Ctrl+K");
    expect(result.schemaVersion).toBe(SETTINGS_SCHEMA_VERSION);
  });

  it("preserves onboardingDone when already completed", () => {
    const result = migrateSettings({
      schemaVersion: 5,
      gui: { closeToTray: true, minimizeOnWatch: false, onboardingDone: true },
    });
    expect(result.gui.onboardingDone).toBe(true);
  });

  it("preserves the last seen changelog version across migrations", () => {
    const result = migrateSettings({
      schemaVersion: 23,
      gui: { lastSeenChangelogVersion: "0.5.21" },
    });
    expect(result.gui.lastSeenChangelogVersion).toBe("0.5.21");
  });

  it("keeps linked dock grips when the open mode is not multistream", () => {
    const result = migrateSettings({
      schemaVersion: 23,
      streaming: { streamOpenMode: "independent", linkedDock: true },
    });
    expect(result.streaming.streamOpenMode).toBe("independent");
    expect(result.streaming.linkedDock).toBe(true);
  });

  it("restores multistream dock grips cleared by leaving the mode", () => {
    const result = migrateSettings({
      schemaVersion: 22,
      streaming: {
        streamOpenMode: "multistream",
        linkedDock: false,
        chatWidthFraction: 0.18,
      },
    });
    expect(result.streaming.linkedDock).toBe(true);
  });

  it("normalizes streamLanguages and defaults missing to empty", () => {
    const empty = migrateSettings({ schemaVersion: 12, streaming: {} });
    expect(empty.streaming.streamLanguages).toEqual([]);
    const kept = migrateSettings({
      schemaVersion: 12,
      streaming: { streamLanguages: ["EN", " de ", "en", "bad!", "pt-br", "other"] },
    });
    expect(kept.streaming.streamLanguages).toEqual(["en", "de", "other"]);
  });

  it("normalizes mutedFollowed and defaults missing to empty", () => {
    const empty = migrateSettings({
      schemaVersion: 13,
      notifications: { followedOnline: true },
    });
    expect(empty.notifications.mutedFollowed).toEqual([]);
    const kept = migrateSettings({
      schemaVersion: 13,
      notifications: {
        followedOnline: true,
        mutedFollowed: ["Forsen", " forsen ", "xqc", ""],
      },
    });
    expect(kept.notifications.mutedFollowed).toEqual(["forsen", "xqc"]);
  });

  it("defaults missing Channel Points HUD keys and sanitizes offset", () => {
    const missing = migrateSettings({ schemaVersion: 18, streaming: {} });
    expect(missing.streaming.channelPointsHud).toBe(false);
    expect(missing.streaming.channelPointsHudOffset).toBeNull();
    const garbage = migrateSettings({
      schemaVersion: 18,
      streaming: { channelPointsHudOffset: { x: "nope", y: 0.2 } },
    });
    expect(garbage.streaming.channelPointsHudOffset).toBeNull();
    const kept = migrateSettings({
      schemaVersion: 18,
      streaming: {
        channelPointsHud: true,
        channelPointsHudOffset: { x: 0.2, y: 0.3 },
      },
    });
    expect(kept.streaming.channelPointsHud).toBe(true);
    expect(kept.streaming.channelPointsHudOffset).toEqual({ x: 0.2, y: 0.3 });
    const clamped = migrateSettings({
      schemaVersion: 18,
      streaming: { channelPointsHudOffset: { x: 1.5, y: -0.2 } },
    });
    expect(clamped.streaming.channelPointsHudOffset).toEqual({ x: 1, y: 0 });
  });

  it("defaults missing debug categories to enabled and preserves explicit filters", () => {
    const missing = migrateSettings({
      schemaVersion: 19,
      gui: { debugMode: true },
    });
    expect(missing.gui.debugCategories).toEqual({
      windows: true,
      pointsCredit: true,
      pointsClaim: true,
      rewards: true,
      polls: true,
      raids: true,
    });

    const kept = migrateSettings({
      schemaVersion: 19,
      gui: {
        debugMode: true,
        debugCategories: {
          windows: false,
          pointsCredit: true,
          pointsClaim: false,
          rewards: true,
          polls: false,
          raids: true,
        },
      },
    });
    expect(kept.gui.debugCategories).toEqual({
      windows: false,
      pointsCredit: true,
      pointsClaim: false,
      rewards: true,
      polls: false,
      raids: true,
    });
  });

  it("turns off webbrowser when migrating from schema < 8", () => {
    const result = migrateSettings({
      schemaVersion: 7,
      streaming: {
        ...defaultSettings().streaming,
        webbrowser: true,
      },
    });
    expect(result.streaming.webbrowser).toBe(false);
  });
});

describe("composeMpvPlayerArgs", () => {
  it("includes recommended flags and appends extras", () => {
    const args = composeMpvPlayerArgs(defaultMpvPresets(), "--vo=gpu", {
      channel: "forsen",
      title: "hello",
      game: "Minecraft",
    });
    expect(args).toContain("--no-border");
    expect(args).toContain("--window-maximized=yes");
    expect(args).toContain("--demuxer-max-back-bytes=250M");
    expect(args).toContain("--vo=gpu");
    expect(args).toContain('--title="forsen-hello"');
  });

  it("uses side geometry instead of maximized for Chatterino layout", () => {
    const args = composeMpvPlayerArgs(
      defaultMpvPresets(),
      "",
      { channel: "forsen", title: "Live", game: "Variety" },
      { sideBySideChat: true },
    );
    expect(args).toContain("--geometry=82%x100%+0+0");
    expect(args).not.toContain("--window-maximized=yes");
  });

  it("applies the configured volume strategy within the saved ceiling", () => {
    const meta = { channel: "forsen", title: "Live", game: "Variety" };
    const maximum = composeMpvPlayerArgs(
      { ...defaultMpvPresets(), volumeBoost: 200, volumeMode: "max" },
      "",
      meta,
    );
    expect(maximum).toContain("--volume-max=200");
    expect(maximum).toContain("--volume=200");

    const custom = composeMpvPlayerArgs(
      {
        ...defaultMpvPresets(),
        volumeBoost: 200,
        volumeMode: "custom",
        volumeCustom: 275,
      },
      "",
      meta,
    );
    expect(custom).toContain("--volume-max=200");
    expect(custom).toContain("--volume=200");

    const normal = composeMpvPlayerArgs(defaultMpvPresets(), "", meta);
    expect(normal).toContain("--volume-max=100");
    expect(normal).toContain("--volume=100");
  });

  it("rejects an unknown stored volume boost", () => {
    expect(
      migrateSettings({ player: { mpv: { volumeBoost: 9000 } } }).player.mpv
        .volumeBoost,
    ).toBe(100);
    expect(
      migrateSettings({ player: { mpv: { volumeBoost: 150 } } }).player.mpv
        .volumeBoost,
    ).toBe(150);
    const custom = migrateSettings({
      player: {
        mpv: { volumeMode: "custom", volumeBoost: 150, volumeCustom: 9000 },
      },
    }).player.mpv;
    expect(custom.volumeMode).toBe("custom");
    expect(custom.volumeCustom).toBe(150);
  });
});

describe("resolveChannelLaunch", () => {
  it("applies per-channel quality override and composes mpv args", () => {
    const settings = defaultSettings();
    settings.channels.forsen = { quality: "720p" };
    const launch = resolveChannelLaunch(settings, "Forsen", {
      title: "Live",
      game: "Variety",
    });
    expect(launch.quality).toBe("720p");
    expect(launch.playerId).toBe("mpv");
    expect(launch.playerCustomArgs).toContain("--no-border");
    expect(launch.playerCustomArgs).toContain("forsen-live");
  });

  it("keeps the previous default and applies saved chat exceptions in both directions", () => {
    const settings = migrateSettings({ chat: { provider: "chatterino" } });
    expect(chatEnabled(settings, "other")).toBe(true);
    settings.channels.video = { chatEnabled: false };
    expect(resolveChannelLaunch(settings, "Video").playerCustomArgs).not.toContain("--geometry=82%");
    settings.chat.enabled = false;
    settings.channels.chat = { chatEnabled: true };
    const saved = migrateSettings(JSON.parse(JSON.stringify(settings)));
    expect(chatEnabled(saved, "other")).toBe(false);
    expect(resolveChannelLaunch(saved, "CHAT").playerCustomArgs).toContain("--geometry=82%");
  });

  it("ignores non-boolean chat preferences in imported settings", () => {
    expect(migrateSettings({ chat: { enabled: "false" } }).chat.enabled).toBe(true);
    const saved = migrateSettings({
      chat: { enabled: false },
      channels: { video: { chatEnabled: "false", quality: "best" } },
    });
    expect(chatEnabled(saved, "video")).toBe(false);
    expect(saved.channels.video.quality).toBe("best");
  });

  it("resets chat without deleting a channel's quality", () => {
    const { setChannelOverride } = useSettingsStore.getState();
    setChannelOverride("Video", { quality: "720p", chatEnabled: false });
    setChannelOverride("video", { chatEnabled: undefined });
    expect(useSettingsStore.getState().settings.channels.video).toEqual({ quality: "720p" });
    setChannelOverride("video", null);
  });

  it("composes side-by-side mpv geometry when chat is Chatterino", () => {
    const settings = defaultSettings();
    settings.chat.provider = "chatterino";
    const launch = resolveChannelLaunch(settings, "forsen");
    expect(launch.playerCustomArgs).toContain("--geometry=82%x100%+0+0");
    expect(launch.playerCustomArgs).not.toContain("--window-maximized=yes");
  });
});

describe("hotkeys", () => {
  it("normalizes ctrl combinations", () => {
    expect(normalizeHotkey("ctrl+k")).toBe("Ctrl+K");
    expect(normalizeHotkey("Control+Shift+s")).toBe("Ctrl+Shift+S");
  });

  it("matches event-like payloads", () => {
    const event = {
      key: "k",
      ctrlKey: true,
      altKey: false,
      shiftKey: false,
      metaKey: false,
    } as KeyboardEvent;
    expect(matchesHotkey(event, "Ctrl+K")).toBe(true);
    expect(matchesHotkey(event, "F5")).toBe(false);
  });
});

describe("isStreamlinkMissingError", () => {
  it("detects Streamlink not-found messages", () => {
    expect(isStreamlinkMissingError("Streamlink executable not found")).toBe(
      true,
    );
    expect(isStreamlinkMissingError("player mpv not found")).toBe(false);
    expect(isStreamlinkMissingError(null)).toBe(false);
  });
});
