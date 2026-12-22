//! Everything the window shows, and what each route needs loaded.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rune::{TextEdit, Tx};

use crate::auth_flow::{self, Auth};
use crate::chat_view::{self, ChatView};
use crate::connections::{self, Connections};
use crate::desktop;
use crate::feed::{Feed, Source, LIVE_REFRESH};
use crate::format;
use crate::host::{self, AppHandle};
use crate::hud::{self, Huds};
use crate::images::Images;
use crate::languages;
use crate::points::{self, Points};
use crate::polls::{self, Polls};
use crate::raids::{self, Raids};
use crate::settings::{OpenMode, Settings, Store, ThemeMode};
use crate::settings_form::{self, SettingsForm};
use crate::twitch::{self, Channel, Follow, Game, Stream, Team, User, ViewerCount};
use crate::updates::{self, Updates};
use crate::viewer_presence::SharedViewerPresence;
use crate::watching::{self, Watching};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Route {
    #[default]
    Followed,
    Streams,
    Games,
    Game {
        id: String,
        name: String,
    },
    Search,
    Teams,
    Team(String),
    Channel(String),
    Watching,
    Multistream,
    Settings,
    About,
}

/// Profiles by login, fetched in batches as streams come up.
#[derive(Default)]
pub struct Users {
    known: HashMap<String, (User, Instant)>,
    pending: HashSet<String>,
    /// Logins Twitch did not return, not asked for again.
    missing: HashSet<String>,
}

impl Users {
    const STALE: Duration = Duration::from_secs(300);

    pub fn get(&self, login: &str) -> Option<&User> {
        self.known.get(&login.to_lowercase()).map(|(user, _)| user)
    }

    /// Mark the logins that need fetching as pending and return them.
    fn take_wanted(&mut self, logins: impl IntoIterator<Item = String>) -> Vec<String> {
        let mut wanted = Vec::new();
        for login in logins {
            let fresh = self
                .known
                .get(&login)
                .is_some_and(|(_, at)| at.elapsed() < Self::STALE);
            if !login.is_empty()
                && !fresh
                && !self.missing.contains(&login)
                && self.pending.insert(login.clone())
            {
                wanted.push(login);
            }
        }
        wanted
    }

    fn receive(&mut self, asked: &[String], reply: Result<Vec<User>, String>) {
        for login in asked {
            self.pending.remove(login);
        }
        let Ok(users) = reply else { return };
        let now = Instant::now();
        let mut unknown: HashSet<_> = asked.iter().cloned().collect();
        for user in users {
            let login = user.login.to_lowercase();
            unknown.remove(&login);
            self.known.insert(login, (user, now));
        }
        self.known.retain(|login, _| !unknown.contains(login));
        self.missing.extend(unknown);
    }
}

/// Writes settings on a thread of its own, newest last.
#[derive(Default)]
struct Saver(Option<(mpsc::Sender<Settings>, JoinHandle<()>)>);

impl Saver {
    fn start(store: Store) -> Self {
        let (sender, receiver) = mpsc::channel::<Settings>();
        let worker = move || {
            while let Ok(mut settings) = receiver.recv() {
                while let Ok(newer) = receiver.try_recv() {
                    settings = newer;
                }
                if let Err(error) = store.save(&settings) {
                    crate::diagnostics::log_line(&format!("[settings] not saved: {error}"));
                }
            }
        };
        let thread = std::thread::Builder::new().name("rillmux-settings".into());
        Self(thread.spawn(worker).ok().map(|thread| (sender, thread)))
    }

    fn save(&self, settings: &Settings) {
        if let Some((sender, _)) = &self.0 {
            let _ = sender.send(settings.clone());
        }
    }

    /// Wait for the last save.
    fn finish(&mut self) {
        if let Some((sender, thread)) = self.0.take() {
            drop(sender);
            let _ = thread.join();
        }
    }
}

#[derive(Default)]
pub struct State {
    pub app: Option<AppHandle>,
    pub presence: Option<SharedViewerPresence>,
    pub settings: Settings,
    saver: Saver,
    pub auth: Auth,
    pub images: Images,
    /// Wall clock behind uptimes and preview URLs; moves once a minute.
    pub now: i64,

