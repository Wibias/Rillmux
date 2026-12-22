//! Remote images: Twitch previews, box art, and avatars.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rune::{Image, ImageCache, ImageId, Waker};
use tokio::sync::Semaphore;

use crate::host;

/// Enough for every list; past it the map is rebuilt from what is on screen.
const MAX_REMEMBERED: usize = 600;
/// Rune's own fetchers stop at 4, which leaves most of a page waiting.
const DOWNLOADS: usize = 24;
const MAX_BYTES: u64 = 8 * 1024 * 1024;
/// Small pictures keep this many pixels per point: sharp up to 200% scaling.
const SMALL_SCALE: f32 = 2.0;

/// A failed download is tried again by the first frame after this long.
const RETRY: Duration = Duration::from_secs(30);

type Bytes = Arc<[u8]>;

/// A finished download on its way to the UI thread.
struct Arrival {
    slot: String,
    url: String,
    /// For a small picture, its longer side in points.
    size: Option<f32>,
    /// Nothing if the download failed.
    bytes: Option<Bytes>,
}

type Inbox = Arc<Mutex<Vec<Arrival>>>;

#[derive(Default)]
struct Slot {
    shown: Option<Image>,
    /// The newest URL asked for.
    latest: Option<String>,
    /// When to ask for `latest` again, after its download failed.
    retry_at: Option<Instant>,
    /// Its image until that is decoded. The cache forgets an image that nobody
    /// holds.
    decoding: Option<Image>,
}

impl Slot {
    /// Show the decoded image if it is ready. Returns whether it was.
    fn settle(&mut self) -> bool {
        let ready = self.decoding.take_if(|image| image.is_ready());
        let settled = ready.is_some();
        if settled {
            self.shown = ready;
        }
        settled
    }
}

struct Loader {
    cache: ImageCache,
    waker: Waker,
}

#[derive(Default)]
pub struct Images {
    loader: Option<Loader>,
    inbox: Inbox,
    /// By URL without its query, and size. Previews change URL every minute, and
    /// the old frame stays up until the new one is there.
    slots: RefCell<HashMap<String, Slot>>,
}

fn image_id(url: &str) -> ImageId {
    let mut id = ImageId::default();
    for (salt, chunk) in id.chunks_mut(8).enumerate() {
        let mut hasher = DefaultHasher::new();
        (salt, url).hash(&mut hasher);
        chunk.copy_from_slice(&hasher.finish().to_le_bytes());
    }
    id
}

fn base(url: &str) -> &str {
    url.split('?').next().unwrap_or(url)
}

async fn download(url: &str) -> Option<Bytes> {
    static TURNS: Semaphore = Semaphore::const_new(DOWNLOADS);
    let _turn = TURNS.acquire().await.ok()?;
    let reply = crate::http::shared_client().get(url).send().await.ok()?;
    let mut reply = reply.error_for_status().ok()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = reply.chunk().await.ok()? {
        if (bytes.len() + chunk.len()) as u64 > MAX_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes.into())
}

impl Images {
    /// `waker` starts a frame, which calls [`Images::arrived`].
    pub fn new(waker: Waker) -> Self {
        Self {
            loader: Some(Loader {
                cache: ImageCache::new(waker.clone()),
                waker,
            }),
            ..Self::default()
        }
    }

    /// An image compiled into the program.
    pub fn embedded(&self, name: &str, bytes: &'static [u8]) -> Option<Image> {
        self.load(name.to_owned(), name, |loader, slot| {
            slot.decoding = Some(loader.cache.load_keyed(image_id(name), bytes));
        })
    }

    /// The image, an older frame of it, or nothing yet.
    pub fn get(&self, url: &str) -> Option<Image> {
        self.fetch(base(url).to_owned(), url, None)
    }

    /// Like [`Images::get`] for a picture shown at most `size` points a side.
    /// Twitch's avatars are 300 pixels wide, a hundred times what a card shows.
    pub fn small(&self, url: &str, size: f32) -> Option<Image> {
        self.fetch(format!("{}@{size}", base(url)), url, Some(size))
    }

    fn fetch(&self, slot: String, url: &str, size: Option<f32>) -> Option<Image> {
        if !url.starts_with("https://") {
            return None;
        }
        self.load(slot.clone(), url, |loader, _| {
            let (url, inbox, waker) = (url.to_owned(), self.inbox.clone(), loader.waker.clone());
            host::spawn(async move {
                let bytes = download(&url).await;
                let mut inbox = inbox.lock().unwrap_or_else(|e| e.into_inner());
                inbox.push(Arrival {
                    slot,
                    url,
                    size,
                    bytes,
                });
                drop(inbox);
                waker();
            });
        })
    }

