//! Reading a shell command for the activity view (the agent activity chore): which files it
//! reads, searches or changes, whether it runs a check (tests, a build, a lint) and on what scope.
//! Pure and generic: providers call it for their Bash / run_command tools.

use crate::agent_activity::{Check, CheckWhat, How, Outcome, ToolKind, Touch, derived_words};
use fuxx_base::text::cut;
use fuxx_term::command_name::{WRAPPERS, past_wrapper, short_form};
use fuxx_term::command_name::{is_assignment, unquote};

mod git_places;
mod shell;

use git_places::git_places;
use shell::*;

/// What a command does, as far as its words tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub kind: ToolKind,
    pub touches: Vec<Touch>,
    /// The check it runs: what, and its normalised scope. Several checks in one command are one
    /// compound check: the first one's kind, their scopes joined by ` && ` (so only the same
    /// command clears it); a `cd` before a check is part of its scope (`cd crates/a && cargo test`).
    pub check: Option<(CheckWhat, String)>,
    /// The command's exit code is the check's own: every check is last or followed only by
    /// `&&`, and none feeds a pipe (`; echo done`, `|| true` and `| tail` hide it).
    pub exit_trusted: bool,
    pub derived: String,
    /// The folders it worked in: those it went to (`cd`, git's `-C`), and a worktree it made.
    pub places: Vec<String>,
}

/// The longest command a listing's title names, in characters.
const TITLE_WORDS_MAX: usize = 60;
/// Programs that run the script they are given (a heredoc, or `-c` / `-e` code).
const INTERPRETERS: [&str; 11] = [
    "python", "python3", "node", "ruby", "perl", "sh", "bash", "zsh", "deno", "bun", "python2",
];
const READERS: [&str; 7] = ["cat", "head", "tail", "less", "wc", "nl", "bat"];
const SEARCHERS: [&str; 3] = ["rg", "grep", "ag"];
const LISTERS: [&str; 3] = ["find", "fd", "ls"];
/// Output flags after a bare `--` (the test binary's) a scope leaves out; the `=`-less ones of
/// `OUTPUT_VALUE_FLAGS` take the next word.
const BINARY_OUTPUT_FLAGS: [&str; 4] = ["--nocapture", "--show-output", "-q", "--quiet"];
const OUTPUT_VALUE_FLAGS: [&str; 3] = ["--color", "--test-threads", "--format"];
/// Flags after a bare `--` whose next word is their value, not a filter (`--skip api`, `-D
/// warnings`).
const BINARY_VALUE_FLAGS: [&str; 10] = [
    "--skip",
    "-D",
    "-W",
    "-A",
    "-F",
    "--deny",
    "--warn",
    "--allow",
    "--forbid",
    "--cap-lints",
];
/// Extensions a script's string literal must end in to be read as a file when it holds no `/`.
const KNOWN_EXTS: [&str; 36] = [
    "rs", "toml", "lock", "py", "js", "mjs", "cjs", "ts", "tsx", "jsx", "json", "yaml", "yml",
    "md", "txt", "sh", "go", "c", "h", "cc", "cpp", "hpp", "java", "kt", "swift", "rb", "html",
    "css", "scss", "xml", "sql", "csv", "ini", "cfg", "conf", "log",
];
/// Output flags a check's scope leaves out: they change how it prints, not what it checks.
const OUTPUT_FLAGS: [&str; 7] = [
    "-q",
    "--quiet",
    "-v",
    "-vv",
    "--verbose",
    "--no-fail-fast",
    "-s",
];
/// Flags whose next word is their value (not a filter).
const VALUE_FLAGS: [&str; 12] = [
    "--bin",
    "-p",
    "--package",
    "--test",
    "--features",
    "-F",
    "--example",
    "--target",
    "--manifest-path",
    "-j",
    "--jobs",
    "--profile",
];
/// Search flags whose next word is their value (not the pattern or a file).
const SEARCH_VALUE_FLAGS: [&str; 14] = [
    "-e",
    "-f",
    "-g",
    "--glob",
    "-t",
    "--type",
    "-T",
    "-A",
    "-B",
    "-C",
    "-m",
    "--max-count",
    "--include",
    "--exclude",
];

