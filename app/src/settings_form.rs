//! What the Settings page holds besides the settings themselves.

use rune::TextEdit;

use crate::settings::Settings;
use crate::state::{Route, State};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Interface,
    Streaming,
    Player,
    Chat,
    Notifications,
    Hotkeys,
    Channels,
    General,
}

impl Tab {
    pub const ALL: [(Tab, &'static str); 8] = [
        (Tab::Interface, "settings:tabInterface"),
        (Tab::Streaming, "settings:tabStreaming"),
        (Tab::Player, "settings:tabPlayer"),
        (Tab::Chat, "settings:tabChat"),
        (Tab::Notifications, "settings:tabNotifications"),
        (Tab::Hotkeys, "settings:tabHotkeys"),
        (Tab::Channels, "settings:tabChannels"),
        (Tab::General, "settings:tabGeneral"),
    ];
}

/// A setting typed into a text field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Draft {
    Quality,
    PlayerPath,
    PlayerArgs,
    Volume,
    RetryStreams,
    RetryMax,
    /// Quality override of one channel.
    Channel(String),
}

impl Draft {
    const FIXED: [Draft; 6] = [
        Draft::Quality,
        Draft::PlayerPath,
        Draft::PlayerArgs,
        Draft::Volume,
        Draft::RetryStreams,
        Draft::RetryMax,
    ];

    pub fn key(&self) -> String {
        match self {
            Draft::Channel(login) => format!("draft-channel-{login}"),
            fixed => format!("draft-{fixed:?}"),
        }
    }

    fn read(&self, settings: &Settings) -> String {
        match self {
            Draft::Quality => settings.streaming.quality.clone(),
            Draft::PlayerPath => settings.player.custom_path.clone(),
            Draft::PlayerArgs => settings.player.custom_args.clone(),
            Draft::Volume => settings.player.mpv.volume_custom.to_string(),
            Draft::RetryStreams => settings.streaming.retry_streams.to_string(),
            Draft::RetryMax => settings.streaming.retry_max.to_string(),
            Draft::Channel(login) => settings
                .channels
                .get(login)
                .and_then(|channel| channel.quality.clone())
                .unwrap_or_default(),
        }
    }

    /// Text that is not a number leaves a number setting as it was.
    fn write(&self, settings: &mut Settings, text: &str) {
        let number = text.trim().parse::<f64>().ok().filter(|n| n.is_finite());
        match self {
            Draft::Quality => settings.streaming.quality = text.to_owned(),
            Draft::PlayerPath => settings.player.custom_path = text.to_owned(),
            Draft::PlayerArgs => settings.player.custom_args = text.to_owned(),
            Draft::Volume => {
                settings.player.mpv.volume_custom =
                    number.unwrap_or(settings.player.mpv.volume_custom)
            }
            Draft::RetryStreams => {
                settings.streaming.retry_streams =
                    number.unwrap_or(settings.streaming.retry_streams).max(0.0)
            }
            Draft::RetryMax => {
                settings.streaming.retry_max =
                    number.unwrap_or(settings.streaming.retry_max).max(0.0)
            }
            // An empty override stays listed until it is removed.
            Draft::Channel(login) => {
                settings.edit_channel(login, |channel| channel.quality = Some(text.to_owned()))
            }
        }
    }
}

struct Entry {
    draft: Draft,
    edit: TextEdit,
    /// The text that was last read from or written to the settings.
    synced: String,
}

#[derive(Default)]
pub struct SettingsForm {
    pub tab: Tab,
    /// "Custom" is chosen, though the text may still name a preset.
    pub custom_quality: bool,
    pub mute_login: TextEdit,
    pub channel_login: TextEdit,
    pub channel_quality: TextEdit,
    /// Why an import or export failed.
    pub error: Option<String>,
    drafts: Vec<Entry>,
}

impl SettingsForm {
    pub fn draft(&self, draft: &Draft) -> Option<&TextEdit> {
        let entry = self.drafts.iter().find(|entry| entry.draft == *draft)?;
        Some(&entry.edit)
    }

    pub fn draft_mut(&mut self, draft: &Draft) -> Option<&mut TextEdit> {
        let entry = self.drafts.iter_mut().find(|entry| entry.draft == *draft)?;
        Some(&mut entry.edit)
    }
}

