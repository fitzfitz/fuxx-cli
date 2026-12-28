//! This Mac's process table (M11i): what runs in a terminal, read from one
//! `ps -A -o pid=,ppid=,pgid=,tpgid=,stat=,args=` run (`/bin/ps`, capped at 2 s, off the UI
//! thread). Zombies (`Z`) never name a program.
//!
//! A shell's row says which process group has its terminal (`tpgid`): its own (or 0) means it
//! is at its prompt; another is the program in the foreground, named by that group's leader
//! (`foreground`). `descendants` gives a process's whole tree (the resources' sample, the jobs
//! stopped below a shell, Force Stop's holders).
//!
//! The ports manager's listeners (M11bc): which of fuxx's processes listen on which TCP port,
//! from one `/usr/sbin/lsof -nP -iTCP -sTCP:LISTEN -a -p <pids> -Fpn` run (capped at 2 s, off
//! the UI thread).
//!
//! What runs in a terminal (`ProgramState`) drives the status bar's word (Running or Ready)
//! and an idle row's dot or ring; never a
//! name. `program_name` says which program it is (only to tell one from another) and `Stable`
//! keeps the answer from flickering.
//!
//! `parse_ps`, `foreground`, `descendants`, `parse_listeners` and `read_listeners` are pure and
//! tested on the tools' output as text; `ps_table` and `listeners` run them and block, so they
//! are called on the background executor.

use std::collections::{HashMap, HashSet, VecDeque};
use std::process::Command;
use std::time::Duration;

use fuxx_base::proc::{Ran, run_capped_bytes, run_capped_outcome};
use fuxx_git::run::GIT_CAP;

/// One process as `ps` lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    /// Its process group.
    pub pgid: u32,
    /// The process group in the foreground of its terminal (0: it has no terminal).
    pub tpgid: u32,
    /// Its state (`stat`): `S`, `R+`, `Z` for a zombie…
    pub stat: String,
    /// Its command line, its arguments joined by spaces (a newline in one shows as `\012`).
    pub args: String,
}

impl Proc {
    /// It has ended and waits for its parent to reap it (`Z`).
    pub fn is_zombie(&self) -> bool {
        self.stat.starts_with('Z')
    }
}

/// What runs in a terminal, as far as is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgramState {
    /// A program other than the shell is in front: which (`program_name`).
    Running(String),
    /// The shell is at its prompt.
    Prompt,
    /// Not looked up (yet), or it can't be: an SSH or background-service terminal.
    Unknown,
}

/// The coding agents fuxx knows, by the name they run as.
const AGENTS: &[&str] = &[
    "claude", "codex", "opencode", "aider", "gemini", "goose", "amp", "agy",
];
/// Agents run from an npm package (`node …/@anthropic-ai/claude-code/cli.js`): the package's
/// path and the agent's name.
const AGENT_PACKAGES: &[(&str, &str)] = &[
    ("@anthropic-ai/claude-code", "claude"),
    ("@openai/codex", "codex"),
    ("@google/gemini-cli", "gemini"),
];

/// Which program a command line from `ps` runs: a known agent (by its name or its package's
/// path, anywhere in it), else the program's file name. Cut at a newline (`ps` writes it
/// `\012`). No argument is kept.
pub fn program_name(args: &str) -> String {
    let line = args.split("\\012").next().unwrap_or_default();
    let line = line.split('\n').next().unwrap_or_default();
    let words: Vec<&str> = line.split_whitespace().collect();
    let agent = words.iter().find_map(|word| {
        let name = file_name(word);
        AGENTS.iter().copied().find(|a| *a == name).or_else(|| {
            AGENT_PACKAGES
                .iter()
                .find(|(package, _)| word.contains(package))
                .map(|(_, agent)| *agent)
        })
    });
    match (agent, words.first()) {
        (Some(agent), _) => agent.to_string(),
        (None, Some(first)) => file_name(first).to_string(),
        (None, None) => String::new(),
    }
}

/// A program's file name: the folder part and a login shell's leading `-` dropped.
fn file_name(word: &str) -> &str {
    let name = word.rsplit('/').next().unwrap_or(word);
    name.trim_start_matches('-')
}

/// Whether `name` (a `program_name`) is one of the coding agents fuxx knows.
pub fn is_known_agent(name: &str) -> bool {
    AGENTS.contains(&name)
}

/// The program a terminal is shown running, kept steady: a new answer is taken only once it
/// comes twice in a row. A known agent is taken at once, and so is the prompt after one; so is
/// the first answer of all (nothing was known before it).
#[derive(Clone, Debug)]
pub struct Stable {
    shown: ProgramState,
    pending: Option<(ProgramState, u8)>,
}

