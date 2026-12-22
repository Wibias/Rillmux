// The rewind buffer on the disk. mpv only ever appends to its cache file, so
// the part that is too old to rewind to is handed back to Windows here, while
// mpv goes on writing at the other end.

#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;

const REWIND_POLL: Duration = Duration::from_secs(2);
/// Seconds of video kept before the oldest point mpv can still seek to.
const REWIND_MARGIN_SECS: f64 = 1.0;
/// Unanswered or useless polls in a row before the disk is given up.
const REWIND_PATIENCE: u32 = 5;
/// What a player without its file keeps in memory: ahead, and behind.
const REWIND_FALLBACK_LIMITS: (u64, u64) = (150 << 20, 60 << 20);

/// mpv evens out steps back in time up to this size itself.
const REWIND_JUMP_SECS: f64 = 10.0;
/// The end of the cache moves by less than this without new video, when mpv
/// takes it from the sound instead of the picture.
const REWIND_STALL_SECS: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct CacheState {
    /// Size of the cache file, with what was handed back.
    file: u64,
    /// Memory of the packet index, and the part of it ahead of playback.
    index: u64,
    ahead: u64,
    /// Oldest second still needed, and the newest one in the cache.
    start: f64,
    end: f64,
}

impl CacheState {
    /// `None` while nothing plays, an error if mpv plays without its file.
    fn read(state: &serde_json::Value) -> Option<Result<Self, ()>> {
        let starts = state["seekable-ranges"].as_array()?.iter();
        let start = starts
            .filter_map(|range| range["start"].as_f64())
            .reduce(f64::min)?;
        let end = state["cache-end"].as_f64()?;
        let Some(file) = state["file-cache-bytes"].as_u64() else {
            return Some(Err(()));
        };
        Some(Ok(Self {
            file,
            index: state["total-bytes"].as_u64()?,
            ahead: state["fw-bytes"].as_u64().unwrap_or(0),
            // After a long pause the next picture is older than the first
            // point mpv can seek to.
            start: state["reader-pts"]
                .as_f64()
                .map_or(start, |at| at.min(start)),
            end,
        }))
    }
}

/// Decides what may go so that a stream stays within its share of the disk.
#[derive(Debug)]
struct RollingFile {
    limit: u64,
    /// Newest second so far and the size of the file at that moment.
    marks: std::collections::VecDeque<(f64, u64)>,
    /// When the file last grew.
    newest: Option<(f64, u64)>,
    /// Everything before this offset was handed back.
    freed: u64,
    limited: bool,
}

#[derive(Debug, PartialEq)]
enum RollingStep {
    Keep {
        /// Hand back the file up to here.
        free_to: Option<u64>,
        /// New limits of the packet index: in all, and behind playback. mpv
        /// counts only the index of a file cache, never the file.
        index_limits: Option<(u64, u64)>,
    },
    /// New video did not reach the file, as on a full disk.
    Stalled,
    /// The clock went back, so time no longer tells old video from new.
    Jumped,
}

/// The most memory the packet index may take for a file of this size. At
/// 3 Mbit/s it is a twentieth of the video, at 8 Mbit/s a sixtieth.
fn most_index_bytes(limit: u64) -> u64 {
    limit / 16
}

impl RollingFile {
    fn new(limit: u64) -> Self {
        Self {
            limit,
            marks: std::collections::VecDeque::new(),
            newest: None,
            freed: 0,
            limited: false,
        }
    }

    fn on_disk(&self, now: &CacheState) -> u64 {
        now.file.saturating_sub(self.freed)
    }

    fn step(&mut self, now: &CacheState) -> RollingStep {
        let mut end = now.end;
        if let Some((newest, file)) = self.newest {
            if now.end < newest - REWIND_JUMP_SECS {
                return RollingStep::Jumped;
            }
            if now.end > newest + REWIND_STALL_SECS && now.file == file {
                return RollingStep::Stalled;
            }
            end = end.max(newest);
        }
        if self.newest.is_none_or(|(_, file)| file != now.file) {
            self.newest = Some((end, now.file));
        }
        self.marks.push_back((end, now.file));
        let mut free_to = None;
        let oldest = now.start - REWIND_MARGIN_SECS;
        while self.marks.front().is_some_and(|(end, _)| *end <= oldest) {
            free_to = self.marks.pop_front().map(|(_, offset)| offset);
        }
        let kept = self.on_disk(now);
        let target = self.limit as f64 * crate::settings::DiskLimit::FILLED;
        self.limited |= kept as f64 > target;
        let index_limits = (self.limited && kept > 0).then(|| {
            let all = (now.index as f64 * target / kept as f64) as u64;
            let all = all.min(most_index_bytes(self.limit));
            (all, all.saturating_sub(now.ahead))
        });
        RollingStep::Keep {
            free_to,
            index_limits,
        }
    }
}