    pub route: Route,
    back: Vec<Route>,
    /// The page's endless list is scrolled close to its end.
    pub near_end: bool,
    pub users: Users,

    pub followed: Feed<Stream>,
    pub streams: Feed<Stream>,
    pub games: Feed<Game>,
    pub game_viewers: HashMap<String, ViewerCount>,
    game_viewers_for: usize,
    pub game_streams: Feed<Stream>,
    pub found_channels: Feed<Channel>,
    pub found_games: Feed<Game>,
    pub channel_stream: Feed<Stream>,
    pub channel_teams: Feed<Team>,
    pub team: Feed<Team>,
    pub team_live: Feed<Stream>,

    pub followed_search: TextEdit,
    pub followed_page: usize,
    pub pins_collapsed: bool,
    /// Stream whose row shows its details, and the follower counts seen there.
    pub open_row: Option<String>,
    pub followers: HashMap<String, u64>,
    /// The open anchored panel, by the key of its button.
    pub open_panel: Option<&'static str>,
    pub search: TextEdit,
    pub searched: String,
    pub team_search: TextEdit,
    pub channel_quality: TextEdit,
    pub code_copied: bool,

    pub watching: Watching,
    pub connections: Connections,
    pub form: SettingsForm,
    pub points: Points,
    pub huds: Huds,
    pub polls: Polls,
    pub raids: Raids,
    pub chat: Option<ChatView>,
    pub chat_error: Option<String>,
    pub updates: Updates,
    pub onboarding_step: usize,
    pub live: desktop::Live,
    pub tray: Option<rune::Tray>,
    crash_reports: Option<sentry::ClientInitGuard>,

    /// Channel search of the Multistream page: typed, waiting, and asked for.
    pub ms_search: TextEdit,
    ms_waiting: String,
    pub ms_query: String,
    pub ms_found: Feed<Channel>,
    pub follows: Feed<Follow>,
    /// Tile being dragged: where it was and where it would go.
    pub slot_drag: Option<(usize, usize)>,
}

const SEARCH_DELAY: Duration = Duration::from_millis(300);
const FOLLOWS_REFRESH: Duration = Duration::from_secs(300);

impl State {
    pub fn new(app: AppHandle, presence: SharedViewerPresence) -> Self {
        let store = Store::open();
        let mut state = State {
            settings: store.load(),
            saver: Saver::start(store),
            presence: Some(presence),
            now: format::now_ms(),
            ..State::default()
        };
        state.watching.start_workers(&app);
        state.huds.start(&app);
        state.crash_reports = desktop::crash_reports(state.settings.sentry_enabled);
        if updates::changelog_due(&state) {
            state.updates.changelog = Some(1);
        }
        state.app = Some(app);
        state.apply_settings(None);
        auth_flow::restore(&mut state);
        connections::refresh(&mut state);
        state
    }

    /// Called a few times a minute: refresh what is due and move the clock.
    /// Returns whether anything on screen changed.
    pub fn tick(&mut self) -> bool {
        let now = format::now_ms();
        let new_minute = now.div_euclid(60_000) != self.now.div_euclid(60_000);
        if new_minute {
            self.now = now;
        }
        self.ensure();
        connections::ensure(self);
        // In case an event was missed.
        points::read_presence(self);
        new_minute
    }

    /// Called once a second. Returns whether anything on screen changed.
    pub fn second(&mut self) -> bool {
        if let Some(app) = &self.app {
            app.remember_handles();
        }
        updates::second(self);
        desktop::notify_live(self);
        hud::sync(self);
        chat_view::sync(self);
        let changed = [
            points::second(self),
            polls::second(self),
            raids::second(self),
            self.connections.mark_slow(Instant::now()),
        ];
        changed.contains(&true)
    }

    /// Runs after every round of input and whenever an image arrives. Returns
    /// whether the view has to be built again.
    pub fn after_input(&mut self) -> bool {
        let typed = self.ms_search.text.trim();
        if typed != self.ms_waiting {
            self.ms_waiting = typed.to_owned();
            self.search_soon();
        }
        settings_form::sync_drafts(self) | self.images.arrived()
    }

