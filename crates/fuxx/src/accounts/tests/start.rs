//! Starting agents with an account (Task 2): the environment that points each agent at an account's folder (note 97),
//! and the account a tab keeps.

use crate::accounts::{self, AccountId, Accounts};
use crate::agent_tab::layout::AgentLayout;
use fuxx_terminal_ui::layout as terminal_layout;
use fuxx_workspace::model::{Model, SavedWorkspace};
use fuxx_workspace::tab::TabData;
use std::path::{Path, PathBuf};

const FOLDER: &str = "/h/.config/fuxx/accounts/x/a0";

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn claude_account_sets_claude_config_dir() {
    let env = accounts::env_for("claude", Path::new(FOLDER));
    assert_eq!(env, pairs(&[("CLAUDE_CONFIG_DIR", FOLDER)]));
}

#[test]
fn codex_account_sets_codex_home() {
    let env = accounts::env_for("codex", Path::new(FOLDER));
    assert_eq!(env, pairs(&[("CODEX_HOME", FOLDER)]));
}

#[test]
fn gemini_account_sets_gemini_cli_home() {
    let env = accounts::env_for("gemini", Path::new(FOLDER));
    assert_eq!(
        env,
        pairs(&[
            ("GEMINI_CLI_HOME", FOLDER),
            ("GEMINI_FORCE_FILE_STORAGE", "true")
        ])
    );
    // Never this one: it sends Google logins to the one Keychain item every folder shares (note 97).
    assert!(
        !env.iter()
            .any(|(k, _)| k == "GEMINI_FORCE_ENCRYPTED_FILE_STORAGE")
    );
}

#[test]
fn opencode_account_sets_xdg_data_and_state() {
    let env = accounts::env_for("opencode", Path::new(FOLDER));
    assert_eq!(
        env,
        pairs(&[
            ("XDG_DATA_HOME", &format!("{FOLDER}/data")),
            ("XDG_STATE_HOME", &format!("{FOLDER}/state")),
        ])
    );
}

#[test]
fn system_sets_nothing() {
    let root = Path::new("/h/.config/fuxx/accounts");
    let mut list = Accounts::default();
    let work = list.add("claude", "Work");
    assert!(accounts::start_env(&list, root, "claude", &AccountId::system()).is_empty());
    assert_eq!(
        accounts::start_env(&list, root, "claude", &work.id),
        pairs(&[(
            "CLAUDE_CONFIG_DIR",
            &format!("/h/.config/fuxx/accounts/claude/{}", work.id.as_str())
        )])
    );
    // An id not (or no longer) on the list starts nothing special either.
    assert!(accounts::start_env(&list, root, "claude", &AccountId::from_file("a9")).is_empty());
}

#[test]
fn agy_and_added_agents_have_system_only() {
    for agent in ["agy", "my-agent", "nobody"] {
        assert!(
            accounts::env_for(agent, Path::new(FOLDER)).is_empty(),
            "{agent}"
        );
        assert!(!accounts::can_add(agent), "{agent}");
    }
    for agent in ["claude", "codex", "opencode", "gemini"] {
        assert!(accounts::can_add(agent), "{agent}");
    }
}

fn agent(provider: &str) -> Box<dyn TabData> {
    crate::agent_tab::tab_item::AgentData {
        provider: provider.into(),
        cwd: PathBuf::from("/p"),
        conversation: None,
        mode: None,
        title: None,
        model: None,
        effort: None,
        classic: None,
        account: None,
        handle: None,
        renamed: None,
        worked: None,
    }
    .boxed()
}

#[test]
fn a_tab_keeps_its_account_after_a_switch() {
    let mut list = Accounts::default();
    let work = list.add("claude", "Work");
    list.set_active("claude", &work.id);
    let mut m = Model::new();
    let tab = m.new_workspace(0, agent("claude+native")).unwrap().tab;
    // A new tab takes the active account, and keeps it.
    let first = accounts::account_for_tab(m.agent_account(tab), "claude", &list);
    assert_eq!(first, work.id);
    assert!(m.set_agent_account(tab, Some(first)));
    list.set_active("claude", &AccountId::system());
    assert_eq!(
        accounts::account_for_tab(m.agent_account(tab), "claude", &list),
        work.id
    );
    // Saved with the tab: a restart starts it on the same account.
    let (saved, active) = terminal_layout::to_saved(&m, |_| None);
    let json = serde_json::to_string(&saved).unwrap();
    assert!(
        json.contains(&format!(r#""account":"{}""#, work.id.as_str())),
        "{json}"
    );
    let back: Vec<SavedWorkspace> = serde_json::from_str(&json).unwrap();
    let m2 = crate::terminal_host::from_saved(&back, active, &[]);
    let tab2 = crate::agent_tab::tab_item::agent_tabs(&m2, m2.workspaces()[0].id)[0];
    assert_eq!(
        accounts::account_for_tab(m2.agent_account(tab2), "claude", &list),
        work.id
    );
}

#[test]
fn a_tab_saved_before_accounts_stays_on_system() {
    let mut list = Accounts::default();
    let work = list.add("claude", "Work");
    list.set_active("claude", &work.id);
    let mut m = Model::new();
    m.new_workspace(0, agent("claude"));
    let (saved, active) = terminal_layout::to_saved(&m, |_| None);
    let json = serde_json::to_string(&saved).unwrap();
    assert!(!json.contains("account"), "{json}");
    let m2 = crate::terminal_host::from_saved(
        &serde_json::from_str::<Vec<SavedWorkspace>>(&json).unwrap(),
        active,
        &[],
    );
    let tab = crate::agent_tab::tab_item::agent_tabs(&m2, m2.workspaces()[0].id)[0];
    assert!(accounts::account_for_tab(m2.agent_account(tab), "claude", &list).is_system());
}

#[test]
fn a_tab_whose_account_was_removed_starts_on_system() {
    let mut list = Accounts::default();
    let work = list.add("claude", "Work");
    list.remove("claude", &work.id);
    assert!(accounts::account_for_tab(Some(work.id), "claude", &list).is_system());
}

#[test]
fn the_account_goes_with_its_tab() {
    let mut m = Model::new();
    let tab = m.new_workspace(0, agent("claude")).unwrap().tab;
    assert!(m.set_agent_account(tab, Some(AccountId::system())));
    assert!(
        !m.set_agent_account(tab, Some(AccountId::system())),
        "already so"
    );
    m.close_tab(tab);
    assert_eq!(m.agent_account(tab), None);
}