/// `path` under the folder a `cd` went to, when it is relative.
fn under(dir: Option<&str>, path: &str) -> String {
    match dir {
        Some(d) if !path.starts_with(['/', '~']) => {
            let path = path.strip_prefix("./").unwrap_or(path);
            format!("{}/{path}", d.trim_end_matches('/'))
        }
        _ => path.to_string(),
    }
}

/// What reading `command` finds. An unclosed quote or nothing readable is a plain run.
pub fn read_command(command: &str) -> Reading {
    let Some(segments) = segments(command) else {
        return plain_run(command);
    };
    let mut scan = Scan::default();
    for (si, seg) in segments.iter().enumerate() {
        scan.segment(si, seg);
    }
    scan.reading(command, &segments)
}

/// A command read as a plain run: its own short form as its words.
fn plain_run(command: &str) -> Reading {
    Reading {
        kind: ToolKind::Execute,
        touches: Vec::new(),
        check: None,
        exit_trusted: true,
        derived: derived_words(
            ToolKind::Execute,
            &[],
            None,
            &short_form(command).unwrap_or_default(),
        ),
        places: Vec::new(),
    }
}

/// A change whose lines aren't known.
fn unknown_change() -> How {
    How::Changed {
        plus: None,
        minus: None,
        at: None,
    }
}

/// What reading a command's segments finds so far (`read_command`).
#[derive(Default)]
struct Scan {
    touches: Vec<Touch>,
    /// Each check: its kind, its scope, the folder a `cd` before it went to, and its segment.
    checks: Vec<(CheckWhat, String, Option<String>, usize)>,
    /// The folder a `cd` went to, for the segments after it.
    dir: Option<String>,
    deleted: bool,
    moved: bool,
    change: bool,
    script: bool,
    searched: bool,
    listed: bool,
    read: bool,
    /// The first search's pattern.
    pattern: String,
    /// A listing's command, in its words (`ls nope`): what a listing says it ran.
    listing: Option<String>,
    /// The folders it went to and the worktree it made, in order.
    places: Vec<String>,
}

impl Scan {
    /// `path` touched `how`, once.
    fn add(&mut self, path: &str, how: How) {
        let t = Touch {
            path: path.to_string(),
            how,
        };
        if !self.touches.contains(&t) {
            self.touches.push(t);
        }
    }

    /// Segment `si`: its `>` targets, then its program (a check, or what it reads and changes).
    fn segment(&mut self, si: usize, seg: &Segment) {
        let here = self.dir.clone();
        let at = |p: &str| under(here.as_deref(), p);
        for out in seg.outs.iter().filter(|o| looks_like_path(o)) {
            self.add(&at(out), unknown_change());
            self.change = true;
        }
        let Some(pi) = program_at(&seg.words) else {
            return;
        };
        let words = &seg.words[pi..];
        if let Some((what, runner)) = check_of(words) {
            self.checks.push((what, scope_of(runner), here, si));
            return;
        }
        self.program(words, seg, here.as_deref());
    }

