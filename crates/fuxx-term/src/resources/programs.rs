//! A tab's processes as the programs you know (M11bo): one name per program, its processes counted, `rustc ×3`. Pure.
//!
//! In order: an agent's MCP servers (its direct children in its own process group, each with what runs below it there) are
//! one row; a macOS app's helpers go under the app; `npx` and its like give way to what they run; a script goes by its own
//! name, not `node`'s; anything else by its program's. A plain subcommand joins in (`next dev`, `cargo test`).
//!
//! Must not: keep an argument other than such a word (`process_label` is for hovers), or read processes.

use std::collections::HashMap;

use super::tree::telling_part;
use super::{Cost, Row};
use crate::procs::{Proc, descendants, is_known_agent, program_name};

/// What an agent's MCP servers are called together, and fuxx's own two halves.
const SERVERS: &str = "MCP servers";
const APP: &str = "App";
const SERVICE: &str = "Background service";
/// An agent runs it to keep the Mac awake: the one child of its group that is no server.
const AWAKE: &str = "caffeinate";
/// A subcommand's longest.
const SUBCOMMAND: usize = 12;

/// One program: its processes, summed.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub name: String,
    /// How many of it run: servers for `MCP servers`, else processes (a runner that gave way isn't one).
    pub count: usize,
    pub cost: Cost,
    /// Every process in it: pid and `process_label`.
    pub processes: Vec<(u32, String)>,
    /// Some of its CPU is that of programs it ran, which have ended.
    pub ended: bool,
}

impl Program {
    fn new(name: String) -> Self {
        Self {
            name,
            count: 0,
            cost: Cost::default(),
            processes: Vec::new(),
            ended: false,
        }
    }

    fn add(&mut self, row: &Row) {
        self.cost.footprint += row.footprint;
        self.cost.cpu += row.cpu;
        self.processes.push((row.pid, row.name.clone()));
        self.ended |= row.ended > 0.0;
    }
}

/// `rows` (one tab's) as programs, the one using most CPU first.
pub fn programs(rows: &[Row], procs: &[Proc]) -> Vec<Program> {
    let tree = Tree::new(rows, procs);
    let mut found: Vec<Program> = Vec::new();
    for row in rows {
        let (name, counts) = tree.program(row.pid, &row.name);
        let at = match found.iter().position(|p| p.name == name) {
            Some(at) => at,
            None => {
                found.push(Program::new(name));
                found.len() - 1
            }
        };
        found[at].add(row);
        found[at].count += usize::from(counts);
    }
    found.sort_by(|a, b| b.cost.cpu.total_cmp(&a.cost.cpu));
    found
}

/// fuxx's own `rows`: the app with all it runs, and its background service (`service`) with all it does.
pub fn fuxx_programs(rows: &[Row], procs: &[Proc], service: Option<u32>) -> Vec<Program> {
    let below = service.map_or(Vec::new(), |pid| descendants(procs, pid));
    let of_service = |row: &&Row| Some(row.pid) == service || below.contains(&row.pid);
    let (service, app): (Vec<&Row>, Vec<&Row>) = rows.iter().partition(of_service);
    [(APP, app), (SERVICE, service)]
        .into_iter()
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(name, rows)| {
            let mut program = Program::new(name.into());
            rows.into_iter().for_each(|row| program.add(row));
            program.count = 1;
            program
        })
        .collect()
}

/// The processes of some rows, by pid, and who started whom.
struct Tree<'a> {
    procs: HashMap<u32, &'a Proc>,
    /// Only the rows' own.
    children: HashMap<u32, Vec<u32>>,
}

impl<'a> Tree<'a> {
    fn new(rows: &[Row], procs: &'a [Proc]) -> Self {
        let procs: HashMap<u32, &Proc> = procs.iter().map(|p| (p.pid, p)).collect();
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        for p in rows.iter().filter_map(|r| procs.get(&r.pid)) {
            children.entry(p.ppid).or_default().push(p.pid);
        }
        Self { procs, children }
    }

    /// The program `pid` belongs to, and whether it counts as one of it. `label`: for a process not in the table.
    fn program(&self, pid: u32, label: &str) -> (String, bool) {
        let Some(p) = self.procs.get(&pid) else {
            return (label.into(), true);
        };
        if let Some(server) = self.server(p) {
            return (SERVERS.into(), server == pid);
        }
        match self.gives_way_to(p) {
            Some(to) => (program_label(&to.args), false),
            None => (program_label(&p.args), true),
        }
    }

    /// The MCP server `p` is, or is below: the child of an agent, in the agent's process group all the way up.
    fn server(&self, p: &Proc) -> Option<u32> {
        let mut at = p;
        for _ in 0..self.procs.len() {
            let up = self.procs.get(&at.ppid).filter(|up| up.pgid == p.pgid)?;
            let name = program_name(&at.args);
            if is_known_agent(&name) {
                return None;
            }
            if is_known_agent(&program_name(&up.args)) {
                return (name != AWAKE).then_some(at.pid);
            }
            at = up;
        }
        None
    }

