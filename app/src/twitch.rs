//! Port of `src/lib/twitch/helix.ts`: typed Helix requests over the backend.

use std::collections::HashMap;

use serde::{de::DeserializeOwned, Deserialize};

pub type Pairs = Vec<(String, String)>;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Pagination {
    pub cursor: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Page<T> {
    // Twitch sends `null` for an empty team list.
    #[serde(default = "Option::default")]
    data: Option<Vec<T>>,
    #[serde(default)]
    pagination: Pagination,
}

impl<T> Page<T> {
    pub fn of(items: Vec<T>) -> Self {
        Self {
            data: Some(items),
            pagination: Pagination::default(),
        }
    }

    pub fn into_parts(self) -> (Vec<T>, Option<String>) {
        let cursor = self.pagination.cursor.filter(|cursor| !cursor.is_empty());
        (self.data.unwrap_or_default(), cursor)
    }
}

/// Something with a stable id, for dropping repeats across pages.
pub trait Item: Clone + Send + 'static {
    fn id(&self) -> &str;
}

macro_rules! item {
    ($type:ty, $field:ident) => {
        impl Item for $type {
            fn id(&self) -> &str {
                &self.$field
            }
        }
    };
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Stream {
    pub id: String,
    pub user_id: String,
    pub user_login: String,
    pub user_name: String,
    pub game_id: String,
    pub game_name: String,
    pub title: String,
    pub viewer_count: u64,
    pub started_at: String,
    pub language: String,
    pub thumbnail_url: String,
    pub is_mature: bool,
    pub tags: Option<Vec<String>>,
}
item!(Stream, id);

impl Stream {
    pub fn login(&self) -> String {
        self.user_login.to_lowercase()
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct User {
    pub id: String,
    pub login: String,
    pub display_name: String,
    pub profile_image_url: String,
    pub description: String,
    pub broadcaster_type: String,
}
item!(User, id);

impl User {
    pub fn is_partner(&self) -> bool {
        self.broadcaster_type == "partner"
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub box_art_url: String,
}
item!(Game, id);

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Channel {
    pub id: String,
    pub broadcaster_login: String,
    pub display_name: String,
    pub game_name: String,
    pub title: String,
    pub thumbnail_url: String,
    pub is_live: bool,
}
item!(Channel, id);

/// A channel the user follows.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Follow {
    pub broadcaster_id: String,
    pub broadcaster_login: String,
}
item!(Follow, broadcaster_id);

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TeamMember {
    pub user_id: String,
    pub user_name: String,
    pub user_login: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Team {
    pub id: String,
    pub team_name: String,
    pub team_display_name: String,
    pub info: Option<String>,
    pub users: Option<Vec<TeamMember>>,
}
item!(Team, id);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewerCount {
    pub count: u64,
    /// Twitch had more streams than the sample, so the total is a lower bound.
    pub partial: bool,
}

async fn get<T: DeserializeOwned>(path: &str, query: Pairs) -> Result<Page<T>, String> {
    let value = crate::helix::fetch(path, &query)
        .await
        .map_err(|error| error.to_string())?;
    serde_json::from_value(value).map_err(|error| format!("unexpected {path} reply: {error}"))
}

fn pair(key: &str, value: impl Into<String>) -> (String, String) {
    (key.to_owned(), value.into())
}

fn with_cursor(mut query: Pairs, cursor: Option<String>) -> Pairs {
    query.extend(cursor.map(|cursor| pair("after", cursor)));
    query
}

pub async fn followed_streams(
    user_id: String,
    cursor: Option<String>,
) -> Result<Page<Stream>, String> {
    let query = vec![pair("user_id", user_id), pair("first", "100")];
    get("streams/followed", with_cursor(query, cursor)).await
}

pub async fn follows(user_id: String, cursor: Option<String>) -> Result<Page<Follow>, String> {
    let query = vec![pair("user_id", user_id), pair("first", "100")];
    get("channels/followed", with_cursor(query, cursor)).await
}

/// Top streams, optionally of one category and in some languages.
pub async fn streams(
    game_id: Option<String>,
    languages: Vec<String>,
    cursor: Option<String>,
) -> Result<Page<Stream>, String> {
    let mut query = vec![pair("first", "25")];
    query.extend(game_id.map(|id| pair("game_id", id)));
    query.extend(
        languages
            .into_iter()
            .take(100)
            .map(|code| pair("language", code)),
    );
    get("streams", with_cursor(query, cursor)).await
}

pub async fn top_games(cursor: Option<String>) -> Result<Page<Game>, String> {
    get("games/top", with_cursor(vec![pair("first", "25")], cursor)).await
}

pub async fn search_channels(query: String) -> Result<Page<Channel>, String> {
    get(
        "search/channels",
        vec![pair("query", query), pair("first", "25")],
    )
    .await
}

pub async fn search_categories(query: String) -> Result<Page<Game>, String> {
    get(
        "search/categories",
        vec![pair("query", query), pair("first", "25")],
    )
    .await
}

pub async fn channel_stream(login: String) -> Result<Page<Stream>, String> {
    get(
        "streams",
        vec![pair("user_login", login), pair("first", "1")],
    )
    .await
}

pub async fn channel_teams(broadcaster_id: String) -> Result<Page<Team>, String> {
    get(
        "teams/channel",
        vec![pair("broadcaster_id", broadcaster_id)],
    )
    .await
}

pub async fn team(name: String) -> Result<Page<Team>, String> {
    get("teams", vec![pair("name", name)]).await
}

pub async fn followers(broadcaster_id: &str) -> Result<u64, String> {
    let query = vec![pair("broadcaster_id", broadcaster_id), pair("first", "1")];
    let reply = crate::helix::fetch("channels/followers", &query)
        .await
        .map_err(|error| error.to_string())?;
    let total = reply["total"].as_u64();
    total.ok_or_else(|| "unexpected channels/followers reply".into())
}

/// Up to 100 profiles.
pub async fn users(logins: &[String]) -> Result<Vec<User>, String> {
    let query = logins.iter().map(|login| pair("login", login)).collect();
    Ok(get("users", query).await?.into_parts().0)
}

pub async fn streams_by_user(ids: Vec<String>) -> Result<Page<Stream>, String> {
    let mut found = Vec::new();
    for batch in ids.chunks(100) {
        let mut query: Pairs = batch.iter().map(|id| pair("user_id", id)).collect();
        query.push(pair("first", batch.len().to_string()));
        found.extend(get("streams", query).await?.into_parts().0);
    }
    Ok(Page::of(found))
}

/// One sample per 100 categories. A category missing from it has no known total.
pub async fn game_viewers(ids: Vec<String>) -> Result<HashMap<String, ViewerCount>, String> {
    let mut totals: HashMap<String, ViewerCount> = HashMap::new();
    for batch in ids.chunks(100) {
        let mut query: Pairs = batch.iter().map(|id| pair("game_id", id)).collect();
        query.push(pair("first", "100"));
        let (streams, next) = get::<Stream>("streams", query).await?.into_parts();
        for stream in streams {
            let total = totals.entry(stream.game_id).or_default();
            total.count += stream.viewer_count;
            total.partial = next.is_some();
        }
    }
    Ok(totals)
}

/// Preview image. The minute in the URL makes Twitch's CDN serve a fresh frame.
pub fn thumbnail(url: &str, width: u32, height: u32, now_ms: i64) -> String {
    let sized = url
        .replace("{width}", &width.to_string())
        .replace("{height}", &height.to_string());
    let separator = if sized.contains('?') { '&' } else { '?' };
    format!("{sized}{separator}t={}", now_ms.div_euclid(60_000))
}

pub fn box_art(url: &str) -> String {
    const SIZE: &str = "285x380";
    if url.contains("{width}") {
        return url.replace("{width}x{height}", SIZE);
    }
    // Category search returns a fixed tiny size (`…-52x72.jpg`) instead.
    let Some((stem, extension)) = url.rsplit_once('.') else {
        return url.to_owned();
    };
    let base = stem.trim_end_matches(|c: char| c.is_ascii_digit() || c == 'x');
    if base.len() == stem.len() {
        return url.to_owned();
    }
    format!("{base}{SIZE}.{extension}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_art_uses_one_size_for_both_helix_formats() {
        let want = "https://cdn/ttv-boxart/509658-285x380.jpg";
        assert_eq!(
            box_art("https://cdn/ttv-boxart/509658-{width}x{height}.jpg"),
            want
        );
        assert_eq!(box_art("https://cdn/ttv-boxart/509658-52x72.jpg"), want);
    }

    #[test]
    fn thumbnails_change_once_a_minute() {
        let at = |ms| thumbnail("https://cdn/a-{width}x{height}.jpg", 440, 248, ms);
        assert_eq!(at(60_000), "https://cdn/a-440x248.jpg?t=1");
        assert_eq!(at(60_000), at(119_999));
        assert_ne!(at(119_999), at(120_000));
    }

    #[test]
    fn a_null_team_list_is_empty() {
        let page: Page<Team> = serde_json::from_str(r#"{"data":null}"#).unwrap();
        assert!(page.into_parts().0.is_empty());
    }
}
