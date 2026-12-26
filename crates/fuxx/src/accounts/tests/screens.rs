//! The screens' state (Task 4): the Agents page's rows, Add account's sign-in tab, Remove's question and what it
//! deletes, the popover's switch, and an agent tab's Log in.

use crate::accounts::{self, AccountId, Accounts, How, Shown, SignInWaits, Status, Wait};
use fuxx_workspace::model::TabId;
use std::path::Path;

fn logged_in(who: &str, how: How) -> Shown {
    Shown::Known(Status::LoggedIn {
        who: Some(who.into()),
        how,
    })
}

#[test]
fn a_row_per_status() {
    let mut list = Accounts::default();
    let work = list.add("claude", "Work");
    list.set_active("claude", &work.id);
    let rows = accounts::rows(&list, "claude", |id| {
        if id.is_system() {
            Shown::Known(Status::LoggedOut)
        } else {
            logged_in("me@work.example", How::Subscription)
        }
    });
    let shown: Vec<(&str, &str, bool)> = rows
        .iter()
        .map(|r| (r.label.as_str(), r.status.as_str(), r.active))
        .collect();
    assert_eq!(
        shown,
        [
            ("System", "Not logged in", false),
            ("Work", "Logged in as me@work.example · subscription", true),
        ]
    );
    assert!(rows[0].id.is_system() && rows[0].logged_out);
    assert!(!rows[1].logged_out);
    // Every other status in words.
    let words = |shown: &Shown| accounts::status_words("claude", shown);
    assert_eq!(words(&Shown::NotChecked), "Checking…");
    assert_eq!(words(&Shown::Checking), "Checking…");
    assert_eq!(words(&Shown::Known(Status::Unknown)), "Status not known");
    assert_eq!(
        words(&logged_in("me@x.example", How::Console)),
        "Logged in as me@x.example · Console (API billing)"
    );
    // Claude's `api_key` is a key in your environment: it beats any login, and the row says so.
    assert_eq!(
        words(&Shown::Known(Status::LoggedIn {
            who: None,
            how: How::ApiKey
        })),
        "Logged in · an API key in your environment is used"
    );
    assert_eq!(
        accounts::status_words(
            "gemini",
            &Shown::Known(Status::LoggedIn {
                who: None,
                how: How::ApiKey
            })
        ),
        "Logged in · API key"
    );
}

#[test]
fn a_new_account_is_named_by_its_number() {
    let mut list = Accounts::default();
    assert_eq!(accounts::next_label(&list, "codex"), "Account 2");
    list.add("codex", "Account 2");
    assert_eq!(accounts::next_label(&list, "codex"), "Account 3");
    assert_eq!(accounts::next_label(&list, "claude"), "Account 2");
}

#[test]
fn add_account_opens_a_terminal_tab_with_the_sign_in() {
    let folder = Path::new("/h/.config/fuxx/accounts/codex/a0");
    let way = &accounts::sign_ins("codex")[0];
    let launch = accounts::sign_in_launch(
        "codex",
        way.command,
        Some(folder),
        "Codex — Account 2",
        Path::new("/h"),
    );
    assert!(launch.run_preset, "the sign-in runs at once");
    let preset = launch.saved.preset.expect("a sign-in");
    assert_eq!(preset.name, "Log in: Codex — Account 2");
    assert_eq!(
        preset.command,
        accounts::sign_in_line("codex", way.command, Some(folder))
    );
    // In your home folder: never a project of yours.
    assert_eq!(launch.saved.project, None);
    assert_eq!(launch.saved.cwd.as_deref(), Some(Path::new("/h")));
}

#[test]
fn remove_asks_first() {
    let work = AccountId::from_file("a0");
    let mut asking = accounts::RemoveAsk::default();
    assert!(!asking.confirm("claude", &work), "nothing asked yet");
    asking.ask("claude", &work);
    assert!(asking.is_asking("claude", &work));
    assert!(!asking.is_asking("codex", &work));
    assert!(asking.confirm("claude", &work));
    assert!(!asking.is_asking("claude", &work), "asked once");
    asking.ask("claude", &work);
    asking.cancel();
    assert!(!asking.confirm("claude", &work));
}

