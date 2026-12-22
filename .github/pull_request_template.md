## Summary

- 

## Verification

- [ ] `npm test`
- [ ] In `app`: `cargo clippy --all-targets -- -D warnings`
- [ ] In `app`: `cargo test`

## Native Windows smoke tests

Complete the relevant items when changing `app/src/backend/streaming/`, `dock.rs`, auth, or release packaging. Mark unrelated items N/A in the PR description.

- [ ] Start and stop a stream; confirm Streamlink/player processes exit as intended.
- [ ] Quit Rillmux with an active stream; confirm owned playback/chat processes follow the documented quit behaviour.
- [ ] Open and close raid, poll/prediction, and Channel Points HUD overlays.
- [ ] Move/dock playback across monitors when window/dock code changed.
- [ ] Confirm the user's unrelated Chatterino window is not moved or terminated when chat ownership code changed.
- [ ] Confirm auth/logout and updater/release flows when those areas changed.