/// Carry typed text into the settings, and changed settings into the fields.
/// Runs after every input while the page shows. Returns whether anything changed.
pub fn sync_drafts(state: &mut State) -> bool {
    if state.route != Route::Settings {
        return false;
    }
    let overrides = state.settings.channels.iter();
    let channels = overrides
        .filter(|(_, channel)| channel.quality.is_some())
        .map(|(login, _)| Draft::Channel(login.clone()));
    let wanted: Vec<_> = Draft::FIXED.into_iter().chain(channels).collect();
    let mut drafts = std::mem::take(&mut state.form.drafts);
    drafts.retain(|entry| wanted.contains(&entry.draft));
    let mut changed = false;
    for draft in wanted {
        if !drafts.iter().any(|entry| entry.draft == draft) {
            let text = draft.read(&state.settings);
            drafts.push(Entry {
                draft,
                edit: TextEdit::new(text.clone()),
                synced: text,
            });
            changed = true;
        }
    }
    for entry in &mut drafts {
        if entry.edit.text != entry.synced {
            entry.synced = entry.edit.text.clone();
            state.edit_settings(|settings| entry.draft.write(settings, &entry.synced));
            changed = true;
        } else if !entry.edit.focused {
            // Also puts back a number that was cleared or clamped.
            let text = entry.draft.read(&state.settings);
            if text != entry.synced {
                entry.edit = TextEdit::new(text.clone());
                entry.synced = text;
                changed = true;
            }
        }
    }
    state.form.drafts = drafts;
    changed
}

/// The page's own keys for a new override or mute: `Some` once it is a login.
pub fn login_of(edit: &TextEdit) -> Option<String> {
    let login = edit.text.trim().trim_start_matches('@').to_lowercase();
    (!login.is_empty()).then_some(login)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_page() -> State {
        let mut state = State::default();
        state.route = Route::Settings;
        sync_drafts(&mut state);
        state
    }

    fn type_into(state: &mut State, draft: &Draft, text: &str) {
        let edit = state.form.draft_mut(draft).unwrap();
        *edit = TextEdit::new(text);
        edit.focused = true;
        assert!(sync_drafts(state));
    }

    #[test]
    fn typing_changes_the_setting_and_a_reset_changes_the_field() {
        let mut state = on_page();
        type_into(&mut state, &Draft::PlayerArgs, "--mute");
        assert_eq!(state.settings.player.custom_args, "--mute");
        state.edit_settings(|settings| settings.player.custom_args.clear());
        state.form.draft_mut(&Draft::PlayerArgs).unwrap().focused = false;
        assert!(sync_drafts(&mut state));
        assert_eq!(state.form.draft(&Draft::PlayerArgs).unwrap().text, "");
        assert!(!sync_drafts(&mut state));
    }

    #[test]
    fn a_number_being_typed_is_not_rewritten_until_the_field_is_left() {
        let mut state = on_page();
        type_into(&mut state, &Draft::Volume, "900");
        assert_eq!(state.settings.player.mpv.volume_custom, 100.0);
        assert_eq!(state.form.draft(&Draft::Volume).unwrap().text, "900");
        type_into(&mut state, &Draft::Volume, "");
        assert_eq!(state.settings.player.mpv.volume_custom, 100.0);
        state.form.draft_mut(&Draft::Volume).unwrap().focused = false;
        sync_drafts(&mut state);
        assert_eq!(state.form.draft(&Draft::Volume).unwrap().text, "100");
    }

    #[test]
    fn channel_fields_follow_the_overrides() {
        let mut state = on_page();
        state.edit_settings(|s| s.edit_channel("ninja", |c| c.quality = Some("720p".into())));
        sync_drafts(&mut state);
        let ninja = Draft::Channel("ninja".into());
        type_into(&mut state, &ninja, "480p");
        assert_eq!(
            state.settings.channels["ninja"].quality.as_deref(),
            Some("480p")
        );
        state.edit_settings(|s| s.edit_channel("ninja", |c| c.quality = None));
        sync_drafts(&mut state);
        assert!(state.form.draft(&ninja).is_none());
    }
}
