#[test]
fn a_new_terminal_follows_where_the_current_one_is() {
    let reported = Path::new("/w/my-app/src");
    let polled = Path::new("/w/my-app");
    // The shell's own report wins; the process look-up is the fallback.
    assert_eq!(
        folder_to_follow(false, Some(reported), Some(polled)),
        Some(reported.to_path_buf())
    );
    assert_eq!(
        folder_to_follow(false, None, Some(polled)),
        Some(polled.to_path_buf())
    );
    assert_eq!(folder_to_follow(false, None, None), None);
    // An SSH terminal's folder is on its host: nothing to follow here.
    assert_eq!(folder_to_follow(true, Some(reported), Some(polled)), None);
}

use super::{
    ZshIntegration, daemon_create, folder_to_follow, helper_plugins_on, scripting_env, session_env,
    starts_window_move, window_title, with_temp,
};
use crate::restore::SavedSession;
use fuxx_agent::presets::Preset;
use fuxx_term::pty::apply_env;
use gpui::MouseButton;
use portable_pty::CommandBuilder;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::Path;

#[test]
fn only_a_held_left_button_starts_a_window_move() {
    assert!(starts_window_move(Some(MouseButton::Left)));
    assert!(!starts_window_move(None));
    assert!(!starts_window_move(Some(MouseButton::Right)));
}

#[test]
fn scripting_variables_follow_whether_this_fuxx_serves_the_socket() {
    let ours = Path::new("/me/Library/Application Support/fuxx/fuxx.sock");
    let exe = Path::new("/apps/fuxx.app/Contents/MacOS");
    for serving in [true, false] {
        // Inherited: as if this fuxx was started from a session of another fuxx.
        for inherited in [true, false] {
            let mut cmd = CommandBuilder::new("sh");
            cmd.env_clear();
            cmd.env("PATH", "/usr/bin");
            if inherited {
                cmd.env("FUXX_SOCKET", "/other/fuxx.sock");
                cmd.env("FUXX_SESSION", "s2");
            }
            let env = scripting_env(
                serving.then_some(ours),
                Some(7),
                Some(exe),
                Some(OsStr::new("/usr/bin")),
                None,
            );
            apply_env(&mut cmd, &env);
            let var = |k: &str| cmd.get_env(k).map(|v| v.to_string_lossy().into_owned());
            let case = format!("serving {serving}, inherited {inherited}");
            if serving {
                assert_eq!(var("FUXX_SOCKET").as_deref(), ours.to_str(), "{case}");
                assert_eq!(var("FUXX_SESSION").as_deref(), Some("s7"), "{case}");
                assert_eq!(
                    var("PATH").as_deref(),
                    Some("/usr/bin:/apps/fuxx.app/Contents/MacOS"),
                    "{case}"
                );
            } else {
                assert_eq!(var("FUXX_SOCKET"), None, "{case}");
                assert_eq!(var("FUXX_SESSION"), None, "{case}");
                assert_eq!(var("PATH").as_deref(), Some("/usr/bin"), "{case}");
            }
        }
    }
}

#[test]
fn an_ssh_session_starts_from_the_login_environment() {
    let ours = Path::new("/me/fuxx.sock");
    let exe = Path::new("/apps/fuxx.app/Contents/MacOS");
    let login = [
        ("PATH".to_string(), "/opt/homebrew/bin:/usr/bin".to_string()),
        ("SSH_AUTH_SOCK".to_string(), "/agent".to_string()),
    ];
    let env = session_env(
        Some(ours),
        Some(4),
        Some(exe),
        Some(&login),
        false,
        None,
        None,
    );
    assert_eq!(env.base.as_deref(), Some(&login[..]));
    let var = |k: &str| {
        env.set
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.as_str())
    };
    // The login PATH, with fuxx's folder at the end.
    assert_eq!(
        var("PATH"),
        Some("/opt/homebrew/bin:/usr/bin:/apps/fuxx.app/Contents/MacOS")
    );
    assert_eq!(var("FUXX_SESSION"), Some("s4"));
    // Without it (a local session, or none read): fuxx's own, as before.
    let own = session_env(Some(ours), Some(4), Some(exe), None, false, None, None);
    assert!(own.base.is_none());
    let path = std::env::var("PATH").unwrap_or_default();
    let expected = if path.is_empty() {
        exe.display().to_string()
    } else {
        format!("{path}:{}", exe.display())
    };
    assert_eq!(
        own.set.iter().find(|(k, _)| k == "PATH").map(|(_, v)| v),
        Some(&expected)
    );
}

