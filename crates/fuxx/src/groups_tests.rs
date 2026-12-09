use super::*;

#[test]
fn the_title_shows_in_a_tooltip_only_when_it_says_more() {
    assert_eq!(
        extra_title("api", Some("me@mac:~/fuxx-cli")),
        Some("me@mac:~/fuxx-cli")
    );
    assert_eq!(extra_title("fuxx-cli", Some("fuxx-cli")), None);
    assert_eq!(extra_title("fuxx-cli", Some("  ")), None);
    assert_eq!(extra_title("fuxx-cli", None), None);
}

#[test]
fn a_new_workspace_is_new_fuxxpace_until_its_terminal_is_named() {
    assert_eq!(workspace_name("╭∩╮"), "New Fuxxpace");
    assert_eq!(workspace_name("claude"), "claude");
    assert_eq!(workspace_name("Chores list"), "Chores list");
}

#[test]
fn auto_name_prefers_user_then_title_then_command_then_preset() {
    let all = |u, t, c, p| auto_name(u, t, c, p);
    assert_eq!(
        all(Some("api"), Some("vim"), Some("pnpm dev"), Some("claude")),
        "api"
    );
    assert_eq!(
        all(Some("  "), Some(" vim "), Some("pnpm dev"), Some("claude")),
        "vim"
    );
    assert_eq!(
        all(None, Some("vim"), Some("pnpm dev"), Some("claude")),
        "vim"
    );
    assert_eq!(
        all(None, None, Some("pnpm dev"), Some("claude")),
        "pnpm dev"
    );
    assert_eq!(all(None, None, Some("  "), Some("claude")), "claude");
    assert_eq!(all(None, None, None, Some("claude")), "claude");
    assert_eq!(all(None, None, None, None), "╭∩╮");
}

fn folder(path: &str) -> GroupKey {
    GroupKey::Folder(path.into())
}

#[test]
fn group_label_adds_the_parent_only_on_a_clash() {
    let (a, b, c) = (
        folder("/w/work/api"),
        folder("/w/home/api"),
        folder("/w/web"),
    );
    assert_eq!(group_label(&a, &[&a, &b, &c]), "api (work)");
    assert_eq!(group_label(&c, &[&a, &b, &c]), "web");
    assert_eq!(group_label(&a, &[&a, &a]), "api");
}

#[test]
fn insert_index_keeps_groups_together() {
    let (a, b) = (folder("/a"), folder("/b"));
    let p = [None, Some(&a), Some(&a), Some(&b)];
    assert_eq!(insert_index(&p, None), 1);
    assert_eq!(insert_index(&p, Some(&a)), 3);
    assert_eq!(insert_index(&p, Some(&b)), 4);
    assert_eq!(insert_index(&p, Some(&folder("/c"))), 4);
    assert_eq!(insert_index(&[], None), 0);
}

#[test]
fn rolled_up_picks_the_most_urgent() {
    // Your report (2026-11-21): a workspace still working shows it, even beside a finished
    // tab — Waiting > Working > Done > Idle.
    assert_eq!(
        rolled_up([Status::Working, Status::Done, Status::Idle]),
        Status::Working
    );
    assert_eq!(rolled_up([Status::Done, Status::Waiting]), Status::Waiting);
    assert_eq!(rolled_up([Status::Idle, Status::Working]), Status::Working);
    assert_eq!(rolled_up([]), Status::Idle);
}

#[test]
fn rows_hide_collapsed_groups() {
    let (a, b) = (folder("/a"), folder("/b"));
    let p = [None, Some(&a), Some(&a), Some(&b)];
    assert_eq!(
        rows(&p, std::slice::from_ref(&a)),
        vec![
            Row::Session {
                index: 0,
                grouped: false
            },
            Row::Header {
                key: a.clone(),
                first: 1,
                len: 2,
                collapsed: true
            },
            Row::Header {
                key: b.clone(),
                first: 3,
                len: 1,
                collapsed: false
            },
            Row::Session {
                index: 3,
                grouped: true
            },
        ]
    );
}

#[test]
fn groups_key_by_folder_or_host() {
    let api = GroupKey::Folder("/w/work/api".into());
    let other_api = GroupKey::Folder("/w/home/api".into());
    let dev = GroupKey::Host("devbox".into());
    let host_api = GroupKey::Host("api".into());
    // A host group is labelled with the host; only folders clash with folders.
    assert_eq!(group_label(&dev, &[&api, &dev]), "devbox");
    assert_eq!(group_label(&api, &[&api, &host_api]), "api");
    assert_eq!(group_label(&api, &[&api, &other_api]), "api (work)");
    // The host wins: an SSH session has no folder group.
    assert_eq!(
        key(Some("devbox"), Some(Path::new("/w/work/api"))),
        Some(dev.clone())
    );
    assert_eq!(key(None, Some(Path::new("/w/work/api"))), Some(api.clone()));
    assert_eq!(key(None, None), None);
    // Ungrouped first, then the groups in first-seen order.
    let keys = [None, Some(&api), Some(&dev), Some(&dev)];
    assert_eq!(insert_index(&keys, None), 1);
    assert_eq!(insert_index(&keys, Some(&api)), 2);
    assert_eq!(insert_index(&keys, Some(&dev)), 4);
    assert_eq!(insert_index(&keys, Some(&GroupKey::Host("new".into()))), 4);
    // A collapsed host hides its sessions.
    assert_eq!(
        rows(&keys, std::slice::from_ref(&dev)),
        vec![
            Row::Session {
                index: 0,
                grouped: false
            },
            Row::Header {
                key: api.clone(),
                first: 1,
                len: 1,
                collapsed: false
            },
            Row::Session {
                index: 1,
                grouped: true
            },
            Row::Header {
                key: dev.clone(),
                first: 2,
                len: 2,
                collapsed: true
            },
        ]
    );
    // A folder and a host of the same name are different groups.
    let same_name = GroupKey::Folder("api".into());
    assert_ne!(same_name, host_api);
    assert_eq!(keys[2], keys[3]);
    // The sessions file keeps collapsed folders and hosts apart; they join back in order.
    assert_eq!(
        collapsed_keys(&[PathBuf::from("/w/work/api")], &["devbox".to_string()]),
        vec![api, dev]
    );
}