#[test]
fn remove_signs_out_in_the_folder_then_deletes_only_it() {
    let root = fuxx_base::test_temp::dir("accounts-remove");
    let mut list = Accounts::default();
    let work = list.add("claude", "Work");
    let removal = accounts::plan_removal(&list, &root, "claude", &work.id).expect("an account");
    let folder = root.join("claude").join(work.id.as_str());
    assert_eq!(removal.folder, folder);
    assert_eq!(
        removal.sign_out.as_deref(),
        Some(&["claude".to_string(), "auth".into(), "logout".into()][..])
    );
    assert_eq!(
        removal.env,
        [(
            "CLAUDE_CONFIG_DIR".to_string(),
            folder.display().to_string()
        )]
    );
    // System, or an id not on the list: nothing to remove.
    assert!(accounts::plan_removal(&list, &root, "claude", &AccountId::system()).is_none());
    assert!(accounts::plan_removal(&list, &root, "claude", &AccountId::from_file("a9")).is_none());
    // The folder goes; nothing outside the accounts folder does.
    std::fs::create_dir_all(folder.join(".claude")).unwrap();
    accounts::delete_folder(&root, &folder).unwrap();
    assert!(!folder.exists() && root.exists());
    let outside = fuxx_base::test_temp::dir("accounts-outside");
    std::fs::create_dir_all(&outside).unwrap();
    assert!(accounts::delete_folder(&root, &outside).is_err());
    assert!(accounts::delete_folder(&root, &root).is_err());
    assert!(accounts::delete_folder(&root, &root.join("claude/../..")).is_err());
    assert!(outside.exists());
    // A link in its place is never followed.
    let link = root.join("claude").join("a1");
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    assert!(accounts::delete_folder(&root, &link).is_err());
    assert!(outside.exists());
}

#[test]
fn the_popover_switch_changes_the_active_account_and_new_tabs_use_it() {
    let config = fuxx_base::test_temp::dir("accounts-switch");
    let mut store = accounts::Store::at(&config);
    let work = store.change(|a| a.add("claude", "Work")).unwrap();
    let choices = accounts::rows(store.accounts(), "claude", |_| Shown::NotChecked);
    assert_eq!(choices.len(), 2);
    assert!(choices[0].active, "System until you switch");
    assert!(store.change(|a| a.set_active("claude", &work.id)).unwrap());
    assert_eq!(
        accounts::account_for_tab(None, "claude", store.accounts()),
        work.id
    );
    // Saved at once: the next run starts new tabs on it too.
    let again = accounts::Store::at(&config);
    assert_eq!(
        accounts::account_for_tab(None, "claude", again.accounts()),
        work.id
    );
}

#[test]
fn the_tabs_log_in_appears_on_a_login_needed_error() {
    let claude = "Claude isn't logged in: run `claude` in a terminal and type /login";
    assert!(accounts::needs_login("claude", claude));
    assert!(accounts::needs_login(
        "claude",
        &format!("Couldn't start Claude: {claude}")
    ));
    assert!(!accounts::needs_login("claude", "Overloaded"));
    assert!(
        !accounts::needs_login("my-agent", claude),
        "another agent's words"
    );
    assert!(accounts::needs_login(
        "codex",
        "Codex isn't logged in: run `codex login` in a terminal"
    ));
    // What it runs: the login the agent offered (its own words), else its own sign-in.
    let offered = vec![vec!["opencode".to_string(), "auth".into(), "login".into()]];
    assert_eq!(
        accounts::login_command("opencode", &offered),
        Some(offered[0].clone())
    );
    assert_eq!(
        accounts::login_command("codex", &[]),
        Some(vec!["codex".to_string(), "login".into()])
    );
    assert_eq!(accounts::login_command("my-agent", &[]), None);
}

#[test]
fn its_message_is_sent_once_the_status_reads_logged_in() {
    let tab = TabId(4);
    let mut waits = SignInWaits::default();
    waits.opened(
        7,
        Wait {
            agent: "claude".into(),
            account: AccountId::system(),
            tab: Some(tab),
        },
    );
    assert!(waits.ended(8).is_none(), "another terminal");
    let wait = waits.ended(7).expect("its sign-in ended");
    assert!(waits.ended(7).is_none(), "once");
    assert_eq!(accounts::retry_tab(&wait, &Status::LoggedOut), None);
    let logged_in = Status::LoggedIn {
        who: None,
        how: How::Subscription,
    };
    assert_eq!(accounts::retry_tab(&wait, &logged_in), Some(tab));
    // An agent fuxx can't ask (agy): the sign-in closed its tab, so it went through.
    assert_eq!(accounts::retry_tab(&wait, &Status::Unknown), Some(tab));
    let page = Wait { tab: None, ..wait };
    assert_eq!(accounts::retry_tab(&page, &logged_in), None);
}

/// A sign-out that failed keeps the folder (its login may still be there) and says so; Remove again deletes it anyway.
/// With nothing to sign out, the folder goes at once.
#[test]
fn a_failed_sign_out_keeps_the_folder_until_you_remove_again() {
    assert!(accounts::delete_after(None, false));
    assert!(accounts::delete_after(Some(true), false));
    assert!(!accounts::delete_after(Some(false), false));
    assert!(accounts::delete_after(Some(false), true));
}