#[test]
fn an_enabled_helper_injects_plugins_even_with_command_blocks_off() {
    use fuxx_plugins::source::Installed;
    let helper = fuxx_plugins::store::Record {
        id: "h".into(),
        name: "H".into(),
        version: "1".into(),
        description: None,
        repo: "o/r".into(),
        installed: Installed::Tag("v1".into()),
        themes: Vec::new(),
        installed_at: 0,
        enabled: true,
        bin: Some("bin".into()),
        engine: None,
        zsh: vec!["a.zsh".into()],
        settings: vec![],
    };
    let p = crate::plugins::Plugins {
        records: vec![helper],
        ..Default::default()
    };
    assert!(!helper_plugins_on(None));
    assert!(helper_plugins_on(Some(&p)));
    let env = session_env(
        None,
        None,
        None,
        None,
        true,
        Some(ZshIntegration {
            dir: Path::new("/i"),
            marks: false,
            plugins: helper_plugins_on(Some(&p)),
            cards: false,
        }),
        None,
    );
    let shell = std::env::var_os("SHELL").unwrap_or_default();
    if Path::new(&shell).file_name() == Some(OsStr::new("zsh")) {
        assert!(
            env.set
                .iter()
                .any(|(k, v)| k == "FUXX_ZSH_PLUGINS" && v == "1")
        );
    }
}

/// The window restores its terminals as it opens, so the plugins must be set before it does.
#[test]
fn main_sets_up_plugins_before_opening_the_window() {
    let main = include_str!("main.rs");
    let init = main.find("plugins::init(cx)").expect("plugins::init call");
    let open = main.find(".open_window(").expect("open_window call");
    assert!(init < open, "plugins::init must run before open_window");
}

/// The temp-files chore: a tab's own temp folder is its `TMPDIR`, with the trailing slash;
/// without one (an SSH tab), `TMPDIR` is left as it is.
#[test]
fn with_temp_sets_tmpdir_when_given() {
    let ours = Path::new("/me/fuxx.sock");
    let env = || session_env(Some(ours), Some(4), None, None, true, None, None);
    let dir = Path::new("/r/terminal-1796400000-1");
    let given = with_temp(env(), Some(dir));
    let tmpdir: Vec<_> = given.set.iter().filter(|(k, _)| k == "TMPDIR").collect();
    assert_eq!(tmpdir.len(), 1);
    assert_eq!(tmpdir[0].1, "/r/terminal-1796400000-1/");
    let none = with_temp(env(), None);
    assert_eq!(none.set, env().set);
    assert!(!none.remove.contains(&"TMPDIR"));
}

#[test]
fn session_env_injects_only_a_login_shell() {
    let ours = Path::new("/me/fuxx.sock");
    let i = Some(ZshIntegration {
        dir: Path::new("/i"),
        marks: true,
        plugins: false,
        cards: false,
    });
    let keys = |env: &fuxx_term::pty::ShellEnv| -> Vec<String> {
        env.set.iter().map(|(k, _)| k.clone()).collect()
    };
    // Not a login shell (SSH's `ssh`, a program): nothing added.
    let program = session_env(Some(ours), Some(4), None, None, false, i, None);
    assert!(!keys(&program).iter().any(|k| k.contains("ZDOTDIR")));
    // No integration (off, or not installed): nothing added either.
    let off = session_env(Some(ours), Some(4), None, None, true, None, None);
    assert_eq!(off.set, program.set);
    // A login shell: what `env_for` gives for `$SHELL`, after the rest; nothing removed.
    let login = session_env(Some(ours), Some(4), None, None, true, i, None);
    let shell = std::env::var_os("SHELL").unwrap_or_default();
    let zdotdir = std::env::var_os("ZDOTDIR");
    let added = fuxx_term::shell_integration::env_for(
        Path::new(&shell),
        zdotdir.as_deref(),
        true,
        false,
        false,
        Some(Path::new("/i")),
    );
    assert_eq!(login.set[..program.set.len()], program.set[..]);
    assert_eq!(login.set[program.set.len()..], added[..]);
    // Only a stray saved ZDOTDIR is removed, and only when you have none.
    let mut removed = program.remove.clone();
    if !added.is_empty() && zdotdir.is_none() {
        removed.push("FUXX_ZSH_ZDOTDIR");
    }
    assert_eq!(login.remove, removed);
    if Path::new(&shell).file_name() == Some(OsStr::new("zsh")) {
        assert!(keys(&login).contains(&"ZDOTDIR".to_string()));
    }
}

