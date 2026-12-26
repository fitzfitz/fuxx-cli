use super::*;
use crate::agent_updates::tests::{NEW, OLD, npm_codex, updates};
use fuxx_agent::updates::{Done, carry_out};
use std::os::unix::fs::PermissionsExt;

/// A `codex` that says the version in `<prefix>/version` and answers its first message (not when that version is in
/// `<prefix>/broken`), and an `npm` beside it that runs `npm` (sh; `$v` is the version it was asked for, `$root` the
/// prefix, `install` puts it there).
fn stand_ins(name: &str, npm: &str) -> (PathBuf, Real) {
    let (prefix, path) = npm_codex(name);
    let root = prefix.display();
    let script = |file: &str, body: String| {
        let file = prefix.join(file);
        std::fs::write(&file, body).unwrap();
        std::fs::set_permissions(&file, PermissionsExt::from_mode(0o755)).unwrap();
    };
    std::fs::write(prefix.join("version"), "0.174.0").unwrap();
    script(
        "lib/node_modules/@openai/codex/bin/codex.js",
        format!(
            "#!/bin/sh\nv=$(cat '{root}/version')\n[ \"$1\" = --version ] && {{ echo \"codex-cli $v\"; exit; }}\n\
             read line\n[ \"$v\" = \"$(cat '{root}/broken' 2>/dev/null)\" ] && exit 1\n\
             echo '{{\"id\":0,\"result\":{{}}}}'\n"
        ),
    );
    script(
        "bin/npm",
        format!(
            "#!/bin/sh\nroot='{root}'\nfor a; do case $a in @openai/codex@*) v=${{a#@openai/codex@}};; esac; done\n\
             install() {{ printf %s \"$v\" > \"$root/version\"; }}\n{npm}\n"
        ),
    );
    let owner = Owner::Npm {
        prefix: prefix.clone(),
    };
    let real = Real::new("codex", updates("codex"), owner).expect("an agent fuxx updates");
    (prefix, real.found(Some(path)))
}

fn update(real: &Real) -> Done {
    carry_out(real, Some(NEW), real.can_pin())
}

#[test]
fn npm_beside_the_program_updates_it() {
    let (prefix, real) = stand_ins(
        "update-works",
        r#"install; echo "$PATH|$PWD" > "$root/ran""#,
    );
    assert_eq!(update(&real), Done::Updated(NEW));
    let ran = std::fs::read_to_string(prefix.join("ran")).unwrap();
    let (path, folder) = ran.trim().split_once('|').unwrap();
    // `node` is found beside npm, and no project's settings are read.
    let first = path.split(':').next().unwrap();
    assert_eq!(first, prefix.join("bin").display().to_string());
    let temp = std::env::temp_dir().canonicalize().unwrap();
    assert_eq!(Path::new(folder).canonicalize().unwrap(), temp);
}

#[test]
fn an_updater_that_fails_says_why() {
    let npm =
        "echo 'npm error code ENOSPC' >&2; echo 'npm error nospc no space left' >&2; exit 228";
    let (_, real) = stand_ins("update-fails", npm);
    let Done::Failed(line) = update(&real) else {
        panic!("it failed");
    };
    assert!(
        line.contains("ENOSPC") || line.contains("no space left"),
        "{line}"
    );
}

#[test]
fn the_version_is_believed_not_the_exit_code() {
    let (_, real) = stand_ins("update-lies-1", "install; exit 1");
    assert_eq!(update(&real), Done::Updated(NEW));
    let (_, real) = stand_ins("update-lies-0", "exit 0");
    let same = "It finished, but the version didn't change";
    assert_eq!(update(&real), Done::Failed(same.into()));
}

#[test]
fn an_updater_that_hangs_is_ended() {
    let (_, real) = stand_ins("update-hangs", "sleep 60");
    let started = std::time::Instant::now();
    let done = update(&real.within(Duration::from_millis(500)));
    let words = "it took over 5 minutes, so fuxx stopped it";
    assert_eq!(done, Done::Failed(words.into()));
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
fn a_version_that_doesnt_answer_is_put_back() {
    let (prefix, real) = stand_ins("update-broken", "install");
    std::fs::write(prefix.join("broken"), "0.180.0").unwrap();
    let back = Done::PutBack {
        bad: NEW,
        back: OLD,
    };
    assert_eq!(update(&real), back);
    assert_eq!(real.version(), Some(OLD));
}
