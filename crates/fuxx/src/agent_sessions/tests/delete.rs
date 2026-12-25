//! Where each agent keeps a session, and deleting it (made-up folders, never yours).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::agent_sessions::delete::{delete, run_way, size};
use crate::agent_sessions::model::Entry;
use fuxx_agent::providers::{DeleteWay, by_name};

const ID: &str = "8b0e7a6c-1d2e-4f3a-9b8c-7d6e5f4a3b2c";
const OTHER: &str = "11111111-2222-4333-8444-555555555555";

fn dir(name: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn entry(agent: &str, home: &Path, project: &Path, id: &str) -> Entry {
    Entry {
        agent: agent.into(),
        home: home.to_path_buf(),
        env: Vec::new(),
        id: id.into(),
        project: project.to_path_buf(),
        title: None,
        started: 0,
        seen: 0,
        from_setup: false,
    }
}

fn files(agent: &str, home: &Path, project: &Path, id: &str) -> BTreeSet<PathBuf> {
    by_name(agent)
        .unwrap()
        .session_files(home, project, id)
        .into_iter()
        .collect()
}

/// A Claude folder with `id`'s files and another session's, for a project at `/w/my-app`.
fn claude_home(name: &str, project_dir: &str) -> PathBuf {
    let home = dir(name).join(".claude");
    for id in [ID, OTHER] {
        put(
            &home.join(format!("projects/{project_dir}/{id}.jsonl")),
            "12345",
        );
        put(
            &home.join(format!("projects/{project_dir}/{id}/subagents/a.jsonl")),
            "123",
        );
        put(&home.join(format!("file-history/{id}/f@v1")), "1");
        put(&home.join(format!("session-env/{id}/x")), "1");
        put(&home.join(format!("tasks/{id}/.lock")), "");
        put(&home.join(format!("debug/{id}.txt")), "1");
    }
    home
}

#[test]
fn claude_files_are_the_ids_own() {
    let home = claude_home("sessions-claude", "-w-my-app");
    let project = Path::new("/w/my-app");
    let want: BTreeSet<PathBuf> = [
        format!("projects/-w-my-app/{ID}.jsonl"),
        format!("projects/-w-my-app/{ID}"),
        format!("file-history/{ID}"),
        format!("session-env/{ID}"),
        format!("tasks/{ID}"),
        format!("debug/{ID}.txt"),
    ]
    .iter()
    .map(|p| home.join(p))
    .collect();
    for claude in ["claude", "claude+acp"] {
        assert_eq!(files(claude, &home, project, ID), want, "{claude}");
    }
    assert_eq!(by_name("claude").unwrap().delete_way(ID), DeleteWay::Files);
    // Space on disk (blocks), as every size fuxx shows (M11be).
    let on_disk: u64 = want.iter().map(|p| fuxx_base::disk::disk_usage(p)).sum();
    assert!(on_disk > 0);
    assert_eq!(size(&entry("claude", &home, project, ID)), Some(on_disk));
    let freed = delete(&entry("claude", &home, project, ID)).unwrap();
    assert_eq!(freed, on_disk);
    assert!(want.iter().all(|p| !p.exists()));
    assert!(
        home.join(format!("projects/-w-my-app/{OTHER}.jsonl"))
            .exists()
    );
    assert!(home.join(format!("file-history/{OTHER}")).exists());
    assert!(home.join(format!("debug/{OTHER}.txt")).exists());
    // Only an id's shape is joined into a path.
    assert!(files("claude", &home, project, "../../etc").is_empty());
}

#[test]
fn every_copy_of_a_transcript_goes() {
    let home = claude_home("sessions-claude-copies", "-w-my-app");
    // The same session under a second project folder too (a project moved, then resumed in both places).
    put(
        &home.join(format!("projects/-w-old-place/{ID}.jsonl")),
        "12345",
    );
    put(
        &home.join(format!("projects/-w-old-place/{ID}/subagents/a.jsonl")),
        "123",
    );
    for project in ["/w/my-app", "/w/new-place"] {
        let found = files("claude", &home, Path::new(project), ID);
        for place in ["-w-my-app", "-w-old-place"] {
            assert!(
                found.contains(&home.join(format!("projects/{place}/{ID}.jsonl"))),
                "{project}: {place}"
            );
            assert!(
                found.contains(&home.join(format!("projects/{place}/{ID}"))),
                "{project}: {place}/"
            );
        }
    }
}

#[test]
fn a_moved_project_still_finds_its_transcript() {
    let home = claude_home("sessions-claude-moved", "-w-old-place");
    let found = files("claude", &home, Path::new("/w/new-place"), ID);
    assert!(found.contains(&home.join(format!("projects/-w-old-place/{ID}.jsonl"))));
    assert!(found.contains(&home.join(format!("projects/-w-old-place/{ID}"))));
}

#[test]
fn gemini_matches_the_full_id() {
    let home = dir("sessions-gemini").join(".gemini");
    let twin = "8b0e7a6c-0000-4000-8000-000000000000";
    let chats = home.join("tmp/my-app/chats");
    put(
        &chats.join("session-2026-12-05T17-50-8b0e7a6c.jsonl"),
        &format!("{{\"sessionId\":\"{ID}\",\"kind\":\"main\"}}\n{{\"type\":\"user\"}}\n"),
    );
    put(
        &chats.join("session-2026-12-06T09-10-8b0e7a6c.jsonl"),
        &format!("{{\"sessionId\":\"{twin}\",\"kind\":\"main\"}}\n"),
    );
    put(&chats.join(format!("{ID}/a.jsonl")), "1");
    put(
        &home.join(format!("tmp/my-app/tool-outputs/session-{ID}/out.txt")),
        "1",
    );
    put(
        &home.join(format!("tmp/my-app/tool-outputs/session-{twin}/out.txt")),
        "1",
    );
    let want: BTreeSet<PathBuf> = [
        chats.join("session-2026-12-05T17-50-8b0e7a6c.jsonl"),
        chats.join(ID),
        home.join(format!("tmp/my-app/tool-outputs/session-{ID}")),
    ]
    .into_iter()
    .collect();
    assert_eq!(files("gemini", &home, Path::new("/w/my-app"), ID), want);
    assert_eq!(by_name("gemini").unwrap().delete_way(ID), DeleteWay::Files);
}

#[test]
fn codex_rollouts_are_found_in_both_folders() {
    let home = dir("sessions-codex").join(".codex");
    // A Codex id (a UUIDv7: its first digits are when it began, 2026-12-04).
    let id = "01a23f6c-1684-7841-9f20-548fb471a273";
    let other = "01a23f6c-6537-7102-9e65-582325b7837d";
    let day = home.join("sessions/2026/12/04");
    put(
        &day.join(format!("rollout-2026-12-04T11-59-38-{id}.jsonl")),
        "1234",
    );
    put(
        &day.join(format!("rollout-2026-12-04T11-59-58-{other}.jsonl")),
        "1",
    );
    put(
        &home.join(format!(
            "archived_sessions/rollout-2026-12-04T11-59-38-{id}.jsonl"
        )),
        "12",
    );
    let want: BTreeSet<PathBuf> = [
        day.join(format!("rollout-2026-12-04T11-59-38-{id}.jsonl")),
        home.join(format!(
            "archived_sessions/rollout-2026-12-04T11-59-38-{id}.jsonl"
        )),
    ]
    .into_iter()
    .collect();
    assert_eq!(files("codex", &home, Path::new("/w/my-app"), id), want);
    assert_eq!(
        by_name("codex").unwrap().delete_way(id),
        DeleteWay::CodexThread
    );
    let on_disk: u64 = want.iter().map(|p| fuxx_base::disk::disk_usage(p)).sum();
    assert!(on_disk > 0);
    assert_eq!(
        size(&entry("codex", &home, Path::new("/w"), id)),
        Some(on_disk)
    );
}

#[test]
fn opencode_runs_its_own_delete() {
    let opencode = by_name("opencode").unwrap();
    let id = "ses_db0438868ffenI3dIBZ733cBqS";
    assert_eq!(
        opencode.delete_way(id),
        DeleteWay::Run(vec![
            "opencode".into(),
            "session".into(),
            "delete".into(),
            id.into()
        ])
    );
    // Only its own id's shape goes on the command line.
    assert_eq!(opencode.delete_way("--help"), DeleteWay::None);
    let home = dir("sessions-opencode");
    assert!(
        opencode
            .session_files(&home, Path::new("/w"), id)
            .is_empty()
    );
    assert_eq!(size(&entry("opencode", &home, Path::new("/w"), id)), None);
}

#[test]
fn a_failed_way_deletes_nothing() {
    let home = dir("sessions-failed");
    let file = home.join("kept.jsonl");
    put(&file, "123");
    let way = DeleteWay::Run(vec![
        "sh".into(),
        "-c".into(),
        "echo nope >&2; exit 3".into(),
    ]);
    let done = run_way(way, "x", &home, std::slice::from_ref(&file), &[]);
    assert!(done.is_err(), "{done:?}");
    assert!(file.exists());
    assert!(
        run_way(
            DeleteWay::None,
            "x",
            &home,
            std::slice::from_ref(&file),
            &[]
        )
        .is_err()
    );
    assert!(file.exists());
}
