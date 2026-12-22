//! New releases: finding, checking, and installing them, and the changelog.
//! Address, key and format of `latest.json` are those of the Tauri app Rillmux
//! was up to 0.5.31, so its installs read the same file and update to this app.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use base64::Engine;
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;

use crate::host::{self, AppHandle};
use crate::state::State;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const MANIFEST: &str = "https://github.com/Wibias/Rillmux/releases/latest/download/latest.json";
/// Public half of the release key, `TAURI_SIGNING_PRIVATE_KEY`.
const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDU5NDQ1N0MzMkM1M0MyQTUKUldTbHdsTXN3MWRFV2U2akl3bjVPUFJmVlFocnBNaWo1S25BekQ2MXJjVXJFN2ZzVWxmKzJGMlIK";
const FIRST_CHECK: Duration = Duration::from_secs(4);
const EVERY: Duration = Duration::from_secs(60 * 60);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// Installers are about 40 MB.
const MAX_BYTES: usize = 512 * 1024 * 1024;

pub const CHANGELOG: &str = include_str!("../../CHANGELOG.md");

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    signature: String,
    url: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Idle,
    Checking,
    /// Checked, and this is the newest.
    Current,
    CheckFailed,
    Available,
    Downloading(u8),
    Installing,
    Failed,
}

#[derive(Default)]
pub struct Updates {
    pub phase: Phase,
    pub release: Option<Release>,
    pub dialog: bool,
    /// How many changelog entries are open.
    pub changelog: Option<usize>,
    started: Option<Instant>,
    checked: Option<Instant>,
}

impl Updates {
    pub fn busy(&self) -> bool {
        matches!(
            self.phase,
            Phase::Checking | Phase::Downloading(_) | Phase::Installing
        )
    }

    /// A download cannot be waved away.
    pub fn closable(&self) -> bool {
        !matches!(self.phase, Phase::Downloading(_) | Phase::Installing)
    }

    /// An offer found earlier is gone, whether installed by hand or withdrawn.
    fn none_newer(&mut self, asked: bool) {
        self.dialog = false;
        if self.release.take().is_some() {
            self.phase = Phase::Idle;
        }
        if asked {
            self.phase = Phase::Current;
        }
    }

    #[cfg(debug_assertions)]
    pub fn sample(phase: Phase, notes: &str) -> Self {
        let release = Release {
            version: "9.0.0".into(),
            notes: notes.into(),
            signature: String::new(),
            url: String::new(),
        };
        Self {
            phase,
            release: Some(release),
            dialog: true,
            ..Self::default()
        }
    }
}

