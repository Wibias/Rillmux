//! Shortcuts written as `Ctrl+Shift+S`. Port of `src/lib/hotkeys.ts`.

use rune::{Key, KeyEvent, Tx};

use crate::settings::Hotkeys;
use crate::state::{Route, State};
use crate::ui::{FOLLOWED_SEARCH, SEARCH_FIELD};
use crate::watching;

/// The shortcut a key press spells, or `None` for a modifier on its own.
/// Names follow `KeyboardEvent.key`, which the saved settings use.
pub fn combo(event: &KeyEvent) -> Option<String> {
    let key = match &event.key {
        Key::Command(c) => c.to_uppercase().to_string(),
        Key::Text(text) if text.chars().count() == 1 => text.to_uppercase(),
        Key::Function(number) => format!("F{number}"),
        Key::Enter => "Enter".into(),
        Key::Backspace => "Backspace".into(),
        Key::Delete => "Delete".into(),
        Key::Insert => "Insert".into(),
        Key::Left => "ArrowLeft".into(),
        Key::Right => "ArrowRight".into(),
        Key::Up => "ArrowUp".into(),
        Key::Down => "ArrowDown".into(),
        Key::Home => "Home".into(),
        Key::End => "End".into(),
        Key::PageUp => "PageUp".into(),
        Key::PageDown => "PageDown".into(),
        Key::Pause => "Pause".into(),
        _ => return None,
    };
    if key.trim().is_empty() {
        return None;
    }
    let mods = event.mods;
    let held = [
        (mods.ctrl || mods.cmd, "Ctrl"),
        (mods.alt, "Alt"),
        (mods.shift, "Shift"),
        (mods.logo, "Meta"),
    ];
    let mut parts: Vec<&str> = held
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, name)| *name)
        .collect();
    parts.push(&key);
    Some(parts.join("+"))
}

fn normalize(combo: &str) -> String {
    // The key itself can be the separator: `+` or `Ctrl++`.
    let combo = combo.trim();
    let before_plus = combo.strip_suffix('+').map(str::trim_end);
    let before_plus = before_plus.filter(|rest| rest.is_empty() || rest.ends_with('+'));
    let combo = before_plus.unwrap_or(combo);
    let parts = combo
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty());
    let names = parts.map(|part| match part.to_lowercase().as_str() {
        "control" | "ctrl" => "Ctrl".to_owned(),
        "meta" | "cmd" | "command" => "Meta".to_owned(),
        "option" | "alt" => "Alt".to_owned(),
        "shift" => "Shift".to_owned(),
        lower if lower.len() == 1 || is_function_key(lower) => part.to_uppercase(),
        _ => part.to_owned(),
    });
    let plus = before_plus.map(|_| "+".to_owned());
    names.chain(plus).collect::<Vec<_>>().join("+")
}

fn is_function_key(lower: &str) -> bool {
    let digits = lower.strip_prefix('f').unwrap_or_default();
    (1..=2).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
}

const LOCAL_SEARCH: &str = "Ctrl+F";

/// Searches the Followed page, unless the user gave the key another job.
pub fn local_search(keys: &Hotkeys) -> Option<&'static str> {
    let taken = [
        &keys.refresh,
        &keys.focus_search,
        &keys.stop_all,
        &keys.open_settings,
        &keys.quit,
        &keys.cycle_dock_monitor,
    ];
    let free = taken.iter().all(|key| normalize(key) != LOCAL_SEARCH);
    free.then_some(LOCAL_SEARCH)
}

/// The window's shortcuts. Returns whether the key was one.
pub fn on_key(state: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(pressed) = combo(event) else {
        return false;
    };
    let keys = &state.settings.hotkeys;
    let is = |wanted: &str| !wanted.trim().is_empty() && normalize(wanted) == pressed;
    // Works while typing too; the others would steal keys from a text field.
    if is(&keys.focus_search) {
        state.go(Route::Search);
        tx.focus(SEARCH_FIELD, false);
        return true;
    }
    let local = local_search(keys).is_some_and(|key| key == pressed);
    if local && state.route == Route::Followed && state.auth.logged_in() {
        let search = &mut state.followed_search;
        (search.anchor, search.focus) = (0, search.text.len());
        tx.focus(FOLLOWED_SEARCH, false);
        return true;
    }
    if tx.text_focused() {
        return false;
    }
    if pressed == "Alt+ArrowLeft" {
        state.go_back();
    } else if is(&keys.refresh) {
        state.reload();
    } else if is(&keys.open_settings) {
        state.go(Route::Settings);
    } else if is(&keys.stop_all) {
        watching::stop_all(state);
    } else if is(&keys.cycle_dock_monitor) {
        crate::host::runtime().spawn_blocking(crate::streaming::dock_cycle_monitor);
    } else if is(&keys.quit) {
        tx.quit();
    } else {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Mods;

    fn press(key: Key, ctrl: bool, shift: bool) -> KeyEvent {
        let mods = Mods {
            ctrl,
            cmd: ctrl,
            shift,
            ..Mods::default()
        };
        KeyEvent { key, mods }
    }

    #[test]
    fn the_default_shortcuts_match_their_keys() {
        let keys = crate::settings::Settings::default().hotkeys;
        let spelled = |event| combo(&event).unwrap();
        assert_eq!(
            spelled(press(Key::Function(5), false, false)),
            normalize(&keys.refresh)
        );
        assert_eq!(
            spelled(press(Key::Command('k'), true, false)),
            normalize(&keys.focus_search)
        );
        assert_eq!(
            spelled(press(Key::Command('s'), true, true)),
            normalize(&keys.stop_all)
        );
        assert_eq!(
            spelled(press(Key::Command(','), true, false)),
            normalize(&keys.open_settings)
        );
    }

    #[test]
    fn saved_spellings_vary() {
        assert_eq!(normalize("control + shift+s"), "Ctrl+Shift+S");
        assert_eq!(normalize("f11"), "F11");
        assert_eq!(normalize("arrowUp"), "arrowUp");
    }

    #[test]
    fn plus_can_be_the_key() {
        for event in [
            press(Key::Text("+".into()), false, false),
            press(Key::Command('+'), true, false),
            press(Key::Command('+'), true, true),
        ] {
            let spelled = combo(&event).unwrap();
            assert_eq!(normalize(&spelled), spelled);
        }
        assert_eq!(normalize("ctrl + +"), "Ctrl++");
        assert_eq!(normalize("Ctrl+"), "Ctrl");
    }

    #[test]
    fn shortcuts_leave_text_fields_and_other_keys_alone() {
        let mut state = State::default();
        let mut tx = Tx::default();
        assert!(!on_key(
            &mut state,
            &press(Key::Text("a".into()), false, false),
            &mut tx
        ));
        assert!(on_key(
            &mut state,
            &press(Key::Command(','), true, false),
            &mut tx
        ));
        assert_eq!(state.route, Route::Settings);
    }
}
