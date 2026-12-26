//! The accounts as the app holds them (the review's fixes): what went wrong for the page to say, how a tab starts
//! on its account, and which tab tells the usage.

/// What went wrong is kept for the Agents page to say (not only the log): an unreadable file from the start, a failed
/// change, a reported failure; the next change that works clears it.
#[test]
fn the_store_says_what_went_wrong() {
    let config = fuxx_base::test_temp::dir("accounts-store-problem");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("accounts.json"), "{ broken").unwrap();
    let mut broken = crate::accounts::Store::at(&config);
    assert!(
        broken
            .problem()
            .is_some_and(|p| p.contains("accounts.json"))
    );
    let _ = std::fs::remove_dir_all(&config);
    let mut store = crate::accounts::Store::at(&config);
    assert_eq!(store.problem(), None);
    store.report("Couldn't sign out Work".into());
    assert_eq!(store.problem(), Some("Couldn't sign out Work"));
    store.change(|a| a.add("claude", "Work")).unwrap();
    assert_eq!(store.problem(), None);
    assert!(broken.change(|a| a.add("claude", "Work")).is_err());
    assert!(broken.problem().is_some());
}

/// A tab starts on its account with its folder made (private); while the file can't be read, a restored tab keeps
/// the account it was saved with (its folder from its id) and nothing about it is saved again.
#[test]
fn a_tab_keeps_its_account_while_the_file_cant_be_read() {
    use std::os::unix::fs::PermissionsExt;
    let config = fuxx_base::test_temp::dir("accounts-store-tab");
    let _ = std::fs::remove_dir_all(&config);
    let mut store = crate::accounts::Store::at(&config);
    let work = store.change(|a| a.add("claude", "Work")).unwrap().id;
    store.change(|a| a.set_active("claude", &work)).unwrap();
    let start = store.tab_start(None, "claude");
    assert_eq!((start.id.clone(), start.save), (work.clone(), true));
    let folder = config.join("accounts/claude").join(work.as_str());
    let mode = std::fs::metadata(&folder).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700, "made at the tab's start");
    std::fs::write(config.join("accounts.json"), "{ broken").unwrap();
    let broken = crate::accounts::Store::at(&config);
    let start = broken.tab_start(Some(work.clone()), "claude");
    assert_eq!((start.id, start.save), (work, false));
    assert_eq!(
        start.env,
        vec![(
            "CLAUDE_CONFIG_DIR".to_string(),
            folder.display().to_string()
        )]
    );
    assert!(!broken.tab_start(None, "claude").save);
}

/// A tab tells the agent's usage only while it runs on the agent's active account (another account's limits aren't
/// the ones the usage shows).
#[test]
fn only_a_tab_on_the_active_account_tells_the_usage() {
    let config = fuxx_base::test_temp::dir("accounts-store-active-env");
    let _ = std::fs::remove_dir_all(&config);
    let mut store = crate::accounts::Store::at(&config);
    let work = store.change(|a| a.add("claude", "Work")).unwrap().id;
    let on_work = store.tab_start(Some(work.clone()), "claude").env;
    assert!(store.on_active("claude", &[]), "System is active");
    assert!(!store.on_active("claude", &on_work));
    store.change(|a| a.set_active("claude", &work)).unwrap();
    assert!(store.on_active("claude", &on_work));
    assert!(!store.on_active("claude", &[]));
    // Whose list a tab brings (M11bk), whichever account is active.
    assert_eq!(store.account_of("claude", &on_work), work);
    assert!(store.account_of("claude", &[]).is_system());
    store.change(|a| a.remove("claude", &work)).unwrap();
    assert!(store.account_of("claude", &on_work).is_system());
}
