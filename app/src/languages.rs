//! Broadcast languages Twitch filters by (Helix `language`).

pub const ALL: [(&str, &str); 28] = [
    ("en", "English"),
    ("de", "German"),
    ("es", "Spanish"),
    ("fr", "French"),
    ("it", "Italian"),
    ("pt", "Portuguese"),
    ("ru", "Russian"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("zh", "Chinese"),
    ("pl", "Polish"),
    ("tr", "Turkish"),
    ("nl", "Dutch"),
    ("sv", "Swedish"),
    ("no", "Norwegian"),
    ("da", "Danish"),
    ("fi", "Finnish"),
    ("cs", "Czech"),
    ("hu", "Hungarian"),
    ("ro", "Romanian"),
    ("th", "Thai"),
    ("ar", "Arabic"),
    ("uk", "Ukrainian"),
    ("el", "Greek"),
    ("id", "Indonesian"),
    ("vi", "Vietnamese"),
    ("hi", "Hindi"),
    ("other", "Other"),
];

pub fn label(code: &str) -> String {
    let code = code.to_lowercase();
    ALL.iter()
        .find(|(known, _)| *known == code)
        .map_or(code.clone(), |(_, label)| (*label).to_owned())
}

/// Order-independent cache key for a language selection.
pub fn key(codes: &[String]) -> String {
    let mut codes: Vec<_> = codes.iter().map(|code| code.to_lowercase()).collect();
    codes.sort();
    codes.dedup();
    codes.join(",")
}

/// `All languages`, `English`, or `English +2`.
pub fn summary(codes: &[String], all: &str) -> String {
    match codes {
        [] => all.to_owned(),
        [one] => label(one),
        [first, rest @ ..] => format!("{} +{}", label(first), rest.len()),
    }
}
