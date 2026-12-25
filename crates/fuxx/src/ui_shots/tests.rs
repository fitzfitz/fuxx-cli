use super::*;

#[test]
fn a_test_file_plans_nothing() {
    // Tests compile only under cfg(test): editing one can't change a picture (review of Arch 1).
    let scenes = registry::claiming();
    for file in [
        "crates/fuxx/src/sidebar_tests.rs",
        "crates/fuxx/src/agent_tab/tests.rs",
        "crates/fuxx/src/ui_shots/registry_tests.rs",
        "crates/fuxx/src/accounts/tests/status.rs",
    ] {
        assert_eq!(
            affected(&[file], &scenes, SHARED),
            Affected::Nothing,
            "{file}"
        );
    }
    // A test file beside a real change doesn't widen it to everything.
    match affected(
        &[
            "crates/fuxx/src/sidebar.rs",
            "crates/fuxx/src/sidebar_tests.rs",
        ],
        &scenes,
        SHARED,
    ) {
        Affected::Some(names) => assert!(names.contains(&"sidebar"), "{names:?}"),
        other => panic!("expected the sidebar's scenes, got {other:?}"),
    }
}

#[test]
fn a_changed_source_plans_its_scenes() {
    let scenes = registry::claiming();
    match affected(&["crates/fuxx/src/sidebar.rs"], &scenes, SHARED) {
        Affected::Some(names) => assert!(names.contains(&"sidebar"), "{names:?}"),
        other => panic!("expected the sidebar's scenes, got {other:?}"),
    }
    assert_eq!(affected(&["docs/x.md"], &scenes, SHARED), Affected::Nothing);
}

#[test]
fn every_reference_folder_belongs_to_a_visual_scene() {
    // A deleted or renamed scene's references would linger unnoticed: `--update-refs`
    // (unfiltered) removes them; this keeps one from being committed.
    let visual: Vec<&str> = scenes()
        .iter()
        .filter(|s| s.kind == Kind::Visual)
        .map(|s| s.name)
        .collect();
    let found = ref_folders();
    assert!(!found.is_empty(), "tests/ui-shots-ref/ has the references");
    assert_eq!(
        orphans(&found, &visual),
        Vec::<String>::new(),
        "folders in tests/ui-shots-ref/ that no visual scene claims"
    );
}

/// Each shard's summed seconds, from `timings` (an untimed name counts `untimed`).
fn loads(timings: &[(&str, f64)], shards: &[Vec<&str>], untimed: f64) -> Vec<f64> {
    shards
        .iter()
        .map(|shard| {
            shard
                .iter()
                .map(|n| {
                    timings
                        .iter()
                        .find(|(t, _)| t == n)
                        .map_or(untimed, |t| t.1)
                })
                .sum()
        })
        .collect()
}

#[test]
fn shards_balance_longest_first_onto_the_least_loaded() {
    let timings = [("a", 10.0), ("b", 9.0), ("c", 2.0), ("d", 2.0), ("e", 1.0)];
    let names = ["a", "b", "c", "d", "e"];
    let shards = shard_of(&timings, &names, 2);
    assert_eq!(shards.len(), 2);
    let mut got = loads(&timings, &shards, 0.0);
    got.sort_by(f64::total_cmp);
    assert!(
        got == [12.0, 12.0] || got == [11.0, 13.0],
        "loads {got:?} from {shards:?}"
    );
}

#[test]
fn every_name_lands_in_exactly_one_shard_in_its_order() {
    let timings = [("b", 5.0), ("d", 1.0), ("f", 3.0)];
    let names = ["a", "b", "c", "d", "e", "f", "g"];
    for n in 1..=9 {
        let shards = shard_of(&timings, &names, n);
        assert_eq!(shards.len(), n, "{n} shards");
        let mut all: Vec<&str> = shards.concat();
        all.sort_unstable();
        assert_eq!(all, names, "{n} shards: every name once");
        for shard in &shards {
            let at = |s: &&str| names.iter().position(|n| n == s);
            assert!(
                shard.is_sorted_by_key(at),
                "{shard:?} keeps the names' order"
            );
        }
    }
}

#[test]
fn an_untimed_name_counts_the_median() {
    // The median of 1, 4 and 10 is 4: x (untimed) gets a shard of its own, as b does, and
    // c joins b (the first least loaded). Counted as 0 s, x would have joined c instead.
    let timings = [("a", 10.0), ("b", 4.0), ("c", 1.0)];
    let names = ["a", "b", "c", "x"];
    let shards = shard_of(&timings, &names, 3);
    assert_eq!(
        loads(&timings, &shards, 4.0),
        [10.0, 5.0, 4.0],
        "{shards:?}"
    );
    assert_eq!(shards, [vec!["a"], vec!["b", "c"], vec!["x"]]);
}

