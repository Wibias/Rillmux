# Changelog

All notable changes to Rillmux are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Planned

- Optional Authenticode-signed installers once a Windows code-signing certificate is available in CI
- Further parity and polish as we dogfood releases

## [0.6.2] - 2026-12-24

### Changed

- **Lower background CPU usage while watching or idle**: the dock grip thread now waits for Windows messages instead of waking up 60 times a second, the dock watchdog skips redundant window scans and Z-order restacks while the layout is unchanged, and the player layout hook ignores invisible desktop windows without locking state.
- **Lower memory usage over long sessions**: the in-memory image cache now caps at 180 remembered pictures instead of 600 and releases cached pictures when Rillmux hides to the system tray.

## [0.6.1] - 2026-12-22

### Added

- **Install mpv and Chatterino7 with one click**, in the setup wizard and under **About**, if they are missing. Rillmux downloads them through `winget`. An install that takes longer than five minutes can be started over. Without `winget` the steps to install them yourself are shown as before.
- The setup wizard has a step for Chatterino7. It is optional.

### Changed

- **Streams start faster**: rest the pointer on a stream and Rillmux already looks it up, so a click only has to play it. It keeps one stream ready at a time, for up to a minute, and downloads no video until you click. It also keeps one Streamlink loaded, which takes about 50 MB of memory. That one asks Twitch twice and takes the faster answer, and checks all qualities at once. Turn both off with **Start streams faster** under **Settings → Streaming**.
- **Multistream** shows the previews that Followed has already loaded, without loading them again.
- **Streams in mpv need far less memory**: the graphics card decodes the video, and the rewind buffer takes about 60 MB per stream instead of growing to about 400 MB. That leaves about a minute to rewind.
- **Choose how far you can rewind** under **Settings → Player**: 1 to 30 minutes in memory, with the memory each choice takes, or the last hours on the disk. A stream takes about 10 GB there, about 2.7 hours, or a limit you choose from 5 to 100 GB. Older video is deleted as the stream goes on. The disk needs **Player input** on Standard, and streams that use it close if Rillmux crashes. The button beside it works out how much disk space that needs.
- Rillmux keeps category pictures and profile pictures for a week, so they show at once the next time.

### Fixed

- Pictures no longer stay blank for many seconds when one connection to Twitch stalls. Rillmux gives up on it quickly and loads them over another one.
- **Streams no longer stop for a moment now and then.** Rillmux asks Twitch for new video every 2 seconds instead of every 6, so mpv does not run dry in between. mpv also starts with about 2 seconds in reserve. Auto catch-up starts at 8 seconds behind instead of 6, because of that reserve. With low latency mpv starts right away instead, and builds up the reserve once it runs dry. A short dropout can therefore stop the picture once.
- **Enter in mpv reloads the stream again.** It used to end the stream and say that the streamer went offline.

## [0.6.0] - 2026-12-22

### Changed

- **Rillmux has a new, native interface** in place of the web page it used to be. It has the same features, opens faster, and needs less memory. The update replaces the old version and keeps your settings and logins.
- There is one installer now, `Rillmux_…_x64-setup.exe`; the `.msi` is gone. If you installed Rillmux from the `.msi`, remove the old version in **Windows Settings → Apps** after updating.
- Settings that never did anything are gone: the two stream retry fields, and the chat choices Default browser, Chrome, and Custom. If you had picked one of those, chat now opens inside Rillmux.
- **New logo**: three streams that flow into one play arrow. It stays readable in the taskbar and on light and dark backgrounds.
- **New look** in dark and light: a violet of its own, softer corners, bolder page titles, and buttons that stand out from the cards they sit on.
- Stream cards show the viewers and the time live on the picture, so the category below has room for its full name.
- **Stop** is red now and no longer looks like the main button of a page.

### Fixed

- A finished Channel Points poll disappears right away. It could stay on screen for up to ten seconds and hide a new prediction.
- Docked chat no longer opens twice when a chat launch finishes just as Rillmux is about to repeat it.
- Closing Rillmux right after a stream ended no longer leaves it hanging in the background.
- Closing a player window no longer counts as the stream going offline.
- The raid countdown appears as soon as the streamer starts the raid. Rillmux used to miss it and only noticed the raid once it had left.
- Polls and predictions update live, as Twitch sends them.
- Voting in a Channel Points poll uses the request Twitch accepts today. Twitch had turned down every vote.
- **Watching** shows the channel of every stream in a small window too.
- The three-dot menu on a stream is easier to hit.

## [0.5.31] - 2026-12-20

### Fixed

- Streams without chat now keep the monitor switch in the upper-right corner of the video. In Independent mode, you can move each player separately, even when only some streams have chat open.
- Minimizing an independent player leaves other streams available. Reopening a stream on a shared monitor reuses a free spot for its switch.

## [0.5.30] - 2026-12-20

### Added

- Turn off **Show chat by default** in **Settings → Chat** to watch without chat. Use a stream’s three-dot menu to save a different choice for that channel.
- Multistream keeps all videos visible and opens only the chats you choose. When the last chat closes, the videos use the full width.

