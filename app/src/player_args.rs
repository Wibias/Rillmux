//! mpv arguments. Port of `src/lib/settings/mpv.ts`.

use crate::settings::{Player, Rewind, RewindStore, VolumeMode};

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

pub fn compose(
    player: &Player,
    extras: &str,
    channel: &str,
    title: &str,
    beside_chat: bool,
    low_latency: bool,
) -> String {
    let mpv = &player.mpv;
    let title = if title.is_empty() { channel } else { title };
    let title = window_title(channel, title);
    let mut args = vec![
        "--force-window=yes".to_owned(),
        "--keep-open=no".into(),
        // Keeps decoded pictures in video memory; mpv decodes on the CPU by default.
        "--hwdec=auto".into(),
    ];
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
    // mpv builds up two seconds after it ran dry, so a short hiccup does not
    // stop the picture again. Without donate-buffer=no, mpv adds the unused
    // forward buffer (150 MB) to the rewind limit.
    let cached = mpv.cache_rewind || mpv.auto_catch_up;
    add(
        cached,
        &[
            "--cache=yes",
            "--cache-pause-wait=2",
            "--demuxer-donate-buffer=no",
        ],
    );
    // Playback starts with that reserve too. With low latency Twitch has less
    // video at hand, so the first picture would come over a second later.
    add(cached && !low_latency, &["--cache-pause-initial=yes"]);
    if mpv.cache_rewind {
        // The backend moves the buffer to the disk once it can watch its size.
        let rewind = match player.rewind_store() {
            RewindStore::Memory => mpv.rewind,
            RewindStore::Disk => Rewind::One,
        };
        let mb = rewind.memory_mb();
        args.push(format!("--demuxer-max-back-bytes={mb}M"));
    }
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
    use crate::settings::{PlayerInput, Settings};

    #[test]
    fn titles_cannot_break_out_of_the_argument() {
        assert_eq!(
            window_title("Shroud", "\" --script=evil.lua \"DROPS!"),
            "shroud-script_evil_lua_drops"
        );
        assert_eq!(window_title("Shroud", "日本語"), "shroud-stream");
    }

    #[test]
    fn default_arguments() {
        let player = Settings::default().player;
        assert_eq!(
            compose(&player, " --mute=yes ", "a", "Hi", false, false),
            "--force-window=yes --keep-open=no --hwdec=auto --no-border --no-keepaspect-window \
             --window-maximized=yes --loop-playlist=inf --loop-file=inf --cache=yes \
             --cache-pause-wait=2 --demuxer-donate-buffer=no --cache-pause-initial=yes --demuxer-max-back-bytes=60M \
             --volume-max=100 --volume=100 \
             --title=\"a-hi\" --force-media-title=\"a-hi\" --mute=yes"
        );
        assert!(compose(&player, "", "a", "", true, false).contains("--geometry=82%x100%+0+0"));
        let low_latency = compose(&player, "", "a", "", false, true);
        assert!(!low_latency.contains("--cache-pause-initial"));
        assert!(low_latency.contains("--cache-pause-wait=2"));
    }

    #[test]
    fn the_disk_starts_with_the_small_buffer() {
        let mut player = Settings::default().player;
        let args = |player: &Player| compose(player, "", "a", "", false, false);
        player.mpv.rewind = Rewind::Five;
        assert!(args(&player).contains("--demuxer-max-back-bytes=300M"));
        assert_eq!(player.rewind_disk_bytes(), None);
        player.mpv.rewind_store = RewindStore::Disk;
        assert!(args(&player).contains("--demuxer-max-back-bytes=60M"));
        assert_eq!(player.rewind_disk_bytes(), Some(10_000_000_000));
        player.input = PlayerInput::Http;
        assert!(args(&player).contains("--demuxer-max-back-bytes=300M"));
        assert_eq!(player.rewind_disk_bytes(), None);
        player.input = PlayerInput::Default;
        player.mpv.cache_rewind = false;
        assert!(!args(&player).contains("cache"));
        assert!(!args(&player).contains("back-bytes"));
        assert_eq!(player.rewind_disk_bytes(), None);
    }
}