    /// A program run in a segment (`words`: it and its arguments), `here` the folder it runs in.
    fn program(&mut self, words: &[String], seg: &Segment, here: Option<&str>) {
        let program = words[0].rsplit('/').next().unwrap_or_default();
        let args = &words[1..];
        let paths: Vec<String> = args
            .iter()
            .filter(|a| looks_like_path(a))
            .map(|a| under(here, a))
            .collect();
        match program {
            "cd" => {
                self.dir = args
                    .iter()
                    .find(|a| !a.starts_with('-'))
                    .map(|to| under(here, to));
                self.places.extend(self.dir.clone());
            }
            "git" => self.places.extend(git_places(args, here)),
            p if READERS.contains(&p) => {
                self.read = true;
                paths
                    .iter()
                    .for_each(|a| self.add(a, How::Read { lines: None }));
            }
            "sed" => self.sed(args, here),
            p if SEARCHERS.contains(&p) => self.search(args, here),
            p if LISTERS.contains(&p) => {
                self.listed = true;
                self.listing.get_or_insert_with(|| words.join(" "));
            }
            "tee" | "touch" => {
                paths.iter().for_each(|a| self.add(a, unknown_change()));
                self.change = true;
            }
            "cp" => {
                if let Some(dest) = paths.last() {
                    self.add(dest, unknown_change());
                    self.change = true;
                }
            }
            "rm" => {
                paths.iter().for_each(|a| self.add(a, unknown_change()));
                self.deleted = true;
            }
            "mv" => {
                paths.iter().for_each(|a| self.add(a, unknown_change()));
                self.moved = true;
            }
            p if INTERPRETERS.contains(&p) => self.interpreted(seg, args, here),
            _ => {}
        }
    }

    /// `sed`: in place, a change (at its line, when its script names one); else a read of its
    /// lines.
    fn sed(&mut self, args: &[String], here: Option<&str>) {
        let (inplace, script_text, files) = sed_parts(args);
        let address = script_text.as_deref().map(sed_address).unwrap_or_default();
        for f in files.iter().map(|f| under(here, f)) {
            if inplace {
                self.change = true;
                let at = match address {
                    Address::Line(n) => Some(n),
                    _ => None,
                };
                self.add(
                    &f,
                    How::Changed {
                        plus: None,
                        minus: None,
                        at,
                    },
                );
            } else {
                self.read = true;
                let lines = match address {
                    Address::Range(a, b) => Some((a, b)),
                    Address::Line(n) => Some((n, n)),
                    Address::None => None,
                };
                self.add(&f, How::Read { lines });
            }
        }
    }

    /// A search (`rg`, `grep`, `ag`): its pattern (the first one's), and the files it searched.
    fn search(&mut self, args: &[String], here: Option<&str>) {
        self.searched = true;
        let (found, files) = search_parts(args);
        if self.pattern.is_empty() {
            self.pattern = found.unwrap_or_default();
        }
        for f in files {
            self.add(&under(here, f), How::Searched { matches: None });
        }
    }

    /// An interpreter running a script (a heredoc, `-c` or `-e` code): the paths its string
    /// literals name.
    fn interpreted(&mut self, seg: &Segment, args: &[String], here: Option<&str>) {
        let code = args
            .iter()
            .position(|a| a == "-c" || a == "-e")
            .and_then(|i| args.get(i + 1));
        for text in seg.body.iter().chain(code) {
            self.script = true;
            literals(text)
                .iter()
                .filter(|l| script_path(l))
                .for_each(|l| self.add(&under(here, l), How::ScriptTouched));
        }
    }

    /// What the command does most: a check, then a delete, a move, a change, a script, a search
    /// or listing, a read; else it runs.
    fn kind(&self, check: bool) -> ToolKind {
        if check {
            ToolKind::Execute
        } else if self.deleted {
            ToolKind::Delete
        } else if self.moved {
            ToolKind::Move
        } else if self.change {
            ToolKind::Edit
        } else if self.script {
            ToolKind::Execute
        } else if self.searched || self.listed {
            ToolKind::Search
        } else if self.read {
            ToolKind::Read
        } else {
            ToolKind::Execute
        }
    }