    /// Pick up what arrived. Returns whether there is a new image to show.
    pub fn arrived(&self) -> bool {
        let Some(loader) = &self.loader else {
            return false;
        };
        let mut slots = self.slots.borrow_mut();
        let downloaded = std::mem::take(&mut *self.inbox.lock().unwrap_or_else(|e| e.into_inner()));
        for done in downloaded {
            // Unless a newer one was asked for meanwhile.
            let slot = slots.get_mut(&done.slot);
            if let Some(slot) = slot.filter(|slot| slot.latest.as_ref() == Some(&done.url)) {
                let Some(bytes) = done.bytes else {
                    slot.retry_at = Some(Instant::now() + RETRY);
                    continue;
                };
                slot.decoding = Some(match done.size {
                    Some(size) => loader.cache.load_scaled(bytes, size, SMALL_SCALE),
                    None => loader.cache.load_keyed(image_id(&done.url), bytes),
                });
            }
        }
        // Not `any`, which would stop at the first.
        slots
            .values_mut()
            .fold(false, |found, slot| slot.settle() | found)
    }

    fn load(
        &self,
        slot: String,
        url: &str,
        request: impl FnOnce(&Loader, &mut Slot),
    ) -> Option<Image> {
        let loader = self.loader.as_ref()?;
        let mut slots = self.slots.borrow_mut();
        if slots.len() >= MAX_REMEMBERED && !slots.contains_key(&slot) {
            slots.clear();
        }
        let slot = slots.entry(slot).or_default();
        let retry = slot.retry_at.is_some_and(|at| at <= Instant::now());
        if retry || slot.latest.as_deref() != Some(url) {
            slot.latest = Some(url.to_owned());
            slot.retry_at = None;
            slot.decoding = None;
            request(loader, slot);
        }
        slot.settle();
        slot.shown.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static ICON: &[u8] = include_bytes!("../assets/32x32.png");

    #[test]
    fn an_image_that_nobody_shows_yet_still_arrives() {
        let images = Images::new(Arc::new(|| {}));
        let started = Instant::now();
        while images.embedded("icon", ICON).is_none() {
            assert!(started.elapsed() < Duration::from_secs(10), "never decoded");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn an_arrived_image_is_reported_once() {
        let images = Images::new(Arc::new(|| {}));
        assert!(!images.arrived());
        images.embedded("icon", ICON);
        let started = Instant::now();
        while !images.arrived() {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "never reported"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!images.arrived());
        assert!(images.embedded("icon", ICON).is_some());
    }

    /// Pretend that `url` for the slot "preview" has been downloaded.
    fn deliver(images: &Images, url: &str, size: Option<f32>) {
        images.inbox.lock().unwrap().push(Arrival {
            slot: "preview".into(),
            url: url.into(),
            size,
            bytes: Some(ICON.into()),
        });
    }

    fn ask(images: &Images, url: &str) -> Option<Image> {
        images.load("preview".into(), url, |_, _| {})
    }

    fn wait(images: &Images) {
        let started = Instant::now();
        while !images.arrived() {
            assert!(started.elapsed() < Duration::from_secs(10), "never shown");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_new_preview_keeps_the_old_frame_until_it_is_there() {
        let images = Images::new(Arc::new(|| {}));
        assert!(ask(&images, "preview?1").is_none());
        deliver(&images, "preview?1", None);
        wait(&images);
        assert!(ask(&images, "preview?2").is_some());
    }

    #[test]
    fn a_download_that_was_overtaken_is_dropped() {
        let images = Images::new(Arc::new(|| {}));
        ask(&images, "preview?1");
        ask(&images, "preview?2");
        deliver(&images, "preview?1", None);
        images.arrived();
        assert!(images.slots.borrow()["preview"].decoding.is_none());
        deliver(&images, "preview?2", None);
        wait(&images);
    }

    #[test]
    fn a_failed_download_is_tried_again_later_and_once() {
        let images = Images::new(Arc::new(|| {}));
        let asked = std::cell::Cell::new(0);
        let ask = || images.load("preview".into(), "url", |_, _| asked.set(asked.get() + 1));
        ask();
        images.inbox.lock().unwrap().push(Arrival {
            slot: "preview".into(),
            url: "url".into(),
            size: None,
            bytes: None,
        });
        images.arrived();
        ask();
        assert_eq!(asked.get(), 1);
        images
            .slots
            .borrow_mut()
            .get_mut("preview")
            .unwrap()
            .retry_at = Some(Instant::now());
        ask();
        ask();
        assert_eq!(asked.get(), 2);
    }

    #[test]
    fn a_small_picture_is_kept_small() {
        let images = Images::new(Arc::new(|| {}));
        ask(&images, "preview");
        deliver(&images, "preview", Some(8.0));
        wait(&images);
        let image = ask(&images, "preview").unwrap();
        assert_eq!(image.wait(), Ok([16, 16]));
    }
}