#[cfg(windows)]
fn mpv_set(pipe: &str, property: &str, value: impl Into<serde_json::Value>) -> bool {
    let command = vec!["set_property".into(), property.into(), value.into()];
    mpv_ipc_json(pipe, command, Duration::from_millis(800)).is_ok()
}

#[cfg(windows)]
fn device_control(file: &fs::File, code: u32, input: &[i64]) -> std::io::Result<()> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn DeviceIoControl(
            device: *mut core::ffi::c_void,
            code: u32,
            input: *const core::ffi::c_void,
            input_size: u32,
            output: *mut core::ffi::c_void,
            output_size: u32,
            returned: *mut u32,
            overlapped: *mut core::ffi::c_void,
        ) -> i32;
    }
    let mut returned = 0;
    // SAFETY: `file` is open, and `input` outlives this synchronous call.
    let ok = unsafe {
        DeviceIoControl(
            file.as_raw_handle().cast(),
            code,
            input.as_ptr().cast(),
            std::mem::size_of_val(input) as u32,
            std::ptr::null_mut(),
            0,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// Opens mpv's cache file beside mpv and lets parts of it be handed back.
#[cfg(windows)]
fn open_sparse(path: &Path) -> std::io::Result<fs::File> {
    const GENERIC_READ_WRITE_DELETE: u32 = 0xC001_0000;
    const SHARE_ALL: u32 = 7;
    const DELETE_ON_CLOSE: u32 = 0x0400_0000;
    const FSCTL_SET_SPARSE: u32 = 0x0009_00C4;
    let file = OpenOptions::new()
        .access_mode(GENERIC_READ_WRITE_DELETE)
        .share_mode(SHARE_ALL)
        // mpv leaves the file behind when it is killed.
        .custom_flags(DELETE_ON_CLOSE)
        .open(path)?;
    device_control(&file, FSCTL_SET_SPARSE, &[])?;
    Ok(file)
}

#[cfg(windows)]
fn hand_back(file: &fs::File, to: u64) -> std::io::Result<()> {
    const FSCTL_SET_ZERO_DATA: u32 = 0x0009_80C8;
    device_control(file, FSCTL_SET_ZERO_DATA, &[0, to as i64])
}

#[cfg(windows)]
fn player_is_gone(pipe: &str) -> bool {
    let opened = OpenOptions::new().read(true).write(true).open(pipe);
    opened.is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
}

/// The file mpv writes now. Reloading a stream starts a new one.
#[cfg(windows)]
fn newest_file(folder: &Path) -> Option<PathBuf> {
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .max_by_key(|entry| entry.metadata().and_then(|about| about.created()).ok())
        .map(|entry| entry.path())
}

fn rewind_root() -> PathBuf {
    std::env::temp_dir().join("rillmux-rewind")
}

/// Deletes what a power cut or a crash left behind. A file that a player of
/// another Rillmux still writes cannot be opened alone, so it stays.
#[cfg(windows)]
fn clean_disk_rewind(root: &Path) {
    // A link to another folder is no directory here, so nothing in it goes.
    if !fs::symlink_metadata(root).is_ok_and(|about| about.is_dir()) {
        return;
    }
    let entries = |folder: &Path| fs::read_dir(folder).into_iter().flatten().flatten();
    for folder in entries(root) {
        if !folder.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        for file in entries(&folder.path()) {
            let name = file.file_name();
            let ours = name.to_string_lossy().starts_with("mpv-cache-");
            let mut alone = OpenOptions::new();
            alone.write(true).share_mode(0);
            if ours && alone.open(file.path()).is_ok() {
                let _ = fs::remove_file(file.path());
            }
        }
        let _ = fs::remove_dir(folder.path());
    }
}

#[cfg(windows)]
fn set_index_limits(pipe: &str, (all, behind): (u64, u64)) -> bool {
    mpv_set(pipe, "demuxer-max-bytes", all) && mpv_set(pipe, "demuxer-max-back-bytes", behind)
}

/// Moves the rewind buffer of an idle player to the disk. If anything fails,
/// the player stays with the small buffer in memory it was started with.
#[cfg(windows)]
fn start_disk_rewind(pipe: &str, limit: u64) {
    let folder = rewind_root().join(Uuid::new_v4().simple().to_string());
    let ready = fs::create_dir_all(&folder).is_ok()
        && mpv_set(pipe, "demuxer-cache-dir", folder.to_string_lossy())
        // Else the file has no name to open it by.
        && mpv_set(pipe, "demuxer-cache-unlink-files", "whendone")
        // A channel's own arguments may lack these two.
        && mpv_set(pipe, "cache", "yes")
        && mpv_set(pipe, "demuxer-donate-buffer", false)
        && mpv_set(pipe, "cache-on-disk", true)
        && set_index_limits(pipe, start_limits(limit));
    if !ready {
        stop_disk_rewind(pipe, "mpv refused");
        let _ = fs::remove_dir(&folder);
        return;
    }
    let pipe = pipe.to_owned();
    thread::spawn(move || {
        roll_disk_rewind(&pipe, &folder, limit);
        let _ = fs::remove_dir(&folder);
    });
}

#[cfg(windows)]
fn start_limits(limit: u64) -> (u64, u64) {
    let index = most_index_bytes(limit);
    (index.max(REWIND_FALLBACK_LIMITS.0), index)
}

/// Back to the memory; what is in the file goes when the stream ends.
#[cfg(windows)]
fn stop_disk_rewind(pipe: &str, why: &str) {
    crate::diagnostics::log_line(&format!("[rewind] back to memory: {why}"));
    mpv_set(pipe, "cache-on-disk", false);
    set_index_limits(pipe, REWIND_FALLBACK_LIMITS);
}

/// Keeps the file within its limit until the player is gone.
#[cfg(windows)]
fn roll_disk_rewind(pipe: &str, folder: &Path, limit: u64) {
    let mut open: Option<(PathBuf, fs::File)> = None;
    let mut rolling = RollingFile::new(limit);
    let (mut unwritten, mut unfreed) = (0, 0);
    let why = loop {
        thread::sleep(REWIND_POLL);
        let path = newest_file(folder);
        let Some(state) = mpv_get_property(pipe, "demuxer-cache-state") else {
            if player_is_gone(pipe) {
                return;
            }
            continue;
        };
        if newest_file(folder) != path {
            continue;
        }
        let Some(now) = CacheState::read(&state) else {
            continue;
        };
        if let Some(path) = path {
            if open.as_ref().is_none_or(|(known, _)| *known != path) {
                rolling = RollingFile::new(limit);
                set_index_limits(pipe, start_limits(limit));
                open = open_sparse(&path).ok().map(|file| (path, file));
            }
        }
        let step = match (&now, &open) {
            (Ok(now), Some(_)) => rolling.step(now),
            _ => RollingStep::Stalled,
        };
        match step {
            RollingStep::Jumped => break "the clock of the stream went back",
            RollingStep::Stalled => unwritten += 1,
            RollingStep::Keep {
                free_to,
                index_limits,
            } => {
                unwritten = 0;
                if let Some(limits) = index_limits {
                    set_index_limits(pipe, limits);
                }
                if let (Some(to), Some((_, file))) = (free_to, &open) {
                    if hand_back(file, to).is_ok() {
                        rolling.freed = to;
                        unfreed = 0;
                    } else {
                        unfreed += 1;
                    }
                }
            }
        }
        if unwritten >= REWIND_PATIENCE {
            break "video does not reach the file";
        }
        let kept = now.map_or(0, |now| rolling.on_disk(&now));
        if unfreed >= REWIND_PATIENCE || kept > limit / 2 * 3 {
            break "the file cannot be kept within its limit";
        }
    };
    stop_disk_rewind(pipe, why);
}

#[cfg(not(windows))]
fn start_disk_rewind(_pipe: &str, _limit: u64) {}
