//! What leaves the terminal of a command line: its short form, and nothing more.
//!
//! A command line may hold secrets (`API_KEY=… npm run deploy --token …`, `echo sk-…`), so only the
//! program, a plain subcommand after it when the program is one known to take subcommands
//! (`SUBCOMMANDS`), and an ellipsis when another command follows may be shown anywhere: a pane's
//! name, a banner, the 🔔 list, Activity. Mark text is untrusted, so the result is cleaned and
//! capped here.

use std::time::{Duration, Instant};

/// The longest program name kept, in characters.
pub const PROGRAM_CAP: usize = 32;
/// The longest subcommand word kept, in characters.
pub const WORD_CAP: usize = 24;
/// What a banner calls a command that has no short form.
pub const NO_SHORT: &str = "command";

/// Programs that run the next command: they and their options are skipped (`past_wrapper`).
pub(crate) const WRAPPERS: [&str; 7] =
    ["sudo", "env", "time", "nohup", "command", "exec", "timeout"];

/// The index past wrapper `words[i]`'s own words: its options, `env`'s assignments and
/// `timeout`'s duration (`timeout 600 cargo test`).
pub(crate) fn past_wrapper(words: &[String], mut i: usize) -> usize {
    let timeout = words.get(i).is_some_and(|w| unquote(w) == "timeout");
    i += 1;
    while words
        .get(i)
        .is_some_and(|w| w.starts_with('-') || is_assignment(w))
    {
        i += 1;
    }
    if timeout
        && words
            .get(i)
            .is_some_and(|w| w.starts_with(|c: char| c.is_ascii_digit()))
    {
        i += 1;
    }
    i
}
/// Programs whose next plain word is a subcommand (`git push`, `pnpm dev`), so it may be shown.
/// Any other program shows its name alone: its next word may be a value, even a secret
/// (`echo sk-…`, `./deploy.sh prod`). The user's call, 2026-11-20.
const SUBCOMMANDS: [&str; 34] = [
    "npm",
    "npx",
    "pnpm",
    "pnpx",
    "yarn",
    "bun",
    "bunx",
    "deno",
    "cargo",
    "rustup",
    "git",
    "gh",
    "go",
    "make",
    "just",
    "docker",
    "podman",
    "kubectl",
    "helm",
    "terraform",
    "brew",
    "pip",
    "pip3",
    "uv",
    "poetry",
    "mix",
    "dotnet",
    "mvn",
    "gradle",
    "gradlew",
    "flutter",
    "dart",
    "swift",
    "bundle",
];
/// Words after which one more word is the thing run (`npm run build`).
const RUNNERS: [&str; 4] = ["run", "exec", "x", "dlx"];

/// The first command's raw words (quotes kept), whether another command follows it, and where
/// the next command starts when the first ends at `&&`, `;` or a new line (not a pipe). `None`
/// for an unclosed quote anywhere in the line.
fn first_command(line: &str) -> Option<(Vec<String>, bool, Option<usize>)> {
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    let mut stopped = false;
    let mut quiet = false; // stopped by a lone `&`: what follows is not "another command"
    let mut more = false;
    let mut rest = None;
    let mut chars = line.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            word.push(c);
            continue;
        }
        if c == '\\' || c == '\'' || c == '"' {
            word.push(c);
            if c == '\\' {
                word.extend(chars.next().map(|(_, c)| c));
            } else {
                quote = Some(c);
            }
            continue;
        }
        if stopped {
            // Only the quotes of the rest matter, and whether any of it is not blank.
            more |= !c.is_whitespace();
            continue;
        }
        let stops =
            matches!(c, ';' | '|' | '\n') || (c == '&' && chars.peek().map(|p| p.1) == Some('&'));
        if !(stops || c.is_whitespace()) {
            word.push(c);
            continue;
        }
        if word == "&" {
            quiet = true;
            stopped = true;
        } else if !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        if stops {
            stopped = true;
            rest = match c {
                '&' => chars.next().map(|(i, _)| i + 1),
                '|' => None,
                _ => Some(at + 1),
            };
        }
    }
    if quote.is_some() {
        return None;
    }
    if !stopped && !word.is_empty() && word != "&" {
        words.push(word);
    }
    Some((words, more && !quiet, rest))
}

/// A word of ASCII letters, digits and `-_.:`, 1 to `WORD_CAP` characters, not starting with `-`.
fn plain(word: &str) -> bool {
    (1..=WORD_CAP).contains(&word.chars().count())
        && !word.starts_with('-')
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
}

/// The short form of a command line: the program, a plain subcommand after it when the program is
/// in `SUBCOMMANDS` (and after `run`, `exec`, `x` or `dlx` one more), and ` …` when another command
/// follows. A leading `cd <folder> &&` (or `;`) is skipped: the command after it is named. `None`
/// when no program can be named.
pub fn short_form(line: &str) -> Option<String> {
    let (words, more, rest) = first_command(line)?;
    if words.first().is_some_and(|w| unquote(w) == "cd")
        && words.len() <= 2
        && let Some(after) = rest.and_then(|at| short_form(&line[at..]))
    {
        return Some(after);
    }
    let mut i = 0;
    while words.get(i).is_some_and(|w| is_assignment(w)) {
        i += 1;
    }
    let mut last_wrapper = None;
    while let Some(w) = words.get(i).filter(|w| WRAPPERS.contains(&unquote(w))) {
        last_wrapper = Some(w);
        i = past_wrapper(&words, i);
    }
    let program = match words.get(i) {
        Some(w) => {
            i += 1;
            w
        }
        None => last_wrapper?,
    };
    let program = unquote(program);
    if program.is_empty() || program.starts_with(['$', '(', '`']) {
        return None;
    }
    let name: String = program
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(PROGRAM_CAP)
        .collect();
    if name.is_empty() {
        return None;
    }
    let takes_subcommand = SUBCOMMANDS.contains(&name.as_str());
    let mut out = name;
    if let Some(w) = words.get(i).filter(|w| takes_subcommand && plain(w)) {
        out.push(' ');
        out.push_str(w);
        if RUNNERS.contains(&w.as_str())
            && let Some(w2) = words.get(i + 1).filter(|w| plain(w))
        {
            out.push(' ');
            out.push_str(w2);
        }
    }
    if more {
        out.push_str(" …");
    }
    Some(out)
}

