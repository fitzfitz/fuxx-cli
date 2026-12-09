use super::*;

fn owned(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn recall_older_newer_and_draft_restored() {
    let snapshot = owned(&["third", "second", "first"]);
    let mut r = Recall::begin(snapshot, "half typed").expect("something to recall");
    assert_eq!(r.shown(), "third", "↑ shows the newest");
    assert_eq!(r.older(), Some("second"));
    assert_eq!(r.older(), Some("first"));
    assert_eq!(r.newer(), Newer::Show("second".into()));
    assert_eq!(r.newer(), Newer::Show("third".into()));
    assert_eq!(
        r.newer(),
        Newer::Draft("half typed".into()),
        "past the newest, the draft"
    );
    assert_eq!(Recall::begin(Vec::new(), ""), None, "nothing to recall");
}

/// ↑ always changes the box: an entry equal to what it holds is passed over.
#[test]
fn recall_skips_an_entry_equal_to_the_box() {
    let snapshot = owned(&["fix the build", "add a test", "fix the build again"]);
    let mut r = Recall::begin(snapshot, "fix the build").unwrap();
    assert_eq!(r.shown(), "add a test");
    assert_eq!(r.older(), Some("fix the build again"));
    assert_eq!(r.newer(), Newer::Show("add a test".into()));
    assert_eq!(r.newer(), Newer::Draft("fix the build".into()));
    assert_eq!(Recall::begin(owned(&["same"]), "same"), None);
}

#[test]
fn editing_a_recalled_prompt_ends_browsing() {
    let r = Recall::begin(owned(&["run the tests"]), "").unwrap();
    assert!(r.browsing("run the tests"));
    assert!(!r.browsing("run the tests again"), "edited");
    assert!(!r.browsing(""), "emptied");
}

#[test]
fn end_of_history_stays() {
    let mut r = Recall::begin(owned(&["newer", "oldest"]), "").unwrap();
    assert_eq!(r.older(), Some("oldest"));
    assert_eq!(r.older(), None, "nothing older");
    assert_eq!(r.shown(), "oldest", "still shown");
    assert_eq!(r.newer(), Newer::Show("newer".into()));
}

#[test]
fn record_moves_a_repeat_to_front_and_caps() {
    let mut s = Store::default();
    assert!(s.record("code/my-app", "one", 1));
    assert!(s.record("code/my-app", "two", 2));
    assert!(s.record("code/my-app", "one", 3));
    assert_eq!(
        s.prompts("code/my-app"),
        ["one", "two"],
        "a repeat moves first"
    );
    for i in 0..PER_FOLDER + 5 {
        s.record("code/my-app", &format!("p{i}"), 10 + i as u64);
    }
    let kept = s.prompts("code/my-app");
    assert_eq!(kept.len(), PER_FOLDER);
    assert_eq!(kept[0], format!("p{}", PER_FOLDER + 4), "the newest first");
    // Folders: the least recently used go past the cap.
    for i in 0..FOLDERS {
        s.record(&format!("code/app-{i}"), "hi", 500);
    }
    assert!(
        s.prompts("code/my-app").is_empty(),
        "the oldest folder went"
    );
    assert_eq!(s.prompts("code/app-0"), ["hi"]);
    s.record("code/app-0", "again", 600);
    s.record("fuxx-cli/src", "new", 700);
    assert_eq!(s.prompts("code/app-0"), ["again", "hi"], "used again: kept");
    assert!(s.prompts("code/app-1").is_empty(), "now the oldest went");
}

#[test]
fn image_markers_stripped_and_image_only_skipped() {
    assert_eq!(
        tidy("look at [Image #1]  and   [Image #12] here ").as_deref(),
        Some("look at and here")
    );
    assert_eq!(tidy("[Image #3]"), None);
    assert_eq!(tidy("  [Image #1] [Image #2]\n "), None);
    assert_eq!(tidy("   "), None);
    // Lines stay; their spaces are tidied.
    assert_eq!(
        tidy("first  line\n\n  second\n").as_deref(),
        Some("first line\n\nsecond")
    );
    // Brackets that aren't a marker stay.
    assert_eq!(
        tidy("see [Image #x] and [Image #]").as_deref(),
        Some("see [Image #x] and [Image #]")
    );
}

#[test]
fn oversized_not_kept() {
    let mut s = Store::default();
    let big = "x".repeat(MAX_CHARS + 1);
    assert!(!s.record("code/my-app", &big, 1));
    assert!(s.prompts("code/my-app").is_empty());
    let fits = "é".repeat(MAX_CHARS);
    assert!(s.record("code/my-app", &fits, 2), "counted in characters");
}

#[test]
fn own_tab_first_then_folder_deduped() {
    let own = owned(&["fix the build", "look at [Image #1] this", "run it"]);
    let folder = ["older idea", "run it", "look at this"];
    assert_eq!(
        entries(&own, &folder),
        ["run it", "look at this", "fix the build", "older idea"]
    );
    assert_eq!(
        entries(&[], &folder),
        ["older idea", "run it", "look at this"]
    );
    assert_eq!(entries(&owned(&["[Image #1]"]), &[]), Vec::<String>::new());
}

#[test]
fn jsonl_round_trip_and_garbage_ignored() {
    let mut s = Store::default();
    s.record("code/my-app", "one", 1);
    s.record("fuxx-cli/src", "two\nlines", 2);
    s.record("code/my-app", "three \"quoted\"", 3);
    let text = s.to_jsonl();
    assert_eq!(Store::parse(&text), (s.clone(), 3));
    let noisy = format!(
        "not json\n{{\"folder\":\"code/my-app\"}}\n\n{text}{}",
        "{\"folder\":\"code/my-app\",\"text\":\"four\",\"at\":4,\"extra\":true}\n"
    );
    let (read, lines) = Store::parse(&noisy);
    assert_eq!(lines, 6, "blank lines aren't counted");
    assert_eq!(
        read.prompts("code/my-app"),
        ["four", "three \"quoted\"", "one"]
    );
    assert_eq!(read.prompts("fuxx-cli/src"), ["two\nlines"]);
    assert_eq!(
        line("code/my-app", "hi", 7),
        r#"{"folder":"code/my-app","text":"hi","at":7}"#
    );
}

#[test]
fn compaction_keeps_newest_per_folder_and_lru_folders() {
    // A file of every send: more than the caps keep.
    let mut text = String::new();
    for i in 0..PER_FOLDER + 20 {
        text.push_str(&line("code/my-app", &format!("p{i}"), i as u64));
        text.push('\n');
    }
    for f in 0..FOLDERS {
        text.push_str(&line(&format!("code/app-{f}"), "hi", 1000));
        text.push('\n');
    }
    let (store, lines) = Store::parse(&text);
    assert_eq!(lines, PER_FOLDER + 20 + FOLDERS);
    assert_eq!(store.kept(), FOLDERS, "my-app was the least recently used");
    assert!(!needs_compaction(lines, store.kept() + lines));
    assert!(needs_compaction(lines, store.kept()));
    assert!(!needs_compaction(0, 0), "no file, nothing to do");
    // Written again, the file holds only what is kept, and reads the same.
    let compacted = store.to_jsonl();
    let (again, again_lines) = Store::parse(&compacted);
    assert_eq!(again, store);
    assert_eq!(again_lines, FOLDERS);
    assert!(!needs_compaction(again_lines, again.kept()));
    // Within a folder, the newest prompts are the ones kept.
    let mut one = String::new();
    for i in 0..PER_FOLDER * 2 {
        one.push_str(&line("fuxx-cli/src", &format!("p{i}"), i as u64));
        one.push('\n');
    }
    let (store, lines) = Store::parse(&one);
    assert!(needs_compaction(lines, store.kept()));
    let kept = store.prompts("fuxx-cli/src");
    assert_eq!(
        kept.first().copied(),
        Some(format!("p{}", PER_FOLDER * 2 - 1).as_str())
    );
    assert_eq!(
        kept.last().copied(),
        Some(format!("p{PER_FOLDER}").as_str())
    );
}

#[test]
fn the_file_follows_the_dev_and_release_split() {
    let home = Path::new("/Users/me");
    assert_eq!(
        history_path_for(home, false),
        Path::new("/Users/me/Library/Application Support/fuxx/prompt-history.jsonl")
    );
    assert_eq!(
        history_path_for(home, true),
        Path::new("/Users/me/Library/Application Support/fuxx/prompt-history-dev.jsonl")
    );
}
