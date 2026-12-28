use std::slice::from_ref;

use super::*;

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

#[test]
fn a_group_closed_before_stays_closed() {
    let (app, web) = (folder("/app"), folder("/web"));
    let (one, two) = (folder("/wt/one"), folder("/wt/two"));
    let to = |key: &GroupKey| match key {
        GroupKey::Folder(p) if p.starts_with("/wt") => folder("/app"),
        key => key.clone(),
    };
    let before = |keys: &[&GroupKey]| -> Vec<Option<GroupKey>> {
        keys.iter()
            .map(|k| Some((*k).clone()))
            .chain([None])
            .collect()
    };
    let all = before(&[&app, &one, &web]);
    // The project's own group keeps how it was, whatever its worktrees' were.
    assert_eq!(closed_after(from_ref(&app), &all, to), from_ref(&app));
    assert_eq!(closed_after(from_ref(&one), &all, to), []);
    let both = [web.clone(), one.clone(), app.clone()];
    assert_eq!(closed_after(&both, &all, to), [web.clone(), app.clone()]);
    // It had none: closed only if every one of its worktrees' was.
    let all = before(&[&one, &two, &one, &web]);
    let closed = [one.clone(), two.clone()];
    assert_eq!(closed_after(&closed, &all, to), from_ref(&app));
    assert_eq!(closed_after(&closed[..1], &all, to), []);
    // Nothing moves: nothing changes.
    let same = |key: &GroupKey| key.clone();
    assert_eq!(closed_after(&closed, &all, same), closed);
}
