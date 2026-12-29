//! Where a `git` command works: the folder its `-C` names, and the worktree it makes. Pure.

use super::under;

/// `git`'s own options that take the next word.
const VALUE_FLAGS: [&str; 5] = [
    "-c",
    "--git-dir",
    "--work-tree",
    "--namespace",
    "--exec-path",
];
/// `git worktree add`'s.
const ADD_VALUE_FLAGS: [&str; 3] = ["-b", "-B", "--reason"];

/// The folders `git` with `args` works in, run in `here` (none: where the command began).
pub(super) fn git_places(args: &[String], here: Option<&str>) -> Vec<String> {
    let mut args = args.iter().map(String::as_str);
    let mut dir = here.map(String::from);
    let mut found = Vec::new();
    let sub = loop {
        match args.next() {
            Some("-C") => {
                let Some(to) = args.next() else {
                    return found;
                };
                let to = under(dir.as_deref(), to);
                found.push(to.clone());
                dir = Some(to);
            }
            Some(flag) if VALUE_FLAGS.contains(&flag) => {
                args.next();
            }
            Some(flag) if flag.starts_with('-') => {}
            sub => break sub,
        }
    };
    if sub == Some("worktree") && args.next() == Some("add") {
        while let Some(word) = args.next() {
            if ADD_VALUE_FLAGS.contains(&word) {
                args.next();
            } else if !word.starts_with('-') {
                found.push(under(dir.as_deref(), word));
                break;
            }
        }
    }
    found
}
