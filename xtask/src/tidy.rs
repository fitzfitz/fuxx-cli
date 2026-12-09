//! `cargo xtask tidy [--strict]`: the architecture report (design 2026-12-09, invariant 5). Lists
//! code files over 800 lines (test files excluded), files whose first non-blank line isn't a
//! `//!` header, files that still hold an inline `mod tests {`, and `#[path]` attributes that
//! point anywhere but a test file. Report-only by default (exit 0); `--strict` exits 1 when any
//! list is non-empty. Owns the scan; must not change any file.

use std::path::{Path, PathBuf};

use crate::size::{count_lines, is_test_file};

/// What `scan` found; every list sorted by path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Report {
    pub(crate) over_800: Vec<(PathBuf, usize)>,
    pub(crate) no_header: Vec<PathBuf>,
    pub(crate) inline_tests: Vec<PathBuf>,
    pub(crate) path_children: Vec<PathBuf>,
}

impl Report {
    pub(crate) fn is_clean(&self) -> bool {
        self.over_800.is_empty()
            && self.no_header.is_empty()
            && self.inline_tests.is_empty()
            && self.path_children.is_empty()
    }
}

/// The value of a `#[path = "…"]` line, if `line` is one.
fn path_attribute(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix("#[path")?.trim_start();
    let rest = rest.strip_prefix('=')?.trim_start().strip_prefix('"')?;
    rest.split('"').next()
}

pub(crate) fn scan(files: &[(PathBuf, String)]) -> Report {
    let mut report = Report::default();
    let mut sorted: Vec<&(PathBuf, String)> = files.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, text) in sorted {
        if is_test_file(path) {
            continue;
        }
        let lines = count_lines(text);
        if lines > 800 {
            report.over_800.push((path.clone(), lines));
        }
        let first = text.lines().find(|l| !l.trim().is_empty());
        if !first.is_some_and(|l| l.trim_start().starts_with("//!")) {
            report.no_header.push(path.clone());
        }
        if text.lines().any(|l| {
            let l = l.trim_start();
            l.starts_with("mod tests {") || l.starts_with("mod tests{")
        }) {
            report.inline_tests.push(path.clone());
        }
        if text
            .lines()
            .filter_map(path_attribute)
            .any(|target| !is_test_file(Path::new(target)))
        {
            report.path_children.push(path.clone());
        }
    }
    report
}

/// Every `.rs` file under the repo's Rust trees (`crates/`, `src/`, `xtask/`), skipping `target/`.
fn rust_files(root: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = ["crates", "src", "xtask"]
        .iter()
        .map(|top| root.join(top))
        .collect();
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            if path.is_dir() {
                if name != "target" && !name.to_string_lossy().starts_with('.') {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "rs")
                && let Ok(bytes) = std::fs::read(&path)
            {
                let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
                out.push((rel, String::from_utf8_lossy(&bytes).into_owned()));
            }
        }
    }
    out
}

fn print_list(title: &str, paths: impl ExactSizeIterator<Item = String>) {
    println!("tidy: {} {title}", paths.len());
    for path in paths {
        println!("  {path}");
    }
}

/// Walks the repo's Rust trees and prints the report; the process's exit code.
pub(crate) fn run(strict: bool) -> i32 {
    let report = scan(&rust_files(&crate::repo_root()));
    let show = |paths: &[PathBuf]| {
        paths
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .into_iter()
    };
    print_list(
        "code files over 800 lines",
        report
            .over_800
            .iter()
            .map(|(p, n)| format!("{} ({n})", p.display()))
            .collect::<Vec<_>>()
            .into_iter(),
    );
    print_list("files without a //! header", show(&report.no_header));
    print_list(
        "files with an inline `mod tests {`",
        show(&report.inline_tests),
    );
    print_list(
        "files with a #[path] child that isn't a test file",
        show(&report.path_children),
    );
    i32::from(strict && !report.is_clean())
}

#[cfg(test)]
#[path = "tidy_tests.rs"]
mod tests;