## [0.5.29] - 2026-12-20

### Added

- A weekly GitHub Actions check opens or updates an issue when a newer stable Streamlink Windows build is available.

### Changed

- Updated the bundled Windows version of Streamlink from 8.4.0 to 8.6.3.

### Fixed

- Streams no longer close on startup when a channel lacks the selected video preset. Rillmux tries other frame rates at the same resolution before trying lower resolutions. Custom quality lists keep their original order.
- The setup check now reports the Streamlink executable and version used for playback, including when Rillmux falls back to the system installation.

## [0.5.28] - 2026-12-19

### Added

- Press Ctrl+F on Followed to search across channel names, titles, games, languages, and tags. Custom shortcuts take priority.
- Use the arrow keys, Home, and End to navigate stream menus. Escape returns focus to the channel's menu button.

### Changed

- Top streams uses your saved language filter from the first request and skips previously loaded profiles when adding pages.
- Pinned favourites show how many channels are pinned and when to scroll for more.
- Categories open while viewer counts load. A plus sign marks partial counts, and unavailable counts stay blank.

### Fixed

- Live alerts now wait for the full list and skip channels already live when Rillmux starts.
- Overlapping pages no longer duplicate entries. Failed requests stop retrying in a loop and keep loaded results available.
- Followed shows complete rows and brings expanded details into view, including on the last row.
- Clearing a search preserves the mature content filter. You can edit the filter directly from the empty results.
- Twitch search and Multistream distinguish failed requests from empty results and let you retry the affected section.

### Internal

- Updated dependencies and GitHub Actions, expanded CodeQL coverage, and switched the Rustls provider to AWS-LC.
- Fixed a timing issue in the browser navigation check.

## [0.5.27] - 2026-11-23

### Changed

- Followed cards reveal a neutral play cue on hover or keyboard focus, and the list view uses larger previews without a redundant badge.
- About groups the version, changelog, and update actions into one toolbar and keeps the Manage connections login compact.
- Settings labels the setup-wizard action as “Open setup wizard”.

### Fixed

- Hover, focus, and selected states on Followed views render their intended accent treatment in dark and light themes.
- Followed list rows no longer fill with accent color on hover.
- Scrollbars follow the active theme instead of the browser default.

### Security

- Updated `url` to 2.5.9 to address RUSTSEC-2026-0592.

### Internal

- Recorded this iteration in the durable design findings ledger.

## [0.5.26] - 2026-11-21

### Changed

- Stream cards show the channel avatar again, with a neutral initial fallback when user data is unavailable.
- The selected navigation item uses the accent tint and keeps it while hovered.
- Settings content headings are subordinate to the page title instead of competing with it.
- The multistream layout selector is compact and sits beside its label.
- The Watching empty state now explains the next step and links directly to Top streams.

### Fixed

- Followed list rows no longer repeat a filled accent play button; accent is reserved for the selected view, current page, and primary actions.
- The stream card action menu has a larger pointer target and a visible keyboard focus ring.
- Faint text roles meet 4.5:1 contrast in both themes.
- The About navigation marker is no longer clipped by the account divider.

### Internal

- Added a durable design findings ledger and before/after captures under `docs/screenshots/design-refresh`.
- Refreshed the README screenshots for the current interface.

## [0.5.25] - 2026-11-01

### Fixed

- The Settings header now uses the same title-and-description band as the other pages.
- The native startup splash always closes once the main window is visible, instead of lingering beside the loaded app.

### Security

- Updated the updater plugin to `zip` 9.2.0, which rejects oversized symlink targets before allocating during update extraction.

### Internal

- Debug builds keep both config windows in their own WebView2 profile, so `tauri:dev` can run beside the installed release.

## [0.5.24] — 2026-10-31

### Added

- A native splash window shows the Rillmux logo while the main window loads.

### Changed

- About lists the four connection statuses in a two-column grid instead of one long stack.
- The main window no longer flashes white on startup; it appears once its page has loaded.
- The Streamlink warm-up starts after the first page load instead of during the app setup.

## [0.5.23] — 2026-10-31

### Fixed

- The in-app updater works again: `v0.5.22` shipped without installer assets, so every download attempt failed with `404 Not Found`.

### Internal

- Release publishing attaches the installers from the nested bundle artifact again and aborts when the payload is incomplete.

## [0.5.22] — 2026-10-31

### Added

- Website authentication and bonus-claim authentication can now be configured directly from About.
- The first-run wizard adds an optional connections step and opens About's connection settings when completed.
- The first launch after an update now shows the installed version's changelog once.
- mpv volume can start from the last used level, the configured maximum, or a custom percentage.

### Changed

- Website-auth and bonus-claim chips no longer occupy the title bar; connection management now lives in About.
- Hovering outside the changelog dialog no longer tints the full-window dismiss layer purple.
- Settings tabs use the same subtle active background as the main navigation instead of a colored side bar.
- Settings, About, channel, team, and game pages now use the same page header bar as the browse pages instead of a smaller inline heading.