    /// Search for a channel once typing pauses.
    fn search_soon(&mut self) {
        let Some(app) = self.app.clone() else { return };
        let query = self.ms_waiting.clone();
        host::spawn(async move {
            tokio::time::sleep(SEARCH_DELAY).await;
            app.ui().update_if(move |state, _| {
                let current = state.ms_waiting == query;
                if current {
                    state.ms_query = query;
                    state.ensure();
                }
                current
            });
        });
    }

    /// Carry settings that live outside the page into the window and backend.
    fn apply_settings(&self, before: Option<&Settings>) {
        let Some(app) = &self.app else { return };
        let settings = &self.settings;
        if before.is_none_or(|before| before.theme != settings.theme) {
            // Also colours the caption buttons.
            app.ui().set_color_scheme(match settings.theme {
                ThemeMode::System => rune::ColorScheme::System,
                ThemeMode::Dark => rune::ColorScheme::Dark,
                ThemeMode::Light => rune::ColorScheme::Light,
            });
        }
        let gui = &settings.gui;
        if before.is_none_or(|before| before.gui.debug_categories != gui.debug_categories) {
            let on = &gui.debug_categories;
            crate::diagnostics::set_debug_categories(crate::diagnostics::DebugCategoryFlags {
                windows: on.windows,
                points_credit: on.points_credit,
                points_claim: on.points_claim,
                rewards: on.rewards,
                polls: on.polls,
                raids: on.raids,
            });
        }
        let ahead = |s: &Settings| (s.streaming.prepare_streams, s.streamlink.clone());
        if before.is_none_or(|before| ahead(before) != ahead(settings)) {
            watching::keep_streamlink_warm(app, settings);
            if before.is_none() && !settings.streaming.prepare_streams {
                desktop::warm_streamlink();
            }
        }
        // At startup, off must not undo `--debug`.
        let was = before.is_some_and(|before| before.gui.debug_mode);
        if was != gui.debug_mode {
            crate::diagnostics::set_debug_enabled(gui.debug_mode);
        }
    }

    pub fn edit_settings(&mut self, edit: impl FnOnce(&mut Settings)) {
        let before = self.settings.clone();
        edit(&mut self.settings);
        self.settings.normalize();
        if self.settings == before {
            return;
        }
        self.saver.save(&self.settings);
        self.apply_settings(Some(&before));
        if places_windows(&before, &self.settings) {
            watching::sync(self);
        }
        hud::sync(self);
        hud::layout_all(self);
        if before.sentry_enabled != self.settings.sentry_enabled {
            // The old reporter has to finish before another starts.
            self.crash_reports = None;
            self.crash_reports = desktop::crash_reports(self.settings.sentry_enabled);
        }
        self.ensure();
    }

    /// Finish pending writes. Call once, on quit.
    pub fn shut_down(&mut self) {
        // The icon would otherwise stay in the tray until the pointer finds it.
        self.tray = None;
        self.chat = None;
        self.saver.finish();
    }

    /// Other matches start on their first page. Rune asks for a field's text on
    /// every key, so only a real change may do this.
    pub fn search_changed(&mut self, field: &str) {
        if field == crate::ui::FOLLOWED_SEARCH {
            self.followed_page = 1;
        }
    }

    pub fn toggle_row(&mut self, stream: &Stream) {
        let open = self.open_row.as_ref() != Some(&stream.id);
        self.open_row = open.then(|| stream.id.clone());
        let id = stream.user_id.clone();
        if !open || self.followers.contains_key(&id) {
            return;
        }
        let Some(app) = self.app.clone() else { return };
        host::spawn(async move {
            // Without an answer the line is left out; opening the row asks again.
            if let Ok(count) = twitch::followers(&id).await {
                app.ui().update(move |state, _| {
                    state.followers.insert(id, count);
                });
            }
        });
    }

    /// Say "Code copied" for a moment.
    pub fn show_code_copied(&mut self) {
        self.code_copied = true;
        let Some(app) = self.app.clone() else { return };
        host::spawn(async move {
            tokio::time::sleep(Duration::from_millis(1800)).await;
            app.ui().update(|state, _| state.code_copied = false);
        });
    }