    /// The reading of the whole command (`segments` its segments): its kind, touches, check,
    /// whether its exit code is the check's, and its words.
    fn reading(self, command: &str, segments: &[Segment]) -> Reading {
        let exit_trusted = self.checks.iter().all(|&(.., si)| {
            segments[si].sep != Sep::Pipe
                && segments[si..]
                    .iter()
                    .all(|s| matches!(s.sep, Sep::And | Sep::End))
        });
        let check = compound(&self.checks);
        let kind = self.kind(check.is_some());
        let probe = check
            .as_ref()
            .map(|(what, scope): &(CheckWhat, String)| Check {
                what: *what,
                scope: scope.clone(),
                outcome: Outcome::Unknown,
            });
        let derived = match kind {
            ToolKind::Search if !self.searched => derived_words(
                ToolKind::Execute,
                &[],
                None,
                &self
                    .listing
                    .map(|l| cut(&l, TITLE_WORDS_MAX))
                    .unwrap_or_default(),
            ),
            ToolKind::Search => derived_words(kind, &self.touches, None, &self.pattern),
            ToolKind::Execute if check.is_none() && !self.script => {
                return Reading {
                    kind,
                    touches: self.touches,
                    places: self.places,
                    ..plain_run(command)
                };
            }
            _ => derived_words(kind, &self.touches, probe.as_ref(), ""),
        };
        Reading {
            kind,
            touches: self.touches,
            check,
            exit_trusted,
            derived,
            places: self.places,
        }
    }
}

/// One check for a command's checks: the first one's kind and their scopes joined by ` && `,
/// each led by `cd <folder>` when a `cd` before it went somewhere new.
fn compound(checks: &[(CheckWhat, String, Option<String>, usize)]) -> Option<(CheckWhat, String)> {
    let (what, ..) = checks.first()?;
    let mut parts: Vec<String> = Vec::new();
    let mut was: Option<&str> = None;
    for (_, scope, dir, _) in checks {
        if let Some(d) = dir.as_deref().filter(|d| Some(*d) != was) {
            parts.push(format!("cd {d}"));
        }
        was = dir.as_deref();
        parts.push(scope.clone());
    }
    Some((*what, parts.join(" && ")))
}

/// The checks a scope names, in order (one for a plain scope, more for a compound one).
pub fn scope_checks(scope: &str) -> Vec<CheckWhat> {
    scope_parts(scope)
        .filter_map(|part| {
            let words: Vec<String> = part.split_whitespace().map(String::from).collect();
            check_of(&words).map(|(what, _)| what)
        })
        .collect()
}

/// A scope's check commands, without its `cd` parts.
fn scope_parts(scope: &str) -> impl Iterator<Item = &str> {
    scope.split(" && ").filter(|p| !p.starts_with("cd "))
}

/// Whether a script's string literal names a file: path-like, not a sed `s/…/…/` expression,
/// and holding a `/` or ending in a known extension (`'os.path'` and `'utf-8'` are words).
fn script_path(lit: &str) -> bool {
    let sed = lit.strip_prefix('s').and_then(|rest| {
        let d = rest.chars().next().filter(|c| !c.is_alphanumeric())?;
        (rest.matches(d).count() >= 3).then_some(())
    });
    looks_like_path(lit)
        && sed.is_none()
        && (lit.contains('/')
            || lit
                .rsplit_once('.')
                .is_some_and(|(_, ext)| KNOWN_EXTS.contains(&ext.to_ascii_lowercase().as_str())))
}

/// Where the program is among `words`: after `NAME=value` assignments and wrappers
/// (`sudo`, `env`, `time` …) with their options.
fn program_at(words: &[String]) -> Option<usize> {
    let mut i = 0;
    loop {
        while words.get(i).is_some_and(|w| is_assignment(w)) {
            i += 1;
        }
        let w = words.get(i)?;
        if WRAPPERS.contains(&w.rsplit('/').next().unwrap_or_default()) {
            i = past_wrapper(words, i);
            continue;
        }
        return (!w.is_empty()).then_some(i);
    }
}