### Internal

- Split the 1,437-line settings panel into focused player, streaming, and remaining panel modules under 500 lines each.
- Split the legacy `windows_layout.rs` and `channel_points.rs` modules into focused responsibility shards; their former 1,900- and 2,400-line bodies are now separate modules with the largest production shard under 750 lines.
- Split the 3,000-line `dock.rs` into geometry, configuration, session, monitor, and grip-window shards; the largest shard is now under 430 lines.
- Split `channel_points_realtime.rs` and `viewer_presence.rs` into state, session, and telemetry shards so each file stays under 350 lines.
- Split `lib.rs` into the app command and lifecycle shards, and `streaming/runtime.rs` into status, start, sessions, teardown, and player-window shards.
- Split `eventsub.rs`, `twitch_web_auth.rs`, and `streaming/overlays.rs` into status, session, storage, and overlay-placement shards.
- Split the remaining large streaming shards (`streaming/dock.rs`, the mpv window/title helpers) so no production Rust file exceeds about 600 lines.
- Split the frontend page, multistream, Channel Points HUD/poll overlay, and streaming store modules into focused components; the largest production source file is now under 580 lines.
- Release verification and installer builds run in parallel, cargo-audit uses a prebuilt binary, and Rust release codegen uses four units instead of one to reduce release wall time.
- Rust CodeQL relies on buildless extraction, which current CodeQL releases require in place of a manual build step.
## [0.5.21] — 2026-10-30

### Added

- About now shows live status for the Twitch account, playback authentication, bonus-claim authentication, and raid notifications, refreshing on focus and every 30 seconds.

### Fixed

- Bonus-claim status is cached after its first credential lookup, so automatic connection-health refreshes do not repeatedly reopen the Windows credential store.

### Internal

- Added real Win32 Z-order tests for dock grips and made CI lint Rust test targets too.
- Added a repeated performance baseline runner so startup, memory, and idle CPU are reported as medians instead of single measurements.
- The native verifier launches the Tauri CLI directly so startup failures are written to its log.

## [0.5.20] — 2026-10-23

### Fixed

- Stream menus do not offer an in-app Follow action. Twitch decommissioned the Follow API in July 2021, so the request could only fail; use "Open in Twitch" to follow on the channel page.
- The bundled Streamlink keeps its `bin/`, `Python/`, and `pkgs/` layout, so a clean install can launch it. Upgrades also remove duplicated legacy payloads, reclaiming roughly 480 MB on an existing install.

### Changed

- Helix failures are written to the debug log with their HTTP status and response body.
- The app no longer requests the unused `user:edit:follows` scope.
- The installer no longer ships Streamlink's unused ffmpeg binary, cutting the NSIS setup from about 66 MiB to about 22 MiB and shrinking automatic updates.
- Release builds use thin LTO, one codegen unit, and debuginfo stripping, reducing `Rillmux.exe` by about 14%.

### Internal

- Added release checks for the bundled Streamlink layout and native backtraces, plus `perf:release` and `perf:dock-ab` measurement commands.
- Removed unused frontend image assets.

## [0.5.19] — 2026-10-23

### Added

- Follow and unfollow channels directly from a stream card's three-dot menu. Unfollowing asks for confirmation, and the Followed list refreshes immediately.

### Fixed

- The stream card action menu is no longer clipped at the bottom of the page. It opens above the card when there is not enough room below and always stays within the window.

### Changed

- Follow actions use the `user:edit:follows` Twitch permission. Existing sessions show a one-time "Log in again to follow" action in the menu.

### Security

- Updated `rustls-webpki`, `webpki-root-certs`, and `webpki-roots` to clear RUSTSEC-2026-0381, RUSTSEC-2026-0382, and RUSTSEC-2026-0383.

## [0.5.18] — 2026-10-20

### Fixed

- Multistream keeps the linked-dock grips when you leave that mode and come back. The chat divider, tile dividers, and monitor switch no longer stay hidden after a switch to Independent or Seamless.

## [0.5.17] — 2026-10-19

### Fixed

- Independent windows use the same side-by-side layout as a single stream: video on the left, that stream's chat on the right, with the seam divider and the monitor-switch button. Chat no longer covers the player. Another independent stream opens on the next monitor, or slightly offset on the same one, instead of joining the multistream grid.

## [0.5.16] — 2026-10-19

### Fixed

- Independent streams can open their own Chatterino window again. The new chat commands were registered but not allowed on the main window, so starting a stream failed with an ACL error.

## [0.5.15] — 2026-10-18

### Fixed

- Independent stream windows no longer merge into a shared Chatterino chat; each stream now opens its own chat window docked to that mpv window, and closing one stream removes only its chat without touching other sessions

### Security

- Updated rustls to 0.23.46 so the in-app updater and Twitch clients pick up the patched TLS session handling

## [0.5.14] — 2026-10-14

### Fixed

- Multistream dock dividers keep an 8 px hit target at rest so near-seam drags resize adjacent panes together instead of grabbing a single mpv window