    pub fn go(&mut self, route: Route) {
        if self.route == route {
            return;
        }
        let previous = self.show(route);
        self.back.push(previous);
        self.back.drain(..self.back.len().saturating_sub(50));
        self.slot_drag = None;
        self.chat_error = None;
        self.streams.forget_failure();
        self.games.forget_failure();
        self.ensure();
        connections::ensure(self);
        chat_view::sync(self);
    }

    pub fn go_back(&mut self) {
        if let Some(route) = self.back.pop() {
            self.show(route);
            self.ensure();
        }
    }

    /// Switch the page and return the one before it.
    fn show(&mut self, route: Route) -> Route {
        if let Route::Channel(login) = &route {
            let channel = self.settings.channels.get(&login.to_lowercase());
            let quality = channel.and_then(|channel| channel.quality.clone());
            self.channel_quality = TextEdit::new(quality.unwrap_or_default());
        }
        self.open_panel = None;
        self.open_row = None;
        self.near_end = false;
        std::mem::replace(&mut self.route, route)
    }

    /// Drop everything loaded for the account that signed out.
    pub fn forget_account(&mut self) {
        self.followed.clear();
        self.streams.clear();
        self.games.clear();
        self.game_viewers.clear();
        self.game_viewers_for = 0;
        self.game_streams.clear();
        self.found_channels.clear();
        self.found_games.clear();
        self.channel_stream.clear();
        self.channel_teams.clear();
        self.team.clear();
        self.team_live.clear();
        self.ms_found.clear();
        self.follows.clear();
        watching::sync(self);
    }

    pub fn on_backend_event(&mut self, event: &str, payload: serde_json::Value, _tx: &mut Tx) {
        match event {
            "stream-status" => watching::on_status(self, &payload),
            "stream-sessions-changed" => watching::refresh(self),
            "player-layout-changed" => self.huds.nudge(),
            "channel-points-pubsub" => points::on_push(self),
            "viewer-presence-changed" => points::read_presence(self),
            "raid-outgoing" => raids::on_raid(self, payload),
            "raid-cancelled" => raids::on_cancelled(self, payload),
            "dock-chat-fraction" => self.keep_chat_width(payload.as_f64()),
            crate::twitch_web_auth::STATUS_CHANGED_EVENT => connections::refresh(self),
            _ => {}
        }
    }

    /// A divider between streams and chat was dragged. The backend has already
    /// moved the windows, so nothing is tiled again.
    fn keep_chat_width(&mut self, fraction: Option<f64>) {
        let Some(fraction) = fraction.filter(|fraction| fraction.is_finite()) else {
            return;
        };
        let fraction = fraction.clamp(0.12, 0.45);
        let kept = &mut self.settings.streaming.chat_width_fraction;
        if (*kept - fraction).abs() >= 0.001 {
            *kept = fraction;
            self.saver.save(&self.settings);
        }
    }

    /// Load whatever the current route shows and does not have yet.
    pub fn ensure(&mut self) {
        let Some(app) = self.app.clone() else { return };
        let Some(user_id) = self.auth.user_id().map(str::to_owned) else {
            return;
        };
        // Always: the sidebar counts them on every page.
        followed_source(&app, user_id.clone()).ensure(self);
        // Ahead of their pages, which then open filled.
        self.streams_source(&app).prefetch(self);
        games_source(&app).prefetch(self);
        match self.route.clone() {
            Route::Multistream if self.multistream() => {
                follows_source(&app, user_id).ensure(self);
                if self.ms_query.chars().count() >= 2 {
                    ms_source(&app, self.ms_query.clone()).ensure(self);
                }
                self.fetch_users(&app, self.watching.slots.clone());
            }
            Route::Streams => self.streams_source(&app).ensure(self),
            Route::Games => {
                games_source(&app).ensure(self);
                self.ensure_game_viewers(&app);
            }
            Route::Game { id, .. } => self.game_source(&app, id).ensure(self),
            Route::Search if !self.searched.is_empty() => {
                channels_source(&app, self.searched.clone()).ensure(self);
                categories_source(&app, self.searched.clone()).ensure(self);
            }
            Route::Channel(login) => {
                channel_source(&app, login.clone()).ensure(self);
                self.fetch_users(&app, [login.to_lowercase()]);
                if let Some(user) = self.users.get(&login) {
                    channel_teams_source(&app, user.id.clone()).ensure(self);
                }
            }
            Route::Team(name) => {
                team_source(&app, name).ensure(self);
                let ids = self.team_members();
                if !ids.is_empty() {
                    team_live_source(&app, ids).ensure(self);
                }
            }
            _ => {}
        }
        let shown = match self.route {
            Route::Followed => &self.followed.items,
            Route::Streams => &self.streams.items,
            Route::Game { .. } => &self.game_streams.items,
            Route::Team(_) => &self.team_live.items,
            _ => return,
        };
        let logins: Vec<_> = shown.iter().map(Stream::login).collect();
        self.fetch_users(&app, logins);
    }