/// The check `words` (from the program on) run, and the words from its runner on
/// (`npx jest api` → `jest api`; `python -m pytest x` → `pytest x`).
fn check_of(words: &[String]) -> Option<(CheckWhat, &[String])> {
    let program = words.first()?.rsplit('/').next().unwrap_or_default();
    let sub = |from: usize| {
        words[from..]
            .iter()
            .position(|w| !w.starts_with('-') && !w.starts_with('+'))
            .map(|i| (from + i, words[from + i].as_str()))
    };
    match program {
        "cargo" => match sub(1)?.1 {
            "test" | "nextest" => Some((CheckWhat::Tests, words)),
            "build" | "check" => Some((CheckWhat::Build, words)),
            "clippy" => Some((CheckWhat::Lint, words)),
            "fmt" if words.iter().any(|w| w == "--check") => Some((CheckWhat::Lint, words)),
            _ => None,
        },
        "pytest" | "py.test" | "jest" | "vitest" => Some((CheckWhat::Tests, words)),
        "python" | "python3" => {
            let m = words.iter().position(|w| w == "-m")?;
            (words.get(m + 1)? == "pytest").then(|| (CheckWhat::Tests, &words[m + 1..]))
        }
        "go" => match sub(1)?.1 {
            "test" => Some((CheckWhat::Tests, words)),
            "build" => Some((CheckWhat::Build, words)),
            "vet" => Some((CheckWhat::Lint, words)),
            _ => None,
        },
        "npx" | "pnpx" | "bunx" => check_of(&words[sub(1)?.0..]),
        "npm" | "pnpm" | "yarn" | "bun" => {
            let (at, word) = sub(1)?;
            match word {
                "test" | "t" => Some((CheckWhat::Tests, words)),
                "run" if words.get(at + 1).is_some_and(|w| w == "test") => {
                    Some((CheckWhat::Tests, words))
                }
                "exec" | "dlx" | "x" => check_of(&words[at + 1..]),
                _ if program != "npm" => check_of(&words[at..]),
                _ => None,
            }
        }
        _ => None,
    }
}

/// A check's scope, normalised so two runs of the same check compare equal: the runner, its
/// target flags and filters, and what follows a bare `--` (`-- cli::`, `--skip api`, `-D
/// warnings` narrow or tighten it); not output flags, redirects or leading assignments.
pub fn scope_of(words: &[String]) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut binary = false;
    let mut words = words
        .iter()
        .map(|w| unquote(w))
        .skip_while(|w| is_assignment(w));
    while let Some(w) = words.next() {
        if w == "--" && !binary {
            binary = true;
            kept.push(w);
            continue;
        }
        if binary {
            if BINARY_OUTPUT_FLAGS.contains(&w) || w.contains('>') || w.contains('<') {
                continue;
            }
            if let Some(flag) = OUTPUT_VALUE_FLAGS
                .iter()
                .find(|f| w == **f || w.starts_with(&format!("{f}=")))
            {
                if w == *flag {
                    words.next();
                }
                continue;
            }
            kept.push(w);
            continue;
        }
        if w.contains('>') || w.contains('<') || w.starts_with('+') || OUTPUT_FLAGS.contains(&w) {
            continue;
        }
        if w.starts_with("--color") || w.starts_with("--message-format") {
            if !w.contains('=') {
                words.next();
            }
            continue;
        }
        kept.push(w);
    }
    if kept.last() == Some(&"--") {
        kept.pop();
    }
    kept.join(" ")
}

