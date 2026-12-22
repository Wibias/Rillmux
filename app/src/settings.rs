//! Settings, in the format of `src/lib/settings/types.ts` (schema 25).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

pub const SCHEMA_VERSION: u32 = 25;
/// The file of the Tauri app (up to 0.5.31), read once to take its settings over.
const TAURI_FILE: &str = "settings.json";
/// Older Tauri versions left a `settings.json` in this folder too.
const FILE: &str = "settings-rune.json";

/// `#[serde(other)]` on the default makes an unknown value read as the default.
macro_rules! choice {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $text:literal),*; $default:ident = $default_text:literal }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name {
            $(#[serde(rename = $text)] $variant,)*
            #[default]
            #[serde(rename = $default_text, other)]
            $default,
        }

        #[allow(dead_code)]
        impl $name {
            /// Every choice, the default first.
            pub const ALL: &'static [Self] = &[Self::$default, $(Self::$variant),*];

            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)*
                    Self::$default => $default_text,
                }
            }

            pub fn parse(text: &str) -> Self {
                match text {
                    $($text => Self::$variant,)*
                    _ => Self::$default,
                }
            }
        }
    };
}

choice!(ThemeMode { Dark = "dark", Light = "light"; System = "system" });
choice!(StreamlinkSource { System = "system", Custom = "custom"; Bundled = "bundled" });
choice!(
    /// How a newly opened stream treats the ones already running.
    OpenMode { Independent = "independent", Multistream = "multistream"; Seamless = "seamless" }
);
choice!(
    /// The 0.5 app also offered a browser, Chrome and "custom", which never
    /// opened a chat. A file that names one of them gets the built-in chat.
    ChatProvider { Chatterino = "chatterino"; Embedded = "embedded" }
);
choice!(PlayerId {
    Vlc = "vlc", Mpc = "mpc", PotPlayer = "potplayer", Custom = "custom"; Mpv = "mpv"
});
choice!(PlayerInput { Fifo = "fifo", Http = "http"; Default = "default" });
choice!(VolumeMode { Max = "max", Custom = "custom"; Last = "last" });
choice!(
    /// Where mpv keeps what was played.
    RewindStore { Disk = "disk"; Memory = "memory" }
);
choice!(
    /// Minutes of a stream mpv keeps in memory.
    Rewind { Two = "2", Five = "5", Ten = "10", Thirty = "30"; One = "1" }
);
choice!(
    /// Gigabytes of a stream mpv keeps on the disk.
    DiskLimit {
        Five = "5", TwentyFive = "25", Fifty = "50", Hundred = "100"; Ten = "10"
    }
);
choice!(FollowedView { List = "list"; Grid = "grid" });
choice!(FollowedSort {
    ViewersAsc = "viewers-asc", Uptime = "uptime-desc", Name = "name";
    ViewersDesc = "viewers-desc"
});
choice!(MainSide { Right = "right", Top = "top", Bottom = "bottom"; Left = "left" });
choice!(Layout {
    One = "1", Two = "2", OneByTwo = "1x2", OneByThree = "1x3", OneByFour = "1x4",
    TwoPlusOne = "2plus1", ThreePlusOne = "3plus1", ThreeByTwo = "3x2", FourByTwo = "4x2",
    EightByOne = "8x1"; TwoByTwo = "2x2"
});

impl Rewind {
    pub fn minutes(self) -> u32 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Five => 5,
            Self::Ten => 10,
            Self::Thirty => 30,
        }
    }

    /// The memory limit given to mpv and shown in the settings: a minute at
    /// 8 Mbit/s is 60 MB.
    pub fn memory_mb(self) -> u32 {
        self.minutes() * 60
    }
}

impl DiskLimit {
    pub const SORTED: [Self; 5] = [
        Self::Five,
        Self::Ten,
        Self::TwentyFive,
        Self::Fifty,
        Self::Hundred,
    ];

    /// Share of the limit that holds video; the rest is room for new video
    /// until old video is deleted.
    pub const FILLED: f64 = 0.97;

    pub fn gigabytes(self) -> u32 {
        match self {
            Self::Five => 5,
            Self::Ten => 10,
            Self::TwentyFive => 25,
            Self::Fifty => 50,
            Self::Hundred => 100,
        }
    }
}

impl Player {
    /// The disk needs a line to mpv that only the standard input leaves open.
    pub fn disk_works(&self) -> bool {
        self.input == PlayerInput::Default
    }

