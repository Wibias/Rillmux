//! The SVG paths of `NavIcons.tsx` and `FollowedIcons.tsx`.

use rune::Icon;

pub static STREAMS: Icon = Icon {
    name: "streams",
    view: 24.0,
    body: r##"<rect x="3.5" y="6" width="17" height="12" rx="2" fill="none" stroke="currentColor" stroke-width="1.8" /> <path fill="currentColor" d="M10 9.2v5.6L15.2 12 10 9.2z" />"##,
};

pub static CATEGORIES: Icon = Icon {
    name: "categories",
    view: 24.0,
    body: r##"<rect x="3.5" y="3.5" width="7" height="7" rx="1.4" fill="none" stroke="currentColor" stroke-width="1.8" /> <rect x="13.5" y="3.5" width="7" height="7" rx="1.4" fill="none" stroke="currentColor" stroke-width="1.8" /> <rect x="3.5" y="13.5" width="7" height="7" rx="1.4" fill="none" stroke="currentColor" stroke-width="1.8" /> <rect x="13.5" y="13.5" width="7" height="7" rx="1.4" fill="none" stroke="currentColor" stroke-width="1.8" />"##,
};

pub static SEARCH: Icon = Icon {
    name: "search",
    view: 24.0,
    body: r##"<circle cx="11" cy="11" r="6.25" fill="none" stroke="currentColor" stroke-width="1.8" /> <path d="M16 16.5 20 20.5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" />"##,
};

pub static TEAMS: Icon = Icon {
    name: "teams",
    view: 24.0,
    body: r##"<circle cx="9" cy="8" r="2.4" fill="none" stroke="currentColor" stroke-width="1.8" /> <circle cx="16" cy="9" r="2" fill="none" stroke="currentColor" stroke-width="1.8" /> <path d="M4.5 18.2c.5-2.6 2.6-4 4.6-4s4.1 1.4 4.6 4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" /> <path d="M13.2 14.8c1.6-.4 3.4.4 4.3 2.6" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" />"##,
};

pub static WATCHING: Icon = Icon {
    name: "watching",
    view: 24.0,
    body: r##"<path d="M2.8 12s3.3-6.2 9.2-6.2S21.2 12 21.2 12 17.9 18.2 12 18.2 2.8 12 2.8 12z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" /> <circle cx="12" cy="12" r="2.4" fill="none" stroke="currentColor" stroke-width="1.8" />"##,
};

pub static MULTISTREAM: Icon = Icon {
    name: "multistream",
    view: 24.0,
    body: r##"<rect x="3.5" y="4.5" width="10" height="7" rx="1.2" fill="none" stroke="currentColor" stroke-width="1.8" /> <rect x="10.5" y="12.5" width="10" height="7" rx="1.2" fill="none" stroke="currentColor" stroke-width="1.8" />"##,
};

pub static SETTINGS: Icon = Icon {
    name: "settings",
    view: 24.0,
    body: r##"<circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" stroke-width="1.8" /> <path d="M19.4 15a1.7 1.7 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.7 1.7 0 0 0-1.82-.33 1.7 1.7 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.7 1.7 0 0 0 9 19.4a1.7 1.7 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.7 1.7 0 0 0 4.68 15a1.7 1.7 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.7 1.7 0 0 0 4.6 9a1.7 1.7 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.7 1.7 0 0 0 9 4.68a1.7 1.7 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09A1.7 1.7 0 0 0 15 4.6a1.7 1.7 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.7 1.7 0 0 0 19.4 9a1.7 1.7 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.7 1.7 0 0 0-1.51 1z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" />"##,
};

pub static ABOUT: Icon = Icon {
    name: "about",
    view: 24.0,
    body: r##"<circle cx="12" cy="12" r="9.4" fill="none" stroke="currentColor" stroke-width="1.8" /> <path d="M12 10.2V17.2M12 7v.2" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" />"##,
};

pub static FILTER: Icon = Icon {
    name: "filter",
    view: 24.0,
    body: r##"<path d="M4.5 5h15l-5.6 6.6v5.3l-3.8 2.1v-7.4L4.5 5z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" />"##,
};

pub static LIST_VIEW: Icon = Icon {
    name: "list_view",
    view: 24.0,
    body: r##"<path d="M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" />"##,
};