/// Remove never runs a sign-out without the account's environment (it would sign out your own login).
#[test]
fn remove_never_signs_out_your_own_login() {
    let mut list = Accounts::default();
    let odd = list.add("agy", "Hand-written");
    let root = fuxx_base::test_temp::dir("accounts-remove-own");
    assert!(accounts::plan_removal(&list, &root, "agy", &odd.id).is_none());
}

/// A link anywhere on the way (the accounts folder, an agent's) is never followed into.
#[test]
fn delete_follows_no_link_on_the_way() {
    let base = fuxx_base::test_temp::dir("accounts-links");
    let _ = std::fs::remove_dir_all(&base);
    let outside = base.join("outside");
    std::fs::create_dir_all(outside.join("a1")).unwrap();
    let root = base.join("accounts");
    std::fs::create_dir_all(&root).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("claude")).unwrap();
    assert!(accounts::delete_folder(&root, &root.join("claude/a1")).is_err());
    assert!(outside.join("a1").exists());
    let linked_root = base.join("linked");
    std::os::unix::fs::symlink(&outside, &linked_root).unwrap();
    assert!(accounts::delete_folder(&linked_root, &linked_root.join("a1")).is_err());
    assert!(outside.join("a1").exists());
    let _ = std::fs::remove_dir_all(&base);
}

/// A sign-in only into an account on the list (System always): a tab still on a removed account can't make a login
/// fuxx no longer shows or removes.
#[test]
fn a_removed_account_cant_be_signed_in() {
    let mut list = Accounts::default();
    let work = list.add("claude", "Work").id;
    assert!(accounts::can_sign_in(&list, "claude", &AccountId::system()));
    assert!(accounts::can_sign_in(&list, "claude", &work));
    assert!(
        !accounts::can_sign_in(&list, "codex", &work),
        "another agent's"
    );
    list.remove("claude", &work);
    assert!(!accounts::can_sign_in(&list, "claude", &work));
}

/// A tab's second Log in replaces its first: when either terminal ends, the tab is retried once, not twice.
#[test]
fn a_tabs_newer_sign_in_replaces_its_older_one() {
    let wait = |tab| Wait {
        agent: "claude".into(),
        account: AccountId::system(),
        tab,
    };
    let mut waits = SignInWaits::default();
    waits.opened(7, wait(Some(TabId(4))));
    waits.opened(8, wait(None));
    waits.opened(9, wait(Some(TabId(4))));
    assert!(waits.ended(7).is_none(), "replaced");
    assert!(waits.ended(8).is_some(), "the Agents page's stays");
    assert!(waits.ended(9).is_some());
}

/// The Welcome card: a built-in agent found on the PATH says whether it is logged in (its active
/// account): Log in when not, who when it is; nothing while unknown or not found.
#[test]
fn login_line_follows_the_active_accounts_status() {
    use crate::agent_detect::Found;
    use accounts::{ACCOUNTS, LOG_IN, Login, login_line};
    let out = Shown::Known(Status::LoggedOut);
    let me = Shown::Known(Status::LoggedIn {
        who: Some("me@example.com".into()),
        how: How::Subscription,
    });
    let key = Shown::Known(Status::LoggedIn {
        who: None,
        how: How::ApiKey,
    });
    assert_eq!(login_line(Found::Yes, Some(&out)), Login::NotLoggedIn);
    assert_eq!(
        login_line(Found::Yes, Some(&me)),
        Login::LoggedIn("Logged in as me@example.com".into())
    );
    assert_eq!(
        login_line(Found::Yes, Some(&key)),
        Login::LoggedIn("Logged in".into())
    );
    assert_eq!(login_line(Found::No, Some(&out)), Login::Nothing);
    assert_eq!(login_line(Found::Checking, Some(&out)), Login::Nothing);
    assert_eq!(
        login_line(Found::Yes, Some(&Shown::Checking)),
        Login::Nothing
    );
    assert_eq!(
        login_line(Found::Yes, Some(&Shown::Known(Status::Unknown))),
        Login::Nothing
    );
    assert_eq!(
        login_line(Found::Yes, None),
        Login::Nothing,
        "not an agent fuxx knows"
    );
    assert_eq!(LOG_IN, "Log in");
    assert_eq!(ACCOUNTS, "Accounts\u{2026}");
    // By its program: `claude --model sonnet` is Claude's; aider isn't one fuxx knows.
    assert_eq!(
        accounts::agent_of_command("claude --model sonnet"),
        Some("claude")
    );
    assert_eq!(accounts::agent_of_command("codex"), Some("codex"));
    assert_eq!(accounts::agent_of_command("aider"), None);
}
