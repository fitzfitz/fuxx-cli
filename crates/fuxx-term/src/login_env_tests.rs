use std::time::{Duration, Instant};

use super::{capture_login_env, parse_env};

#[test]
fn the_login_environment_is_parsed_from_env_0() {
    // An rc file that prints before env: its text is not part of the first name.
    let text = "Welcome!\nPATH=/opt/homebrew/bin:/usr/bin\0SSH_AUTH_SOCK=/a b/agent\0\
                    NOTE=two\nlines\0EMPTY=\0SHLVL=2\0PWD=/x\0OLDPWD=/y\0_=/usr/bin/env\0\
                    bad name=1\0=nameless\0no-equals\0trailing junk";
    assert_eq!(
        parse_env(text),
        [
            ("PATH", "/opt/homebrew/bin:/usr/bin"),
            ("SSH_AUTH_SOCK", "/a b/agent"),
            ("NOTE", "two\nlines"),
            ("EMPTY", ""),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
    );
    assert!(parse_env("").is_empty());
}

#[test]
fn the_login_environment_comes_from_the_shell() {
    let dir = fuxx_base::test_temp::dir("fuxx-login-env");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let script = |name: &str, body: &str| {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    };
    // Asked for exactly this: an interactive login shell running `command env -0`.
    let shell = script(
        "shell",
        "[ \"$1 $2\" = \"-ilc command env -0\" ] || exit 3\n\
             read line && exit 4\n\
             printf 'PATH=/opt/homebrew/bin:/usr/bin\\0SSH_AUTH_SOCK=/agent\\0'",
    );
    // Generous: a freshly written script can take seconds to start under a full run.
    let enough = Duration::from_secs(10);
    assert_eq!(
        capture_login_env(shell.as_os_str(), enough),
        Some(vec![
            ("PATH".to_string(), "/opt/homebrew/bin:/usr/bin".to_string()),
            ("SSH_AUTH_SOCK".to_string(), "/agent".to_string()),
        ])
    );
    // A shell that fails, prints nothing, or hangs: none (fuxx's own is used).
    let failing = script("failing", "printf 'A=1\\0'; exit 1");
    assert_eq!(capture_login_env(failing.as_os_str(), enough), None);
    let silent = script("silent", "exit 0");
    assert_eq!(capture_login_env(silent.as_os_str(), enough), None);
    let hung = script("hung", "sleep 30");
    let start = Instant::now();
    assert_eq!(
        capture_login_env(hung.as_os_str(), Duration::from_millis(300)),
        None
    );
    assert!(start.elapsed() < Duration::from_secs(3));
}