    /// The refresh button (and F5): reload the lists on this page.
    pub fn reload(&mut self) {
        let Some(app) = self.app.clone() else { return };
        let Some(user_id) = self.auth.user_id().map(str::to_owned) else {
            return;
        };
        match self.route.clone() {
            Route::Streams => self.streams_source(&app).reload(self),
            Route::Games => {
                self.game_viewers_for = 0;
                games_source(&app).reload(self);
            }
            Route::Game { id, .. } => self.game_source(&app, id).reload(self),
            Route::Search if !self.searched.is_empty() => {
                channels_source(&app, self.searched.clone()).reload(self);
                categories_source(&app, self.searched.clone()).reload(self);
            }
            Route::Channel(login) => channel_source(&app, login).reload(self),
            Route::Team(name) => {
                team_source(&app, name).reload(self);
                let ids = self.team_members();
                if !ids.is_empty() {
                    team_live_source(&app, ids).reload(self);
                }
            }
            Route::Multistream if self.ms_query.chars().count() >= 2 => {
                ms_source(&app, self.ms_query.clone()).reload(self);
            }
            _ => followed_source(&app, user_id).reload(self),
        }
    }

    pub fn load_more(&mut self) {
        let Some(app) = self.app.clone() else { return };
        match self.route.clone() {
            Route::Streams => self.streams_source(&app).load_more(self),
            Route::Games => games_source(&app).load_more(self),
            Route::Game { id, .. } => self.game_source(&app, id).load_more(self),
            _ => {}
        }
    }

    /// Load more for a list that was already near its end when it could not.
    /// Only once: the list reports where it is again when it has grown.
    pub fn load_near_end(&mut self) {
        // Only Retry asks again after an error.
        let failed = match self.route {
            Route::Streams => self.streams.more_error.is_some(),
            Route::Games => self.games.more_error.is_some(),
            Route::Game { .. } => self.game_streams.more_error.is_some(),
            _ => false,
        };
        if !failed && std::mem::take(&mut self.near_end) {
            self.load_more();
        }
    }

    /// User ids of the open team.
    fn team_members(&self) -> Vec<String> {
        let members = self.team.items.first().and_then(|team| team.users.as_ref());
        let ids = members.into_iter().flatten();
        ids.map(|member| member.user_id.clone()).collect()
    }

    pub fn multistream(&self) -> bool {
        self.settings.streaming.stream_open_mode == OpenMode::Multistream
    }

    fn streams_source(&self, app: &AppHandle) -> Source<Stream, impl StreamPages> {
        let chosen = self.settings.streaming.stream_languages.clone();
        Source {
            app: app.clone(),
            feed: |state| &mut state.streams,
            key: languages::key(&chosen),
            all: false,
            every: Some(LIVE_REFRESH),
            fetch: move |cursor| boxed(twitch::streams(None, chosen.clone(), cursor)),
        }
    }

    fn game_source(&self, app: &AppHandle, id: String) -> Source<Stream, impl StreamPages> {
        let chosen = self.settings.streaming.stream_languages.clone();
        Source {
            app: app.clone(),
            feed: |state| &mut state.game_streams,
            key: format!("{id}:{}", languages::key(&chosen)),
            all: false,
            every: Some(LIVE_REFRESH),
            fetch: move |cursor| boxed(twitch::streams(Some(id.clone()), chosen.clone(), cursor)),
        }
    }

