//! One paged Twitch list: what is loaded, what is in flight, when it is due.

use std::collections::HashSet;
use std::future::Future;
use std::time::{Duration, Instant};

use crate::host::{self, AppHandle};
use crate::state::State;
use crate::twitch::{Item, Page};

/// Live lists and their previews refresh this often.
pub const LIVE_REFRESH: Duration = Duration::from_secs(60);

/// How much to load. Refreshing keeps as many pages as were on screen.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Span {
    Pages(usize),
    More,
}

pub struct Feed<T> {
    /// What the list is of (filters, search text). Another key starts over.
    key: Option<String>,
    pub items: Vec<T>,
    pub loaded: bool,
    pub fetching: bool,
    pub loading_more: bool,
    pub error: Option<String>,
    pub more_error: Option<String>,
    /// A multi-page load stopped early, so `items` is incomplete.
    pub partial: bool,
    next: Option<String>,
    pages: usize,
    tried_at: Option<Instant>,
    /// Replies to an older request are dropped.
    generation: u64,
}

impl<T> Default for Feed<T> {
    fn default() -> Self {
        Self {
            key: None,
            items: Vec::new(),
            loaded: false,
            fetching: false,
            loading_more: false,
            error: None,
            more_error: None,
            partial: false,
            next: None,
            pages: 0,
            tried_at: None,
            generation: 0,
        }
    }
}

struct Loaded<T> {
    items: Vec<T>,
    next: Option<String>,
    pages: usize,
    error: Option<String>,
}

impl<T: Item> Feed<T> {
    /// A complete list that did not come from Twitch.
    #[cfg(debug_assertions)]
    pub fn loaded(items: Vec<T>) -> Self {
        Self {
            items,
            loaded: true,
            ..Self::default()
        }
    }

    pub fn has_more(&self) -> bool {
        self.next.is_some()
    }

    /// A made-up list of `key`, for scenes and tests.
    #[cfg(debug_assertions)]
    pub fn of(mut self, key: &str) -> Self {
        self.key = Some(key.to_owned());
        self
    }

    pub fn is_for(&self, key: &str) -> bool {
        self.key.as_deref() == Some(key)
    }

    /// Forget everything, including replies still on their way.
    pub fn clear(&mut self) {
        *self = Self {
            generation: self.generation + 1,
            ..Self::default()
        };
    }

    /// Let a list that never loaded be asked for again.
    pub fn forget_failure(&mut self) {
        if !self.loaded && !self.fetching {
            self.tried_at = None;
        }
    }

    /// Whether `key` needs loading now. `every` also refreshes it on a timer.
    fn due(&self, key: &str, every: Option<Duration>) -> bool {
        if !self.is_for(key) {
            return true;
        }
        if self.fetching {
            return false;
        }
        match (self.tried_at, every) {
            (None, _) => true,
            (Some(at), Some(every)) => at.elapsed() >= every,
            (Some(_), None) => false,
        }
    }

    fn begin(&mut self, key: &str, span: Span) -> u64 {
        if !self.is_for(key) {
            self.clear();
            self.key = Some(key.to_owned());
        }
        self.generation += 1;
        self.fetching = true;
        self.loading_more = span == Span::More;
        self.more_error = None;
        self.generation
    }

    fn finish(&mut self, span: Span, reply: Loaded<T>) {
        self.fetching = false;
        self.loading_more = false;
        if span == Span::More {
            self.more_error = reply.error;
            if reply.pages > 0 {
                self.next = reply.next;
                self.pages += reply.pages;
                self.items.extend(reply.items);
                self.drop_repeats();
            }
            return;
        }
        self.tried_at = Some(Instant::now());
        let complete = reply.error.is_none();
        // A failed refresh keeps the complete list already on screen.
        let keep_old = !complete && (reply.pages == 0 || (self.loaded && !self.partial));
        self.error = reply.error;
        if keep_old {
            return;
        }
        self.loaded = true;
        self.partial = !complete;
        self.items = reply.items;
        self.next = reply.next;
        self.pages = reply.pages;
        self.drop_repeats();
    }

    /// Live lists shift between requests, so a stream can be on two pages.
    fn drop_repeats(&mut self) {
        let mut seen = HashSet::new();
        self.items.retain(|item| seen.insert(item.id().to_owned()));
    }
}

/// Follow cursors for up to `limit` pages, keeping what arrived before an error.
async fn load<T, F, R>(fetch: F, mut cursor: Option<String>, limit: usize) -> Loaded<T>
where
    F: Fn(Option<String>) -> R,
    R: Future<Output = Result<Page<T>, String>>,
{
    let mut out = Loaded {
        items: Vec::new(),
        next: None,
        pages: 0,
        error: None,
    };
    let mut seen: HashSet<String> = cursor.iter().cloned().collect();
    while out.pages < limit {
        match fetch(cursor.take()).await {
            Ok(page) => {
                let (items, next) = page.into_parts();
                out.items.extend(items);
                out.pages += 1;
                // Twitch can hand back a cursor it already gave: that is the end.
                out.next = next.filter(|next| seen.insert(next.clone()));
                match &out.next {
                    Some(next) => cursor = Some(next.clone()),
                    None => break,
                }
            }
            Err(error) => {
                out.error = Some(error);
                break;
            }
        }
    }
    out
}

