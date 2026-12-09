//! The accounts file (Task 1): what it keeps, how ids are given, and that a folder never leaves the accounts root.

use crate::accounts::{AccountId, Accounts, AccountsError};
use proptest::prelude::*;
use std::path::Path;

fn path(name: &str) -> std::path::PathBuf {
    fuxx_base::test_temp::dir(name).join("accounts.json")
}

#[test]
fn a_missing_file_loads_as_no_accounts() {
    let accounts = Accounts::load(&path("accounts-missing")).unwrap();
    assert_eq!(accounts.of("claude").count(), 0);
    assert!(accounts.active_for("claude").is_system());
}

#[test]
fn the_file_round_trips() {
    let file = path("accounts-round-trip");
    let mut accounts = Accounts::default();
    let work = accounts.add("claude", "Work");
    accounts.add("codex", "Personal");
    assert!(accounts.set_active("claude", &work.id));
    accounts.save(&file).unwrap();
    let again = Accounts::load(&file).unwrap();
    assert_eq!(again, accounts);
    assert_eq!(again.active_for("claude"), work.id);
    assert_eq!(
        again
            .of("codex")
            .map(|a| a.label.as_str())
            .collect::<Vec<_>>(),
        ["Personal"]
    );
}

#[test]
fn the_file_and_its_folder_are_private() {
    use std::os::unix::fs::PermissionsExt;
    let file = path("accounts-private");
    Accounts::default().save(&file).unwrap();
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&file), 0o600);
    assert_eq!(mode(file.parent().unwrap()), 0o700, "a folder it makes");
    // An existing folder (fuxx's own config folder) is left as it is.
    let open = fuxx_base::test_temp::dir("accounts-open-folder");
    std::fs::create_dir_all(&open).unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).unwrap();
    Accounts::default()
        .save(&open.join("accounts.json"))
        .unwrap();
    assert_eq!(mode(&open), 0o755);
    assert_eq!(mode(&open.join("accounts.json")), 0o600);
}

#[test]
fn a_broken_file_is_an_error_not_an_empty_list() {
    let file = path("accounts-broken");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "{ not json").unwrap();
    assert!(matches!(
        Accounts::load(&file),
        Err(AccountsError::Read { .. })
    ));
}

#[test]
fn ids_are_unique_and_never_reused() {
    let mut accounts = Accounts::default();
    let a = accounts.add("claude", "A");
    let b = accounts.add("claude", "B");
    assert_ne!(a.id, b.id);
    accounts.remove("claude", &b.id);
    let c = accounts.add("claude", "C");
    assert_ne!(c.id, b.id, "a removed account's id names no new one");
    assert_ne!(c.id, a.id);
    // Another agent's ids don't collide either.
    let other = accounts.add("codex", "X");
    assert!(!accounts.of("claude").any(|x| x.id == other.id));
}

#[test]
fn rename_changes_only_the_label() {
    let mut accounts = Accounts::default();
    let a = accounts.add("gemini", "Old");
    assert!(accounts.rename("gemini", &a.id, "New"));
    let renamed = accounts.get("gemini", &a.id).unwrap();
    assert_eq!((renamed.label.as_str(), &renamed.id), ("New", &a.id));
    assert!(!accounts.rename("gemini", &AccountId::system(), "System?"));
}

#[test]
fn removing_the_active_account_makes_system_active() {
    let mut accounts = Accounts::default();
    let a = accounts.add("claude", "Work");
    accounts.set_active("claude", &a.id);
    assert_eq!(
        accounts.remove("claude", &a.id).map(|x| x.label),
        Some("Work".into())
    );
    assert!(accounts.active_for("claude").is_system());
    assert!(accounts.remove("claude", &a.id).is_none());
}

#[test]
fn only_system_or_a_known_account_can_be_active() {
    let mut accounts = Accounts::default();
    assert!(!accounts.set_active("claude", &AccountId::from_file("a9")));
    assert!(accounts.set_active("claude", &AccountId::system()));
    assert!(accounts.active_for("claude").is_system());
}