impl Default for Stable {
    fn default() -> Self {
        Self::new()
    }
}

impl Stable {
    /// Nothing known yet.
    pub fn new() -> Stable {
        Stable {
            shown: ProgramState::Unknown,
            pending: None,
        }
    }

    /// A lookup saw `seen`; true when what's shown changed.
    pub fn offer(&mut self, seen: ProgramState) -> bool {
        if seen == self.shown {
            self.pending = None;
            return false;
        }
        let agent = |state: &ProgramState| matches!(state, ProgramState::Running(name) if is_known_agent(name));
        let at_once = self.shown == ProgramState::Unknown
            || agent(&seen)
            || (seen == ProgramState::Prompt && agent(&self.shown));
        let count = match &self.pending {
            Some((pending, count)) if *pending == seen => count + 1,
            _ => 1,
        };
        if at_once || count >= 2 {
            self.shown = seen;
            self.pending = None;
            true
        } else {
            self.pending = Some((seen, count));
            false
        }
    }

    /// What's shown.
    pub fn shown(&self) -> &ProgramState {
        &self.shown
    }
}

/// What a shell's terminal is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Foreground {
    /// The shell has its terminal: it is at its prompt.
    Prompt,
    /// Another job has it: its leader's command line.
    Program(String),
    /// The shell isn't in the table (it has ended, or isn't ours to see).
    Unknown,
}

/// `ps -A -o pid=,ppid=,pgid=,tpgid=,stat=,args=`'s output read: four numbers, the state, then
/// the command line on each line. A line that doesn't read so (short, or not numbers) is skipped.
pub fn parse_ps(stdout: &str) -> Vec<Proc> {
    stdout.lines().filter_map(parse_line).collect()
}

/// One line of `parse_ps`.
fn parse_line(line: &str) -> Option<Proc> {
    let mut rest = line.trim_start();
    let mut number = || -> Option<u32> {
        let end = rest.find(char::is_whitespace)?;
        let n = rest[..end].parse().ok()?;
        rest = rest[end..].trim_start();
        Some(n)
    };
    let (pid, ppid, pgid, tpgid) = (number()?, number()?, number()?, number()?);
    let end = rest.find(char::is_whitespace)?;
    let stat = rest[..end].to_string();
    let args = rest[end..].trim();
    (!args.is_empty()).then(|| Proc {
        pid,
        ppid,
        pgid,
        tpgid,
        stat,
        args: args.to_string(),
    })
}

/// `parse_ps` on `ps`'s raw output, read lossily: one process whose arguments aren't UTF-8
/// mustn't cost the whole table.
pub fn parse_ps_bytes(stdout: &[u8]) -> Vec<Proc> {
    parse_ps(&String::from_utf8_lossy(stdout))
}

/// What the terminal of shell `shell` (its pid) is doing, from `procs`.
pub fn foreground(procs: &[Proc], shell: u32) -> Foreground {
    let Some(me) = procs.iter().find(|p| p.pid == shell) else {
        return Foreground::Unknown;
    };
    let front = me.tpgid;
    if front == 0 || front == me.pgid {
        return Foreground::Prompt;
    }
    // The job's leader names it; gone or a zombie (it ended, not reaped yet), a member still
    // running in it does.
    let live = procs.iter().filter(|p| !p.is_zombie());
    live.clone()
        .find(|p| p.pid == front)
        .or_else(|| live.clone().find(|p| p.pgid == front))
        // The whole job just ended: the shell has its terminal back.
        .map_or(Foreground::Prompt, |p| Foreground::Program(p.args.clone()))
}

/// The programs stopped as jobs below `shell` (Ctrl-Z: state `T`), by `program_name`.
pub fn stopped_below(procs: &[Proc], shell: u32) -> Vec<String> {
    let below = descendants(procs, shell);
    procs
        .iter()
        .filter(|p| below.contains(&p.pid) && p.stat.starts_with('T'))
        .map(|p| program_name(&p.args))
        .collect()
}

/// Every process below `root` (its children, theirs, and so on), `root` not included.
pub fn descendants(procs: &[Proc], root: u32) -> Vec<u32> {
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for p in procs {
        children.entry(p.ppid).or_default().push(p.pid);
    }
    let mut seen = HashSet::from([root]);
    let mut queue = VecDeque::from([root]);
    let mut below = Vec::new();
    while let Some(pid) = queue.pop_front() {
        for &child in children.get(&pid).into_iter().flatten() {
            // `seen`: a table read mid-change can't loop.
            if seen.insert(child) {
                below.push(child);
                queue.push_back(child);
            }
        }
    }
    below
}

