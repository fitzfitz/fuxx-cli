use super::*;

const HEAD: &str = "1111111111111111111111111111111111111111";

fn listed(path: &str, branch: Option<&str>, main: bool, lock: Option<&str>) -> Listed {
    Listed {
        path: path.into(),
        head: HEAD.into(),
        branch: branch.map(Into::into),
        main,
        lock: lock.map(Into::into),
    }
}

#[test]
fn locks_and_detached_read() {
    let text = format!(
        "worktree /r/app\nHEAD {HEAD}\nbranch refs/heads/main\n\n\
         worktree /r/a\nHEAD {HEAD}\nbranch refs/heads/a\nlocked\n\n\
         worktree /r/b\nHEAD {HEAD}\ndetached\nlocked claude session b (pid 7 start Mon Dec 28 09:37:21 2026)\n\n"
    );
    assert_eq!(
        parse_list(&text),
        [
            listed("/r/app", Some("main"), true, None),
            listed("/r/a", Some("a"), false, Some("")),
            listed(
                "/r/b",
                None,
                false,
                Some("claude session b (pid 7 start Mon Dec 28 09:37:21 2026)")
            ),
        ]
    );
    assert!(parse_list("").is_empty());
}

#[test]
fn odd_names_read_whole() {
    let text = format!(
        "worktree /r/my app\nHEAD {HEAD}\nbranch refs/heads/main\n\n\
         worktree /r/my app/a b\nHEAD {HEAD}\nbranch refs/heads/feat/x/y\n\n"
    );
    assert_eq!(
        parse_list(&text),
        [
            listed("/r/my app", Some("main"), true, None),
            listed("/r/my app/a b", Some("feat/x/y"), false, None),
        ]
    );
}

/// A bare repository has no main folder: its linked worktrees are none of them "main".
#[test]
fn a_bare_main_is_left_out() {
    let text = format!(
        "worktree /r/app.git\nbare\n\nworktree /r/a\nHEAD {HEAD}\nbranch refs/heads/a\n\n\
         worktree /r/gone\nHEAD {HEAD}\nbranch refs/heads/gone\nprunable gitdir file points to non-existent location\n\n"
    );
    assert_eq!(parse_list(&text), [listed("/r/a", Some("a"), false, None)]);
}