#[test]
fn an_account_folder_is_its_agent_and_id_under_the_root() {
    let root = Path::new("/h/.config/fuxx/accounts");
    let mut accounts = Accounts::default();
    let a = accounts.add("claude", "Work");
    let folder = Accounts::folder(root, "claude", &a.id).unwrap();
    assert_eq!(folder, root.join("claude").join(a.id.as_str()));
    assert!(Accounts::folder(root, "claude", &AccountId::system()).is_none());
}

#[test]
fn a_hand_edited_id_never_reaches_outside_the_root() {
    let root = Path::new("/h/.config/fuxx/accounts");
    for bad in ["../../x", "/etc", "", "..", "a/b", "a1/../../..", "system"] {
        assert!(
            Accounts::folder(root, "claude", &AccountId::from_file(bad)).is_none(),
            "{bad:?}"
        );
    }
    for bad in ["../x", "", "/", "a/b"] {
        assert!(
            Accounts::folder(root, bad, &AccountId::from_file("a1")).is_none(),
            "{bad:?}"
        );
    }
}

#[test]
fn a_file_naming_a_bad_id_loads_without_it() {
    let file = path("accounts-bad-id");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(
        &file,
        r#"{"next":3,"list":[{"agent":"claude","id":"../../x","label":"Evil"},{"agent":"claude","id":"a2","label":"Ok"}],"active":{"claude":"../../x"}}"#,
    )
    .unwrap();
    let accounts = Accounts::load(&file).unwrap();
    assert_eq!(
        accounts
            .of("claude")
            .map(|a| a.label.as_str())
            .collect::<Vec<_>>(),
        ["Ok"]
    );
    assert!(accounts.active_for("claude").is_system());
}

proptest! {
    #[test]
    fn any_folder_given_stays_inside_the_root(agent in ".{0,12}", id in ".{0,12}") {
        let root = Path::new("/h/.config/fuxx/accounts");
        if let Some(folder) = Accounts::folder(root, &agent, &AccountId::from_file(&id)) {
            prop_assert!(folder.starts_with(root));
            prop_assert_eq!(folder.components().count(), root.components().count() + 2);
        }
    }
}

#[test]
fn the_store_saves_each_change() {
    let config = fuxx_base::test_temp::dir("accounts-store");
    let mut store = crate::accounts::Store::at(&config);
    let work = store.change(|a| a.add("claude", "Work")).unwrap();
    let again = Accounts::load(&config.join("accounts.json")).unwrap();
    assert_eq!(
        again.get("claude", &work.id).map(|a| a.label.as_str()),
        Some("Work")
    );
    assert_eq!(store.root(), config.join("accounts"));
}

#[test]
fn the_store_never_writes_over_a_file_it_could_not_read() {
    let config = fuxx_base::test_temp::dir("accounts-store-broken");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("accounts.json"), "{ yours, broken").unwrap();
    let mut store = crate::accounts::Store::at(&config);
    assert!(store.change(|a| a.add("claude", "Work")).is_err());
    assert_eq!(store.accounts().of("claude").count(), 0);
    let left = std::fs::read_to_string(config.join("accounts.json")).unwrap();
    assert_eq!(left, "{ yours, broken");
}

/// A hand-edited counter at its top (or an id there) neither overflows nor gives an id twice.
#[test]
fn a_counter_at_its_top_still_gives_new_ids() {
    let file = path("accounts-counter-top");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(
        &file,
        r#"{"next":4294967295,"list":[{"agent":"claude","id":"a4294967295","label":"Top"}]}"#,
    )
    .unwrap();
    let mut accounts = Accounts::load(&file).unwrap();
    let one = accounts.add("claude", "One").id;
    let two = accounts.add("claude", "Two").id;
    let ids: Vec<_> = accounts.of("claude").map(|a| a.id.clone()).collect();
    assert_eq!(ids.len(), 3);
    assert!(one != two && ids.iter().filter(|i| **i == one || **i == two).count() == 2);
    assert!(!ids[1..].contains(&AccountId::from_file("a4294967295")));
}
