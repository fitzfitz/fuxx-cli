//! Rules every crate's sources keep (not their tests), checked by scanning them (Arch 2c): one walk
//! (`sources`), one test per rule, each with the few files allowed to break it.
//!
//! - Every process fuxx waits on runs under a cap, through the one runner (`fuxx_base::proc`): a
//!   blocking `.output()` or `.status()` anywhere else could hang its thread forever.
//! - Your home folder is read in one place (`fuxx_base::paths::home`, which treats an empty `HOME`
//!   as unset) and shown as `~` by one helper (`paths::home_relative`).
//! - The time is read in one place (`fuxx_base::clock`): the screenshot scenes freeze it, so a
//!   picture that shows a time is the same every run and on every machine.

/// Each line of every source but the `allowed` ones where `breaks` holds, as `<crate>/src/<path>:<line>`.
fn breaking(allowed: &[&str], breaks: impl Fn(&str) -> bool) -> Vec<String> {
    let mut stray = Vec::new();
    for (rel, path) in sources() {
        if allowed.contains(&rel.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for (i, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            if breaks(code) {
                stray.push(format!("{rel}:{}", i + 1));
            }
        }
    }
    stray
}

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
fn waits(code: &str) -> bool {
    code.contains(".output()")
        || (code.contains(".status()")
            && (code.trim().starts_with(".status()") || code.contains("Command::new")))
}

#[test]
fn processes_are_waited_on_only_through_the_runner() {
    let stray = breaking(&["fuxx-base/src/proc.rs"], waits);
    assert!(
        stray.is_empty(),
        "wait on processes through fuxx_base::proc (it caps them): {stray:#?}"
    );
}

/// A line that reads `$HOME` itself, or turns a path into `~/…` its own way.
fn reads_home(code: &str) -> bool {
    [
        "var_os(\"HOME\")",
        "var(\"HOME\")",
        "env_path(\"HOME\")",
        "home_dir()",
        "fn tildify",
    ]
    .iter()
    .any(|read| code.contains(read))
}

#[test]
fn home_is_read_only_through_paths() {
    let stray = breaking(&["fuxx-base/src/paths.rs"], reads_home);
    assert!(
        stray.is_empty(),
        "read your home folder with fuxx_base::paths::home (and show it with home_relative): {stray:#?}"
    );
}

/// A line that reads the wall clock or the machine's timezone itself.
fn reads_clock(code: &str) -> bool {
    ["SystemTime::now()", "localtime_r(", "local_utc_offset("]
        .iter()
        .any(|read| code.contains(read))
}

#[test]
fn the_time_is_read_only_through_the_clock() {
    let stray = breaking(&["fuxx-base/src/clock.rs"], reads_clock);
    assert!(
        stray.is_empty(),
        "read the time with fuxx_base::clock (scenes freeze it): {stray:#?}"
    );
}