## [0.5.13] — 2026-10-04

### Added

- Stream quality presets for 1440p and 2160p in Settings → Streaming
- The mpv volume you set carries over when switching streams, following a raid, or opening another window instead of resetting to the configured default
- Optional mpv auto catch-up (Settings → Player): while a stream has drifted behind live, playback speeds up to 1.1× and returns to normal once it has caught up

### Internal

- Refreshed crate, npm, and GitHub Actions dependencies

## [0.5.12] — 2026-09-18

### Added

- Stream cards show the game next to the viewer count and uptime, dropping the segment for streams without one
- Optional mpv volume booster in Settings → Player (Off/130/150/200/300) that composes `--volume-max`/`--volume` and is honoured when a stream attaches

### Changed

- Caption controls move from `tauri-plugin-window-controls` to `tauri-plugin-decorum`, keeping the app-themed title bar and Windows 11 Snap Layouts; `withGlobalTauri` is enabled for its injected runtime

### Fixed

- Quitting closes the overlay webviews and waits for them before exiting, removing Chromium's `Failed to unregister class Chrome_WidgetWin_0` (error 1412) teardown error in debug builds
- React Doctor's effect-event rule satisfied in the update dialog after the React 19.3 bump

### Internal

- Project verifier under `.agents/skills/verify-rillmux/` with WebView-side native logging and drives for the volume booster and the card meta line

## [0.5.11] — 2026-09-04

### Changed

- Channel Points HUD placement reacts to native player-layout changes, serializes geometry work, and backs off to low-frequency polling while the player is idle
- Website-auth status is cached after the first credential lookup and uses bounded retry backoff after failures instead of repeatedly hitting the keyring/filesystem
- Refreshed frontend/Rust dependencies and pinned CodeQL/release actions while keeping the existing CI and release gates intact

### Fixed

- Stored Twitch sessions keep using the Twitch Client ID that issued their token across debug/release restarts, including legacy keyring rows that predate persisted client identity
- Twitch token refresh and other mutable auth entry points are serialized so concurrent session restore, Helix, and EventSub callers cannot race a one-time-use refresh token
- Legacy sessions recover their issuing Client ID before proactive refresh when possible, and a fallback-client rejection no longer destroys a still-recoverable shared keyring session
- Async Tauri listeners, poll-overlay bindings, and tray bootstrap now clean up correctly across rapid mount/unmount, partial registration failure, and StrictMode-style restart races
- EventSub connection attempts have a bounded connect timeout and retry instead of hanging indefinitely during a failed handshake
- Channel Points HUD sync no longer overlaps passes, and repeated movement/layout nudges still make forward placement progress without leaving stale geometry behind

## [0.5.10] — 2026-09-03

### Changed

- Dock dividers are a hairline at rest and thicken only while hovered, like the Windows splitter

### Fixed

- Closed or expired Channel Points polls no longer flash on first stream load
- The Channel Points HUD hides when that stream is minimized instead of staying on the desktop
- Closing one stream in a multistream layout retires leftover docked chat and retile the remaining streams
- The monitor-switch handle sits below the title bar so min/max/close stay clickable

## [0.5.9] — 2026-09-02

### Fixed

- `tauri:dev` no longer offers GitHub production updates (a debug build reports the workspace version, often 0.5.6, and could launch the 0.5.8 installer)
- Dismissing an update keeps that version quiet across restarts instead of asking again on every launch; a newer release can still appear

## [0.5.8] — 2026-09-01

### Changed

- Changelog, update, onboarding, and poll/prediction cards use native dialogs
- CI fails the `react-doctor` job on any finding so the frontend health score stays at 100

### Fixed

- Channel Points HUD and reward catalog stay above their mpv player after a dock or multistream layout raise, so the chip stays clickable
- Dock dividers stay stacked above streams and chat without covering Chatterino usercards or other programs
- Release workflow parses again: Authenticode secrets are gated inside the import step instead of `if: secrets.*`, so Actions shows **Release** instead of the workflow file path

## [0.5.7] — 2026-08-29

### Added

- Channel Points reward catalog shows Twitch's prompt/subtext when a reward is selected

### Changed

- Locked Channel Points predictions stay on the overlay for five seconds, then close
- mpv/stream window titles use `{streamer}-{stream_title}` instead of `rillmux-{streamer}`

### Fixed

- Raid follow prompt appears when the raid starts instead of only after the source stream has already ended

## [0.5.6] — 2026-08-26

### Fixed

- Moving a linked dock to another monitor no longer leaves the monitor picker/divider on the previous display or temporarily makes it unresponsive while mpv and Chatterino are being retiled
- Opening a stream after a Channel Points Prediction has already started now hydrates the current active or locked Prediction immediately, so the overlay appears without waiting for a new realtime Prediction event

## [0.5.5] — 2026-08-26

### Added

- Explicit **Independent**, **Seamless**, and **Multistream** stream-opening modes, so multiple standalone player windows can run at the same time without automatically joining the coordinated multistream layout
- Settings migration that preserves the behavior of existing `seamlessSwitch` configurations while moving stream-opening behavior to the explicit mode model