/// How a command ended, from the exit code its end mark carried (if any).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Done,
    Stopped,
    Failed(i32),
    Finished,
}

impl Ending {
    /// 0 is done, 130 (⌃C) stopped, any other code failed; no code just finished.
    pub fn of(exit: Option<i32>) -> Ending {
        match exit {
            Some(0) => Ending::Done,
            Some(130) => Ending::Stopped,
            Some(n) => Ending::Failed(n),
            None => Ending::Finished,
        }
    }

    pub fn failed(self) -> bool {
        matches!(self, Ending::Failed(_))
    }
}

/// A run's length in its two largest units, the smaller left out when zero: `40s`, `3m 12s`,
/// `2m`, `1h 4m`, `1d 2h`.
/// A card's duration (M11ab): under a second in hundredths (`0.04s`), under a minute in tenths
/// (`3.2s`), from a minute as `ran_label` (`3m 12s`).
pub fn card_duration(ms: u64) -> String {
    match ms {
        0..=999 => format!("{:.2}s", ms as f64 / 1000.0),
        1_000..=59_999 => format!("{:.1}s", ms as f64 / 1000.0),
        _ => ran_label(Duration::from_millis(ms)),
    }
}

pub fn ran_label(d: Duration) -> String {
    let s = d.as_secs();
    let units = [(86_400, 'd'), (3600, 'h'), (60, 'm'), (1, 's')];
    let Some(i) = units.iter().position(|&(n, _)| s >= n) else {
        return "0s".to_string();
    };
    let (big, big_c) = units[i];
    let mut out = format!("{}{big_c}", s / big);
    if let Some(&(small, small_c)) = units.get(i + 1) {
        let rest = (s % big) / small;
        if rest > 0 {
            out.push_str(&format!(" {rest}{small_c}"));
        }
    }
    out
}

/// The banner's body for an ending.
pub fn ending_words(ending: Ending, ran: Duration) -> String {
    let d = ran_label(ran);
    match ending {
        Ending::Done => format!("Done in {d}"),
        Ending::Stopped => format!("Stopped after {d}"),
        Ending::Failed(n) => format!("Failed (exit {n}) after {d}"),
        Ending::Finished => format!("Finished after {d}"),
    }
}

/// A command that ended: its short form (if it had one), how, and how long it ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finished {
    pub short: Option<String>,
    pub ending: Ending,
    pub ran: Duration,
}

impl Finished {
    pub fn name(&self) -> &str {
        self.short.as_deref().unwrap_or(NO_SHORT)
    }

    pub fn words(&self) -> String {
        ending_words(self.ending, self.ran)
    }

    /// The 🔔 list's line.
    pub fn listed(&self) -> String {
        format!("{} · {}", self.name(), self.words())
    }

    /// Activity's line.
    pub fn logged(&self) -> String {
        format!("{} — {}", self.name(), self.words())
    }
}

/// What the OSC 133 marks say about the command at the shell prompt, already reduced to its
/// short form: the full command line never leaves the parser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandMark {
    /// A command started; `short` is its short form, if it had a command line to make one from.
    Started { short: Option<String> },
    /// The command ended; `exit` is its status when the shell reported one.
    Ended { exit: Option<i32> },
    /// A new prompt: nothing runs.
    Prompt,
    /// What runs is not known any more (a reattach snapshot); never made by `blocks::advance`.
    Unknown,
}

/// What a mark changed in what runs now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Started(Option<String>),
    Ended(Finished),
    Cleared,
}

/// The command running at a shell prompt now, and when it started.
#[derive(Default)]
pub struct CommandRun {
    running: Option<(Option<String>, Instant)>,
}

impl CommandRun {
    pub fn on_mark(&mut self, mark: CommandMark, now: Instant) -> Option<Change> {
        match mark {
            CommandMark::Started { short } => {
                self.running = Some((short.clone(), now));
                Some(Change::Started(short))
            }
            CommandMark::Ended { exit } => {
                let (short, since) = self.running.take()?;
                Some(Change::Ended(Finished {
                    short,
                    ending: Ending::of(exit),
                    ran: now.saturating_duration_since(since),
                }))
            }
            CommandMark::Prompt | CommandMark::Unknown => {
                self.running.take().map(|_| Change::Cleared)
            }
        }
    }

    /// The running command's short form, if it has one.
    pub fn running(&self) -> Option<&str> {
        self.running.as_ref()?.0.as_deref()
    }

    /// When the command running now started (M11ab: the running chip's time).
    pub fn started(&self) -> Option<Instant> {
        self.running.as_ref().map(|(_, at)| *at)
    }
}

/// `NAME=value` with `NAME` of `[A-Za-z_][A-Za-z0-9_]*`.
pub(crate) fn is_assignment(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else {
        return false;
    };
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// One layer of matching `'…'` or `"…"` removed.
pub(crate) fn unquote(word: &str) -> &str {
    for q in ['\'', '"'] {
        if let Some(inner) = word.strip_prefix(q).and_then(|w| w.strip_suffix(q)) {
            return inner;
        }
    }
    word
}

#[cfg(test)]
#[path = "command_name_tests.rs"]
mod tests;
