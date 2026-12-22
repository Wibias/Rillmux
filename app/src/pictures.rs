//! Picture downloads that one stalled connection cannot hold up.
//!
//! Over HTTP/2 every picture shares one connection to Twitch, and when that
//! stalls, a whole page of them stays blank. So they are spread over a few, and
//! a silent one is given up early and replaced.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use reqwest::Client;
use tokio::sync::Semaphore;
use tokio::time::timeout;

const CONNECTIONS: usize = 4;
/// Rune's own fetchers stop at 4, which leaves most of a page waiting.
const DOWNLOADS: usize = 24;
const MAX_BYTES: usize = 8 * 1024 * 1024;
/// How long the server may stay silent, for each attempt. It grows, because
/// Twitch takes seconds for a preview size that nobody asked for before.
const PATIENCE: [Duration; 3] = [
    Duration::from_millis(1500),
    Duration::from_secs(3),
    Duration::from_secs(6),
];
/// A category can get new box art under its old address.
const KEEP: Duration = Duration::from_secs(7 * 24 * 60 * 60);

#[derive(Debug, PartialEq)]
enum Failure {
    /// Asking again would not help.
    Refused,
    Connection,
}

/// A client keeps one connection. The number tells a replaced one apart.
type Slot = Mutex<(usize, Client)>;

fn slot(turn: usize) -> &'static Slot {
    static SLOTS: OnceLock<[Slot; CONNECTIONS]> = OnceLock::new();
    let slots =
        SLOTS.get_or_init(|| std::array::from_fn(|_| Mutex::new((0, crate::http::build_client()))));
    &slots[turn % CONNECTIONS]
}

fn connection(turn: usize) -> (usize, Client) {
    slot(turn).lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Many downloads fail together on one connection; only the first replaces it.
fn replace_connection(turn: usize, failed: usize) {
    let mut slot = slot(turn).lock().unwrap_or_else(|e| e.into_inner());
    if slot.0 == failed {
        *slot = (failed + 1, crate::http::build_client());
    }
}

async fn attempt(client: &Client, url: &str, patience: Duration) -> Result<Vec<u8>, Failure> {
    let reply = timeout(patience, client.get(url).send()).await;
    let reply = reply.ok().and_then(Result::ok).ok_or(Failure::Connection)?;
    let mut reply = reply.error_for_status().map_err(|_| Failure::Refused)?;
    let mut bytes = Vec::new();
    loop {
        let chunk = timeout(patience, reply.chunk()).await;
        let chunk = chunk.ok().and_then(Result::ok).ok_or(Failure::Connection)?;
        let Some(chunk) = chunk else {
            return Ok(bytes);
        };
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err(Failure::Refused);
        }
        bytes.extend_from_slice(&chunk);
    }
}

async fn fetch(url: &str, patience: &[Duration]) -> Result<Vec<u8>, Failure> {
    static TURNS: Semaphore = Semaphore::const_new(DOWNLOADS);
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let _turn = TURNS.acquire().await;
    let first = NEXT.fetch_add(1, Ordering::Relaxed);
    for (tried, patience) in patience.iter().enumerate() {
        let turn = first.wrapping_add(tried);
        let (number, client) = connection(turn);
        match attempt(&client, url, *patience).await {
            Err(Failure::Connection) => replace_connection(turn, number),
            done => return done,
        }
    }
    Err(Failure::Connection)
}

pub async fn download(url: &str) -> Option<Vec<u8>> {
    let stored = stored_path(url);
    if let Some(bytes) = stored.as_deref().and_then(read_stored) {
        return Some(bytes);
    }
    let bytes = fetch(url, &PATIENCE).await.ok()?;
    if let Some(path) = stored {
        store(&path, &bytes);
    }
    Some(bytes)
}

fn folder() -> PathBuf {
    crate::diagnostics::app_data_dir().join("pictures")
}

/// Box art and avatars stay the same for days. Previews change every minute.
fn stored_path(url: &str) -> Option<PathBuf> {
    let lasting = url.contains("/ttv-boxart/") || url.contains("/jtv_user_pictures/");
    lasting.then(|| {
        let name: String = crate::images::image_id(url)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        folder().join(name)
    })
}

fn is_current(path: &Path) -> bool {
    let written = path.metadata().and_then(|about| about.modified());
    written.is_ok_and(|at| at.elapsed().is_ok_and(|age| age < KEEP))
}

fn read_stored(path: &Path) -> Option<Vec<u8>> {
    is_current(path).then(|| std::fs::read(path).ok()).flatten()
}

/// Written under another name first, so nobody reads half a picture.
fn store(path: &Path, bytes: &[u8]) {
    static WRITES: AtomicUsize = AtomicUsize::new(0);
    let number = WRITES.fetch_add(1, Ordering::Relaxed);
    let part = path.with_extension(format!("{}-{number}.part", std::process::id()));
    let _ = path.parent().map(std::fs::create_dir_all);
    let written = std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
}

pub fn remove_old() {
    remove_old_in(&folder());
}

fn remove_old_in(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if !is_current(&path) {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Answers with `replies` in turn, one per connection. Nothing means that
    /// it stays silent.
    fn server(replies: Vec<Option<&'static str>>) -> (String, std::sync::Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a", listener.local_addr().unwrap());
        let asked = std::sync::Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        std::thread::spawn(move || {
            let mut silent = Vec::new();
            for reply in replies {
                let (mut stream, _) = listener.accept().unwrap();
                let _ = stream.read(&mut [0; 1024]);
                count.fetch_add(1, Ordering::SeqCst);
                match reply {
                    Some(reply) => stream.write_all(reply.as_bytes()).unwrap(),
                    None => silent.push(stream),
                }
            }
            std::thread::sleep(Duration::from_secs(5));
        });
        (url, asked)
    }

    const PICTURE: &str = "HTTP/1.1 200 OK\r\ncontent-length: 3\r\nconnection: close\r\n\r\nabc";
    const MISSING: &str =
        "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
    const SHORT: [Duration; 3] = [Duration::from_millis(300); 3];

    #[tokio::test]
    async fn a_silent_connection_is_given_up_for_another() {
        let (url, asked) = server(vec![None, Some(PICTURE)]);
        assert_eq!(fetch(&url, &SHORT).await, Ok(b"abc".to_vec()));
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_missing_picture_is_asked_for_once() {
        let (url, asked) = server(vec![Some(MISSING), Some(PICTURE)]);
        assert_eq!(fetch(&url, &SHORT).await, Err(Failure::Refused));
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn only_lasting_pictures_are_stored() {
        let stored = |path: &str| stored_path(&format!("https://static-cdn.jtvnw.net/{path}"));
        assert!(stored("previews-ttv/live_user_a-440x248.jpg?t=1").is_none());
        let first = stored("ttv-boxart/1-285x380.jpg").unwrap();
        assert_ne!(first, stored("ttv-boxart/2-285x380.jpg").unwrap());
        assert!(stored("jtv_user_pictures/a-300x300.png").is_some());
    }

    #[test]
    fn stored_pictures_expire() {
        let folder = std::env::temp_dir().join(format!("rillmux-pictures-{}", std::process::id()));
        let (new, old) = (folder.join("new"), folder.join("old"));
        store(&new, b"new");
        store(&old, b"old");
        let file = std::fs::File::options().write(true).open(&old).unwrap();
        file.set_modified(std::time::SystemTime::now() - KEEP)
            .unwrap();
        drop(file);
        assert_eq!(read_stored(&new).as_deref(), Some(&b"new"[..]));
        assert_eq!(read_stored(&old), None);
        remove_old_in(&folder);
        assert!(new.exists() && !old.exists());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
