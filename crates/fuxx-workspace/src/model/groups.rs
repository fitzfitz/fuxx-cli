//! The sidebar's groups: what a group is for (a folder or a host), its label, where a new workspace goes so groups stay
//! together, and the rows as listed. Pure, so the rules are unit-tested. Must not: name a session's status or its words
//! (the terminal's own, in the app).

use std::path::{Path, PathBuf};

/// What a sidebar group is for: a folder (M7), or a host (M10b SSH sessions).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum GroupKey {
    Folder(PathBuf),
    Host(String),
}

/// A session's group: its host if it is an SSH session, else its folder, else none.
pub fn key(host: Option<&str>, project: Option<&Path>) -> Option<GroupKey> {
    match (host, project) {
        (Some(host), _) => Some(GroupKey::Host(host.to_string())),
        (None, Some(project)) => Some(GroupKey::Folder(project.to_path_buf())),
        (None, None) => None,
    }
}

/// The collapsed groups as the sessions file keeps them (folders and hosts apart), joined.
pub fn collapsed_keys(folders: &[PathBuf], hosts: &[String]) -> Vec<GroupKey> {
    let folders = folders.iter().cloned().map(GroupKey::Folder);
    folders
        .chain(hosts.iter().cloned().map(GroupKey::Host))
        .collect()
}

/// The closed groups once each of `before` is shown as `to` says (a worktree's folder in its project's group): one that
/// was a group stays as it was; one that wasn't is closed when every group that went into it was.
pub fn closed_after(
    collapsed: &[GroupKey],
    before: &[Option<GroupKey>],
    to: impl Fn(&GroupKey) -> GroupKey,
) -> Vec<GroupKey> {
    let mut closed: Vec<GroupKey> = Vec::new();
    for key in collapsed {
        let project = to(key);
        let mut into = before.iter().flatten().filter(|k| to(k) == project);
        let stays = project == *key || into.all(|k| collapsed.contains(k));
        if stays && !closed.contains(&project) {
            closed.push(project);
        }
    }
    closed
}

fn last_component(path: &Path) -> Option<String> {
    path.file_name().map(|n| n.to_string_lossy().into_owned())
}

/// A host group's label is the host. A folder's is its name; when a different folder in `all`
/// shares it, the parent's name is appended.
pub fn group_label(key: &GroupKey, all: &[&GroupKey]) -> String {
    let project = match key {
        GroupKey::Host(host) => return host.clone(),
        GroupKey::Folder(project) => project.as_path(),
    };
    let Some(name) = last_component(project) else {
        return project.display().to_string();
    };
    let clash = all.iter().any(|k| match k {
        GroupKey::Folder(p) => p != project && last_component(p).as_deref() == Some(name.as_str()),
        GroupKey::Host(_) => false,
    });
    match project.parent().and_then(last_component) {
        Some(parent) if clash => format!("{name} ({parent})"),
        _ => name,
    }
}

/// Where a new session goes so groups stay together: ungrouped ones sit in the leading run,
/// a grouped one goes right after its group (or at the end when the group is new).
pub fn insert_index(keys: &[Option<&GroupKey>], key: Option<&GroupKey>) -> usize {
    match key {
        None => keys.iter().take_while(|k| k.is_none()).count(),
        Some(k) => keys
            .iter()
            .rposition(|q| *q == Some(k))
            .map_or(keys.len(), |i| i + 1),
    }
}

/// One sidebar row: a group header, or a session (by index into the session list).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Header {
        key: GroupKey,
        first: usize,
        len: usize,
        collapsed: bool,
    },
    Session {
        index: usize,
        grouped: bool,
    },
}

/// The sidebar rows: leading ungrouped sessions, then each group's run under a header
/// (its sessions are omitted when the group is collapsed).
pub fn rows(keys: &[Option<&GroupKey>], collapsed: &[GroupKey]) -> Vec<Row> {
    let mut out = Vec::new();
    let lead = keys.iter().take_while(|k| k.is_none()).count();
    out.extend((0..lead).map(|index| Row::Session {
        index,
        grouped: false,
    }));
    let mut i = lead;
    while i < keys.len() {
        let Some(key) = keys[i] else {
            // Ungrouped session after a group: not produced by insert_index; show it plainly.
            out.push(Row::Session {
                index: i,
                grouped: false,
            });
            i += 1;
            continue;
        };
        let len = keys[i..].iter().take_while(|k| **k == Some(key)).count();
        let is_collapsed = collapsed.contains(key);
        out.push(Row::Header {
            key: key.clone(),
            first: i,
            len,
            collapsed: is_collapsed,
        });
        if !is_collapsed {
            out.extend((i..i + len).map(|index| Row::Session {
                index,
                grouped: true,
            }));
        }
        i += len;
    }
    out
}

#[cfg(test)]
#[path = "groups_tests.rs"]
mod tests;
