use std::{fs, path::Path};

fn sources(dir: &Path, found: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let text = fs::read_to_string(&path).unwrap();
            found.push((path.display().to_string(), text));
        }
    }
}

/// `GetWindowTextW` on one of our own windows waits for its thread. Quitting
/// right after a stream ended hung that way.
#[test]
fn window_titles_are_read_without_waiting_for_our_own_threads() {
    let mut found = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    assert!(!found.is_empty());
    for (path, text) in found {
        assert!(!text.contains("GetWindowTextW("), "{path}");
    }
}
