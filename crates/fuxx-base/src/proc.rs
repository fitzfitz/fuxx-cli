//! The one capped process runner (Arch 1: git's runner and `ssh -G`'s runner merged). A command runs with no
//! terminal, its pipes served by threads so a full pipe never stalls it, and is killed at its cap. Two option
//! sets keep each caller's old behaviour: `RunOptions::git` (its own session, so the cap kills its whole process
//! group) and `RunOptions::plain` (the caller's session, a retry on "text file busy", a 1 s wait for output after
//! exit). `run_ok` (a command nobody reads: did it work?), `open` (macOS's `open`) and `alive` (does a pid exist)
//! are its small doors; every process fuxx waits on goes through here (`source_scan` checks). Must not: run
//! anything on the UI thread's behalf without a cap.

use std::ffi::c_int;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

/// What a capped command did; what it printed as text (`String`), or as bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ran<Out = String> {
    /// It ran to its end: its exit code (none: ended by a signal) and what it printed.
    Exited(Option<i32>, Out),
    /// It was still running at the cap, and was killed.
    TimedOut,
    /// It couldn't be started, or what it printed couldn't be read.
    Failed,
}

impl<Out> Ran<Out> {
    /// What it printed, if it exited successfully (0).
    pub fn success(self) -> Option<Out> {
        match self {
            Ran::Exited(Some(0), out) => Some(out),
            _ => None,
        }
    }
}

/// How `run` runs a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunOptions {
    /// Killed when still running after this long.
    pub cap: Duration,
    /// Keep stderr (else it is dropped and the second stream is empty).
    pub capture_stderr: bool,
    /// Lead a session (and process group) of its own, so the cap kills its children too.
    pub own_session: bool,
    /// Try the start again a few times on ETXTBSY ("text file busy").
    pub retry_text_busy: bool,
    /// After it exits, wait at most this long for its output (none: until the pipe closes).
    pub output_grace: Option<Duration>,
    /// Output still held open when that is over: the exit counts, with what was printed so far (else `Failed`).
    pub so_far: bool,
}

impl RunOptions {
    /// git's runner: its own session, no retry, output read to its end.
    pub fn git(cap: Duration) -> Self {
        Self {
            cap,
            capture_stderr: false,
            own_session: true,
            retry_text_busy: false,
            output_grace: None,
            so_far: false,
        }
    }

    /// `ssh -G`'s runner: the caller's session, a retry on ETXTBSY, a 1 s wait for output after exit.
    pub fn plain(cap: Duration) -> Self {
        Self {
            cap,
            capture_stderr: false,
            own_session: false,
            retry_text_busy: true,
            output_grace: Some(Duration::from_secs(1)),
            so_far: false,
        }
    }
}

unsafe extern "C" {
    fn setsid() -> c_int;
    fn kill(pid: c_int, sig: c_int) -> c_int;
}

/// A signal fuxx sends (`<sys/signal.h>`'s numbers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// `SIGINT`: Ctrl-C.
    Interrupt,
    /// `SIGTERM`: a polite end.
    Terminate,
    /// `SIGKILL`: no say in it.
    Kill,
}

impl Signal {
    fn number(self) -> c_int {
        match self {
            Signal::Interrupt => 2,
            Signal::Terminate => 15,
            Signal::Kill => 9,
        }
    }
}

/// Whether `id` may be signalled: never 0 (every process in the caller's group) or 1 (launchd).
fn may_signal(id: u32) -> bool {
    id > 1
}

/// Send `sig` to process `pid` (or, `group`, to process group `pid`); true when the kernel took it.
fn send(pid: u32, sig: Signal, group: bool) -> bool {
    let Ok(id) = c_int::try_from(pid) else {
        return false;
    };
    if !may_signal(pid) {
        return false;
    }
    let target = if group { -id } else { id };
    // SAFETY: a plain signal to one process or group, never 0, -1 or launchd (`may_signal`).
    unsafe { kill(target, sig.number()) == 0 }
}

/// Send `sig` to process `pid`; true when the kernel took it (false for 0 and 1, never sent).
pub fn signal(pid: u32, sig: Signal) -> bool {
    send(pid, sig, false)
}