    fn fetch_users(&mut self, app: &AppHandle, logins: impl IntoIterator<Item = String>) {
        let wanted = self.users.take_wanted(logins);
        for batch in wanted.chunks(100) {
            let batch = batch.to_vec();
            let app = app.clone();
            host::spawn(async move {
                let reply = twitch::users(&batch).await;
                app.ui().update(move |state, _| {
                    let failed = reply.is_err();
                    state.users.receive(&batch, reply);
                    // Not after a failure: the tick retries it without spinning.
                    if !failed {
                        state.ensure();
                    }
                });
            });
        }
    }

    /// Viewer totals, once per change in the loaded categories.
    fn ensure_game_viewers(&mut self, app: &AppHandle) {
        let count = self.games.items.len();
        if self.games.fetching || self.game_viewers_for == count {
            return;
        }
        self.game_viewers_for = count;
        let ids: Vec<_> = self
            .games
            .items
            .iter()
            .map(|game| game.id.clone())
            .collect();
        let app = app.clone();
        host::spawn(async move {
            if let Ok(viewers) = twitch::game_viewers(ids).await {
                app.ui().update(move |state, _| {
                    // It covers every category unless more have loaded since.
                    if state.game_viewers_for == count {
                        state.game_viewers = viewers;
                    }
                });
            }
        });
    }
}

/// Whether an edit moves players or chats, or changes how they are opened.
/// Dragging the points chip does not.
fn places_windows(before: &Settings, after: &Settings) -> bool {
    let relevant = |settings: &Settings| {
        let mut streaming = settings.streaming.clone();
        streaming.channel_points_hud_offset = None;
        (settings.chat.clone(), streaming, settings.channels.clone())
    };
    relevant(before) != relevant(after)
}

type Reply<T> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<twitch::Page<T>, String>> + Send>>;

/// A closure that fetches one page of streams.
trait StreamPages: Fn(Option<String>) -> Reply<Stream> + Send + 'static {}
impl<F: Fn(Option<String>) -> Reply<Stream> + Send + 'static> StreamPages for F {}

fn boxed<T>(
    future: impl std::future::Future<Output = Result<twitch::Page<T>, String>> + Send + 'static,
) -> Reply<T> {
    Box::pin(future)
}

/// `source!(name(args) -> Type, feed field, key, all pages?, refresh?, fetch)`
macro_rules! source {
    ($name:ident($arg:ident: $arg_type:ty) -> $type:ty, $field:ident, $key:expr, $all:expr, $every:expr, $fetch:expr) => {
        fn $name(
            app: &AppHandle,
            $arg: $arg_type,
        ) -> Source<$type, impl Fn(Option<String>) -> Reply<$type> + Send + 'static> {
            Source {
                app: app.clone(),
                feed: |state| &mut state.$field,
                key: $key,
                all: $all,
                every: $every,
                fetch: $fetch,
            }
        }
    };
}

source!(
    followed_source(user: String) -> Stream,
    followed,
    user.clone(),
    true,
    Some(LIVE_REFRESH),
    move |cursor| boxed(twitch::followed_streams(user.clone(), cursor))
);
source!(
    channels_source(query: String) -> Channel,
    found_channels,
    query.clone(),
    false,
    None,
    move |_| boxed(twitch::search_channels(query.clone()))
);
source!(
    ms_source(query: String) -> Channel,
    ms_found,
    query.clone(),
    false,
    None,
    move |_| boxed(twitch::search_channels(query.clone()))
);
source!(
    follows_source(user: String) -> Follow,
    follows,
    user.clone(),
    true,
    Some(FOLLOWS_REFRESH),
    move |cursor| boxed(twitch::follows(user.clone(), cursor))
);
source!(
    categories_source(query: String) -> Game,
    found_games,
    query.clone(),
    false,
    None,
    move |_| boxed(twitch::search_categories(query.clone()))
);
source!(
    channel_source(login: String) -> Stream,
    channel_stream,
    login.clone(),
    false,
    Some(LIVE_REFRESH),
    move |_| boxed(twitch::channel_stream(login.clone()))
);
source!(
    channel_teams_source(id: String) -> Team,
    channel_teams,
    id.clone(),
    false,
    None,
    move |_| boxed(twitch::channel_teams(id.clone()))
);
source!(
    team_source(name: String) -> Team,
    team,
    name.clone(),
    false,
    None,
    move |_| boxed(twitch::team(name.clone()))
);
source!(
    team_live_source(ids: Vec<String>) -> Stream,
    team_live,
    ids.join(","),
    false,
    Some(LIVE_REFRESH),
    move |_| boxed(twitch::streams_by_user(ids.clone()))
);