### Changed

- Independent streams no longer participate in multistream slot capacity, shared tiling, or linked-dock layout behavior merely because more than one stream is open
- Ordinary native layout refreshes only synchronize chat width when the persisted value actually differs, leaving normal player/Chatterino placement to the existing delayed latest-generation retile path

### Fixed

- Opening a second stream no longer re-enters the interactive chat-width setter and synchronously blocks the Rillmux UI while Chatterino is restarting; explicit chat-width changes also avoid a duplicate full native layout apply
- Channel Points HUDs keep their last valid player geometry and open reward catalogs across transient player-HWND lookup gaps during stream/layout transitions
- Adding or removing another running stream no longer tears down every existing Channel Points HUD as a side effect of the HUD synchronization effect restarting
- Existing Channel Points HUDs use a bounded grace period for temporary placement misses while their stream remains running, while genuine stream removal still closes only the corresponding HUD
- Temporary website-auth status lookup failures no longer get treated as logout and destroy otherwise healthy Channel Points HUDs

## [0.5.4] — 2026-08-26

### Added

- Scheduled cleanup for completed GitHub Actions histories whose local workflow files and live branch copies no longer exist, with ref revalidation before destructive cleanup
- Release-like CI contracts for frontend/Sentry bundle splitting and warning-free release-profile Rust builds

### Changed

- Browse, settings, multistream, auth, and supporting frontend code are split into route and stable vendor chunks instead of loading the former monolithic application bundle up front
- Sentry's React SDK is loaded only when telemetry is configured and enabled, keeping the SDK out of the normal initial frontend graph while preserving crash capture through a local error boundary
- Release CI treats Rust warnings as errors and verifies the release profile before packaging; stale NSIS/MSI JSON upload globs were removed while the updater manifest remains intact

### Fixed

- Successful Prediction votes now show an explicit confirmation with the selected stake and immediately disable further voting for that prediction
- Confirmed Prediction participation is synchronized between the host and overlay windows so delayed Twitch snapshots cannot re-enable controls and allow an accidental duplicate point spend
- Poll/prediction overlays now use a bounded ready/acknowledgement handshake and remain hidden until real state is available, preventing the blank gray startup window
- Prediction participation remains visible when a later Twitch snapshot temporarily omits the user's selected outcome or stake
- The poll/prediction dismiss action now says **Close** instead of **Hide**

## [0.5.3] — 2026-08-26

### Added

- Optional Channel Points HUD on each mpv window with live balance, drag/reset positioning, and the custom reward catalog/redemption flow
- Category-filtered Debug Mode diagnostics for stream/windows, watch credit, +50 claims, rewards, polls/predictions, and raids/EventSub in a bounded rotating `rillmux.log`
- Local crash files (panic text + Windows minidumps) under `%APPDATA%\Rillmux\crashes`, plus optional Sentry when enabled
- Current Channel Points private-GQL operation registry and compatibility fallbacks for balance, rewards, claims, polls, and predictions
- Path-aware CI and advanced CodeQL jobs so frontend/Rust scans only run when their relevant paths change

### Changed

- First-load splash uses the app icon, a larger wordmark, and a short fade into the shell
- Title bar is 38px tall, including website-auth / bonus-claims state and caption controls
- Website playback auth stays in Windows Credential Manager and is supplied to Streamlink through a randomized ephemeral launch config instead of persisting a managed token in `config.twitch`
- Docked Chatterino runs in an isolated Rillmux-owned profile and uses exact ownership/main-window detection so unrelated user Chatterino windows stay untouched
- Twitch private GraphQL operation names, hashes, fallbacks, and auth ownership are centralized instead of being scattered through the Channel Points runtime
- Update checks run shortly after startup and hourly while the app remains open
- The native streaming runtime was decomposed into focused shards while keeping its public module API unchanged
- Refreshed frontend, Rust, and GitHub Actions dependencies and kept RustSec/CodeQL gates in the release path

### Fixed