/// A scope's filter: its words past the runner and its subcommands, without flags and their
/// values (`cargo test --bin fuxx cli::` → `cli::`; `-- --skip api` → nothing); a compound
/// scope's filters joined.
pub fn scope_filter(scope: &str) -> String {
    scope_parts(scope)
        .map(part_filter)
        .filter(|f| !f.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn part_filter(scope: &str) -> String {
    let mut words = scope.split_whitespace().skip(1).peekable();
    while words.peek().is_some_and(|w| {
        [
            "test", "build", "check", "clippy", "fmt", "vet", "run", "nextest",
        ]
        .contains(w)
    }) {
        words.next();
    }
    let mut kept = Vec::new();
    let mut binary = false;
    while let Some(w) = words.next() {
        if w == "--" {
            binary = true;
        } else if VALUE_FLAGS.contains(&w) && !binary || binary && BINARY_VALUE_FLAGS.contains(&w) {
            words.next();
        } else if !w.starts_with('-') {
            kept.push(w);
        }
    }
    kept.join(" ")
}

/// Whether a word names a file: not a flag, number, URL, glob or device, and either holds a `/`
/// or ends in an extension.
pub fn looks_like_path(word: &str) -> bool {
    if word.is_empty()
        || word.starts_with('-')
        || word.contains("://")
        || word.starts_with("/dev/")
        || word.parse::<f64>().is_ok()
        || word
            .chars()
            .any(|c| c.is_whitespace() || "*?[]{}$%=<>|&;()`'\"\\".contains(c))
    {
        return false;
    }
    if word.contains('/') {
        return word.chars().any(|c| c.is_alphanumeric());
    }
    match word.rsplit_once('.') {
        Some((stem, ext)) => {
            !ext.is_empty()
                && ext.len() <= 10
                && ext.chars().all(|c| c.is_ascii_alphanumeric())
                && ext.chars().any(|c| c.is_ascii_alphabetic())
                && (!stem.is_empty() || ext.len() > 1)
        }
        None => false,
    }
}

#[derive(Clone, Copy, Default)]
enum Address {
    #[default]
    None,
    Line(u32),
    Range(u32, u32),
}

/// sed's `-i`, its script and its files.
fn sed_parts(args: &[String]) -> (bool, Option<String>, Vec<&String>) {
    let (mut inplace, mut script, mut files) = (false, None, Vec::new());
    let mut it = args.iter().peekable();
    while let Some(a) = it.next() {
        let letters = a
            .strip_prefix('-')
            .filter(|f| !f.starts_with('-'))
            .map(|f| {
                f.split(|c: char| !c.is_ascii_alphabetic())
                    .next()
                    .unwrap_or("")
            });
        if letters.is_some_and(|l| l.contains('i')) || a.starts_with("--in-place") {
            inplace = true;
            if it.peek().is_some_and(|n| n.is_empty()) {
                it.next(); // macOS `sed -i '' …`
            }
        } else if a == "-e" || a == "--expression" {
            script = it.next().cloned();
        } else if a.starts_with('-') || a.is_empty() {
        } else if script.is_none() {
            script = Some(a.clone());
        } else if looks_like_path(a) {
            files.push(a);
        }
    }
    (inplace, script, files)
}

/// A sed script's leading address: `543s/…/` → line 543; `80,400p` → lines 80–400.
fn sed_address(script: &str) -> Address {
    let digits = |s: &str| -> (Option<u32>, usize) {
        let n: String = s.chars().take_while(char::is_ascii_digit).collect();
        (n.parse().ok(), n.len())
    };
    let (Some(a), len) = digits(script) else {
        return Address::None;
    };
    let rest = &script[len..];
    match rest.strip_prefix(',') {
        Some(tail) => match digits(tail) {
            (Some(b), _) => Address::Range(a, b),
            _ => Address::Line(a),
        },
        None => Address::Line(a),
    }
}

/// A search's pattern and the files it searches.
fn search_parts(args: &[String]) -> (Option<String>, Vec<&String>) {
    let (mut pattern, mut files) = (None, Vec::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "-e" || a == "--regexp" {
            pattern = it.next().cloned();
        } else if SEARCH_VALUE_FLAGS.contains(&a.as_str()) {
            it.next();
        } else if a.starts_with('-') {
        } else if pattern.is_none() {
            pattern = Some(a.clone());
        } else if looks_like_path(a) {
            files.push(a);
        }
    }
    (pattern, files)
}

#[cfg(test)]
mod tests;
