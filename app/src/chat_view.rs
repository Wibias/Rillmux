//! Twitch chat inside the Watching page: a WebView2 hosted by Rune.

use rune::NativeView;
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder};

use crate::state::{Route, State};
use crate::{diagnostics, watching};

pub struct ChatView {
    // Dropped in this order: the page, then the box and profile it lives in.
    web: WebView,
    pub slot: NativeView,
    _context: WebContext,
    login: String,
}

/// Twitch's own pop-out chat.
fn address(login: &str) -> String {
    format!("https://www.twitch.tv/popout/{login}/chat?popout=&darkpopout")
}

/// Chat and Twitch's sign-in stay inside; every other page goes to the browser.
fn stays(url: &str) -> bool {
    let Ok(url) = url::Url::parse(url) else {
        return false;
    };
    let twitch = |host: &str| host == "twitch.tv" || host.ends_with(".twitch.tv");
    match url.scheme() {
        "https" => url.host_str().is_some_and(twitch),
        "about" => true,
        _ => false,
    }
}

fn open_outside(app: &crate::host::AppHandle, url: String) {
    let web = url::Url::parse(&url).is_ok_and(|url| matches!(url.scheme(), "http" | "https"));
    if web {
        app.ui().update(move |_, tx| {
            let _ = tx.open_url(&url);
        });
    }
}

impl ChatView {
    fn open(app: &crate::host::AppHandle, login: &str) -> Result<Self, String> {
        // A debug build may run beside the release; one profile serves one app.
        let folder = if cfg!(debug_assertions) {
            "webview-dev"
        } else {
            "webview"
        };
        let mut context = WebContext::new(Some(diagnostics::app_data_dir().join(folder)));
        let slot = NativeView::new();
        let (left, popped) = (app.clone(), app.clone());
        let web = WebViewBuilder::new_with_web_context(&mut context)
            .with_url(address(login))
            .with_background_color((14, 14, 16, 255))
            .with_focused(false)
            .with_navigation_handler(move |url| {
                let stay = stays(&url);
                if !stay {
                    open_outside(&left, url);
                }
                stay
            })
            .with_new_window_req_handler(move |url, _| {
                open_outside(&popped, url);
                NewWindowResponse::Deny
            })
            .build_as_child(&slot)
            .map_err(|e| e.to_string())?;
        slot.set_occupied(true);
        Ok(Self {
            web,
            slot,
            _context: context,
            login: login.to_owned(),
        })
    }

    fn fill(&self, [_, _, width, height]: [f32; 4]) {
        let bounds = Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(width, height).into(),
        };
        if let Err(error) = self.web.set_bounds(bounds) {
            diagnostics::log_line(&format!("[chat] {error}"));
        }
    }
}

/// The chat's place in the window changed. Rune sizes the box around the page,
/// but wry leaves the page itself at its first size.
pub fn place(state: &mut State, area: [f32; 4]) {
    state.polls.chat_area = Some(area);
    if let Some(chat) = &state.chat {
        chat.fill(area);
    }
}

/// Once a second and on every page change: show the selected stream's chat.
/// It keeps running while another page is open and closes with the stream.
pub fn sync(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    let Some(login) = watching::embedded_chat(state) else {
        state.chat = None;
        state.chat_error = None;
        return;
    };
    match &mut state.chat {
        Some(chat) if chat.login == login => {}
        Some(chat) => {
            let loaded = chat.web.load_url(&address(&login));
            // The old login stays after a failure, so the next second tries again.
            if loaded.is_ok() {
                chat.login = login;
            }
            state.chat_error = loaded.err().map(|e| e.to_string());
        }
        None if state.route == Route::Watching && state.chat_error.is_none() => {
            match ChatView::open(&app, &login) {
                Ok(chat) => {
                    if let Some(area) = state.polls.chat_area {
                        chat.fill(area);
                    }
                    state.chat = Some(chat);
                }
                Err(error) => {
                    diagnostics::log_line(&format!("[chat] {error}"));
                    state.chat_error = Some(error);
                }
            }
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_twitch_opens_inside() {
        assert!(stays(&address("streamer")));
        assert!(stays("https://id.twitch.tv/oauth2"));
        assert!(stays("about:blank"));
        assert!(!stays("https://nottwitch.tv/"));
        assert!(!stays("https://twitch.tv.example.com/"));
        assert!(!stays("http://www.twitch.tv/"));
        assert!(!stays("file:///C:/a"));
    }
}
