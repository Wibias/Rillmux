// A Streamlink that has loaded Python and its own code, and waits for its
// arguments. Loading takes longer than asking Twitch for a stream.

/// What Streamlink's launcher does, except that the arguments come later. The
/// written byte says that everything is loaded. Without Rillmux the input ends,
/// and so does this.
const WARM_START: &str = r#"
import json, os, site, sys
root = os.path.dirname(os.path.dirname(sys.executable))
pkgs = os.path.join(root, "pkgs")
sys.path.insert(0, pkgs)
site.addsitedir(pkgs)
os.environ["PYTHONPATH"] = pkgs + os.pathsep + os.environ.get("PYTHONPATH", "")
os.environ["PATH"] += ";" + os.path.dirname(sys.executable)
from streamlink_cli.main import main
import streamlink.plugins.twitch
os.write(1, b"\n")
line = sys.stdin.buffer.readline()
if line:
    sys.argv = ["streamlink", *json.loads(line)]
    sys.exit(main())
"#;

#[derive(Default)]
struct WarmSlot {
    wanted: Option<PathBuf>,
    starting: bool,
    ready: Option<Warm>,
}

struct Warm {
    program: PathBuf,
    streamlink: Streamlink,
}

impl Warm {
    fn start(program: &Path) -> Option<Self> {
        // One of Streamlink's libraries does not load from a `\\?\` path.
        let plain = program.to_str()?;
        let plain = Path::new(plain.strip_prefix(r"\\?\").unwrap_or(plain));
        let root = plain.parent()?.parent()?;
        let python = root.join("Python").join("pythonw.exe");
        if !python.is_file() || !root.join("pkgs").is_dir() {
            return None;
        }
        let mut command = Command::new(python);
        // -P: no modules from the current folder.
        command.args(["-P", "-c", WARM_START]).stdin(Stdio::piped());
        let mut streamlink = Streamlink::spawn(command, None).ok()?;
        end_with_app(&streamlink.job, true);
        let mut loaded = [0];
        let stdout = streamlink.child.stdout.as_mut()?;
        if stdout.read_exact(&mut loaded).is_err() {
            streamlink.stop();
            return None;
        }
        Some(Self {
            program: program.to_owned(),
            streamlink,
        })
    }

    fn run(mut self, args: &[String]) -> Option<Streamlink> {
        let mut line = serde_json::to_vec(args).ok()?;
        line.push(b'\n');
        let mut stdin = self.streamlink.child.stdin.take()?;
        if stdin.write_all(&line).is_err() {
            self.streamlink.stop();
            return None;
        }
        end_with_app(&self.streamlink.job, false);
        Some(self.streamlink)
    }
}

/// `revision` is the one the caller got when the setting changed.
pub fn keep_warm(state: &SharedStreaming, revision: u64, program: Option<PathBuf>) {
    let mut slot = state.warm.lock().unwrap_or_else(|e| e.into_inner());
    if revision != state.ahead_revision() {
        return;
    }
    let other = slot
        .ready
        .take_if(|warm| Some(&warm.program) != program.as_ref());
    let off = program.is_none();
    slot.wanted = program;
    drop(slot);
    if off {
        // The setting may be back on by now, with a stream looked up since.
        discard_prepared(state, |_| revision == state.ahead_revision());
    }
    if let Some(other) = other {
        other.streamlink.stop();
    }
    warm_up(state);
}

fn warm_up(state: &SharedStreaming) {
    let mut slot = state.warm.lock().unwrap_or_else(|e| e.into_inner());
    if slot.starting || slot.ready.is_some() {
        return;
    }
    let Some(program) = slot.wanted.clone() else {
        return;
    };
    slot.starting = true;
    drop(slot);
    let state = state.clone();
    thread::spawn(move || {
        let warm = Warm::start(&program);
        let mut slot = state.warm.lock().unwrap_or_else(|e| e.into_inner());
        slot.starting = false;
        if slot.wanted.as_ref() == Some(&program) {
            if warm.is_none() {
                // Another build of Streamlink: every start would fail again.
                slot.wanted = None;
                crate::diagnostics::log_event(
                    crate::diagnostics::DebugCategory::Windows,
                    "streamlink.warm",
                    "failed",
                );
            }
            slot.ready = warm;
            return;
        }
        drop(slot);
        if let Some(warm) = warm {
            warm.streamlink.stop();
        }
        warm_up(&state);
    });
}

fn run_warm(state: &SharedStreaming, program: &Path, args: &[String]) -> Option<Streamlink> {
    let mut slot = state.warm.lock().unwrap_or_else(|e| e.into_inner());
    let warm = slot.ready.take_if(|warm| warm.program == program);
    drop(slot);
    let running = warm?.run(args);
    warm_up(state);
    running
}