    /// Where the buffer goes, whatever was chosen.
    pub fn rewind_store(&self) -> RewindStore {
        if self.disk_works() {
            self.mpv.rewind_store
        } else {
            RewindStore::Memory
        }
    }

    pub fn rewind_disk_bytes(&self) -> Option<u64> {
        let disk = self.mpv.cache_rewind && self.rewind_store() == RewindStore::Disk;
        disk.then(|| u64::from(self.mpv.rewind_disk.gigabytes()) * 1_000_000_000)
    }
}

impl Layout {
    pub fn capacity(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two | Self::OneByTwo => 2,
            Self::OneByThree | Self::TwoPlusOne => 3,
            Self::OneByFour | Self::TwoByTwo | Self::ThreePlusOne => 4,
            Self::ThreeByTwo => 6,
            Self::FourByTwo | Self::EightByOne => 8,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Streamlink {
    pub source: StreamlinkSource,
    pub custom_path: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mpv {
    pub no_border: bool,
    pub no_keepaspect_window: bool,
    pub window_maximized: bool,
    pub loop_reload: bool,
    pub cache_rewind: bool,
    pub rewind_store: RewindStore,
    pub rewind: Rewind,
    pub rewind_disk: DiskLimit,
    pub volume_mode: VolumeMode,
    pub volume_custom: f64,
    pub volume_boost: f64,
    pub auto_catch_up: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub id: PlayerId,
    pub custom_path: String,
    pub custom_args: String,
    pub input: PlayerInput,
    pub mpv: Mpv,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    pub enabled: bool,
    pub provider: ChatProvider,
    pub custom_path: String,
    pub custom_args: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HudOffset {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Streaming {
    pub quality: String,
    pub low_latency: bool,
    pub prepare_streams: bool,
    pub disable_ads: bool,
    pub channel_points: bool,
    pub channel_points_polls: bool,
    pub channel_points_hud: bool,
    pub channel_points_hud_offset: Option<HudOffset>,
    pub stream_open_mode: OpenMode,
    /// Mirror of `stream_open_mode` in settings taken over from 0.5.x.
    pub seamless_switch: bool,
    pub multistream_layout: Layout,
    pub uneven_main_side: MainSide,
    pub linked_dock: bool,
    pub follow_raids: bool,
    pub stream_languages: Vec<String>,
    pub chat_width_fraction: f64,
    pub webbrowser: bool,
    pub webbrowser_headless: bool,
    pub webbrowser_executable: String,
    /// Neither has ever had an effect; kept because the file has them.
    pub retry_streams: f64,
    pub retry_max: f64,
    pub player_no_close: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugCategories {
    pub windows: bool,
    pub points_credit: bool,
    pub points_claim: bool,
    pub rewards: bool,
    pub polls: bool,
    pub raids: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gui {
    pub close_to_tray: bool,
    pub minimize_on_watch: bool,
    pub onboarding_done: bool,
    pub deep_link_auto_watch: bool,
    pub followed_view: FollowedView,
    pub followed_sort: FollowedSort,
    pub followed_page_size: u32,
    pub pinned_followed: Vec<String>,
    pub hide_mature_followed: bool,
    pub debug_mode: bool,
    pub debug_categories: DebugCategories,
    pub last_seen_changelog_version: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notifications {
    pub followed_online: bool,
    pub muted_followed: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hotkeys {
    pub refresh: String,
    pub focus_search: String,
    pub stop_all: String,
    pub open_settings: String,
    pub quit: String,
    pub cycle_dock_monitor: String,
}

/// Launch settings of one channel. `None` follows the global setting.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChannelOverride {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub low_latency: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disable_ads: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player_id: Option<PlayerId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player_custom_args: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub schema_version: u32,
    pub theme: ThemeMode,
    pub streamlink: Streamlink,
    pub player: Player,
    pub chat: Chat,
    pub streaming: Streaming,
    pub gui: Gui,
    pub notifications: Notifications,
    pub hotkeys: Hotkeys,
    pub channels: BTreeMap<String, ChannelOverride>,
    pub sentry_enabled: bool,
}

fn defaults() -> Value {
    json!({
        "schemaVersion": SCHEMA_VERSION,
        "theme": "system",
        "streamlink": { "source": "bundled", "customPath": "" },
        "player": {
            "id": "mpv", "customPath": "", "customArgs": "", "input": "default",
            "mpv": {
                "noBorder": true, "noKeepaspectWindow": true, "windowMaximized": true,
                "loopReload": true, "cacheRewind": true, "rewindStore": "memory", "rewind": "1", "rewindDisk": "10", "volumeMode": "last",
                "volumeCustom": 100.0, "volumeBoost": 100.0, "autoCatchUp": false,
            },
        },
        "chat": { "enabled": true, "provider": "embedded", "customPath": "", "customArgs": "" },
        "streaming": {
            "quality": "best", "lowLatency": false, "disableAds": false,
            "prepareStreams": true,
            "channelPoints": false, "channelPointsPolls": false, "channelPointsHud": false,
            "channelPointsHudOffset": null,
            "streamOpenMode": "seamless", "seamlessSwitch": true,
            "multistreamLayout": "2x2", "unevenMainSide": "left",
            "linkedDock": false, "followRaids": true, "streamLanguages": [],
            "chatWidthFraction": 0.18,
            "webbrowser": false, "webbrowserHeadless": true, "webbrowserExecutable": "",
            "retryStreams": 1.0, "retryMax": 3.0, "playerNoClose": false,
        },
        "gui": {
            "closeToTray": true, "minimizeOnWatch": false, "onboardingDone": false,
            "deepLinkAutoWatch": false, "followedView": "grid", "followedSort": "viewers-desc",
            "followedPageSize": 24, "pinnedFollowed": [], "hideMatureFollowed": false,
            "debugMode": false,
            "debugCategories": {
                "windows": true, "pointsCredit": true, "pointsClaim": true,
                "rewards": true, "polls": true, "raids": true,
            },
            "lastSeenChangelogVersion": null,
        },
        "notifications": { "followedOnline": true, "mutedFollowed": [] },
        "hotkeys": {
            "refresh": "F5", "focusSearch": "Ctrl+K", "stopAll": "Ctrl+Shift+S",
            "openSettings": "Ctrl+,", "quit": "Ctrl+Q", "cycleDockMonitor": "Ctrl+Shift+M",
        },
        "channels": {},
        "sentryEnabled": false,
    })
}

impl Default for Settings {
    fn default() -> Self {
        serde_json::from_value(defaults()).expect("default settings match the types")
    }
}

/// Keep each stored value whose type fits; one bad field must not reset the rest.
fn overlay(base: &mut Value, input: &Value) {
    match (base, input) {
        (Value::Object(base), Value::Object(input)) => {
            for (key, slot) in base.iter_mut() {
                if let Some(value) = input.get(key) {
                    overlay(slot, value);
                }
            }
        }
        (slot @ Value::Bool(_), Value::Bool(_))
        | (slot @ Value::String(_), Value::String(_))
        | (slot @ Value::Number(_), Value::Number(_)) => *slot = input.clone(),
        (Value::Array(slot), Value::Array(items)) => {
            *slot = items
                .iter()
                .filter(|item| item.is_string())
                .cloned()
                .collect();
        }
        _ => {}
    }
}

fn clean_logins(logins: &mut Vec<String>, max: usize) {
    let mut seen = std::collections::HashSet::new();
    *logins = std::mem::take(logins)
        .iter()
        .map(|login| login.trim().to_lowercase())
        .filter(|login| !login.is_empty() && seen.insert(login.clone()))
        .take(max)
        .collect();
}

impl Settings {
    /// Read a settings blob of any earlier version.
    pub fn migrate(raw: &Value) -> Self {
        let mut merged = defaults();
        overlay(&mut merged, raw);

        let streaming = &raw["streaming"];
        // v0 kept these two at the top level.
        if streaming["quality"].is_null() && raw["quality"].is_string() {
            merged["streaming"]["quality"] = raw["quality"].clone();
        }
        if raw["gui"]["closeToTray"].is_null() && raw["closeToTray"].is_boolean() {
            merged["gui"]["closeToTray"] = raw["closeToTray"].clone();
        }
        // Up to v20 the open mode was one switch.
        let known_mode = matches!(
            streaming["streamOpenMode"].as_str(),
            Some("independent" | "seamless" | "multistream")
        );
        if !known_mode && streaming["seamlessSwitch"] == Value::Bool(false) {
            merged["streaming"]["streamOpenMode"] = "multistream".into();
        }
        // These default to null, which says nothing about their type.
        merged["streaming"]["channelPointsHudOffset"] =
            hud_offset(&streaming["channelPointsHudOffset"]);
        if let Some(version) = raw["gui"]["lastSeenChangelogVersion"].as_str() {
            if !version.trim().is_empty() {
                merged["gui"]["lastSeenChangelogVersion"] = version.trim().into();
            }
        }
        if let Some(channels) = raw["channels"].as_object() {
            merged["channels"] = Value::Object(readable_channels(channels));
        }
        if !matches!(
            merged["gui"]["followedPageSize"].as_f64(),
            Some(12.0 | 24.0 | 48.0)
        ) {
            merged["gui"]["followedPageSize"] = 24.into();
        }
        let page_size = merged["gui"]["followedPageSize"].as_f64().unwrap_or(24.0) as u32;
        merged["gui"]["followedPageSize"] = page_size.into();
        merged["schemaVersion"] = SCHEMA_VERSION.into();

        let mut settings: Settings = serde_json::from_value(merged).unwrap_or_default();
        let schema = raw["schemaVersion"].as_f64().unwrap_or(0.0);
        if schema < 23.0
            && settings.streaming.stream_open_mode == OpenMode::Multistream
            && streaming["linkedDock"] != Value::Bool(true)
        {
            settings.streaming.linked_dock = true;
        }
        // v8 turned this off: it made the first stream start very slow.
        if schema < 8.0 {
            settings.streaming.webbrowser = false;
        }
        settings.normalize();
        settings
    }

    /// Bring every value into its allowed range.
    pub fn normalize(&mut self) {
        let mpv = &mut self.player.mpv;
        if ![100.0, 130.0, 150.0, 200.0, 300.0].contains(&mpv.volume_boost) {
            mpv.volume_boost = 100.0;
        }
        mpv.volume_custom = mpv.volume_custom.round().clamp(1.0, mpv.volume_boost);

        let streaming = &mut self.streaming;
        streaming.chat_width_fraction = streaming.chat_width_fraction.clamp(0.12, 0.45);
        streaming.seamless_switch = streaming.stream_open_mode != OpenMode::Multistream;
        clean_logins(&mut streaming.stream_languages, usize::MAX);
        streaming.stream_languages.retain(|code| {
            code == "other" || (code.len() == 2 && code.bytes().all(|b| b.is_ascii_lowercase()))
        });
        streaming.stream_languages.truncate(100);

        clean_logins(&mut self.gui.pinned_followed, 50);
        clean_logins(&mut self.notifications.muted_followed, usize::MAX);
    }

    pub fn chat_enabled(&self, login: &str) -> bool {
        self.channels
            .get(&login.trim().to_lowercase())
            .and_then(|channel| channel.chat_enabled)
            .unwrap_or(self.chat.enabled)
    }

    pub fn wants_chatterino(&self, login: &str) -> bool {
        self.chat.provider == ChatProvider::Chatterino && self.chat_enabled(login)
    }

    /// Edit a channel's overrides, dropping the entry once it says nothing.
    pub fn edit_channel(&mut self, login: &str, edit: impl FnOnce(&mut ChannelOverride)) {
        let login = login.trim().to_lowercase();
        if login.is_empty() {
            return;
        }
        let mut channel = self.channels.remove(&login).unwrap_or_default();
        edit(&mut channel);
        if channel != ChannelOverride::default() {
            self.channels.insert(login, channel);
        }
    }

    pub fn toggle_pin(&mut self, login: &str) {
        let login = login.trim().to_lowercase();
        let pins = &mut self.gui.pinned_followed;
        match pins.iter().position(|pin| *pin == login) {
            Some(index) => drop(pins.remove(index)),
            None => pins.push(login),
        }
        self.normalize();
    }
}

fn hud_offset(raw: &Value) -> Value {
    match (raw["x"].as_f64(), raw["y"].as_f64()) {
        (Some(x), Some(y)) => json!({ "x": x.clamp(0.0, 1.0), "y": y.clamp(0.0, 1.0) }),
        _ => Value::Null,
    }
}

/// Channel entries with every unreadable field removed.
fn readable_channels(channels: &Map<String, Value>) -> Map<String, Value> {
    let read = |value: &Value| serde_json::from_value::<ChannelOverride>(value.clone()).is_ok();
    channels
        .iter()
        .filter_map(|(login, value)| {
            let fields = value.as_object()?;
            let fields: Map<_, _> = fields
                .iter()
                .filter(|(key, value)| read(&json!({ key.as_str(): value })))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            Some((login.to_lowercase(), Value::Object(fields)))
        })
        .collect()
}

/// `%APPDATA%\Rillmux\settings-rune.json`.
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn open() -> Self {
        Self {
            path: crate::diagnostics::app_data_dir().join(FILE),
        }
    }

    /// Stored settings, or the Tauri app's on first start.
    pub fn load(&self) -> Settings {
        let tauri = self.path.parent().and_then(Path::parent).map(|root| {
            root.join(crate::branding::APP_DATA_FOLDER_PACKAGE)
                .join(TAURI_FILE)
        });
        std::iter::once(self.path.clone())
            .chain(tauri)
            // `app_data_dir` moves the Tauri app's folder here if it finds no other.
            .chain([self.path.with_file_name(TAURI_FILE)])
            .find_map(|path| read(&path))
            .unwrap_or_default()
    }

    /// Replace the file in one step, so a crash cannot leave half of it.
    pub fn save(&self, settings: &Settings) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_vec_pretty(&json!({ "settings": settings }))?;
        let draft = self.path.with_extension("json.tmp");
        std::fs::write(&draft, text)?;
        std::fs::rename(&draft, &self.path)
    }
}

fn read(path: &Path) -> Option<Settings> {
    let value: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    value.get("settings").map(Settings::migrate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_start_takes_over_the_tauri_apps_settings() {
        let root = std::env::temp_dir().join(format!("rillmux-settings-{}", uuid::Uuid::new_v4()));
        let store = Store {
            path: root.join("Rillmux").join(FILE),
        };
        let write = |folder: &str, follow: bool| {
            let dir = root.join(folder);
            std::fs::create_dir_all(&dir).unwrap();
            let blob = json!({ "settings": { "streaming": { "followRaids": follow } } });
            std::fs::write(dir.join(TAURI_FILE), blob.to_string()).unwrap();
        };
        let default = Settings::default().streaming.follow_raids;
        assert_eq!(store.load().streaming.follow_raids, default);
        // Its folder already moved to the new name.
        write("Rillmux", !default);
        assert_eq!(store.load().streaming.follow_raids, !default);
        // Both there: the one beside `Rillmux` is newer.
        write(crate::branding::APP_DATA_FOLDER_PACKAGE, default);
        assert_eq!(store.load().streaming.follow_raids, default);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_saved_blob_reads_back_unchanged() {
        let mut settings = Settings::default();
        settings.gui.followed_sort = FollowedSort::Uptime;
        settings.edit_channel("Shroud", |channel| channel.quality = Some("720p60".into()));
        let blob = serde_json::to_value(&settings).unwrap();
        assert_eq!(Settings::migrate(&blob), settings);
    }

    #[test]
    fn one_bad_value_does_not_reset_the_rest() {
        let settings = Settings::migrate(&json!({
            "schemaVersion": 25,
            "theme": 7,
            "player": { "id": "winamp", "customPath": "C:/mpv.exe" },
            "streaming": { "quality": "720p", "chatWidthFraction": 9 },
            "channels": { "Ninja": { "chatEnabled": "yes", "quality": "480p" } },
        }));
        assert_eq!(settings.theme, ThemeMode::System);
        assert_eq!(settings.player.id, PlayerId::Mpv);
        assert_eq!(settings.player.custom_path, "C:/mpv.exe");
        assert_eq!(settings.streaming.quality, "720p");
        assert_eq!(settings.streaming.chat_width_fraction, 0.45);
        assert_eq!(settings.channels["ninja"].quality.as_deref(), Some("480p"));
        assert!(settings.channels["ninja"].chat_enabled.is_none());
    }

    #[test]
    fn old_schemas_migrate_like_the_react_app() {
        let settings = Settings::migrate(&json!({
            "schemaVersion": 7,
            "quality": "480p",
            "closeToTray": false,
            "streaming": { "seamlessSwitch": false, "webbrowser": true },
        }));
        assert_eq!(settings.streaming.quality, "480p");
        assert!(!settings.gui.close_to_tray);
        assert_eq!(settings.streaming.stream_open_mode, OpenMode::Multistream);
        assert!(!settings.streaming.webbrowser);
    }

    #[test]
    fn rewind_length_survives_and_defaults() {
        let read = |rewind: Value| {
            let blob = json!({ "player": { "mpv": { "rewind": rewind } } });
            Settings::migrate(&blob).player.mpv.rewind
        };
        assert_eq!(read(json!("10")), Rewind::Ten);
        assert_eq!(read(json!("7")), Rewind::One);
        assert_eq!(read(Value::Null), Rewind::One);
    }

    #[test]
    fn clearing_the_last_override_drops_the_channel() {
        let mut settings = Settings::default();
        settings.edit_channel("a", |channel| channel.chat_enabled = Some(false));
        assert!(!settings.chat_enabled("A"));
        settings.edit_channel("a", |channel| channel.chat_enabled = None);
        assert!(settings.channels.is_empty());
    }
}