- Followed grid hides a final stream row unless the window is tall enough for the full card text instead of clipping it against pagination
- Debug `tauri:dev` no longer stacks leftover tray icons, can run next to an installed Rillmux, and X actually quits instead of leaving a hidden process
- Linked dock no longer freezes the Rillmux window while multistream grips retile mpv/Chatterino
- Regular dock dividers stay immediately above the dock group without becoming globally TOPMOST over unrelated applications
- Chatterino first-start no longer selects or leaves the blank white/black notebook over the real chat split; startup, restart, and current `Chatterino <version>` main-window selection are hardened
- Chatterino user cards, menus, settings, and unrelated windows are protected from dock duplicate cleanup
- Channel Points context uses current reward-capable query fallbacks again, restoring balance/reward data after Twitch query changes
- Passive Channel Points watch credit starts when a stream transitions to ready instead of remaining at zero presence targets
- +50 bonus claiming works again with the restored watch/presence lifecycle; successful claims are independently observable in Debug Mode
- Channel Points poll and prediction overlays recover when optional Hermes topic subscriptions are unavailable or rejected, with acknowledged subscriptions and a faster GQL safety-net refresh
- Channel Points HUD no longer flashes/jumps while opening the reward catalog and keeps dragged/reset positions clear of caption controls
- Channel Points HUD host logging reports meaningful found/lost transitions instead of repeating the same watchdog state several times per second
- Channel Points HUD ignores hidden or temporarily parked player HWNDs that do not intersect a real monitor, preventing the chip from following transient off-screen player coordinates while preserving legitimate negative multi-monitor coordinates
- Raid EventSub resyncs after settings hydration/toggles and has hardened reconnect URL, socket handoff, keepalive, and auth-session recovery
- Stored Twitch login and related Twitch HTTP entry points recover from transient offline/transport failures without requiring an app restart
- Deep links accept only the documented `stg://watch/<login>` / `stg://channel/<login>` forms and clean up late listener registration safely
- Release builds compile the configured Twitch client identity correctly, native Sentry follows persisted consent, and hard app exit tears down owned playback/chat processes
- Debug logs rotate at 10 MiB instead of growing without bound

### Security

- Split Tauri capabilities by main/raid/poll/points overlays and registered custom commands with the app manifest so privileged commands are not globally callable
- Reduced the dedicated bonus-claim Twitch TV session to the read-only `user_read` scope instead of unrelated account-write scopes
- Removed persistent Streamlink playback-token storage from the user config and tightened release identity, telemetry-consent, deep-link, and external-process boundaries
- Added automated Cargo/RustSec advisory coverage and hardened unsafe Windows version-info pointer validation

## [0.5.2] — 2026-08-22

### Fixed

- Stored Twitch login recovers after starting offline: validate retries when the network returns instead of staying on Login with Twitch until restart
- Prediction overlay uses MakePrediction's `prediction` field (not `predictionEvent`) and clears on completed, cancelled, or resolved events

## [0.5.1] — 2026-08-21

### Changed

- Title bar is 42px tall, with larger caption icons and website-auth / bonus-claims chips
- Default window height is 880px

### Fixed

- Minimize / maximize / close missing in release builds: production CSP dropped the overlay plugin's inline stylesheet while still hiding the HTML fallback
- Bonus claims chip opens a panel like website auth instead of disconnecting on the first click

## [0.5.0] — 2026-08-20

Covers browse, Channel Points, and the desktop shell since 0.4.1.

### Added

- Followed **list and grid** views, search (`Ctrl+K`), sort (viewers, uptime, name), hide mature, and pagination that fills the window
- **Pinned favourites** on Followed (pin from the stream menu)
- Stream **actions menu**: watch, pin, channel page, open on Twitch, copy URL
- Live thumbnails refresh every minute and cache-bust so WebView2 actually shows a new preview
- Channel Points presence on every ready Streamlink session, up to 8 streams
- Raid Follow/Stay prompt overlays mpv or Chatterino instead of the hidden app window
- Opt-in Channel Points **polls and predictions** over chat (live Hermes updates; vote or predict from the overlay)
- Settings split into sections: Interface, Streaming, Player, Chat, Notifications, Hotkeys, Channels, Other
- About **View changelog** (last five releases) plus a setup check for Streamlink, mpv, and Chatterino
- Category viewer counts; search category box art at 285×380 instead of Helix’s tiny 52×72 thumbs
- Device Code on login is copyable
- Player install help (winget / Scoop / download) for mpv, VLC, MPC-HC, and PotPlayer
- Frameless window with Windows 11 caption buttons (HTML controls if the overlay is unavailable)
- Short ledes under page titles on browse pages

### Changed

- Browse **Games** is now **Categories**
- Minimum window size is 1024×700
- Settings no longer shows a Streamlink executable picker under Streaming
- Bonus claims sit left of Website auth
- Language filter hides locale codes and makes Clear easier to see
- Followed, go-live notifications, and Multistream share one Helix followed-streams query (100 per page, refreshed every minute)
- Poll/prediction UI follows Hermes; GraphQL is a 60s fallback on the host window only
- Viewer presence updates from session events (30s status fallback); Channel Points balance refresh is throttled to 15s
- Idle watching uses less CPU: dock/session watchdogs sleep when the layout is stable, Watching no longer polls the session list every 4s, HLS playlist lines are ignored after playback starts, and stopping a stream no longer blocks other sessions while the process exits
- Poll overlay only repositions when chat actually moved

### Fixed

- Closing the last stream also tears down leftover dock grips and monitor-number overlays
- Multistream rows can be dragged to reorder
- About/setup checks no longer flash a console window
- Raid prompt stays visible after the source stream ends

## [0.4.1] — 2026-08-14

### Changed

- Update prompt is now a modal window: it shows the release notes (changelog) for the new version with **Download & install** / **Cancel**, and closes when you click outside it (Esc works too)

### Fixed

- Change-monitor handle no longer covers a stream tile's close control at the divider between streams and Chatterino in multistream layouts

