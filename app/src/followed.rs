//! Port of `src/lib/browse/followedList.ts`: filter, sort, pin, and paginate.

use crate::settings::{FollowedSort, FollowedView};
use crate::twitch::Stream;
use crate::{format, languages};

pub const COLUMN_GAP: f32 = 16.0;
pub const ROW_GAP: f32 = 18.4;
pub const MIN_CARD: f32 = 200.0;
/// Name, title, and category under the preview. A row without room for all
/// three is left out rather than cut.
pub const CARD_BODY: f32 = 74.0;
pub const LIST_HEAD: f32 = 40.0;
pub const LIST_ROW: f32 = 56.0;

/// Columns of at least `min` that fit into `width`.
pub fn columns(width: f32, min: f32, gap: f32) -> usize {
    (((width + gap) / (min + gap)).floor() as usize).max(1)
}

fn matches(stream: &Stream, terms: &[&str]) -> bool {
    let mut text = [
        stream.user_login.as_str(),
        &stream.user_name,
        &stream.game_name,
        &stream.title,
        &stream.language,
        &languages::label(&stream.language),
    ]
    .join(" ");
    for tag in stream.tags.iter().flatten() {
        text.push(' ');
        text.push_str(tag);
    }
    let text = text.to_lowercase();
    terms.iter().all(|term| text.contains(term))
}

/// Streams to show, pinned ones first in pin order.
pub struct Arranged<'a> {
    pub pinned: Vec<&'a Stream>,
    pub rest: Vec<&'a Stream>,
}

pub fn arrange<'a>(
    streams: &'a [Stream],
    query: &str,
    hide_mature: bool,
    sort: FollowedSort,
    pins: &[String],
) -> Arranged<'a> {
    let query = query.to_lowercase();
    let terms: Vec<_> = query.split_whitespace().collect();
    let mut shown: Vec<_> = streams
        .iter()
        .filter(|stream| !(hide_mature && stream.is_mature) && matches(stream, &terms))
        .collect();
    match sort {
        FollowedSort::ViewersDesc => shown.sort_by_key(|s| std::cmp::Reverse(s.viewer_count)),
        FollowedSort::ViewersAsc => shown.sort_by_key(|s| s.viewer_count),
        FollowedSort::Uptime => {
            shown.sort_by_key(|s| format::parse_utc(&s.started_at).unwrap_or(i64::MAX));
        }
        FollowedSort::Name => shown.sort_by_key(|s| s.user_name.to_lowercase()),
    }
    let pin = |stream: &Stream| pins.iter().position(|pin| *pin == stream.login());
    let (mut pinned, rest): (Vec<_>, Vec<_>) =
        shown.into_iter().partition(|stream| pin(stream).is_some());
    pinned.sort_by_key(|stream| pin(stream));
    Arranged { pinned, rest }
}

/// How many streams fit without scrolling.
pub fn visible_count(view: FollowedView, width: f32, height: f32) -> usize {
    if view == FollowedView::List {
        return (((height - LIST_HEAD) / LIST_ROW).floor() as usize).max(1);
    }
    let columns = columns(width, MIN_CARD, COLUMN_GAP);
    let card = ((width - COLUMN_GAP * (columns - 1) as f32) / columns as f32).max(MIN_CARD);
    let card_height = card * 9.0 / 16.0 + CARD_BODY;
    let rows = (((height + ROW_GAP) / (card_height + ROW_GAP)).floor() as usize).max(1);
    columns * rows
}

/// One page of a list. Pages count from 1.
#[derive(Debug, PartialEq, Eq)]
pub struct Paging {
    pub page: usize,
    pub count: usize,
    pub start: usize,
    pub end: usize,
}

pub fn paginate(total: usize, page: usize, size: usize) -> Paging {
    let count = total.div_ceil(size.max(1)).max(1);
    let page = page.clamp(1, count);
    let start = (page - 1) * size;
    Paging {
        page,
        count,
        start,
        end: (start + size).min(total),
    }
}

/// Page buttons: at most nine, around the current page.
pub fn page_buttons(paging: &Paging) -> std::ops::RangeInclusive<usize> {
    if paging.count <= 9 {
        return 1..=paging.count;
    }
    let start = paging.page.saturating_sub(3).clamp(1, paging.count - 8);
    start..=start + 8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(login: &str, viewers: u64, title: &str) -> Stream {
        Stream {
            id: login.into(),
            user_login: login.into(),
            user_name: login.into(),
            title: title.into(),
            language: "de".into(),
            viewer_count: viewers,
            is_mature: title.contains("18"),
            ..Stream::default()
        }
    }

    fn logins(streams: &[&Stream]) -> Vec<String> {
        streams.iter().map(|stream| stream.login()).collect()
    }

    #[test]
    fn pins_keep_their_own_order_and_the_rest_is_sorted() {
        let streams = [stream("a", 1, ""), stream("b", 9, ""), stream("c", 5, "")];
        let pins = ["c".to_owned(), "a".to_owned()];
        let shown = arrange(&streams, "", false, FollowedSort::ViewersDesc, &pins);
        assert_eq!(logins(&shown.pinned), ["c", "a"]);
        assert_eq!(logins(&shown.rest), ["b"]);
    }

    #[test]
    fn every_search_term_must_match_somewhere() {
        let streams = [stream("a", 1, "Speedrun"), stream("b", 2, "Chatting")];
        let find = |query| {
            let shown = arrange(&streams, query, false, FollowedSort::Name, &[]);
            logins(&shown.rest)
        };
        assert_eq!(find("german SPEED"), ["a"]);
        assert_eq!(find("german"), ["a", "b"]);
        assert!(find("speed chatting").is_empty());
    }

    #[test]
    fn mature_streams_can_be_hidden() {
        let streams = [stream("a", 1, "18+"), stream("b", 2, "")];
        let shown = arrange(&streams, "", true, FollowedSort::Name, &[]);
        assert_eq!(logins(&shown.rest), ["b"]);
    }

    #[test]
    fn a_row_that_does_not_fit_is_not_counted() {
        let two_columns = 2.0 * MIN_CARD + COLUMN_GAP;
        let row = MIN_CARD * 9.0 / 16.0 + CARD_BODY;
        let count = |height| visible_count(FollowedView::Grid, two_columns, height);
        assert_eq!(count(2.0 * row + ROW_GAP), 4);
        assert_eq!(count(2.0 * row + ROW_GAP - 1.0), 2);
    }

    #[test]
    fn a_page_past_the_end_becomes_the_last() {
        let paging = paginate(25, 99, 10);
        assert_eq!((paging.page, paging.start, paging.end), (3, 20, 25));
        assert_eq!(paginate(0, 1, 10).count, 1);
        assert_eq!(page_buttons(&paginate(200, 20, 10)), 12..=20);
        assert_eq!(page_buttons(&paginate(200, 10, 10)), 7..=15);
    }
}
