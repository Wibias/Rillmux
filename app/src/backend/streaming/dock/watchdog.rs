// Dock visibility watchdog that keeps grips and chat in place.

#[cfg(windows)]
fn restore_independent_chat(hwnd: *mut core::ffi::c_void) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ShowWindow(hwnd: *mut core::ffi::c_void, cmd: i32) -> i32;
    }
    const SW_RESTORE: i32 = 9;
    unsafe {
        ShowWindow(hwnd, SW_RESTORE);
    }
}

pub(crate) fn watchdog_should_restack_grips(
    anchor: Option<isize>,
    last_anchor: Option<isize>,
    transition: bool,
) -> bool {
    match anchor {
        Some(a) if a != 0 => transition || last_anchor != Some(a),
        _ => false,
    }
}

pub(crate) fn watchdog_should_rescan_members(
    cached_len: usize,
    expected_len: usize,
    elapsed_ms: u64,
    rescan_interval_ms: u64,
) -> bool {
    cached_len < expected_len || elapsed_ms >= rescan_interval_ms
}

#[cfg(windows)]
fn hwnd_matches_pid(hwnd: *mut core::ffi::c_void, expected_pid: u32) -> bool {
    if !is_hwnd_alive(hwnd) || expected_pid == 0 {
        return false;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetWindowThreadProcessId(hwnd: *mut core::ffi::c_void, pid: *mut u32) -> u32;
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    pid == expected_pid
}

#[cfg(windows)]
fn start_dock_visibility_watchdog() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    thread::spawn(|| {
        let mut group_minimized = false;
        let mut seam_suppressed = false;
        let mut mover_hidden = false;
        let mut previous_visible = Vec::<String>::new();
        let mut paired_chats = std::collections::HashMap::<String, isize>::new();
        let mut cached: Vec<*mut core::ffi::c_void> = Vec::new();
        let mut cached_chat_hwnd: Option<(u32, *mut core::ffi::c_void)> = None;
        let mut last_restacked_anchor: Option<isize> = None;
        let mut last_member_scan: Option<Instant> = None;
        let mut last_dock_channels = Vec::<String>::new();
        let mut last_hwnd_count = 0usize;
        let mut last_focus: Option<DockFocusKind> = None;
        let mut last_popup = false;
        let mut sleep_ms = 100u64;
        loop {
            thread::sleep(Duration::from_millis(sleep_ms));
            let cfg = crate::dock::snapshot();
            let mover_only = !cfg.linked && !cfg.reserve_chat && !cfg.channels.is_empty();
            if mover_hidden && !mover_only {
                crate::dock::show_grips();
                mover_hidden = false;
            }
            if cfg.layout == "independent" && !cfg.channels.is_empty() {
                if group_minimized {
                    group_minimized = false;
                    DOCK_GROUP_MINIMIZED.store(false, Ordering::SeqCst);
                    crate::dock::show_grips();
                }
                cached.clear();
                let mut visible = Vec::new();
                let mut members = Vec::new();
                paired_chats.retain(|channel, _| cfg.channels.contains(channel));
                for channel in &cfg.channels {
                    let player = find_player_window(channel).filter(|&h| is_hwnd_restored(h));
                    let chat = independent_chat_hwnd(channel);
                    if let Some(player) = player {
                        visible.push(channel.clone());
                        members.push(player);
                        if let Some(chat) = chat {
                            if paired_chats.remove(channel) == Some(chat as isize)
                                && is_hwnd_iconic(chat)
                            {
                                restore_independent_chat(chat);
                            }
                            if is_hwnd_restored(chat) {
                                members.push(chat);
                            }
                        }
                    } else if let Some(chat) = chat.filter(|&h| is_hwnd_restored(h)) {
                        if previous_visible.contains(channel) {
                            minimize_dock_group(&[chat]);
                            paired_chats.insert(channel.clone(), chat as isize);
                        }
                    }
                }
                if visible
                    .iter()
                    .any(|channel| !previous_visible.contains(channel))
                {
                    place_independent_windows(crate::dock::newly_visible_splits(
                        crate::dock::independent_window_splits(),
                        &previous_visible,
                        &visible,
                    ));
                }
                let changed = crate::dock::sync_independent_visibility(&visible);
                previous_visible = visible;
                if changed {
                    if let Some(app) = DOCK_APP.get() {
                        restack_all_points_huds(app);
                    }
                }
                let anchor = topmost_dock_member(&members);
                let anchor_id = anchor.map(|h| h as isize);
                if watchdog_should_restack_grips(anchor_id, last_restacked_anchor, changed) {
                    if let Some(anchor) = anchor {
                        crate::dock::restack_grips_above(anchor as isize);
                        last_restacked_anchor = Some(anchor as isize);
                    }
                } else if anchor.is_none() {
                    last_restacked_anchor = None;
                }
                sleep_ms = dock_watchdog_interval_ms(true, changed);
                continue;
            }
            previous_visible.clear();
            paired_chats.clear();
            let dock_active = !cfg.channels.is_empty() && (cfg.linked || cfg.reserve_chat);
            if !dock_active {
                if group_minimized {
                    group_minimized = false;
                    DOCK_GROUP_MINIMIZED.store(false, Ordering::SeqCst);
                    crate::dock::show_grips();
                }
                cached.clear();
                last_hwnd_count = 0;
                last_focus = None;
                last_popup = false;
                // Keep the monitor picker available without linking minimize/restore.
                if mover_only {
                    let mut players = dock_member_hwnds(&cfg.channels, false);
                    players.retain(|&hwnd| !is_hwnd_iconic(hwnd));
                    let anchor = topmost_dock_member(&players);
                    let visibility_changed = anchor.is_none() != mover_hidden;
                    if visibility_changed {
                        mover_hidden = anchor.is_none();
                        last_restacked_anchor = None;
                        if mover_hidden {
                            crate::dock::hide_grips();
                        } else {
                            crate::dock::show_grips();
                        }
                    }
                    let anchor_id = anchor.map(|h| h as isize);
                    if watchdog_should_restack_grips(
                        anchor_id,
                        last_restacked_anchor,
                        visibility_changed,
                    ) {
                        if let Some(a) = anchor_id {
                            crate::dock::restack_grips_above(a);
                            last_restacked_anchor = Some(a);
                        }
                    }
                } else {
                    last_restacked_anchor = None;
                }
                sleep_ms = dock_watchdog_interval_ms(mover_only, false);
                continue;
            }
            cached.retain(|&h| is_hwnd_alive(h));
            let expected_members = cfg.channels.len().min(8) + usize::from(cfg.reserve_chat);
            let channels_changed = cfg.channels != last_dock_channels;
            let elapsed_ms = last_member_scan
                .map(|t| t.elapsed().as_millis() as u64)
                .unwrap_or(u64::MAX);
            let found = if channels_changed
                || watchdog_should_rescan_members(cached.len(), expected_members, elapsed_ms, 2_000)
            {
                last_dock_channels = cfg.channels.clone();
                last_member_scan = Some(Instant::now());
                dock_member_hwnds(&cfg.channels, cfg.reserve_chat)
            } else {
                Vec::new()
            };
            for &h in &found {
                if !h.is_null() && !cached.contains(&h) {
                    cached.push(h);
                }
            }
            // Prefer the union so an iconic mpv still participates.
            let hwnds: Vec<_> = if cached.is_empty() {
                found
            } else {
                cached.clone()
            };
            if hwnds.is_empty() {
                sleep_ms = dock_watchdog_interval_ms(true, true);
                continue;
            }
            let any_iconic = hwnds.iter().any(|&h| is_hwnd_iconic(h));
            let any_zoomed = hwnds.iter().any(|&h| is_hwnd_zoomed(h));
            let any_restored = hwnds.iter().any(|&h| is_hwnd_restored(h));
            let focus = if cfg.linked {
                Some(dock_focus_kind(&hwnds))
            } else {
                None
            };
            let has_popup = cfg.linked && cfg.reserve_chat && chatterino_has_overlay_popup();
            let needs_fast = dock_watchdog_needs_fast_tick(
                group_minimized,
                any_iconic,
                any_zoomed,
                focus != last_focus,
                has_popup != last_popup,
                hwnds.len() != last_hwnd_count,
            );
            last_focus = focus;
            last_popup = has_popup;
            last_hwnd_count = hwnds.len();
            sleep_ms = dock_watchdog_interval_ms(true, needs_fast);

            if !group_minimized && any_iconic {
                DOCK_GROUP_MINIMIZED.store(true, Ordering::SeqCst);
                last_restacked_anchor = None;
                crate::dock::hide_grips();
                minimize_dock_group(&hwnds);
                if let Some(app) = DOCK_APP.get() {
                    restack_all_points_huds(app);
                }
                group_minimized = true;
                sleep_ms = dock_watchdog_interval_ms(true, true);
                continue;
            }
            if group_minimized {
                if any_restored {
                    DOCK_GROUP_MINIMIZED.store(false, Ordering::SeqCst);
                    last_restacked_anchor = None;
                    restore_dock_group(&cfg.channels, cfg.reserve_chat, &cfg.layout);
                    // Clears grip-minimized latch; Sync no-ops grips when unlinked.
                    crate::dock::show_grips();
                    group_minimized = false;
                    seam_suppressed = false;
                    // Refresh cache from live finds after restore/retile.
                    cached = dock_member_hwnds(&cfg.channels, cfg.reserve_chat);
                    sleep_ms = dock_watchdog_interval_ms(true, true);
                    continue;
                }
                // Chatterino (or a new mpv) may appear after the group was
                // minimized — keep every member iconic.
                let stragglers: Vec<_> = hwnds
                    .iter()
                    .copied()
                    .filter(|&h| is_hwnd_alive(h) && !is_hwnd_iconic(h))
                    .collect();
                if !stragglers.is_empty() {
                    minimize_dock_group(&stragglers);
                    sleep_ms = dock_watchdog_interval_ms(true, true);
                }
                continue;
            }
            // Solo maximize breaks the dock — snap everyone back to tiles.
            if any_zoomed {
                restore_dock_group(&cfg.channels, cfg.reserve_chat, &cfg.layout);
                if cfg.linked {
                    crate::dock::show_grips();
                }
            }

            if cfg.linked {
                let anchor = topmost_dock_member(&hwnds);
                let anchor_id = anchor.map(|h| h as isize);
                if watchdog_should_restack_grips(anchor_id, last_restacked_anchor, needs_fast) {
                    if let Some(anchor) = anchor {
                        crate::dock::restack_grips_above(anchor as isize);
                        last_restacked_anchor = Some(anchor as isize);
                    }
                } else if anchor.is_none() {
                    last_restacked_anchor = None;
                }
                if matches!(
                    focus.unwrap_or(DockFocusKind::Unknown),
                    DockFocusKind::DockOrApp | DockFocusKind::Unknown
                ) {
                    raise_poll_overlay();
                }
            } else {
                last_restacked_anchor = None;
            }

            // Chatterino usercards/menus sit above the main chat window; seam
            // grips used to slice through them. Hide seam grips while a
            // secondary Chatterino window is visible.
            if cfg.linked && cfg.reserve_chat {
                if has_popup && !seam_suppressed {
                    crate::dock::suppress_seam_grips();
                    seam_suppressed = true;
                } else if !has_popup && seam_suppressed {
                    crate::dock::restore_seam_grips();
                    seam_suppressed = false;
                }
            } else if seam_suppressed {
                crate::dock::restore_seam_grips();
                seam_suppressed = false;
            }

            if cfg.reserve_chat {
                let pid = owned_chatterino_pid()
                    .lock()
                    .ok()
                    .and_then(|g| *g)
                    .filter(|p| pid_is_alive(*p))
                    .or_else(find_rillmux_dock_chatterino_pid)
                    .unwrap_or(0);
                if pid != 0 && pid_is_alive(pid) {
                    if let Ok(mut g) = owned_chatterino_pid().lock() {
                        *g = Some(pid);
                    }
                    if let Some(target) = overlay_rect_from_reserved_chat() {
                        let hwnd = match cached_chat_hwnd {
                            Some((cpid, ch)) if cpid == pid && hwnd_matches_pid(ch, pid) => {
                                Some(ch)
                            }
                            _ => {
                                let found_chat = find_main_window_for_pid(pid);
                                cached_chat_hwnd = found_chat.map(|ch| (pid, ch));
                                found_chat
                            }
                        };
                        let visible = hwnd.and_then(dwm_visible_overlay_rect);
                        if chatterino_watchdog_should_place(
                            hwnd.is_some(),
                            true,
                            visible,
                            target,
                            chatterino_place_slop_px(),
                        ) {
                            place_chatterino_window_right(pid);
                        }
                    }
                } else {
                    let last_set = last_chatterino_channels()
                        .lock()
                        .ok()
                        .is_some_and(|g| !g.is_empty());
                    let elapsed = last_chatterino_watchdog_relaunch()
                        .lock()
                        .ok()
                        .and_then(|g| *g)
                        .map(|t| t.elapsed().as_millis() as u64)
                        .unwrap_or(u64::MAX);
                    if chatterino_watchdog_should_relaunch(false, true, last_set, elapsed, 2_000) {
                        if let Ok(_launch) = chatterino_launch_lock().try_lock() {
                            // A launch may have finished since the look above.
                            let launched = owned_chatterino_pid()
                                .lock()
                                .ok()
                                .and_then(|g| *g)
                                .is_some_and(pid_is_alive);
                            if launched {
                                continue;
                            }
                            if let Ok(mut g) = last_chatterino_watchdog_relaunch().lock() {
                                *g = Some(Instant::now());
                            }
                            let list = last_chatterino_channels()
                                .lock()
                                .ok()
                                .map(|g| g.clone())
                                .unwrap_or_default();
                            if !list.is_empty() {
                                if let Some(path) = cached_chatterino_path() {
                                    crate::diagnostics::log_line("[chatterino] watchdog relaunch");
                                    if let Err(err) =
                                        launch_chatterino_with_path(&path, &list, true, true)
                                    {
                                        crate::diagnostics::log_line(&format!(
                                            "[chatterino] watchdog relaunch failed: {err}"
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    });
}

#[cfg(not(windows))]
fn start_dock_visibility_watchdog() {}
