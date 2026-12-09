//! Signing in and reading statuses (Task 3): each agent's own sign-in, run in a terminal pointed at the account's
//! folder; its status read the same way, or from its files (Gemini); and the statuses the rows show.

use crate::accounts::{self, AccountId, How, Shown, Status, Statuses};
use std::cell::RefCell;
use std::path::Path;

#[test]
fn each_agent_signs_in_its_own_way() {
    let labels = |agent| {
        accounts::sign_ins(agent)
            .iter()
            .map(|s| s.label)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        labels("claude"),
        ["Claude subscription", "Anthropic Console (API billing)"]
    );
    assert_eq!(
        labels("codex"),
        ["ChatGPT", "API key (paste it, then press Ctrl-D)"]
    );
    assert_eq!(labels("opencode").len(), 1);
    assert_eq!(labels("gemini").len(), 1);
    assert_eq!(labels("agy").len(), 1);
    assert!(labels("my-agent").is_empty());
    assert_eq!(
        accounts::sign_ins("opencode")[0].command,
        ["opencode", "auth", "login"]
    );
}

/// The Agents page says what an added account doesn't share with your own login, in each agent's words.
#[test]
fn each_agent_says_what_an_added_account_leaves_behind() {
    let note = |agent| accounts::account_note(agent).unwrap_or_default();
    assert!(note("claude").contains("MCP servers"));
    assert!(note("codex").contains("config.toml"));
    assert!(note("gemini").contains("settings"));
    assert!(note("opencode").contains("commands it runs"));
    assert_eq!(accounts::account_note("agy"), None);
    assert_eq!(accounts::account_note("my-agent"), None);
}

#[test]
fn signin_runs_the_agents_own_command_in_the_accounts_folder() {
    let folder = Path::new("/h/.config/fuxx/accounts/claude/a0");
    let claude = &accounts::sign_ins("claude")[0];
    assert_eq!(
        accounts::sign_in_line("claude", claude.command, Some(folder)),
        "CLAUDE_CONFIG_DIR='/h/.config/fuxx/accounts/claude/a0' 'claude' 'auth' 'login' '--claudeai' && exit"
    );
    // System: the agent's own login, nothing set.
    assert_eq!(
        accounts::sign_in_line("claude", claude.command, None),
        "'claude' 'auth' 'login' '--claudeai' && exit"
    );
    // A command the agent offered (its own words) is quoted too.
    let odd = ["/opt/my agent/bin/x", "it's"];
    assert_eq!(
        accounts::sign_in_line("agy", &odd, None),
        r"'/opt/my agent/bin/x' 'it'\''s' && exit"
    );
}

/// A tab's classic view types the agent's resume on the tab's account (its env, quoted, in front); System's is as it was.
#[test]
fn a_command_runs_on_the_accounts_env() {
    let env = [("CLAUDE_CONFIG_DIR".to_string(), "/h/my $dir".to_string())];
    assert_eq!(
        accounts::with_env(&env, "claude --resume x"),
        "CLAUDE_CONFIG_DIR='/h/my $dir' claude --resume x"
    );
    assert_eq!(
        accounts::with_env(&[], "claude --resume x"),
        "claude --resume x"
    );
}

/// An agent's folder or an account's made before (by the agent itself, say) is made private too.
#[test]
fn folders_made_before_are_made_private() {
    use std::os::unix::fs::PermissionsExt;
    let root = fuxx_base::test_temp::dir("accounts-loose");
    let _ = std::fs::remove_dir_all(&root);
    let open = std::fs::Permissions::from_mode(0o755);
    std::fs::create_dir_all(root.join("claude/a4")).unwrap();
    std::fs::set_permissions(root.join("claude"), open.clone()).unwrap();
    std::fs::set_permissions(root.join("claude/a4"), open).unwrap();
    accounts::prepare_folder(&root, "claude", &AccountId::from_file("a4")).unwrap();
    for at in ["claude", "claude/a4"] {
        let mode = std::fs::metadata(root.join(at))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o700, "{at}");
    }
}

#[test]
fn an_accounts_folder_is_made_private_and_only_under_the_root() {
    use std::os::unix::fs::PermissionsExt;
    let root = fuxx_base::test_temp::dir("accounts-root");
    let folder = accounts::prepare_folder(&root, "claude", &AccountId::from_file("a3")).unwrap();
    assert_eq!(folder, root.join("claude/a3"));
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!((mode(&root), mode(&folder)), (0o700, 0o700));
    assert!(accounts::prepare_folder(&root, "claude", &AccountId::system()).is_err());
    assert!(accounts::prepare_folder(&root, "claude", &AccountId::from_file("../x")).is_err());
}