/// Where a feed lives in the state, plus how to fetch one page of it.
pub struct Source<T, F> {
    pub app: AppHandle,
    pub feed: fn(&mut State) -> &mut Feed<T>,
    pub key: String,
    /// Load every page rather than the first.
    pub all: bool,
    pub every: Option<Duration>,
    pub fetch: F,
}

impl<T, F, R> Source<T, F>
where
    T: Item,
    F: Fn(Option<String>) -> R + Send + 'static,
    R: Future<Output = Result<Page<T>, String>> + Send + 'static,
{
    /// Load the feed if it is missing or stale.
    pub fn ensure(self, state: &mut State) {
        if (self.feed)(state).due(&self.key, self.every) {
            self.reload(state);
        }
    }

    /// Load the feed ahead of its page, once.
    pub fn prefetch(self, state: &mut State) {
        if !(self.feed)(state).is_for(&self.key) {
            self.reload(state);
        }
    }

    pub fn reload(self, state: &mut State) {
        let feed = (self.feed)(state);
        let pages = if self.all {
            usize::MAX
        } else if feed.is_for(&self.key) {
            feed.pages.max(1)
        } else {
            1
        };
        self.run(state, Span::Pages(pages));
    }

    pub fn load_more(self, state: &mut State) {
        let feed = (self.feed)(state);
        if feed.is_for(&self.key) && !feed.fetching && feed.has_more() {
            self.run(state, Span::More);
        }
    }

    fn run(self, state: &mut State, span: Span) {
        let Source {
            app,
            feed,
            key,
            fetch,
            ..
        } = self;
        let generation = feed(state).begin(&key, span);
        let (cursor, limit) = match span {
            Span::Pages(pages) => (None, pages),
            Span::More => (feed(state).next.clone(), 1),
        };
        host::spawn(async move {
            let reply = load(fetch, cursor, limit).await;
            app.ui().update(move |state, _| {
                let feed = feed(state);
                if feed.generation == generation {
                    feed.finish(span, reply);
                    state.ensure();
                    // A refresh turns away a list that asks for more meanwhile.
                    if span != Span::More {
                        state.load_near_end();
                    }
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::twitch::Game;

    fn games(ids: &[&str]) -> Vec<Game> {
        ids.iter()
            .map(|id| Game {
                id: (*id).into(),
                ..Game::default()
            })
            .collect()
    }

    fn reply(ids: &[&str], next: Option<&str>, error: Option<&str>) -> Loaded<Game> {
        Loaded {
            items: games(ids),
            next: next.map(Into::into),
            pages: usize::from(!ids.is_empty()),
            error: error.map(Into::into),
        }
    }

    fn ids(feed: &Feed<Game>) -> Vec<&str> {
        feed.items.iter().map(Item::id).collect()
    }

    #[test]
    fn a_failed_refresh_keeps_the_list_and_reports_the_error() {
        let mut feed = Feed::default();
        feed.begin("top", Span::Pages(1));
        feed.finish(Span::Pages(1), reply(&["a", "b"], Some("2"), None));
        feed.begin("top", Span::Pages(1));
        feed.finish(Span::Pages(1), reply(&[], None, Some("offline")));
        assert_eq!(ids(&feed), ["a", "b"]);
        assert_eq!(feed.error.as_deref(), Some("offline"));
        assert!(feed.has_more());
    }

    #[test]
    fn a_first_load_that_stops_early_is_partial() {
        let mut feed = Feed::default();
        feed.begin("followed", Span::Pages(usize::MAX));
        feed.finish(
            Span::Pages(usize::MAX),
            reply(&["a"], Some("2"), Some("offline")),
        );
        assert!(feed.loaded && feed.partial);
    }

    #[test]
    fn more_pages_append_without_repeats() {
        let mut feed = Feed::default();
        feed.begin("top", Span::Pages(1));
        feed.finish(Span::Pages(1), reply(&["a", "b"], Some("2"), None));
        feed.begin("top", Span::More);
        feed.finish(Span::More, reply(&["b", "c"], None, None));
        assert_eq!(ids(&feed), ["a", "b", "c"]);
        assert!(!feed.has_more());
    }

    #[test]
    fn a_new_key_starts_over() {
        let mut feed = Feed::default();
        let first = feed.begin("en", Span::Pages(1));
        feed.finish(Span::Pages(1), reply(&["a"], None, None));
        assert!(!feed.due("en", None));
        assert!(feed.due("de", None));
        assert!(feed.begin("de", Span::Pages(1)) > first);
        assert!(feed.items.is_empty());
    }

    #[test]
    fn a_repeated_cursor_ends_the_list() {
        let loaded = host::runtime().block_on(load(
            |_| async {
                serde_json::from_str::<Page<Game>>(
                    r#"{"data":[{"id":"a"}],"pagination":{"cursor":"same"}}"#,
                )
                .map_err(|e| e.to_string())
            },
            None,
            usize::MAX,
        ));
        assert_eq!(loaded.pages, 2);
        assert!(loaded.next.is_none());
    }
}
