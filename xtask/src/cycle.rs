//! `cargo xtask cycle`: how tangled the app crate is (Arch 4a). A module is a file or folder at the top of
//! `crates/fuxx/src` (without `main.rs`, the tests and the screenshot scenes); it uses another when a line of its code names
//! `crate::<that module>`. Prints the largest set of modules that all reach each other. Report-only; must not change a file.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::size::{count_lines, is_test_file};

/// One top-level module of the app: its lines of code files, and the modules it names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Module {
    pub(crate) name: String,
    pub(crate) lines: usize,
    pub(crate) uses: BTreeSet<String>,
}

/// `text` without its comments: a line's from `//` on, unless that sits inside a word (`https://`).
fn code_of(text: &str) -> String {
    let mut code = String::with_capacity(text.len());
    for line in text.lines() {
        let cut = line.match_indices("//").map(|(at, _)| at).find(|&at| {
            line[..at]
                .chars()
                .next_back()
                .is_none_or(char::is_whitespace)
        });
        code.push_str(&line[..cut.unwrap_or(line.len())]);
        code.push('\n');
    }
    code
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The word `text` starts with.
fn first_word(text: &str) -> &str {
    let text = text.trim_start();
    text.split(|c| !is_word(c)).next().unwrap_or("")
}

/// What `text` names right after a `crate::`: one word, or each first word of a `{…}` group.
fn named(text: &str, out: &mut BTreeSet<String>) {
    let Some(group) = text.strip_prefix('{') else {
        out.insert(first_word(text).to_string());
        return;
    };
    let mut depth = 0;
    let mut start = 0;
    for (at, c) in group.char_indices() {
        match c {
            '{' => depth += 1,
            '}' | ',' if depth == 0 => {
                out.insert(first_word(&group[start..at]).to_string());
                start = at + 1;
                if c == '}' {
                    return;
                }
            }
            '}' => depth -= 1,
            _ => {}
        }
    }
}

/// The modules of the app's `files` (paths from `crates/fuxx/src`), sorted by name.
pub(crate) fn modules_of(files: &[(PathBuf, String)]) -> Vec<Module> {
    let mut modules: BTreeMap<String, Module> = BTreeMap::new();
    for (path, text) in files {
        let top = path.components().next().unwrap().as_os_str();
        let name = top.to_string_lossy();
        let name = name.trim_end_matches(".rs");
        if is_test_file(path) || name == "main" || name == "ui_shots" {
            continue;
        }
        let module = modules.entry(name.to_string()).or_default();
        module.name = name.to_string();
        module.lines += count_lines(text);
        let code = code_of(text);
        for (at, word) in code.match_indices("crate::") {
            if !code[..at]
                .chars()
                .next_back()
                .is_some_and(|c| is_word(c) || c == '$')
            {
                named(&code[at + word.len()..], &mut module.uses);
            }
        }
    }
    let names: BTreeSet<String> = modules.keys().cloned().collect();
    modules
        .into_values()
        .map(|mut m| {
            m.uses.retain(|u| names.contains(u) && *u != m.name);
            m
        })
        .collect()
}

/// The set of modules, most lines first, that all reach each other; sorted, empty when none do.
pub(crate) fn largest_cycle(modules: &[Module]) -> Vec<String> {
    let by_name: BTreeMap<&str, &Module> = modules.iter().map(|m| (m.name.as_str(), m)).collect();
    let reached = |from: &str| -> BTreeSet<&str> {
        let mut seen = BTreeSet::new();
        let mut stack = vec![from];
        while let Some(at) = stack.pop() {
            for next in by_name.get(at).into_iter().flat_map(|m| &m.uses) {
                if by_name.contains_key(next.as_str()) && seen.insert(next.as_str()) {
                    stack.push(next);
                }
            }
        }
        seen
    };
    let reach: BTreeMap<&str, BTreeSet<&str>> = by_name.keys().map(|n| (*n, reached(n))).collect();
    let lines = |set: &[&str]| -> usize { set.iter().map(|n| by_name[n].lines).sum() };
    reach
        .iter()
        .map(|(name, seen)| -> Vec<&str> {
            let back = seen.iter().filter(|o| reach[*o].contains(name));
            back.copied().collect()
        })
        .filter(|set| set.len() > 1)
        .max_by_key(|set| lines(set))
        .unwrap_or_default()
        .into_iter()
        .map(str::to_string)
        .collect()
}

/// Every `.rs` file under `dir`, its path from `root`.
fn read(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, String)>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            read(root, &path, out);
        } else if path.extension().is_some_and(|e| e == "rs")
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            out.push((path.strip_prefix(root).unwrap().to_path_buf(), text));
        }
    }
}

/// Prints the app's largest cycle; the process's exit code.
pub(crate) fn run() -> i32 {
    let root = crate::repo_root().join("crates/fuxx/src");
    let mut files = Vec::new();
    read(&root, &root, &mut files);
    let modules = modules_of(&files);
    let cycle = largest_cycle(&modules);
    let lines = |of: &dyn Fn(&Module) -> bool| -> usize {
        modules.iter().filter(|m| of(m)).map(|m| m.lines).sum()
    };
    println!(
        "cycle: {} of {} modules, {} of {} lines",
        cycle.len(),
        modules.len(),
        lines(&|m| cycle.contains(&m.name)),
        lines(&|_| true),
    );
    println!("  {}", cycle.join(" "));
    0
}

#[cfg(test)]
#[path = "cycle_tests.rs"]
mod tests;