/// Send `sig` to every process in group `pgid`; true when the kernel took it (false for 0 and 1,
/// never sent).
pub fn signal_group(pgid: u32, sig: Signal) -> bool {
    send(pgid, sig, true)
}

/// `command.spawn()`, tried again a few times on ETXTBSY ("text file busy"): a program file still open for
/// writing somewhere (e.g. just written by a thread that forked meanwhile) can't be run for a moment.
fn spawn_retrying(command: &mut Command) -> Option<Child> {
    const ETXTBSY: i32 = 26;
    for _ in 0..5 {
        match command.spawn() {
            Err(err) if err.raw_os_error() == Some(ETXTBSY) => {
                std::thread::sleep(Duration::from_millis(20));
            }
            spawned => return spawned.ok(),
        }
    }
    command.spawn().ok()
}

/// Starts `command` to run beside fuxx (stdin, stdout and stderr closed, its own session) until the caller kills
/// it, as `caffeinate` while a tab is remote; `None` when it can't start. The caller reaps it (`kill` + `wait`).
pub fn spawn_held(mut command: Command) -> Option<Child> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: setsid is async-signal-safe; it only detaches the child from fuxx's session.
    unsafe {
        command.pre_exec(|| {
            setsid();
            Ok(())
        });
    }
    spawn_retrying(&mut command)
}

/// One of a command's streams, read on a thread.
struct Reading {
    so_far: Arc<Mutex<Vec<u8>>>,
    /// The stream is over: whether it could be read.
    over: mpsc::Receiver<bool>,
}

impl Reading {
    fn of(mut stream: impl Read + Send + 'static) -> Reading {
        let so_far = Arc::new(Mutex::new(Vec::new()));
        let (tell, over) = mpsc::channel();
        let into = so_far.clone();
        std::thread::spawn(move || {
            let mut part = vec![0; 64 * 1024];
            let read = loop {
                match stream.read(&mut part) {
                    Ok(0) => break true,
                    Ok(n) => {
                        let mut all = into.lock().unwrap_or_else(PoisonError::into_inner);
                        all.extend_from_slice(&part[..n]);
                    }
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    Err(_) => break false,
                }
            };
            let _ = tell.send(read);
        });
        Reading { so_far, over }
    }

    /// All of it, waited for as `opts` says.
    fn all(self, opts: &RunOptions) -> Option<Vec<u8>> {
        let read = match opts.output_grace {
            Some(grace) => self.over.recv_timeout(grace).unwrap_or(opts.so_far),
            None => self.over.recv().unwrap_or(false),
        };
        let mut all = self.so_far.lock().unwrap_or_else(PoisonError::into_inner);
        read.then(|| std::mem::take(&mut *all))
    }
}

/// Runs `command` with `input` (if any) on its stdin; what it printed on stdout and stderr. The one kill
/// loop every capped command goes through.
pub fn run(
    mut command: Command,
    input: Option<&[u8]>,
    opts: &RunOptions,
) -> Ran<(Vec<u8>, Vec<u8>)> {
    command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(if opts.capture_stderr {
            Stdio::piped()
        } else {
            Stdio::null()
        });
    if opts.own_session {
        // SAFETY: setsid is async-signal-safe; it only detaches the child from fuxx's session (and so from any
        // controlling terminal fuxx has), making it its own process group's leader.
        unsafe {
            command.pre_exec(|| {
                setsid();
                Ok(())
            });
        }
    }
    let spawned = if opts.retry_text_busy {
        spawn_retrying(&mut command)
    } else {
        command.spawn().ok()
    };
    let Some(mut child) = spawned else {
        return Ran::Failed;
    };
    // Both pipes are served by threads so a big input or output never stalls the command (a full pipe would
    // hold it until the cap). They end by themselves: the writer when it is done or the command's end closes
    // (a broken pipe, as when the cap kills it), the readers at the end of their stream.
    let writer = input.zip(child.stdin.take()).map(|(input, mut stdin)| {
        let input = input.to_vec();
        std::thread::spawn(move || {
            let _ = stdin.write_all(&input); // dropped after: the command sees the end of its input
        })
    });
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Ran::Failed;
    };
    let out = Reading::of(stdout);
    let err = child.stderr.take().map(Reading::of);
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < opts.cap => {
                std::thread::sleep(Duration::from_millis(10));
            }
            waited => {
                // With its own session the child leads its group, so its children go with it. Before `wait`,
                // while the child's pid can't have been reused.
                if opts.own_session {
                    signal_group(child.id(), Signal::Kill);
                }
                let _ = child.kill();
                let _ = child.wait();
                return match waited {
                    Ok(None) => Ran::TimedOut,
                    _ => Ran::Failed,
                };
            }
        }
    };
    if let Some(writer) = writer {
        let _ = writer.join();
    }
    let err = err.map_or_else(|| Some(Vec::new()), |err| err.all(opts));
    match (out.all(opts), err) {
        (Some(out), Some(err)) => Ran::Exited(status.code(), (out, err)),
        _ => Ran::Failed,
    }
}