pub static GRID_VIEW: Icon = Icon {
    name: "grid_view",
    view: 24.0,
    body: r##"<rect x="4" y="4" width="6.5" height="6.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.8" /> <rect x="13.5" y="4" width="6.5" height="6.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.8" /> <rect x="4" y="13.5" width="6.5" height="6.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.8" /> <rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.8" />"##,
};

pub static REFRESH: Icon = Icon {
    name: "refresh",
    view: 24.0,
    body: r##"<path d="M19.25 12a7.25 7.25 0 1 1-2.12-5.13" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" /> <path d="M19.1 5.4v3.9h-3.9" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />"##,
};

pub static PIN: Icon = Icon {
    name: "pin",
    view: 24.0,
    body: r##"<path d="M15.2 4.4 19.6 8.8l-3.3 1.1-4.2 4.2-1.2 3.4-2.3-2.3-3.6 3.6-.8-.8 3.6-3.6-2.3-2.3 3.4-1.2 4.2-4.2 1.1-3.3z" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" />"##,
};

pub static PLAY: Icon = Icon {
    name: "play",
    view: 24.0,
    body: r##"<path fill="currentColor" d="M8 5.14v13.72L19 12 8 5.14z" />"##,
};

pub static VERIFIED: Icon = Icon {
    name: "verified",
    view: 16.0,
    body: r##"<circle cx="8" cy="8" r="7" fill="currentColor" /> <path d="M5.2 8.2 7 10l3.8-4.2" fill="none" stroke="#fff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />"##,
};

pub static GRIP: Icon = Icon {
    name: "grip",
    view: 16.0,
    body: r##"<circle cx="5" cy="3.5" r="1.15" fill="currentColor" /> <circle cx="11" cy="3.5" r="1.15" fill="currentColor" /> <circle cx="5" cy="8" r="1.15" fill="currentColor" /> <circle cx="11" cy="8" r="1.15" fill="currentColor" /> <circle cx="5" cy="12.5" r="1.15" fill="currentColor" /> <circle cx="11" cy="12.5" r="1.15" fill="currentColor" />"##,
};

pub static HEART: Icon = Icon {
    name: "heart",
    view: 24.0,
    body: r##"<path d="M12 19.4C7.15 15.75 4.5 13.05 4.5 10.2 4.5 8 6 6.5 8.1 6.5c1.25 0 2.7.62 3.9 1.6 1.2-.98 2.65-1.6 3.9-1.6 2.1 0 3.6 1.5 3.6 3.7 0 2.85-2.65 5.55-7.5 9.2Z" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" />"##,
};

pub static HEART_FILLED: Icon = Icon {
    name: "heart_filled",
    view: 24.0,
    body: r##"<path d="M12 19.4C7.15 15.75 4.5 13.05 4.5 10.2 4.5 8 6 6.5 8.1 6.5c1.25 0 2.7.62 3.9 1.6 1.2-.98 2.65-1.6 3.9-1.6 2.1 0 3.6 1.5 3.6 3.7 0 2.85-2.65 5.55-7.5 9.2Z" fill="currentColor" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" />"##,
};

pub static CHEVRON_UP: Icon = Icon {
    name: "chevron_up",
    view: 24.0,
    body: r##"<path d="M7 14.5 12 9.5l5 5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />"##,
};

pub static CHEVRON_DOWN: Icon = Icon {
    name: "chevron_down",
    view: 24.0,
    body: r##"<path d="M7 9.5 12 14.5l5-5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />"##,
};

pub static MORE: Icon = Icon {
    name: "more",
    view: 24.0,
    body: r##"<circle cx="12" cy="6" r="1.7" fill="currentColor" /><circle cx="12" cy="12" r="1.7" fill="currentColor" /><circle cx="12" cy="18" r="1.7" fill="currentColor" />"##,
};

pub static INFO: Icon = Icon {
    name: "info",
    view: 24.0,
    body: r##"<circle cx="12" cy="12" r="8.4" fill="none" stroke="currentColor" stroke-width="1.8" /><path d="M12 11v5.2M12 7.6v.2" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" />"##,
};

pub static CHECK: Icon = Icon {
    name: "check",
    view: 24.0,
    body: r##"<path d="M5.5 12.5 10 17l8.5-9.5" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" />"##,
};