## [0.4.0] — 2026-08-09

### Added

- **Twitch Website authentication** for authenticated playback (separate from Device Code Helix login)
- **Channel Points (experimental)**: optional viewer presence while watching; balance display; auto-claim watch/bonus rewards when Website auth is configured
- **Channel Points claim auth**: separate Twitch TV login used only for bonus claims when Website session cannot claim
- **Channel Points diagnostics** in the auth bar (Hermes presence, Spade telemetry, protocol status)
- **Multistream vertical layouts** (`1x2`, `1x3`, `1x4`, `8x1`) and drag-and-drop slot ordering fix
- Dependabot configuration for npm and Cargo

### Fixed

- Viewer presence sync after settings hydration and Twitch login
- 20-second Channel Points heartbeat cadence
- Spade telemetry headers and isolated transport (stale connection recovery)
- Authenticated Hermes WebSocket presence for Channel Points
- Pre-push CI hook works from GitHub Desktop (minimal PATH / Node discovery)
- Various Channel Points watch contract and Web-player alignment fixes

### Changed

- Settings schema adds `streaming.channelPoints` (default off, experimental)
- README release section version reference to 0.4.0

## [0.3.1] — 2026-08-01

### Fixed

- **Grey dock grips usable again**: temporarily TOPMOST while the dock or app is focused (re-asserted so mpv/Chatterino cannot bury them), and demoted only when another program is clearly foreground. A failed window title scan no longer drops the bars under the stream.

## [0.3.0] — 2026-08-01

### Added

- **Follow raids**: EventSub WebSocket watches for outgoing `channel.raid` on streams you’re watching; a 15s banner (Follow now / Stay) then switches that slot’s stream and chat to the raid target. Multistream: only the raiding slot moves. Toggle under Settings → Streaming (`followRaids`, default on).
- **Browse language filter**: multi-select broadcast languages on Top streams and category pages (Helix `language` params). Empty selection = all languages. Persisted as `streaming.streamLanguages`.
- **Teams search**: Browse → Teams looks up a Twitch team by name and opens the team page (live members + watch). Channel → team links unchanged.
- **Per-channel notification mute**: global “notify when followed go live” remains; mute individual channels from the channel page or Settings → Notifications (`mutedFollowed`).

### Notes

- Settings schema advanced through **12 → 14** (follow raids, stream languages, muted followed). Older settings migrate with safe defaults.

## [0.2.1] — 2026-08-01

### Added

- About page shows the running app **version** (Tauri `getVersion()` / package version in browser)

### Fixed

- **No audio / mpv speaker “!”**: JSON IPC was sending `mute: "no"` (truthy string → mute on); mute is now a real boolean, with `--mute=no` on the CLI
- **Linked dock minimize sync**: minimizing mpv (or Chatterino) also minimizes the grey grips and the rest of the group, and restore brings everyone back
- Dock window finder still resolves **minimized** mpv/Chatterino windows (iconic rects used to drop them from the group)
- Grey dock borders are **no longer always-on-top** over unrelated apps; they only raise while the dock group is focused (monitor-number overlays still go topmost briefly)

## [0.2.0] — 2026-07-31

### Added

- **Linked dock** (Windows): thin always-on-top grips to resize chat|video and multistream tiles live; center ◀ ▶ handle (or Ctrl+Shift+M) opens Windows-style monitor numbers to pick a display
- Multistream layouts **2+1** and **8×1**, plus **large-pane position** (left / right / top / bottom) for 2+1 and 3+1
- Per-stream **Mute / Unmute** via mpv IPC on the Watching list
- When a stream goes offline: branded loading art and OSD **“The streamer {channel} went offline”**, then the player closes after 5 seconds (manual Stop still closes immediately)
- **Refresh** button on Followed, Top streams, Top games, and Streams in this category

### Changed

