import { afterEach, expect, it, vi } from "vitest";
import { useSettingsStore } from "../settings/store";
import { defaultSettings } from "../settings/types";
import { invoke } from "../tauri";
import { useWatchingStore } from "./store";
import { syncChatLayout } from "./store/layoutSchedule";
import { chatSyncState, independentChatChannels } from "./store/state";

vi.mock("../tauri", () => ({
  isTauri: () => true,
  invoke: vi.fn(async () => undefined),
}));

afterEach(() => {
  vi.useRealTimers();
  vi.clearAllMocks();
  independentChatChannels.clear();
  Object.assign(chatSyncState, { lastKey: "", inflight: "", generation: 0 });
  useWatchingStore.setState({ sessions: [], slotChannels: [] });
  useSettingsStore.getState().replaceSettings(defaultSettings());
});

it.each(["independent", "multistream"] as const)(
  "keeps video-only streams out of %s chat and releases the last dock",
  async (mode) => {
    vi.useFakeTimers();
    const settings = defaultSettings();
    settings.streaming.streamOpenMode = mode;
    settings.chat.provider = "chatterino";
    settings.chat.enabled = false;
    settings.channels.chat = { chatEnabled: true };
    useSettingsStore.setState({ settings });
    const channels = ["video", "chat"];
    useWatchingStore.setState({
      slotChannels: channels,
      sessions: channels.map((channel) => ({
        channel, id: channel, quality: "best", running: true,
      })),
    });
    syncChatLayout();
    await vi.advanceTimersByTimeAsync(110);
    if (mode === "multistream") {
      expect(invoke).toHaveBeenCalledWith("open_chatterino_chat", { channels: ["chat"] });
      expect(invoke).toHaveBeenCalledWith("layout_watching",
        expect.objectContaining({ channels, reserveChat: true }));
    } else {
      expect(invoke).toHaveBeenCalledWith("open_independent_chatterino_chat", { channel: "chat" });
      expect(invoke).not.toHaveBeenCalledWith("open_independent_chatterino_chat", { channel: "video" });
    }
    if (mode === "multistream") {
      const remaining = useWatchingStore.getState().sessions.slice(0, 1);
      vi.mocked(invoke).mockResolvedValueOnce(undefined).mockResolvedValueOnce(remaining);
      await useWatchingStore.getState().stopSession("chat");
    } else {
      useSettingsStore.getState().setChannelOverride("chat", null);
      syncChatLayout();
    }
    await vi.advanceTimersByTimeAsync(110);
    expect(invoke).toHaveBeenLastCalledWith("layout_watching", expect.objectContaining({
      channels: mode === "multistream" ? ["video"] : [],
      reserveChat: false,
    }));
    if (mode === "multistream") {
      expect(invoke).toHaveBeenCalledWith("close_owned_chatterino");
    } else {
      expect(invoke).toHaveBeenCalledWith("close_independent_chatterino_chat", { channel: "chat" });
    }
  },
);