    /// What a runner (or the shell it runs a command in) runs; none for any other process, or while it runs nothing.
    fn gives_way_to(&self, p: &Proc) -> Option<&Proc> {
        let child = |p: &Proc| {
            let first = self.children.get(&p.pid)?.first()?;
            self.procs.get(first).copied()
        };
        let runs = |p: &Proc| runner(&p.args).is_some();
        let shell = |p: &Proc| {
            let up = self.procs.get(&p.ppid);
            up.is_some_and(|up| runs(up))
                && matches!(&*program_name(&p.args), "sh" | "bash" | "zsh")
        };
        if !runs(p) && !shell(p) {
            return None;
        }
        let mut at = child(p)?;
        for _ in 0..self.procs.len() {
            match child(at).filter(|_| runs(at) || shell(at)) {
                Some(next) => at = next,
                None => return Some(at),
            }
        }
        None
    }
}

/// A command line's program, as its row says it.
pub fn program_label(args: &str) -> String {
    let line = args.split("\\012").next().unwrap_or_default();
    let line = line.split('\n').next().unwrap_or_default();
    if let Some(app) = app_name(line) {
        return app.into();
    }
    let name = program_name(line);
    if is_known_agent(&name) {
        return name;
    }
    if let Some(package) = runner(line) {
        return package.map_or(name, String::from);
    }
    let words: Vec<&str> = line.split_whitespace().skip(1).collect();
    let (name, rest) = match script(&name, &words) {
        Some(found) => found,
        None => (plain_name(&name).to_string(), words.as_slice()),
    };
    match rest.first().filter(|w| is_subcommand(w)) {
        Some(sub) => format!("{name} {sub}"),
        None => name,
    }
}

/// The macOS app a program's path is in: the outermost `X.app`, unless it is a framework's own.
fn app_name(line: &str) -> Option<&str> {
    let before = &line[..line.find(".app/Contents/")?];
    let of_the_program =
        before.starts_with('/') && !before.contains(" /") && !before.contains(" -");
    if !of_the_program || before.contains(".framework/") {
        return None;
    }
    before.rsplit('/').next().filter(|name| !name.is_empty())
}

/// Whether `line` runs a package's program (`npx`, `npm exec`…), and that package's name when it says one.
fn runner(line: &str) -> Option<Option<&str>> {
    let mut words = line.split_whitespace();
    let program = words.next()?.rsplit('/').next()?;
    let first = words.clone().next();
    match program {
        "npx" | "bunx" => {}
        "npm" | "pnpm" if matches!(first, Some("exec" | "dlx" | "x")) => {
            words.next();
        }
        _ => return None,
    }
    let package = words.find(|w| !w.starts_with('-'));
    Some(package.map(|word| {
        let name = word.rsplit('/').next().unwrap_or(word);
        name.split('@').next().unwrap_or(name)
    }))
}

/// `python3.13` and `Python` are `python`.
fn plain_name(name: &str) -> &str {
    let is_python = name
        .get(..6)
        .is_some_and(|s| s.eq_ignore_ascii_case("python"));
    if is_python { "python" } else { name }
}

/// The script interpreter `name` runs, and the words after it; none: `name` is no interpreter, or it runs none.
fn script<'a>(name: &str, words: &'a [&'a str]) -> Option<(String, &'a [&'a str])> {
    let name = plain_name(name);
    if !matches!(name, "node" | "bun" | "deno" | "python" | "ruby") {
        return None;
    }
    let mut at = 0;
    while let Some(word) = words.get(at) {
        match *word {
            "-m" => {
                let module = words.get(at + 1)?;
                return Some((format!("{name} {module}"), &[]));
            }
            // Code in the arguments: nothing to name.
            "-e" | "-c" | "-p" | "--eval" | "--print" | "-" => return Some((name.into(), &[])),
            "-r" | "--require" | "--import" | "--loader" => at += 2,
            flag if flag.starts_with('-') => at += 1,
            // `bun run`, `deno task`: a subcommand of its own.
            word if name != "node" && is_subcommand(word) => return None,
            word => {
                let told = telling_part(word).unwrap_or(name);
                return Some((told.into(), &words[at + 1..]));
            }
        }
    }
    None
}

/// A word that says what a program does (`dev`, `test`), not what it does it to.
fn is_subcommand(word: &str) -> bool {
    let plain = |c: char| c.is_ascii_lowercase() || c == ':' || c == '-';
    let begins = word.starts_with(|c: char| c.is_ascii_lowercase());
    word == "--watch" || (begins && word.len() <= SUBCOMMAND && word.chars().all(plain))
}

#[cfg(test)]
#[path = "programs_tests.rs"]
mod tests;