/// A command a stand-in runner was asked to run, and its environment.
type Ran = (Vec<String>, Vec<(String, String)>);

fn fixture(name: &str) -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/accounts/fixtures/");
    std::fs::read_to_string(format!("{path}{name}")).unwrap()
}

#[test]
fn a_status_is_read_with_the_accounts_environment() {
    let ran: RefCell<Vec<Ran>> = RefCell::default();
    let run = |argv: &[String], env: &[(String, String)]| {
        ran.borrow_mut().push((argv.to_vec(), env.to_vec()));
        Some(fixture("claude-status-logged-in.json"))
    };
    let folder = Path::new("/h/.config/fuxx/accounts/claude/a0");
    let status = accounts::read_status("claude", Some(folder), Path::new("/h"), &run);
    assert_eq!(
        status,
        Status::LoggedIn {
            who: Some("you@example.com".into()),
            how: How::Subscription
        }
    );
    let ran = ran.borrow();
    assert_eq!(ran[0].0, ["claude", "auth", "status"]);
    assert_eq!(
        ran[0].1,
        [(
            "CLAUDE_CONFIG_DIR".to_string(),
            folder.display().to_string()
        )]
    );
}

#[test]
fn codex_status_is_read_from_its_stderr_too() {
    let run = |argv: &[String], _: &[(String, String)]| {
        assert_eq!(argv[..2], ["sh", "-c"]);
        assert!(argv[2].ends_with("2>&1"), "{argv:?}");
        Some(fixture("codex-status-logged-out.txt"))
    };
    assert_eq!(
        accounts::read_status("codex", None, Path::new("/h"), &run),
        Status::LoggedOut
    );
}

#[test]
fn gemini_status_is_read_from_its_files() {
    let home = fuxx_base::test_temp::dir("gemini-home");
    let never = |_: &[String], _: &[(String, String)]| -> Option<String> {
        panic!("Gemini has no status command")
    };
    assert_eq!(
        accounts::read_status("gemini", None, &home, &never),
        Status::LoggedOut
    );
    let gemini = home.join(".gemini");
    std::fs::create_dir_all(&gemini).unwrap();
    std::fs::write(
        gemini.join("settings.json"),
        fixture("gemini-settings-api-key.json"),
    )
    .unwrap();
    assert_eq!(
        accounts::read_status("gemini", None, &home, &never),
        Status::LoggedIn {
            who: None,
            how: How::ApiKey
        }
    );
    // An added account's files are in its folder, not your home.
    let folder = fuxx_base::test_temp::dir("gemini-account");
    assert_eq!(
        accounts::read_status("gemini", Some(&folder), &home, &never),
        Status::LoggedOut
    );
}

#[test]
fn an_agent_with_no_status_or_a_failed_probe_is_unknown() {
    let never = |_: &[String], _: &[(String, String)]| -> Option<String> {
        panic!("agy has no status command")
    };
    assert_eq!(
        accounts::read_status("agy", None, Path::new("/h"), &never),
        Status::Unknown
    );
    let failed = |_: &[String], _: &[(String, String)]| None;
    assert_eq!(
        accounts::read_status("claude", None, Path::new("/h"), &failed),
        Status::Unknown
    );
}

#[test]
fn a_status_probe_runs_off_the_ui_thread_and_updates_the_row() {
    // The rows' model: a probe begins (the row says Checking), at most once at a time, and its answer replaces it.
    let mut statuses = Statuses::default();
    let work = AccountId::from_file("a0");
    assert_eq!(statuses.shown("claude", &work), Shown::NotChecked);
    assert!(statuses.begin("claude", &work));
    assert!(!statuses.begin("claude", &work), "one probe at a time");
    assert_eq!(statuses.shown("claude", &work), Shown::Checking);
    statuses.finish("claude", &work, Status::LoggedOut);
    assert_eq!(
        statuses.shown("claude", &work),
        Shown::Known(Status::LoggedOut)
    );
    // Checking again keeps what it knew on screen.
    assert!(statuses.begin("claude", &work));
    assert_eq!(
        statuses.shown("claude", &work),
        Shown::Known(Status::LoggedOut)
    );
    assert_eq!(statuses.shown("codex", &work), Shown::NotChecked);
}

/// By hand (`cargo test --bin fuxx real_status_probes -- --ignored --nocapture`): each agent's real status probe on
/// this Mac's own logins (read only).
#[test]
#[ignore = "runs the installed agents"]
fn real_status_probes() {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap());
    for agent in ["claude", "codex", "opencode", "gemini", "agy"] {
        let status = accounts::read_status(agent, None, &home, &crate::accounts::run_command);
        println!("{agent}: {status:?}");
    }
}