fn numbers(version: &str) -> Vec<u64> {
    let version = version.trim().trim_start_matches(['v', 'V']);
    let version = version.split(['-', '+']).next().unwrap_or_default();
    version
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

fn is_newer(version: &str, than: &str) -> bool {
    let (mut a, mut b) = (numbers(version), numbers(than));
    let length = a.len().max(b.len());
    a.resize(length, 0);
    b.resize(length, 0);
    a > b
}

/// The version the user closed the dialog on. A file of its own, because the
/// settings file keeps the format of the Tauri app's.
fn skipped_path() -> PathBuf {
    crate::diagnostics::app_data_dir().join("skipped-update.txt")
}

fn parse(manifest: &str) -> Result<Release, String> {
    #[derive(Deserialize)]
    struct Platform {
        signature: String,
        url: String,
    }
    #[derive(Deserialize)]
    struct Manifest {
        version: String,
        #[serde(default)]
        notes: String,
        platforms: std::collections::HashMap<String, Platform>,
    }
    let mut manifest: Manifest = serde_json::from_str(manifest).map_err(|e| e.to_string())?;
    let platform = manifest.platforms.remove("windows-x86_64");
    let platform = platform.ok_or("no Windows installer in this release")?;
    if !platform.url.starts_with("https://") {
        return Err("the installer address is not https".into());
    }
    Ok(Release {
        version: manifest.version,
        notes: manifest.notes,
        signature: platform.signature,
        url: platform.url,
    })
}

fn verify(data: &[u8], signature: &str, key: &str) -> Result<(), String> {
    // Tauri wraps both files in another layer of base64.
    let text = |encoded: &str| {
        let bytes = base64::engine::general_purpose::STANDARD.decode(encoded.trim());
        let bytes = bytes.map_err(|e| e.to_string())?;
        String::from_utf8(bytes).map_err(|e| e.to_string())
    };
    let key = PublicKey::decode(&text(key)?).map_err(|e| e.to_string())?;
    let signature = Signature::decode(&text(signature)?).map_err(|e| e.to_string())?;
    key.verify(data, &signature, true)
        .map_err(|e| e.to_string())
}

async fn latest() -> Result<Release, String> {
    let reply = crate::http::shared_client().get(MANIFEST).send().await;
    let reply = reply
        .and_then(|reply| reply.error_for_status())
        .map_err(|e| e.to_string())?;
    parse(&reply.text().await.map_err(|e| e.to_string())?)
}

/// Once a second: check soon after the start and then every hour. Never in a
/// debug build, which an installer would not replace.
pub fn second(state: &mut State) {
    let updates = &mut state.updates;
    let started = *updates.started.get_or_insert_with(Instant::now);
    let due = updates
        .checked
        .map_or(started.elapsed() >= FIRST_CHECK, |at| at.elapsed() >= EVERY);
    if due && !cfg!(debug_assertions) {
        check(state, false);
    }
}

/// `asked`: the user pressed the button, so say what came of it.
pub fn check(state: &mut State, asked: bool) {
    let Some(app) = state.app.clone() else { return };
    let updates = &mut state.updates;
    if updates.busy() {
        return;
    }
    updates.checked = Some(Instant::now());
    if asked {
        updates.phase = Phase::Checking;
    }
    host::spawn(async move {
        let reply = latest().await;
        let skipped = std::fs::read_to_string(skipped_path()).unwrap_or_default();
        app.ui().update(move |state, _| {
            let updates = &mut state.updates;
            if !updates.closable() {
                return;
            }
            match reply {
                Ok(release) if is_newer(&release.version, VERSION) => {
                    updates.phase = Phase::Available;
                    updates.dialog |= asked || is_newer(&release.version, &skipped);
                    updates.release = Some(release);
                }
                Ok(_) => updates.none_newer(asked),
                Err(error) => {
                    crate::diagnostics::log_line(&format!("[update] check failed: {error}"));
                    if asked {
                        updates.phase = Phase::CheckFailed;
                    }
                }
            }
        });
    });
}

/// Close the dialog and do not open it again for this version.
pub fn dismiss(state: &mut State) {
    let updates = &mut state.updates;
    if !updates.closable() {
        return;
    }
    updates.dialog = false;
    if let Some(release) = &updates.release {
        if let Err(error) = std::fs::write(skipped_path(), &release.version) {
            crate::diagnostics::log_line(&format!("[update] choice not saved: {error}"));
        }
    }
}

pub fn install(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    let updates = &mut state.updates;
    let Some(release) = updates.release.clone().filter(|_| !updates.busy()) else {
        return;
    };
    updates.phase = Phase::Downloading(0);
    updates.dialog = true;
    host::spawn(async move {
        let reply = download(&app, &release).await;
        app.ui().update(move |state, tx| match reply {
            // The installer replaces this program, which must be gone by then.
            Ok(installer) if host::open_installer(&installer) => {
                state.updates.phase = Phase::Installing;
                tx.quit();
            }
            Ok(_) => state.updates.phase = Phase::Failed,
            Err(error) => {
                crate::diagnostics::log_line(&format!("[update] {error}"));
                state.updates.phase = Phase::Failed;
            }
        });
    });
}

async fn download(app: &AppHandle, release: &Release) -> Result<PathBuf, String> {
    let request = crate::http::shared_client()
        .get(&release.url)
        .timeout(DOWNLOAD_TIMEOUT);
    let reply = request
        .send()
        .await
        .and_then(|reply| reply.error_for_status());
    let mut reply = reply.map_err(|e| e.to_string())?;
    let total = reply.content_length().unwrap_or(0).max(1);
    let (mut data, mut shown) = (Vec::new(), 0);
    while let Some(chunk) = reply.chunk().await.map_err(|e| e.to_string())? {
        data.extend_from_slice(&chunk);
        if data.len() > MAX_BYTES {
            return Err("the installer is too large".into());
        }
        // The last percent is the signature check.
        let percent = (data.len() as u64 * 100 / total).min(99) as u8;
        if percent != shown {
            shown = percent;
            app.ui()
                .update(move |state, _| state.updates.phase = Phase::Downloading(percent));
        }
    }
    verify(&data, &release.signature, KEY)?;
    // A new folder, so nothing can be waiting beside the installer.
    let folder = std::env::temp_dir().join(format!("rillmux-update-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&folder).map_err(|e| e.to_string())?;
    let installer = folder.join("Rillmux-setup.exe");
    std::fs::write(&installer, data).map_err(|e| e.to_string())?;
    Ok(installer)
}

/// Whether the notes of this version are due: once, after an update.
pub fn changelog_due(state: &State) -> bool {
    let gui = &state.settings.gui;
    gui.onboarding_done && gui.last_seen_changelog_version.as_deref() != Some(VERSION)
}

pub fn close_changelog(state: &mut State) {
    state.updates.changelog = None;
    state.edit_settings(|settings| {
        settings.gui.last_seen_changelog_version = Some(VERSION.into());
    });
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Block<'a> {
    Heading(&'a str),
    Subheading(&'a str),
    Bullet(&'a str),
    Paragraph(&'a str),
}

fn block(line: &str) -> Option<Block<'_>> {
    let line = line.trim();
    let after = |mark: &str| line.strip_prefix(mark).map(str::trim);
    if line.is_empty() {
        None
    } else if let Some(text) = after("### ") {
        Some(Block::Subheading(text))
    } else if let Some(text) = after("## ").or_else(|| after("# ")) {
        Some(Block::Heading(text))
    } else if let Some(text) = after("- ").or_else(|| after("* ")) {
        Some(Block::Bullet(text))
    } else {
        Some(Block::Paragraph(line))
    }
}

pub fn blocks(notes: &str) -> Vec<Block<'_>> {
    notes.lines().filter_map(block).collect()
}

/// The newest `count` released sections of the changelog.
pub fn recent(changelog: &str, count: usize) -> &str {
    let mut starts = Vec::new();
    let mut at = 0;
    for line in changelog.split_inclusive('\n') {
        if line.starts_with("## [") {
            starts.push((at, line.to_lowercase().contains("[unreleased]")));
        }
        at += line.len();
    }
    let released = starts.iter().position(|(_, unreleased)| !unreleased);
    let Some(first) = released else { return "" };
    let end = starts
        .get(first + count)
        .map_or(changelog.len(), |(at, _)| *at);
    changelog[starts[first].0..end].trim()
}

/// A stretch of text with its markdown resolved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rich {
    pub text: String,
    pub bold: Vec<std::ops::Range<usize>>,
    pub links: Vec<(std::ops::Range<usize>, String)>,
}

fn is_web_url(url: &str) -> bool {
    let web = url.starts_with("https://") || url.starts_with("http://");
    web && !url.contains(|c: char| c.is_whitespace() || "\"'<>".contains(c))
}

/// Resolve `**bold**`, `[label](url)` and code marks; anything else stays as written.
pub fn rich(source: &str) -> Rich {
    let mut out = Rich::default();
    let mut rest = source;
    while let Some(at) = rest.find(['*', '[', '`']) {
        out.text.push_str(&rest[..at]);
        rest = &rest[at..];
        let start = out.text.len();
        if let Some((bold, after)) = rest.strip_prefix("**").and_then(|r| r.split_once("**")) {
            if !bold.is_empty() {
                out.text.push_str(bold);
                out.bold.push(start..out.text.len());
                rest = after;
                continue;
            }
        }
        let code = rest.strip_prefix('`').and_then(|r| r.split_once('`'));
        if let Some((code, after)) = code.filter(|(code, _)| !code.is_empty()) {
            out.text.push_str(code);
            rest = after;
            continue;
        }
        let link = rest.strip_prefix('[').and_then(|r| r.split_once("]("));
        let link = link.and_then(|(label, r)| r.split_once(')').map(|(url, r)| (label, url, r)));
        if let Some((label, url, after)) =
            link.filter(|(label, url, _)| !label.is_empty() && is_web_url(url))
        {
            out.text.push_str(label);
            out.links.push((start..out.text.len(), url.to_owned()));
            rest = after;
            continue;
        }
        // Each mark is one byte.
        out.text.push_str(&rest[..1]);
        rest = &rest[1..];
    }
    out.text.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("0.5.32", "0.5.31"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(!is_newer("0.5.31", "0.5.31"));
        assert!(!is_newer("0.5", "0.5.0"));
        assert!(is_newer("0.1", ""));
    }

    #[test]
    fn only_a_signed_installer_passes() {
        // The example of the minisign-verify documentation, wrapped like Tauri does.
        let wrap = |text: &str| base64::engine::general_purpose::STANDARD.encode(text);
        let key = wrap(
            "untrusted comment: minisign public key E7620F1842B4E81F\n\
             RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3",
        );
        let signature = wrap(
            "untrusted comment: signature from minisign secret key\n\
             RUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\n\
             trusted comment: timestamp:1633700835\tfile:test\tprehashed\n\
             wLMDjy9FLAuxZ3q4NlEvkgtyhrr0gtTu6KC4KBJdITbbOeAi1zBIYo0v4iTgt8jJpIidRJnp94ABQkJAgAooBQ==",
        );
        assert_eq!(verify(b"test", &signature, &key), Ok(()));
        assert!(verify(b"Test", &signature, &key).is_err());
        assert!(verify(b"test", &signature, KEY).is_err());
        assert!(verify(b"test", "", &key).is_err());
    }

    #[test]
    fn a_manifest_without_a_safe_windows_installer_is_refused() {
        let manifest = |url: &str| {
            format!(
                r#"{{"version":"1.0.0","platforms":{{"windows-x86_64":{{"signature":"s","url":"{url}"}}}}}}"#
            )
        };
        assert_eq!(
            parse(&manifest("https://a/b.exe")).unwrap().version,
            "1.0.0"
        );
        assert!(parse(&manifest("http://a/b.exe")).is_err());
        assert!(parse(r#"{"version":"1.0.0","platforms":{}}"#).is_err());
    }

    #[test]
    fn the_changelog_skips_unreleased_work() {
        let log = "# Log\n\n## [Unreleased]\n- later\n\n## [1.1.0] - x\n- b\n\n## [1.0.0]\n- a\n";
        assert_eq!(recent(log, 1), "## [1.1.0] - x\n- b");
        assert!(recent(log, 5).ends_with("- a"));
        assert_eq!(recent("nothing", 1), "");
        assert!(recent(CHANGELOG, 1).contains(VERSION));
    }

    #[test]
    fn notes_resolve_their_markdown() {
        let notes = rich("Use **Settings** or [the docs](https://a.b/c) * [x](javascript:1)");
        assert_eq!(notes.text, "Use Settings or the docs * [x](javascript:1)");
        assert_eq!(&notes.text[notes.bold[0].clone()], "Settings");
        assert_eq!(&notes.text[notes.links[0].0.clone()], "the docs");
        assert_eq!(notes.links.len(), 1);
        assert_eq!(rich("the `.msi` * ` is").text, "the .msi * ` is");
        assert_eq!(
            blocks("## A\n\n### B\n- c\nd"),
            [
                Block::Heading("A"),
                Block::Subheading("B"),
                Block::Bullet("c"),
                Block::Paragraph("d")
            ]
        );
    }
}