#[test]
fn with_no_timings_the_names_go_round_robin() {
    let names = ["a", "b", "c", "d", "e"];
    let shards = shard_of(&[], &names, 2);
    assert_eq!(shards, [vec!["a", "c", "e"], vec!["b", "d"]]);
}

#[test]
fn one_shard_is_every_name_in_order() {
    let timings = [("c", 9.0), ("a", 1.0)];
    let names = ["a", "b", "c"];
    assert_eq!(shard_of(&timings, &names, 1), [vec!["a", "b", "c"]]);
}

#[test]
fn a_shard_never_has_a_serial_scene_and_serial_only_has_them_all_in_order() {
    let all = scenes();
    let timings: Vec<(&str, f64)> = Vec::new();
    let opts = |shard, serial_only| RunOptions {
        shard,
        serial_only,
        ..RunOptions::default()
    };
    let mut sharded: Vec<&str> = Vec::new();
    for i in 1..=4 {
        let picked = selected(&all, &opts(Some((i, 4)), false), &timings);
        assert!(
            picked.iter().all(|s| !s.serial),
            "shard {i}/4 has a serial scene"
        );
        sharded.extend(picked.iter().map(|s| s.name));
    }
    let serial: Vec<&str> = selected(&all, &opts(None, true), &timings)
        .iter()
        .map(|s| s.name)
        .collect();
    let want: Vec<&str> = all.iter().filter(|s| s.serial).map(|s| s.name).collect();
    assert_eq!(serial, want, "the serial scenes, in ORDER");
    sharded.extend(serial);
    sharded.sort_unstable();
    let mut every: Vec<&str> = registry::ORDER.to_vec();
    every.sort_unstable();
    assert_eq!(
        sharded, every,
        "the shards and the serial run cover every scene once"
    );
}

#[test]
fn timings_tsv_reads_two_or_three_columns_and_skips_bad_lines() {
    let read = parse_timings("a\t1.5\nb\t2.0\tok\nbad line\nc\tx\n\nd\t0.3\tFAILED\n");
    assert_eq!(
        read,
        [("a".to_string(), 1.5), ("b".into(), 2.0), ("d".into(), 0.3)]
    );
}

#[test]
fn every_declared_scene_runs_once_in_order() {
    let declared: usize = registry::AREAS.iter().map(|(_, area)| area.len()).sum();
    let run: Vec<&str> = scenes().iter().map(|s| s.name).collect();
    assert_eq!(run, registry::ORDER);
    assert_eq!(run.len(), declared);
}

#[test]
fn png_has_the_signature_header_and_known_checksums() {
    assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
    let shot = Shot {
        width: 2,
        height: 1,
        rgba: vec![1, 2, 3, 255, 4, 5, 6, 255],
    };
    let bytes = png(&shot);
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&bytes[12..16], b"IHDR");
    assert_eq!(&bytes[16..24], &[0, 0, 0, 2, 0, 0, 0, 1]);
    assert!(bytes.ends_with(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82]));
}