/// `run` with `RunOptions::plain`: whether it exited 0, and its stdout as text; `None` if it couldn't start,
/// timed out, or its output wasn't text.
pub fn run_plain(command: &mut Command, cap: Duration) -> Option<(bool, String)> {
    let command = std::mem::replace(command, Command::new(command.get_program()));
    match run(command, None, &RunOptions::plain(cap)) {
        Ran::Exited(code, (out, _)) => {
            Some((code == Some(0), String::from_utf8(out).unwrap_or_default()))
        }
        Ran::TimedOut | Ran::Failed => None,
    }
}

/// `run` with `RunOptions::plain` for a command whose output nobody reads (`open`, a banner, a
/// sound): whether it exited 0 within `cap`.
pub fn run_ok(command: Command, cap: Duration) -> bool {
    matches!(
        run(command, None, &RunOptions::plain(cap)),
        Ran::Exited(Some(0), _)
    )
}

/// How long `open` may take (Finder, an app starting): it returns once the app is asked.
pub const OPEN_CAP: Duration = Duration::from_secs(10);

/// macOS's `open` with `args` (a file, `-R` to reveal it, `-b` and a bundle id) under `OPEN_CAP`:
/// whether it worked.
pub fn open<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let mut command = Command::new("/usr/bin/open");
    command.args(args);
    run_ok(command, OPEN_CAP)
}

/// Whether process `pid` exists (one owned by someone else counts).
pub fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only checks that `pid` exists; nothing is sent.
    let r = unsafe { kill(pid, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() != Some(ESRCH)
}

/// "No such process", the same on macOS and Linux.
const ESRCH: i32 = 3;

/// git's runner: stdout if it exits 0 within `cap`.
pub fn run_capped(command: Command, cap: Duration) -> Option<String> {
    run_capped_outcome(command, None, cap).success()
}

/// git's runner: exit code and stdout as text.
pub fn run_capped_outcome(command: Command, input: Option<&[u8]>, cap: Duration) -> Ran {
    match run_capped_bytes(command, input, cap) {
        Ran::Exited(code, out) => {
            String::from_utf8(out).map_or(Ran::Failed, |out| Ran::Exited(code, out))
        }
        Ran::TimedOut => Ran::TimedOut,
        Ran::Failed => Ran::Failed,
    }
}

/// git's runner: exit code and stdout as bytes (`ps`, whose output may not be UTF-8).
pub fn run_capped_bytes(command: Command, input: Option<&[u8]>, cap: Duration) -> Ran<Vec<u8>> {
    match run_capped_streams(command, input, cap, false) {
        Ran::Exited(code, (out, _)) => Ran::Exited(code, out),
        Ran::TimedOut => Ran::TimedOut,
        Ran::Failed => Ran::Failed,
    }
}

/// git's runner, optionally keeping stderr.
pub fn run_capped_streams(
    command: Command,
    input: Option<&[u8]>,
    cap: Duration,
    capture_stderr: bool,
) -> Ran<(Vec<u8>, Vec<u8>)> {
    let opts = RunOptions {
        capture_stderr,
        ..RunOptions::git(cap)
    };
    run(command, input, &opts)
}

#[cfg(test)]
#[path = "proc_tests.rs"]
mod tests;