fn games_source(
    app: &AppHandle,
) -> Source<Game, impl Fn(Option<String>) -> Reply<Game> + Send + 'static> {
    Source {
        app: app.clone(),
        feed: |state| &mut state.games,
        key: "top".into(),
        all: false,
        every: None,
        fetch: |cursor| boxed(twitch::top_games(cursor)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_login_is_fetched_once_while_pending_and_never_if_unknown() {
        let mut users = Users::default();
        let ask = |users: &mut Users| users.take_wanted(["a".to_owned(), "ghost".to_owned()]);
        assert_eq!(ask(&mut users), ["a", "ghost"]);
        assert!(ask(&mut users).is_empty());
        let user = User {
            login: "A".into(),
            ..User::default()
        };
        users.receive(&["a".into(), "ghost".into()], Ok(vec![user]));
        assert!(users.get("a").is_some());
        assert!(ask(&mut users).is_empty());
    }

    #[test]
    fn a_profile_that_is_gone_is_forgotten() {
        let mut users = Users::default();
        let user = User {
            login: "a".into(),
            ..User::default()
        };
        users.receive(&["a".into()], Ok(vec![user]));
        users.receive(&["a".into()], Err("offline".into()));
        assert!(users.get("a").is_some());
        users.receive(&["a".into()], Ok(Vec::new()));
        assert!(users.get("a").is_none());
        assert!(users.take_wanted(["a".to_owned()]).is_empty());
    }

    #[test]
    fn going_back_to_a_channel_shows_its_quality() {
        let mut state = State::default();
        state
            .settings
            .edit_channel("a", |channel| channel.quality = Some("720p".into()));
        state.go(Route::Channel("a".into()));
        state.go(Route::Channel("b".into()));
        assert_eq!(state.channel_quality.text, "");
        state.go_back();
        assert_eq!(state.channel_quality.text, "720p");
    }

    #[test]
    fn a_background_reply_does_not_retry_a_failed_page() {
        let mut state = State {
            route: Route::Streams,
            near_end: true,
            ..State::default()
        };
        state.streams.more_error = Some("offline".into());
        state.load_near_end();
        assert!(state.near_end, "asked again without Retry");
        state.streams.more_error = None;
        state.load_near_end();
        assert!(!state.near_end);
    }

    #[test]
    fn a_failed_profile_request_is_tried_again() {
        let mut users = Users::default();
        users.take_wanted(["a".to_owned()]);
        users.receive(&["a".into()], Err("offline".into()));
        assert_eq!(users.take_wanted(["a".to_owned()]), ["a"]);
    }

    #[test]
    fn moving_the_chip_does_not_retile_the_players() {
        let before = Settings::default();
        let mut after = before.clone();
        after.streaming.channel_points_hud_offset =
            Some(crate::settings::HudOffset { x: 0.1, y: 0.2 });
        assert!(!places_windows(&before, &after));
        after.streaming.linked_dock ^= true;
        assert!(places_windows(&before, &after));
    }

    #[test]
    fn a_dragged_divider_is_kept_within_limits() {
        let mut state = State::default();
        state.keep_chat_width(Some(0.9));
        assert_eq!(state.settings.streaming.chat_width_fraction, 0.45);
        state.keep_chat_width(Some(f64::NAN));
        state.keep_chat_width(None);
        assert_eq!(state.settings.streaming.chat_width_fraction, 0.45);
    }

    #[test]
    fn back_returns_to_the_previous_page() {
        let mut state = State::default();
        state.go(Route::Streams);
        state.go(Route::Channel("a".into()));
        state.go_back();
        assert_eq!(state.route, Route::Streams);
        state.go_back();
        assert_eq!(state.route, Route::Followed);
    }
}
