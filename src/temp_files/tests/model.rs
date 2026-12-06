//! Which folders go, and how the setting and the size read.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::temp_files::model::{
    Folder, Keep, Why, dir_name, is_ours, newly_closed, size_label, to_delete,
};

const MIN: Duration = Duration::from_secs(60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

fn folder(
    name: &str,
    owner: Option<u32>,
    made_ago: Duration,
    closed_ago: Option<Duration>,
) -> Folder {
    Folder {
        path: PathBuf::from("/root").join(name),
        owner,
        made: now() - made_ago,
        closed: closed_ago.map(|ago| now() - ago),
    }
}

fn names(paths: Vec<&Path>) -> Vec<String> {
    paths
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

fn alive(pids: &[u32]) -> HashSet<u32> {
    pids.iter().copied().collect()
}

#[test]
fn nothing_goes_without_a_process_list() {
    let folders = [folder("a", Some(7), DAY * 30, Some(DAY * 30))];
    assert!(to_delete(&folders, None, now(), Why::Clean).is_empty());
    assert!(to_delete(&folders, None, now(), Why::Sweep(Keep::Day1)).is_empty());
    assert!(newly_closed(&folders, None, now()).is_empty());
}

#[test]
fn a_running_owner_keeps_its_folder() {
    let folders = [folder("a", Some(7), DAY * 30, Some(DAY * 30))];
    let running = alive(&[7]);
    assert!(to_delete(&folders, Some(&running), now(), Why::Clean).is_empty());
    assert!(to_delete(&folders, Some(&running), now(), Why::Sweep(Keep::Day1)).is_empty());
    assert!(newly_closed(&folders, Some(&running), now()).is_empty());
}

#[test]
fn an_unowned_folder_is_kept_while_young() {
    let folders = [
        folder("young", None, MIN * 9, None),
        folder("old", None, MIN * 11, None),
    ];
    let none = alive(&[]);
    assert_eq!(
        names(to_delete(&folders, Some(&none), now(), Why::Clean)),
        ["old"]
    );
    assert_eq!(names(newly_closed(&folders, Some(&none), now())), ["old"]);
}

#[test]
fn clean_takes_every_closed_folder() {
    let folders = [
        folder("open", Some(1), DAY, None),
        folder("just-closed", Some(2), DAY, None),
        folder("long-closed", Some(3), DAY * 40, Some(DAY * 39)),
    ];
    let running = alive(&[1]);
    assert_eq!(
        names(to_delete(&folders, Some(&running), now(), Why::Clean)),
        ["just-closed", "long-closed"]
    );
    // Only the one with no stamp yet is newly closed.
    assert_eq!(
        names(newly_closed(&folders, Some(&running), now())),
        ["just-closed"]
    );
}

#[test]
fn sweep_waits_the_chosen_days() {
    let folders = [
        folder("six", Some(2), DAY * 10, Some(DAY * 6)),
        folder("eight", Some(3), DAY * 10, Some(DAY * 8)),
        folder("unstamped", Some(4), DAY * 10, None),
    ];
    let none = alive(&[]);
    assert_eq!(
        names(to_delete(
            &folders,
            Some(&none),
            now(),
            Why::Sweep(Keep::Day7)
        )),
        ["eight"]
    );
    assert!(to_delete(&folders, Some(&none), now(), Why::Sweep(Keep::Off)).is_empty());
}

#[test]
fn only_fuxx_named_folders_go() {
    assert!(is_ours("claude-1796400000-3"));
    assert!(is_ours("terminal-1796400000-0"));
    assert!(is_ours("my-agent-1796400000-12"));
    // Unix seconds: short enough for a `TMPDIR` a socket fits under.
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_400_000);
    assert_eq!(dir_name("claude", at, 3), "claude-1796400000-3");
    assert!(is_ours(&dir_name("claude", at, 3)));
    for name in [
        "notes",
        "claude-x-1",
        "claude-1-2-3",
        "-1796400000-3",
        "Claude-1796400000-3",
    ] {
        assert!(!is_ours(name), "{name}");
    }
}

#[test]
fn keep_round_trips() {
    assert_eq!(Keep::default(), Keep::Day7);
    let values: Vec<_> = Keep::ALL.iter().map(|k| k.value()).collect();
    assert_eq!(values, ["off", "1d", "7d", "30d"]);
    let labels: Vec<_> = Keep::ALL.iter().map(|k| k.label()).collect();
    assert_eq!(labels, ["Off", "1 day", "7 days", "30 days"]);
    assert_eq!(Keep::Off.age(), None);
    assert_eq!(Keep::Day30.age(), Some(DAY * 30));
}

#[test]
fn size_label_reads_well() {
    assert_eq!(size_label(0), "0 B");
    assert_eq!(size_label(999), "999 B");
    assert_eq!(size_label(812_000), "812 KB");
    assert_eq!(size_label(1_400_000), "1.4 MB");
    assert_eq!(size_label(2_300_000_000), "2.3 GB");
}
