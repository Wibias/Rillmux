//! mpv arguments. Port of `src/lib/settings/mpv.ts`.

use crate::settings::{Mpv, VolumeMode};

/// Share of the screen kept free for a chat beside the player.
const CHAT_WIDTH: f64 = 0.18;

fn is_plain(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

fn or_stream(text: String) -> String {
    if text.is_empty() {
        "stream".into()
    } else {
        text
    }
}

/// `<channel>-<stream_title>`, using only characters that need no quoting.
/// The title comes from Twitch, so nothing else may reach the command line.
pub fn window_title(channel: &str, title: &str) -> String {
    let channel: String = channel.chars().filter(|c| is_plain(*c)).collect();
    let mut fragment = String::new();
    for c in title.to_lowercase().chars() {
        if is_plain(c) {
            fragment.push(c);
        } else if !fragment.ends_with('_') {
            fragment.push('_');
        }
    }
    let fragment: String = fragment.trim_matches(['_', '-']).chars().take(80).collect();
    format!(
        "{}-{}",
        or_stream(channel.to_lowercase()),
        or_stream(fragment.trim_end_matches('_').to_owned())
    )
}

pub fn compose(mpv: &Mpv, extras: &str, channel: &str, title: &str, beside_chat: bool) -> String {
    let title = if title.is_empty() { channel } else { title };
    let title = window_title(channel, title);
    let mut args = vec!["--force-window=yes".to_owned(), "--keep-open=no".into()];
    let mut add = |on: bool, flags: &[&str]| {
        if on {
            args.extend(flags.iter().map(|flag| (*flag).to_owned()));
        }
    };
    add(mpv.no_border, &["--no-border"]);
    add(mpv.no_keepaspect_window, &["--no-keepaspect-window"]);
    let beside = format!("--geometry={:.0}%x100%+0+0", (1.0 - CHAT_WIDTH) * 100.0);
    add(beside_chat, &[&beside]);
    add(
        mpv.window_maximized && !beside_chat,
        &["--window-maximized=yes"],
    );
    add(mpv.loop_reload, &["--loop-playlist=inf", "--loop-file=inf"]);
    // Catch-up drains a forward buffer; without one there is no lag to measure.
    add(mpv.cache_rewind || mpv.auto_catch_up, &["--cache=yes"]);
    add(mpv.cache_rewind, &["--demuxer-max-back-bytes=250M"]);
    let volume = match mpv.volume_mode {
        VolumeMode::Max => mpv.volume_boost,
        VolumeMode::Custom => mpv.volume_custom,
        VolumeMode::Last => 100.0,
    };
    // The ceiling is passed even at 100, so the setting is a hard cap.
    args.push(format!("--volume-max={}", mpv.volume_boost));
    args.push(format!("--volume={volume}"));
    args.push(format!("--title=\"{title}\""));
    args.push(format!("--force-media-title=\"{title}\""));
    let extras = extras.trim();
    if !extras.is_empty() {
        args.push(extras.to_owned());
    }
    args.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn titles_cannot_break_out_of_the_argument() {
        assert_eq!(
            window_title("Shroud", "\" --script=evil.lua \"DROPS!"),
            "shroud-script_evil_lua_drops"
        );
        assert_eq!(window_title("Shroud", "日本語"), "shroud-stream");
    }

    #[test]
    fn defaults_match_the_react_app() {
        let mpv = Settings::default().player.mpv;
        assert_eq!(
            compose(&mpv, " --mute=yes ", "a", "Hi", false),
            "--force-window=yes --keep-open=no --no-border --no-keepaspect-window \
             --window-maximized=yes --loop-playlist=inf --loop-file=inf --cache=yes \
             --demuxer-max-back-bytes=250M --volume-max=100 --volume=100 \
             --title=\"a-hi\" --force-media-title=\"a-hi\" --mute=yes"
        );
        assert!(compose(&mpv, "", "a", "", true).contains("--geometry=82%x100%+0+0"));
    }
}
