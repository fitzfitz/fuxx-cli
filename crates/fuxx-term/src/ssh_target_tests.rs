use super::*;

// Recorded from `ssh -G` (trimmed to the lines that matter plus a few neighbours).
const PLAIN: &str = "host devbox\nuser alice\nhostname example.com\nport 22\n\
        controlmaster false\ncontrolpersist no\nserveralivecountmax 3\nserveraliveinterval 0\n";
const CONFIGURED: &str = "host build\nuser bob\nhostname build.internal\nport 22\n\
        controlmaster auto\ncontrolpath /home/bob/.ssh/cm-%C\ncontrolpersist 600\n\
        serveralivecountmax 3\nserveraliveinterval 30\n";

fn target(host: &str, tmux: bool) -> SshTarget {
    SshTarget {
        host: host.to_string(),
        tmux,
        tmux_name: None,
    }
}

fn v(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

#[test]
fn validate_host_refuses_options_and_control_text() {
    for bad in ["", "   ", "-oProxyCommand=x", "a b", "h\nx", "h\tx"] {
        assert!(validate_host(bad).is_err(), "{bad:?} should be refused");
    }
    assert_eq!(validate_host("h;rm"), Ok("h;rm".to_string()));
    assert_eq!(validate_host(" user@host "), Ok("user@host".to_string()));
}

#[test]
fn parse_effective_reads_recorded_output() {
    assert_eq!(
        parse_effective(PLAIN),
        Effective {
            user: Some("alice".into()),
            hostname: Some("example.com".into()),
            has_control_master: false,
            has_keepalive: false,
        }
    );
    assert_eq!(
        parse_effective(CONFIGURED),
        Effective {
            user: Some("bob".into()),
            hostname: Some("build.internal".into()),
            has_control_master: true,
            has_keepalive: true,
        }
    );
    assert_eq!(parse_effective(""), Effective::default());
}

#[test]
fn git_hosts_are_hidden() {
    let git_user = parse_effective("user git\nhostname code.example.com\n");
    let github = parse_effective("user alice\nhostname github.com\n");
    assert!(is_git_host(&git_user));
    assert!(is_git_host(&github));
    assert!(is_git_host(&parse_effective("hostname GitHub.com\n")));
    assert!(!is_git_host(&parse_effective(PLAIN)));
}

#[test]
fn tmux_names_are_safe() {
    assert_eq!(tmux_session_name("my agent!"), "my_agent_");
    assert_eq!(tmux_session_name(&"a".repeat(40)), "a".repeat(32));
    assert_eq!(tmux_session_name(""), "session");
}

#[test]
fn argv_adds_reuse_and_keepalive_only_when_unset() {
    let dir = Path::new("/tmp/fuxx-501");
    let plain = parse_effective(PLAIN);
    let configured = parse_effective(CONFIGURED);

    assert_eq!(
        ssh_argv(&target("devbox", false), "n", &plain, Some(dir)),
        v(&[
            "ssh",
            "-t",
            "-o",
            "ControlMaster=auto",
            "-o",
            "ControlPath=/tmp/fuxx-501/%C",
            "-o",
            "ControlPersist=10m",
            "-o",
            "ServerAliveInterval=20",
            "-o",
            "ServerAliveCountMax=2",
            "--",
            "devbox"
        ])
    );
    assert_eq!(
        ssh_argv(&target("devbox", true), "my agent!", &plain, Some(dir)),
        v(&[
            "ssh",
            "-t",
            "-o",
            "ControlMaster=auto",
            "-o",
            "ControlPath=/tmp/fuxx-501/%C",
            "-o",
            "ControlPersist=10m",
            "-o",
            "ServerAliveInterval=20",
            "-o",
            "ServerAliveCountMax=2",
            "--",
            "devbox",
            "tmux",
            "new",
            "-A",
            "-s",
            "fuxx-my_agent_"
        ])
    );
    // No shared-connection folder: keepalive only.
    assert_eq!(
        ssh_argv(&target("devbox", false), "n", &plain, None),
        v(&[
            "ssh",
            "-t",
            "-o",
            "ServerAliveInterval=20",
            "-o",
            "ServerAliveCountMax=2",
            "--",
            "devbox"
        ])
    );
    // Everything already configured: nothing added.
    assert_eq!(
        ssh_argv(&target("build", false), "n", &configured, Some(dir)),
        v(&["ssh", "-t", "--", "build"])
    );
    assert_eq!(
        ssh_argv(&target("build", true), "", &configured, Some(dir)),
        v(&[
            "ssh",
            "-t",
            "--",
            "build",
            "tmux",
            "new",
            "-A",
            "-s",
            "fuxx-session"
        ])
    );
}