/// This Mac's processes, now; none when `ps` fails or takes longer than `GIT_CAP` (2 s).
/// Blocks: call it off the UI thread.
pub fn ps_table() -> Option<Vec<Proc>> {
    let out = run_capped_bytes(ps_command(), None, GIT_CAP).success()?;
    Some(parse_ps_bytes(&out))
}

/// How long each process has run (M11bl), by its pid; none when `ps` fails or takes longer than `GIT_CAP`.
/// Blocks: call it off the UI thread.
pub fn ages() -> Option<HashMap<u32, Duration>> {
    let mut ps = Command::new("/bin/ps");
    ps.args(["-A", "-o", "pid=,etime="])
        .env("LC_ALL", "en_US.UTF-8");
    let out = run_capped_bytes(ps, None, GIT_CAP).success()?;
    Some(parse_ages(&String::from_utf8_lossy(&out)))
}

/// `ps -A -o pid=,etime=`'s output read: `[[days-]hours:]minutes:seconds` per process. A line that doesn't read so
/// is skipped.
pub fn parse_ages(stdout: &str) -> HashMap<u32, Duration> {
    let line = |line: &str| {
        let (pid, etime) = line.trim().split_once(char::is_whitespace)?;
        let (days, clock) = match etime.trim().split_once('-') {
            Some((days, clock)) => (days.parse::<u64>().ok()?, clock),
            None => (0, etime.trim()),
        };
        let secs = clock
            .split(':')
            .try_fold(0u64, |sum, part| Some(sum * 60 + part.parse::<u64>().ok()?))?;
        Some((pid.parse().ok()?, Duration::from_secs(days * 86_400 + secs)))
    };
    stdout.lines().filter_map(line).collect()
}

/// The `ps` run: in a UTF-8 locale, since in the C locale (an app opened from the Finder) it
/// writes non-ASCII as `M-CM-)`.
fn ps_command() -> Command {
    let mut ps = Command::new("/bin/ps");
    ps.args(["-A", "-o", "pid=,ppid=,pgid=,tpgid=,stat=,args="])
        .env("LC_ALL", "en_US.UTF-8");
    ps
}

/// A process listening on a TCP port (M11bc).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Listener {
    pub pid: u32,
    pub port: u16,
}

/// `lsof -Fpn`'s output read with each `n` line's process (the `p` line above it): one listener
/// per process and port (a server on IPv4 and IPv6 is one), sorted by port then pid. Connections
/// (`local->remote`) and lines that don't read so are skipped.
pub fn parse_listeners(stdout: &str) -> Vec<Listener> {
    let mut pid = None;
    let mut found = Vec::new();
    for line in stdout.lines() {
        if let Some(p) = line.strip_prefix('p') {
            pid = p.parse().ok();
        } else if let Some(name) = line.strip_prefix('n').filter(|n| !n.contains("->")) {
            let port = name.rsplit_once(':').and_then(|(_, p)| p.parse().ok());
            if let (Some(pid), Some(port)) = (pid, port) {
                found.push(Listener { pid, port });
            }
        }
    }
    found.sort_unstable_by_key(|l| (l.port, l.pid));
    found.dedup();
    found
}

/// Which of processes `pids` listen on which TCP port, now; none when `lsof` fails or takes
/// longer than `GIT_CAP` (2 s). No pids: none listen, and nothing is run. Blocks: call it off
/// the UI thread.
pub fn listeners(pids: &[u32]) -> Option<Vec<Listener>> {
    let Some(lsof) = lsof_command(pids) else {
        return Some(Vec::new());
    };
    read_listeners(run_capped_outcome(lsof, None, GIT_CAP))
}

/// What an `lsof` run said, read: its listeners when it ran to its end (1 too: lsof says 1 when
/// one of the pids has ended or none listens, yet lists the rest); none when it failed, wasn't
/// there, or ran past the cap.
pub(crate) fn read_listeners(ran: Ran) -> Option<Vec<Listener>> {
    match ran {
        Ran::Exited(Some(0 | 1), out) => Some(parse_listeners(&out)),
        _ => None,
    }
}

/// The `lsof` run for `pids`: listening TCP sockets (`-a`: and) of those processes, numbers
/// left as numbers (`-nP`), one field per line (`-Fpn`); none for no pids (nothing to run).
fn lsof_command(pids: &[u32]) -> Option<Command> {
    if pids.is_empty() {
        return None;
    }
    let list: Vec<String> = pids.iter().map(u32::to_string).collect();
    let mut lsof = Command::new("/usr/sbin/lsof");
    lsof.args(["-nP", "-iTCP", "-sTCP:LISTEN", "-a", "-p"])
        .arg(list.join(","))
        .arg("-Fpn");
    Some(lsof)
}

#[cfg(test)]
#[path = "procs_tests.rs"]
mod tests;
