//! The React app's English strings, read from the same JSON files.

use std::collections::HashMap;
use std::sync::OnceLock;

const NAMESPACES: [(&str, &str); 7] = [
    ("common", include_str!("../../src/locales/en/common.json")),
    ("errors", include_str!("../../src/locales/en/errors.json")),
    (
        "multistream",
        include_str!("../../src/locales/en/multistream.json"),
    ),
    ("nav", include_str!("../../src/locales/en/nav.json")),
    (
        "onboarding",
        include_str!("../../src/locales/en/onboarding.json"),
    ),
    ("routes", include_str!("../../src/locales/en/routes.json")),
    (
        "settings",
        include_str!("../../src/locales/en/settings.json"),
    ),
];

fn strings() -> &'static HashMap<String, String> {
    static STRINGS: OnceLock<HashMap<String, String>> = OnceLock::new();
    STRINGS.get_or_init(|| {
        let mut out = HashMap::new();
        for (namespace, json) in NAMESPACES {
            let value = serde_json::from_str(json).expect("locale files are valid JSON");
            flatten(namespace, ':', &value, &mut out);
        }
        out
    })
}

fn flatten(prefix: &str, sep: char, value: &serde_json::Value, out: &mut HashMap<String, String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, value) in map {
                flatten(&format!("{prefix}{sep}{key}"), '.', value, out);
            }
        }
        serde_json::Value::String(text) => {
            out.insert(prefix.to_owned(), text.clone());
        }
        _ => {}
    }
}

/// `t("routes:followedTitle")`. An unknown key shows itself, as i18next does.
pub fn t(key: &str) -> &str {
    strings().get(key).map_or(key, String::as_str)
}

/// `t` with `{{name}}` placeholders filled in.
pub fn tf(key: &str, vars: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = t(key);
    // One pass, so a stream title containing `{{…}}` is never expanded.
    while let Some((before, after)) = rest.split_once("{{") {
        out.push_str(before);
        let Some((name, tail)) = after.split_once("}}") else {
            rest = after;
            break;
        };
        let value = vars.iter().find(|(key, _)| *key == name.trim());
        out.push_str(value.map_or("", |(_, value)| value));
        rest = tail;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_placeholders_without_expanding_the_values() {
        let text = tf(
            "routes:streamViewersUptimeGame",
            &[
                ("viewers", "1.2K"),
                ("uptime", "3h"),
                ("game", "{{viewers}}"),
            ],
        );
        assert_eq!(text, "1.2K viewers • 3h • {{viewers}}");
    }

    #[test]
    fn unknown_keys_show_themselves() {
        assert_eq!(t("routes:nope"), "routes:nope");
    }
}