- External chat target is **[Chatterino7](https://github.com/SevenTV/chatterino7)**: doctor/setup links, install commands, and docs recommend it for 7TV name paints, personal emotes, animated avatars, and 4× 7TV/FFZ images. Stock Chatterino 2 still works if installed
- Seamless off turns linked dock on (and the reverse); chat width is configurable when the dock reserves space for Chatterino7
- Docked mpv uses `--keep-open=yes` so the offline goodbye screen can show before quit

### Fixed

- Multistream tile grey bars move with the streams while resizing (no longer lag until mouse-up)
- Monitor move no longer relies on buggy drag-to-cycle; click the handle and pick a numbered screen
- Chatterino usercards are less likely to sit under the seam grips (temporary seam suppress while popups are focused)

## [0.1.1] — 2026-07-30

### Added

- Startup update check: a banner appears when a new release is available, with download progress; the NSIS installer opens (`basicUi`) and the app relaunches into the new version

### Fixed

- `streamlink:fetch` works on Node 22 + Windows (pipeline hang, bsdtar path parsing)
- Updater manifest uses GitHub's sanitized asset names (spaces → dots) so the download URL no longer 404s

## [0.1.0] — 2026-07-30

First public preview of the Windows rewrite (Tauri 2 + React + TypeScript). The classic NW.js + Ember app was removed; this release replaces it.

### Added

- Desktop shell with tray, single-instance, and `stg://` deep links
- Twitch Device Code login with OS keyring token storage
- Browse: followed streams, top streams, games, search, channel, teams
- Streamlink launch path (bundled / system / custom) with mpv-oriented defaults
- Watching sessions, Streamlink status text, and seamless dual-process channel switch
- **Fast stream start**: pre-launched idle mpv (window in ~0.4 s) attached to Streamlink's loopback HTTP server via IPC; player windows open already snapped to their dock tile
- **Branded loading screen** in the player window with phase-accurate OSD status (resolving, pre-roll ads, errors) instead of mpv's "Drop files" idle screen
- **Multistream page** (sidebar): channel search with followed channels ranked first, quick-add from live followed channels, layout picker with capacity indicator, drag & drop slot ordering, per-slot chat selection; all chats open as Chatterino tabs
- Embedded chat by default; Chatterino / browser options in settings
- Settings schema with import/export, hotkeys, per-channel overrides, notifications
- Boot splash to hide the WebView white flash while the UI loads
- First-run setup wizard (Streamlink → player → optional login) and install help when tools are missing
- Sentry wiring (opt-out) and GitHub Actions release pipeline (NSIS + MSI + updater signatures)
- Auto-generated GitHub release notes on `v*` tags (this file is the curated narrative)

### Changed

- Low latency and ad filtering are **opt-in** (defaults off)
- Default mpv args follow upstream wiki Recommendations (verified against current mpv manual): borderless, maximized, loop for Enter-reload, cache + `demuxer-max-back-bytes=1800M`
- mpv install link uses `https://mpv.io/installation/`
- Player settings: plain-language preset summary, **Reset to recommended**, and toggles for wiki mpv flags; clearer Windows install help (winget / Scoop / portable `.7z`)
- Multistream layout selection moved from Settings to the Multistream page

### Security

- Helix API proxied through Rust — the OAuth token never exists in webview JS
- Bundled Streamlink verified, deep links hardened, iframe sandbox + CSP
- Opt-in scrubbed crash reports, React error boundary, CI gates
- react-router-dom v7 → react-router v8.3.0 (GHSA-qwww-vcr4-c8h2)

### Fixed

- Retry player window retiling until every window is placed
- Partially filled layout presets shrink to the running channel count
- Chatterino closes within a second of stream end (process-handle wait + Streamlink EOF prune) instead of up to 40 s
- App window restores when the last stream ends (minimizeOnWatch)
- Stream lifecycle, dock args, device-flow polling, updater manifest

### Notes

- Windows only for this rewrite
- Chatty is intentionally not supported
- Unsigned installers may show a SmartScreen “Unknown publisher” warning until Authenticode is configured

[Unreleased]: https://github.com/Wibias/Rillmux/compare/v0.5.11...HEAD
[0.5.11]: https://github.com/Wibias/Rillmux/compare/v0.5.10...v0.5.11
[0.5.10]: https://github.com/Wibias/Rillmux/compare/v0.5.9...v0.5.10
[0.5.9]: https://github.com/Wibias/Rillmux/compare/v0.5.8...v0.5.9
[0.5.8]: https://github.com/Wibias/Rillmux/compare/v0.5.7...v0.5.8
[0.5.7]: https://github.com/Wibias/Rillmux/compare/v0.5.6...v0.5.7
[0.5.6]: https://github.com/Wibias/Rillmux/compare/v0.5.5...v0.5.6
[0.5.5]: https://github.com/Wibias/Rillmux/compare/v0.5.4...v0.5.5
[0.5.4]: https://github.com/Wibias/Rillmux/compare/v0.5.3...v0.5.4
[0.5.3]: https://github.com/Wibias/Rillmux/compare/v0.5.2...v0.5.3
[0.5.2]: https://github.com/Wibias/Rillmux/releases/tag/v0.5.2
[0.5.1]: https://github.com/Wibias/Rillmux/releases/tag/v0.5.1
[0.5.0]: https://github.com/Wibias/Rillmux/releases/tag/v0.5.0
[0.4.1]: https://github.com/Wibias/streamlink-twitch-gui/releases/tag/v0.4.1
[0.4.0]: https://github.com/Wibias/streamlink-twitch-gui/releases/tag/v0.4.0
[0.3.1]: https://github.com/Wibias/streamlink-twitch-gui/releases/tag/v0.3.1
[0.3.0]: https://github.com/Wibias/streamlink-twitch-gui/releases/tag/v0.3.0
[0.2.1]: https://github.com/Wibias/streamlink-twitch-gui/releases/tag/v0.2.1
[0.2.0]: https://github.com/Wibias/streamlink-twitch-gui/releases/tag/v0.2.0
[0.1.1]: https://github.com/Wibias/streamlink-twitch-gui/releases/tag/v0.1.1
[0.1.0]: https://github.com/Wibias/streamlink-twitch-gui/releases/tag/v0.1.0
