use super::*;
use fuxx_ui::theme::every_theme;
use fuxx_ui::theme::tokens::{TEXT_MIN, contrast};

#[test]
fn palette_inks_meet_the_floors() {
    let mut failures = Vec::new();
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let surfaces = [
            ("panel", ui.panel),
            ("panel_hover", ui.panel_hover),
            ("row_active", ui.row_active),
        ];
        for (bg_name, bg) in surfaces {
            for (fg_name, fg) in [
                ("text", ui.text),
                ("text_dim", ui.text_dim),
                ("text_faint", ui.text_faint),
            ] {
                let c = contrast(fg, bg);
                if c < TEXT_MIN {
                    failures.push(format!("{name}: {fg_name} on {bg_name} {c:.2}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

fn cached(paths: &[&str], more: usize, walked: bool, failed: bool) -> CachedFiles {
    CachedFiles {
        root: PathBuf::from("/w/fuxx-cli"),
        paths: Arc::new(paths.iter().map(|p| p.to_string()).collect()),
        more,
        walked,
        failed,
        listed_at: Instant::now(),
        wait: crate::palette_files::FRESH,
    }
}

#[test]
fn files_data_says_what_there_is() {
    use crate::palette_items::{NO_FOLDER, SSH_NOTE};
    let folder = || Some((PathBuf::from("/w/fuxx-cli/src"), false));
    let ok = cached(&["a.rs"], 0, false, false);
    assert_eq!(files_data(None, None), FilesData::Note(NO_FOLDER));
    assert_eq!(files_data(None, Some(&ok)), FilesData::Note(NO_FOLDER));
    // An SSH terminal: the note, whatever is cached.
    let ssh = Some((PathBuf::from("/srv"), true));
    assert_eq!(files_data(ssh, Some(&ok)), FilesData::Note(SSH_NOTE));
    // Nothing listed yet (a first listing running, or about to): Listing.
    assert_eq!(files_data(folder(), None), FilesData::Listing);
    let failed = cached(&[], 0, false, true);
    assert_eq!(files_data(folder(), Some(&failed)), FilesData::Failed);
    let walk = cached(&["a.rs", "b.rs"], 3, true, false);
    match files_data(folder(), Some(&walk)) {
        FilesData::Ready {
            root,
            paths,
            more,
            walked,
        } => {
            assert_eq!(root, PathBuf::from("/w/fuxx-cli"));
            assert!(Arc::ptr_eq(&paths, &walk.paths), "the listing's own paths");
            assert_eq!((more, walked), (3, true));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_capped_walk_tells_compose_so() {
    let data = FilesData::Ready {
        root: PathBuf::from("/w/notes"),
        paths: Arc::new(vec!["a".into()]),
        more: 5,
        walked: true,
    };
    match data.as_files(None) {
        Files::Ready { capped, walked, .. } => assert!(capped && walked),
        _ => panic!("ready"),
    }
    let hits = (
        1,
        vec![FileHit {
            rel: "a".into(),
            positions: vec![0],
            score: 40,
        }],
        9,
    );
    match data.as_files(Some(&hits)) {
        Files::Ready { hits, total, .. } => assert_eq!((hits.len(), total), (1, 9)),
        _ => panic!("ready"),
    }
}

#[test]
fn files_data_compares_listings_by_pointer() {
    let ready = |paths: &Arc<Vec<String>>| FilesData::Ready {
        root: PathBuf::from("/w"),
        paths: paths.clone(),
        more: 0,
        walked: false,
    };
    let one = Arc::new(vec!["a".to_string()]);
    let twin = Arc::new(vec!["a".to_string()]);
    assert!(ready(&one).same(&ready(&one)));
    // A new listing (even with the same paths) is a change: no deep comparison.
    assert!(!ready(&one).same(&ready(&twin)));
    assert!(FilesData::Listing.same(&FilesData::Listing));
    assert!(!FilesData::Listing.same(&FilesData::Failed));
    assert!(!FilesData::Failed.same(&ready(&one)));
}

#[test]
fn an_older_rankings_answer_is_dropped() {
    let current = AtomicU64::new(4);
    let answer = || Some((Vec::new(), 7));
    assert_eq!(
        fresh_answer(&current, 4, answer()),
        Some((4, Vec::new(), 7))
    );
    assert_eq!(fresh_answer(&current, 3, answer()), None);
    assert_eq!(fresh_answer(&current, 4, None), None);
}

#[test]
fn a_file_row_splits_into_name_and_folder() {
    // "view" in src/view.rs: 4 5 6 7.
    let (name, at, folder, folder_at) = file_parts("src/view.rs", &[0, 4, 5, 6, 7]);
    assert_eq!((name.as_str(), folder.as_str()), ("view.rs", "src"));
    assert_eq!(at, [0, 1, 2, 3]);
    assert_eq!(folder_at, [0]);
    let (name, at, folder, _) = file_parts("README", &[0, 1]);
    assert_eq!((name.as_str(), folder.as_str()), ("README", ""));
    assert_eq!(at, [0, 1]);
    // Chars, not bytes.
    let (name, at, folder, _) = file_parts("d\u{fc}r/\u{e9}t\u{e9}.md", &[4, 5]);
    assert_eq!(
        (name.as_str(), folder.as_str()),
        ("\u{e9}t\u{e9}.md", "d\u{fc}r")
    );
    assert_eq!(at, [0, 1]);
}

#[test]
fn a_listing_of_the_disk_is_named_slash() {
    let data = |root: &str| FilesData::Ready {
        root: PathBuf::from(root),
        paths: Arc::new(vec!["a".into()]),
        more: 0,
        walked: true,
    };
    let name = |data: &FilesData| match data.as_files(None) {
        Files::Ready { root_name, .. } => root_name.to_string(),
        _ => panic!("ready"),
    };
    assert_eq!(name(&data("/")), "/");
    assert_eq!(name(&data("/w/fuxx-cli")), "fuxx-cli");
}

/// A Recent file shows while the last listing has it or a file tab has it open.
#[test]
fn a_recent_file_stands_while_listed_or_open_in_a_tab() {
    let data = FilesData::Ready {
        root: PathBuf::from("/w/fuxx-cli"),
        paths: Arc::new(vec!["src/a.rs".into()]),
        more: 0,
        walked: false,
    };
    let open = [PathBuf::from("/elsewhere/notes.md")];
    let file = |p: &str| Key::File(PathBuf::from(p));
    assert!(recent_valid(&data, &open, &file("/w/fuxx-cli/src/a.rs")));
    assert!(recent_valid(&data, &open, &file("/elsewhere/notes.md")));
    assert!(!recent_valid(&data, &open, &file("/w/fuxx-cli/gone.rs")));
    // Open in a tab while the first listing is still running.
    assert!(recent_valid(
        &FilesData::Listing,
        &open,
        &file("/elsewhere/notes.md")
    ));
    assert!(!recent_valid(&FilesData::Listing, &[], &file("/w/x")));
    assert!(recent_valid(&data, &[], &Key::Workspace(3)));
}

/// Enter waits while the files can show for the query and their first listing is still
/// running, or while the query's ranking hasn't answered; else it picks at once.
#[test]
fn enter_waits_for_a_first_listing_or_a_ranking() {
    let listing = FilesData::Listing;
    let ready = FilesData::Ready {
        root: PathBuf::from("/w"),
        paths: Arc::new(Vec::new()),
        more: 0,
        walked: false,
    };
    // (files, shows files, query typed, ranking running, answered)
    assert!(enter_waits(&listing, true, "view", false, false));
    assert!(!enter_waits(&listing, false, "view", false, false));
    // Nothing typed: the files add no rows, so nothing to wait for.
    assert!(!enter_waits(&listing, true, " ", false, false));
    assert!(!enter_waits(&FilesData::Failed, true, "view", false, false));
    assert!(!enter_waits(
        &FilesData::Note(NO_FOLDER),
        true,
        "view",
        false,
        false
    ));
    assert!(enter_waits(&ready, true, "view", true, false));
    assert!(!enter_waits(&ready, true, "view", true, true));
    assert!(!enter_waits(&ready, true, "view", false, false));
}

#[test]
fn the_list_is_at_most_420_and_keeps_200_from_the_bottom() {
    assert_eq!(list_max_height(1000.0), 420.0);
    assert_eq!(list_max_height(600.0), 400.0);
    assert_eq!(list_max_height(300.0), 120.0);
    assert_eq!(list_max_height(100.0), 120.0);
}
