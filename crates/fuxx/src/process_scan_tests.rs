//! Every process fuxx waits on runs under a cap, through the one runner (`fuxx_base::proc`): a
//! blocking `.output()` or `.status()` anywhere else could hang its thread forever (a stuck disk,
//! a dead network, a hung child). Scans every crate's sources, not its tests (Arch 2c).

/// The sources that may wait on a process directly: the runner itself.
const ALLOWED: &[&str] = &["fuxx-base/src/proc.rs"];

/// `crates/<name>/src/**.rs` for every crate, tests left out, as `<name>/src/<path>`.
fn sources() -> Vec<(String, std::path::PathBuf)> {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    let mut stack: Vec<std::path::PathBuf> = std::fs::read_dir(&crates)
        .unwrap()
        .flatten()
        .map(|e| e.path().join("src"))
        .filter(|p| p.is_dir())
        .collect();
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if name != "tests" {
                    stack.push(path);
                }
                continue;
            }
            if name.ends_with(".rs") && !name.ends_with("_tests.rs") && name != "tests.rs" {
                let rel = path.strip_prefix(&crates).unwrap().display().to_string();
                out.push((rel, path));
            }
        }
    }
    out
}

/// A line that waits on a process: `.output()` anywhere, or `.status()` closing a command (alone on
/// its line in a chain, or on the line that makes the `Command`).
fn waits(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or("");
    code.contains(".output()")
        || (code.contains(".status()")
            && (code.trim().starts_with(".status()") || code.contains("Command::new")))
}

#[test]
fn processes_are_waited_on_only_through_the_runner() {
    let mut stray = Vec::new();
    for (rel, path) in sources() {
        if ALLOWED.contains(&rel.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for (i, line) in text.lines().enumerate() {
            if waits(line) {
                stray.push(format!("{rel}:{}", i + 1));
            }
        }
    }
    assert!(
        stray.is_empty(),
        "wait on processes through fuxx_base::proc (it caps them): {stray:#?}"
    );
}