/// Auto-opens (chore after M11ar): the shim folder first on `PATH` (once, even when the
/// inherited `PATH` has it already), `BROWSER` its `fuxx-browser`, and `FUXX_SHIMS` for the
/// zsh integration. Not serving: none of it, and an inherited `FUXX_SHIMS` or agent tab goes.
#[test]
fn a_terminal_gets_the_shims_first_and_its_browser() {
    let ours = Path::new("/me/fuxx.sock");
    let exe = Path::new("/apps/fuxx.app/Contents/MacOS");
    let shims = Path::new("/me/.local/share/fuxx/shims");
    let inherited = OsStr::new("/usr/bin:/me/.local/share/fuxx/shims:/bin");
    let env = scripting_env(Some(ours), Some(4), Some(exe), Some(inherited), Some(shims));
    let var = |k: &str| {
        env.set
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.as_str())
    };
    assert_eq!(
        var("PATH"),
        Some(
            "/me/.local/share/fuxx/shims:/usr/bin:/bin:\
                 /apps/fuxx.app/Contents/MacOS"
        )
    );
    assert_eq!(
        var("BROWSER"),
        Some("/me/.local/share/fuxx/shims/fuxx-browser")
    );
    assert_eq!(var("FUXX_SHIMS"), shims.to_str());
    // An SSH session's login PATH gets them too (its remote shell doesn't).
    let login = [("PATH".to_string(), "/usr/bin".to_string())];
    let ssh = session_env(
        Some(ours),
        Some(4),
        None,
        Some(&login),
        false,
        None,
        Some(shims),
    );
    let path = ssh
        .set
        .iter()
        .find(|(k, _)| k == "PATH")
        .map(|(_, v)| v.as_str());
    assert_eq!(path, Some("/me/.local/share/fuxx/shims:/usr/bin"));
    let off = scripting_env(None, Some(4), Some(exe), Some(inherited), Some(shims));
    assert!(off.set.is_empty());
    assert!(off.remove.contains(&"FUXX_SHIMS"));
    assert!(off.remove.contains(&"FUXX_AGENT_TAB"));
}

#[test]
fn a_daemon_session_gets_its_id_from_the_daemon_not_the_window() {
    let ours = Path::new("/me/fuxx.sock");
    let exe = Path::new("/apps/fuxx.app/Contents/MacOS");
    let env = scripting_env(
        Some(ours),
        None,
        Some(exe),
        Some(OsStr::new("/usr/bin")),
        None,
    );
    let keys: Vec<&str> = env.set.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["FUXX_SOCKET", "PATH"]);
    assert!(env.remove.is_empty());
    // Not serving: both still removed (the daemon then drops FUXX_SESSION too).
    let off = scripting_env(None, None, Some(exe), None, None);
    assert!(off.set.is_empty());
    assert_eq!(
        off.remove,
        [
            "FUXX_SOCKET",
            "FUXX_SESSION",
            "FUXX_SHIMS",
            "FUXX_AGENT_TAB"
        ]
    );
}

/// A reopen starts where the terminal last was, while that folder exists; else where it
/// started (M11u). Its agent is typed in either way.
#[test]
fn a_reopened_terminal_starts_where_it_last_was() {
    let tmp = std::env::temp_dir();
    let saved = SavedSession {
        project: Some(tmp.clone()),
        cwd: Some(tmp.join("fuxx-no-such-folder-m11u")),
        preset: Some(Preset {
            name: "claude".into(),
            command: "claude".into(),
        }),
        ..SavedSession::default()
    };
    assert_eq!(
        super::start_in(&saved, true),
        (Some(tmp.clone()), Some("claude".into())),
        "gone: where it started"
    );
    let here = SavedSession {
        cwd: Some(Path::new("/").to_path_buf()),
        ..saved
    };
    assert_eq!(
        super::start_in(&here, false),
        (Some(Path::new("/").to_path_buf()), None)
    );
}

#[test]
fn a_daemon_create_carries_the_session_as_spawn_would_start_it() {
    let saved = SavedSession {
        name: Some("api".into()),
        project: Some("/x/api".into()),
        preset: Some(Preset {
            name: "claude".into(),
            command: "claude --resume".into(),
        }),
        daemon_id: None,
        ssh: None,
        color: None,
        cwd: None,
        agent: None,
    };
    let env = BTreeMap::from([("A".to_string(), "1".to_string())]);
    let c = daemon_create(
        Some(Path::new("/x/api")),
        Some("claude --resume"),
        env.clone(),
        &saved,
    );
    assert_eq!(c.cwd.as_deref(), Some("/x/api"));
    assert_eq!(c.startup.as_deref(), Some("claude --resume"));
    assert_eq!(c.env, env);
    assert_eq!((c.dims.cols, c.dims.rows), (80, 24));
    assert_eq!(c.name.as_deref(), Some("api"));
    assert_eq!(c.project.as_deref(), Some("/x/api"));
    assert_eq!(c.preset.as_deref(), Some("claude"));
    // A plain session in home: nothing but the env.
    let plain = daemon_create(None, None, BTreeMap::new(), &SavedSession::default());
    assert_eq!(
        (
            plain.cwd,
            plain.startup,
            plain.name,
            plain.project,
            plain.preset
        ),
        (None, None, None, None, None)
    );
}

#[test]
fn notification_and_title_text() {
    assert_eq!(window_title(3, "claude"), "fuxx \u{2014} #3 claude");
}