/// A scene named `name` that covers `sources`.
fn covering(name: &'static str, sources: &'static [&'static str]) -> Scene {
    Scene {
        name,
        run: || {},
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources,
    }
}

fn some_scenes() -> [Scene; 3] {
    [
        covering(
            "tab",
            &[
                "crates/fuxx/src/file_tab/mod.rs",
                "crates/fuxx/src/file_view.rs",
            ],
        ),
        covering(
            "tab-md",
            &["crates/fuxx/src/file_tab/mod.rs", "assets/themes/x.json"],
        ),
        covering("side", &["crates/fuxx/src/sidebar.rs"]),
    ]
}

#[test]
fn a_changed_source_runs_the_scenes_that_claim_it() {
    let got = affected(&["crates/fuxx/src/file_tab/mod.rs"], &some_scenes(), SHARED);
    assert_eq!(got, Affected::Some(vec!["tab", "tab-md"]));
    let got = affected(
        &["crates/fuxx/src/sidebar.rs", "README.md"],
        &some_scenes(),
        SHARED,
    );
    assert_eq!(got, Affected::Some(vec!["side"]));
}

#[test]
fn a_shared_file_runs_everything() {
    // A shared folder (ending in `/`) stands for a file under it.
    let files: Vec<String> = SHARED
        .iter()
        .map(|s| {
            if s.ends_with('/') {
                format!("{s}lib.rs")
            } else {
                s.to_string()
            }
        })
        .collect();
    for file in files.iter().map(String::as_str) {
        let got = affected(&[file], &some_scenes(), SHARED);
        assert_eq!(
            got,
            Affected::All {
                shared: vec![file.to_string()],
                unclaimed: vec![]
            },
            "{file}"
        );
    }
    assert!(SHARED.contains(&"crates/fuxx-ui/") && SHARED.contains(&"crates/fuxx/src/main.rs"));
}

#[test]
fn an_unclaimed_source_runs_everything_and_is_named() {
    let got = affected(
        &["crates/fuxx/src/file_tab/mod.rs", "crates/fuxx/src/foo.rs"],
        &some_scenes(),
        SHARED,
    );
    assert_eq!(
        got,
        Affected::All {
            shared: vec![],
            unclaimed: vec!["crates/fuxx/src/foo.rs".to_string()]
        }
    );
}

#[test]
fn changes_outside_src_assets_and_cargo_run_nothing() {
    let files = ["docs/x.md", "scripts/ui-shots.sh", ".gitignore"];
    assert_eq!(affected(&files, &some_scenes(), SHARED), Affected::Nothing);
    assert_eq!(affected(&[], &some_scenes(), SHARED), Affected::Nothing);
}

#[test]
fn an_asset_runs_the_scenes_that_claim_it_else_everything() {
    let got = affected(&["assets/themes/x.json"], &some_scenes(), SHARED);
    assert_eq!(got, Affected::Some(vec!["tab-md"]));
    let got = affected(&["assets/logo/y.png"], &some_scenes(), SHARED);
    assert_eq!(
        got,
        Affected::All {
            shared: vec![],
            unclaimed: vec!["assets/logo/y.png".to_string()]
        }
    );
}

#[test]
fn every_scene_source_is_a_real_file() {
    for scene in scenes() {
        for source in scene.sources {
            assert!(
                crate::repo_root().join(source).exists(),
                "{}: source {source} is not a file",
                scene.name
            );
        }
    }
}

#[test]
fn a_shared_change_does_not_hide_an_unclaimed_file() {
    let got = affected(
        &["crates/fuxx-ui/src/theme/mod.rs", "crates/fuxx/src/foo.rs"],
        &some_scenes(),
        SHARED,
    );
    assert_eq!(
        got,
        Affected::All {
            shared: vec!["crates/fuxx-ui/src/theme/mod.rs".to_string()],
            unclaimed: vec!["crates/fuxx/src/foo.rs".to_string()]
        }
    );
}

#[test]
fn runner_files_alone_run_nothing_but_do_not_hide_a_real_change() {
    let files = [
        "crates/fuxx/src/ui_shots/registry.rs",
        "crates/fuxx/src/ui_shots/args.rs",
        "crates/fuxx/src/ui_shots/changed.rs",
    ];
    assert_eq!(affected(&files, &some_scenes(), SHARED), Affected::Nothing);
    let files = [
        "crates/fuxx/src/ui_shots/registry.rs",
        "crates/fuxx/src/sidebar.rs",
    ];
    let got = affected(&files, &some_scenes(), SHARED);
    assert_eq!(got, Affected::Some(vec!["side"]));
}

#[test]
fn an_area_file_runs_its_own_scenes_and_a_runner_file_none() {
    let all = registry::claiming();
    for (file, area) in registry::AREAS {
        let own: Vec<&str> = area.iter().map(|s| s.name).collect();
        assert!(!own.is_empty(), "{file} has scenes");
        let got = affected(&[*file], &all, SHARED);
        let Affected::Some(got) = got else {
            panic!("{file}: {got:?}");
        };
        for name in &own {
            assert!(got.contains(name), "{file} runs {name}");
        }
        // Any other scene run claims the file in its own `sources`.
        for name in got.iter().filter(|n| !own.contains(n)) {
            let scene = registry::AREAS
                .iter()
                .flat_map(|(_, a)| a.iter())
                .find(|s| s.name == *name)
                .unwrap();
            assert!(scene.sources.contains(file), "{file} runs {name}");
        }
    }
    let got = affected(&["crates/fuxx/src/ui_shots/registry.rs"], &all, SHARED);
    assert_eq!(got, Affected::Nothing);
}

#[test]
fn a_scene_file_edit_runs_that_areas_scenes_only() {
    let all = registry::claiming();
    let Affected::Some(got) = affected(&["crates/fuxx/src/ui_shots/file_tab.rs"], &all, SHARED)
    else {
        panic!("file_tab.rs should pick scenes");
    };
    let own: Vec<&str> = file_tab::SCENES.iter().map(|s| s.name).collect();
    assert_eq!(got, own);
}
