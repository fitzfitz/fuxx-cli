use super::*;
use std::os::unix::fs::symlink;

fn tmp(tag: &str) -> PathBuf {
    let d = fuxx_base::test_temp::dir(&format!("fuxx-plugin-store-{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn folders(tag: &str) -> (PathBuf, Folders) {
    let home = tmp(tag);
    let f = Folders::under(&home);
    std::fs::create_dir_all(f.staging()).unwrap();
    std::fs::create_dir_all(&f.data).unwrap();
    (home, f)
}
fn manifest(id: &str) -> Manifest {
    Manifest {
        format: 1,
        id: id.into(),
        name: "Sunset".into(),
        version: "1.0".into(),
        description: Some("d".into()),
        themes: vec!["themes/Sunset".into()],
        bin: None,
        engine: None,
        zsh: vec![],
        settings: vec![],
    }
}
fn repo(o: &str, n: &str) -> Repo {
    Repo {
        owner: o.into(),
        name: n.into(),
    }
}
/// A staged folder as the downloader would leave it.
fn stage(f: &Folders, name: &str, file: &str) -> PathBuf {
    let d = f.staging().join(name);
    std::fs::create_dir_all(d.join("themes")).unwrap();
    std::fs::write(d.join("themes/Sunset"), "x").unwrap();
    std::fs::write(d.join(file), "x").unwrap();
    d
}
fn tag(t: &str) -> Installed {
    Installed::Tag(t.into())
}

#[test]
fn folders_live_in_application_support() {
    let f = Folders::under(Path::new("/h"));
    assert_eq!(
        f.plugins,
        Path::new("/h/Library/Application Support/fuxx/plugins")
    );
    assert_eq!(
        f.data,
        Path::new("/h/Library/Application Support/fuxx/plugin-data")
    );
    assert_eq!(f.staging(), f.plugins.join(".staging"));
}

#[test]
fn load_of_missing_or_broken_file_is_empty() {
    let (_h, f) = folders("load-empty");
    assert!(load(&f).is_empty());
    std::fs::write(f.records(), "not json").unwrap();
    assert!(load(&f).is_empty());
}

#[test]
fn commit_creates_the_plugins_folder() {
    let home = tmp("commit-creates");
    let f = Folders::under(&home);
    std::fs::create_dir_all(home.join("stage")).unwrap();
    let r = commit(
        &f,
        &home.join("stage"),
        &manifest("sunset"),
        &repo("o", "a"),
        &tag("v1"),
        5,
    )
    .unwrap();
    assert_eq!(r.repo, "o/a");
    assert!(f.plugin("sunset").is_dir());
    assert_eq!(load(&f), vec![r]);
}

#[test]
fn install_then_uninstall_leaves_nothing() {
    let (_h, f) = folders("roundtrip");
    let staged = stage(&f, "123-x", "a.txt");
    let r = commit(
        &f,
        &staged,
        &manifest("sunset"),
        &repo("o", "a"),
        &tag("v1"),
        7,
    )
    .unwrap();
    assert_eq!(r.themes, vec!["themes/Sunset".to_string()]);
    std::fs::create_dir_all(f.data_of("sunset")).unwrap();
    std::fs::write(f.data_of("sunset").join("state"), "s").unwrap();
    assert_eq!(load(&f).len(), 1);
    uninstall(&f, "sunset").unwrap();
    assert!(!f.plugin("sunset").exists());
    assert!(!f.data_of("sunset").exists());
    assert!(load(&f).is_empty());
    let mut left: Vec<String> = std::fs::read_dir(&f.plugins)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n != ".staging")
        .collect();
    left.sort();
    assert_eq!(left, vec!["plugins.json".to_string()]);
}

#[test]
fn uninstall_never_follows_a_symlink_out() {
    let (h, f) = folders("symlink");
    let outside = h.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("keep.txt"), "k").unwrap();
    let staged = stage(&f, "s", "a.txt");
    symlink(&outside, staged.join("escape")).unwrap();
    commit(
        &f,
        &staged,
        &manifest("sunset"),
        &repo("o", "a"),
        &tag("v1"),
        1,
    )
    .unwrap();
    uninstall(&f, "sunset").unwrap();
    assert!(outside.join("keep.txt").exists());
    assert!(!f.plugin("sunset").exists());
}

#[test]
fn uninstall_removes_a_symlinked_data_folder_but_not_its_target() {
    let (h, f) = folders("data-link");
    let outside = h.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("keep.txt"), "k").unwrap();
    let staged = stage(&f, "s", "a.txt");
    commit(
        &f,
        &staged,
        &manifest("sunset"),
        &repo("o", "a"),
        &tag("v1"),
        1,
    )
    .unwrap();
    symlink(&outside, f.data_of("sunset")).unwrap();
    uninstall(&f, "sunset").unwrap();
    assert!(outside.join("keep.txt").exists());
    assert!(!exists(&f.data_of("sunset")));
}

#[test]
fn same_id_from_another_repo_is_refused() {
    let (_h, f) = folders("other-repo");
    let a = stage(&f, "a", "a.txt");
    commit(&f, &a, &manifest("sunset"), &repo("o", "a"), &tag("v1"), 1).unwrap();
    let b = stage(&f, "b", "b.txt");
    let err = commit(&f, &b, &manifest("sunset"), &repo("o", "b"), &tag("v1"), 2).unwrap_err();
    assert_eq!(
        err,
        "A plugin called sunset is already installed from github.com/o/a."
    );
    assert!(f.plugin("sunset").join("a.txt").exists());
    assert!(b.exists());
}

#[test]
fn same_id_same_repo_replaces() {
    let (_h, f) = folders("replace");
    let a = stage(&f, "a", "old.txt");
    commit(&f, &a, &manifest("sunset"), &repo("o", "a"), &tag("v1"), 1).unwrap();
    let b = stage(&f, "b", "new.txt");
    let mut m = manifest("sunset");
    m.version = "2.0".into();
    commit(&f, &b, &m, &repo("o", "a"), &tag("v2"), 2).unwrap();
    let rs = load(&f);
    assert_eq!(rs.len(), 1);
    assert_eq!(rs[0].version, "2.0");
    assert_eq!(rs[0].installed, tag("v2"));
    assert!(f.plugin("sunset").join("new.txt").exists());
    assert!(!f.plugin("sunset").join("old.txt").exists());
    assert!(std::fs::read_dir(&f.plugins).unwrap().all(|e| {
        !e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".trash-")
    }));
}

#[test]
fn uninstall_refuses_a_bad_or_unknown_id() {
    let (h, f) = folders("bad-id");
    std::fs::write(h.join("x"), "precious").unwrap();
    std::fs::create_dir_all(f.plugins.join("nope")).unwrap();
    assert_eq!(
        uninstall(&f, "../x").unwrap_err(),
        "No plugin called ../x is installed."
    );
    assert_eq!(
        uninstall(&f, "nope").unwrap_err(),
        "No plugin called nope is installed."
    );
    assert!(h.join("x").exists());
    assert!(f.plugins.join("nope").exists());
}

#[test]
fn launch_cleanup_mends_a_crash() {
    let (_h, f) = folders("cleanup");
    let kept = stage(&f, "k", "a.txt");
    commit(
        &f,
        &kept,
        &manifest("sunset"),
        &repo("o", "a"),
        &tag("v1"),
        1,
    )
    .unwrap();
    let mut rs = load(&f);
    let mut gone = rs[0].clone();
    gone.id = "gone".into();
    rs.push(gone);
    save(&f, &rs).unwrap();
    stage(&f, "123-x", "half.txt");
    std::fs::create_dir_all(f.plugins.join(".trash-sunset-1/inner")).unwrap();
    std::fs::create_dir_all(f.plugins.join("orphan")).unwrap();
    std::fs::create_dir_all(f.plugins.join("Notes")).unwrap();
    std::fs::create_dir_all(f.data_of("orphan")).unwrap();
    std::fs::create_dir_all(f.data_of("sunset")).unwrap();
    std::fs::create_dir_all(f.data.join("Mine")).unwrap();
    launch_cleanup(&f);
    assert!(f.staging().is_dir());
    assert_eq!(std::fs::read_dir(f.staging()).unwrap().count(), 0);
    assert!(!f.plugins.join(".trash-sunset-1").exists());
    assert!(!f.plugin("orphan").exists());
    assert!(!f.data_of("orphan").exists());
    assert!(f.plugins.join("Notes").exists());
    assert!(f.data.join("Mine").exists());
    assert!(f.plugin("sunset").exists());
    assert!(f.data_of("sunset").exists());
    let ids: Vec<String> = load(&f).into_iter().map(|r| r.id).collect();
    assert_eq!(ids, vec!["sunset".to_string()]);
}

#[test]
fn a_damaged_record_file_deletes_nothing() {
    let (_h, f) = folders("damaged");
    std::fs::create_dir_all(f.plugin("sunset")).unwrap();
    std::fs::create_dir_all(f.data_of("sunset")).unwrap();
    std::fs::write(f.records(), "{ not json").unwrap();
    launch_cleanup(&f);
    assert!(f.plugin("sunset").exists());
    assert!(f.data_of("sunset").exists());
    assert_eq!(std::fs::read_to_string(f.records()).unwrap(), "{ not json");
    let staged = stage(&f, "s", "a.txt");
    let err = commit(
        &f,
        &staged,
        &manifest("other"),
        &repo("o", "a"),
        &tag("v1"),
        1,
    )
    .unwrap_err();
    assert_eq!(err, DAMAGED);
    assert!(staged.exists());
    assert!(!f.plugin("other").exists());
    assert_eq!(uninstall(&f, "sunset").unwrap_err(), DAMAGED);
    assert!(f.plugin("sunset").exists());
    assert_eq!(std::fs::read_to_string(f.records()).unwrap(), "{ not json");
}

#[test]
fn a_symlinked_staging_folder_is_unlinked_not_emptied() {
    let (h, f) = folders("staging-link");
    let outside = h.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("keep.txt"), "k").unwrap();
    std::fs::remove_dir_all(f.staging()).unwrap();
    symlink(&outside, f.staging()).unwrap();
    launch_cleanup(&f);
    assert!(outside.join("keep.txt").exists());
    assert!(!exists(&f.staging()));
}

/// A staged plugin with a read-only subfolder, as an archive can leave.
fn stage_locked(f: &Folders, name: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let d = stage(f, name, "a.txt");
    std::fs::create_dir_all(d.join("locked")).unwrap();
    std::fs::write(d.join("locked/f"), "x").unwrap();
    std::fs::set_permissions(d.join("locked"), std::fs::Permissions::from_mode(0o555)).unwrap();
    d
}
fn no_trash(f: &Folders) -> bool {
    std::fs::read_dir(&f.plugins).unwrap().all(|e| {
        !e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".trash-")
    })
}

#[test]
fn a_read_only_subfolder_does_not_survive_uninstall_or_update() {
    let (_h, f) = folders("readonly");
    let a = stage_locked(&f, "a");
    commit(&f, &a, &manifest("sunset"), &repo("o", "a"), &tag("v1"), 1).unwrap();
    let b = stage_locked(&f, "b");
    commit(&f, &b, &manifest("sunset"), &repo("o", "a"), &tag("v2"), 2).unwrap();
    assert!(no_trash(&f));
    uninstall(&f, "sunset").unwrap();
    assert!(no_trash(&f));
    assert!(!f.plugin("sunset").exists());
    launch_cleanup(&f);
    assert!(no_trash(&f));
}

#[test]
fn an_update_keeps_its_place_in_the_list() {
    let (_h, f) = folders("order");
    for (id, n) in [("aa", "a"), ("bb", "b")] {
        let d = stage(&f, id, "x");
        commit(&f, &d, &manifest(id), &repo("o", n), &tag("v1"), 1).unwrap();
    }
    let d = stage(&f, "again", "x");
    commit(&f, &d, &manifest("aa"), &repo("o", "a"), &tag("v2"), 2).unwrap();
    let rs = load(&f);
    let ids: Vec<&str> = rs.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["aa", "bb"]);
    assert_eq!(rs[0].installed, tag("v2"));
}

#[test]
fn trash_ids_keep_their_dashes() {
    assert_eq!(trash_id(".trash-my-plug-12-0"), Some("my-plug"));
    assert_eq!(trash_id(".trash-sunset-1"), None);
    assert_eq!(trash_id("orphan"), None);
}

#[test]
fn a_crash_mid_update_is_undone_by_launch_cleanup() {
    let (_h, f) = folders("midcrash");
    let a = stage(&f, "a", "old.txt");
    commit(&f, &a, &manifest("my-plug"), &repo("o", "a"), &tag("v1"), 1).unwrap();
    std::fs::create_dir_all(f.data_of("my-plug")).unwrap();
    std::fs::rename(f.plugin("my-plug"), f.plugins.join(".trash-my-plug-5-0")).unwrap();
    launch_cleanup(&f);
    assert!(f.plugin("my-plug").join("old.txt").exists());
    assert!(f.data_of("my-plug").exists());
    assert_eq!(load(&f).len(), 1);
    assert!(no_trash(&f));
}

#[test]
fn a_failed_save_rolls_an_update_back() {
    let (_h, f) = folders("save-fails");
    let a = stage(&f, "a", "old.txt");
    commit(&f, &a, &manifest("sunset"), &repo("o", "a"), &tag("v1"), 1).unwrap();
    std::fs::remove_file(f.records()).unwrap();
    std::fs::create_dir(f.records()).unwrap();
    let b = stage(&f, "b", "new.txt");
    assert!(commit(&f, &b, &manifest("sunset"), &repo("o", "a"), &tag("v2"), 2).is_err());
    assert!(f.plugin("sunset").join("old.txt").exists());
    assert!(b.join("new.txt").exists());
    assert!(no_trash(&f));
}

#[test]
fn an_m11y_record_file_still_reads() {
    let (_h, f) = folders("m11y-record");
    std::fs::write(
        f.records(),
        r#"{"plugins":[{"id":"sunset","name":"Sunset","version":"1.0","description":null,
            "repo":"o/a","installed":{"tag":"v1"},"themes":["themes/Sunset"],"installed_at":5}]}"#,
    )
    .unwrap();
    let records = load(&f);
    assert_eq!(records.len(), 1);
    assert!(records[0].enabled);
    assert_eq!(records[0].bin, None);
    assert_eq!(records[0].engine, None);
    assert!(records[0].zsh.is_empty());
    assert!(!records[0].runs_code());
    // From before M11au: no declared settings.
    assert!(records[0].settings.is_empty());
}

#[test]
fn a_setting_kind_from_a_newer_fuxx_is_skipped_not_fatal() {
    use crate::settings::Kind;
    let (_h, f) = folders("future-kind");
    std::fs::write(
        f.records(),
        r#"{"plugins":[{"id":"helper","name":"Helper","version":"1.0","description":null,
            "repo":"o/b","installed":{"tag":"v1"},"themes":[],"installed_at":5,"zsh":["a.zsh"],
            "settings":[
              {"name":"mode","kind":"choice","default":"a","label":"Mode"},
              {"name":"list","kind":"bool","default":"on","label":"Show a list"}]}]}"#,
    )
    .unwrap();
    let records = load_checked(&f).ok().expect("the file still reads");
    assert_eq!(records.len(), 1);
    let names: Vec<&str> = records[0]
        .settings
        .iter()
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(names, ["list"]);
    assert_eq!(records[0].settings[0].kind, Kind::Bool);
}

#[test]
fn install_and_update_take_the_declared_settings() {
    use crate::settings::{Kind, Setting};
    let (_h, f) = folders("settings");
    let mut helper = manifest("helper");
    helper.zsh = vec!["a.zsh".into()];
    let list = Setting {
        name: "list".into(),
        kind: Kind::Bool,
        default: "on".into(),
        label: "Show a list".into(),
    };
    helper.settings = vec![list.clone()];
    let staged = stage(&f, "1-a", "a.zsh");
    let r = commit(&f, &staged, &helper, &repo("o", "b"), &tag("v1"), 1).unwrap();
    assert_eq!(r.settings, std::slice::from_ref(&list));
    assert_eq!(load(&f)[0].settings, [list]);

    // An update that drops them drops them from the record.
    helper.settings = vec![];
    let staged = stage(&f, "2-a", "a.zsh");
    let r = commit(&f, &staged, &helper, &repo("o", "b"), &tag("v2"), 2).unwrap();
    assert!(r.settings.is_empty());
    assert!(load(&f)[0].settings.is_empty());
}

#[test]
fn install_creates_the_data_folder_for_code_only() {
    let (_h, f) = folders("data-folder");
    let staged = stage(&f, "1-a", "a.txt");
    commit(
        &f,
        &staged,
        &manifest("sunset"),
        &repo("o", "a"),
        &tag("v1"),
        1,
    )
    .unwrap();
    assert!(!f.data_of("sunset").exists());

    let staged = stage(&f, "2-b", "a.zsh");
    let mut helper = manifest("helper");
    helper.zsh = vec!["a.zsh".into()];
    let r = commit(&f, &staged, &helper, &repo("o", "b"), &tag("v1"), 2).unwrap();
    assert!(f.data_of("helper").is_dir());
    assert!(r.runs_code());
    assert_eq!(r.zsh, ["a.zsh"]);
    assert!(r.enabled);
}

#[test]
fn set_enabled_flips_and_survives_update() {
    let (_h, f) = folders("set-enabled");
    let mut helper = manifest("helper");
    helper.zsh = vec!["a.zsh".into()];
    let staged = stage(&f, "1-a", "a.zsh");
    commit(&f, &staged, &helper, &repo("o", "b"), &tag("v1"), 1).unwrap();

    let r = set_enabled(&f, "helper", false).unwrap();
    assert!(!r.enabled);
    assert!(!load(&f)[0].enabled);

    let staged = stage(&f, "2-a", "a.zsh");
    let r = commit(&f, &staged, &helper, &repo("o", "b"), &tag("v2"), 2).unwrap();
    assert!(!r.enabled);
    assert!(!load(&f)[0].enabled);

    assert!(set_enabled(&f, "helper", true).unwrap().enabled);
    assert_eq!(
        set_enabled(&f, "nope", true),
        Err("No plugin called nope is installed.".to_string())
    );
    std::fs::write(f.records(), "not json").unwrap();
    assert_eq!(set_enabled(&f, "helper", true), Err(DAMAGED.to_string()));
}

/// An installed engine, its Chrome, its profile and a download that was cut.
fn engine(f: &Folders) -> Manifest {
    let mut m = manifest("chromium");
    m.engine = Some("bin/fuxx-chromium".into());
    let staged = stage(f, "1-e", "fuxx-chromium");
    let r = commit(f, &staged, &m, &repo("o", "c"), &tag("v1"), 1).unwrap();
    assert_eq!(r.engine, m.engine);
    let data = f.data_of("chromium");
    for file in [
        "chrome/159.0.1.2/Chrome",
        "profile/Cookies",
        "getting/part.zip",
    ] {
        std::fs::create_dir_all(data.join(file).parent().unwrap()).unwrap();
        std::fs::write(data.join(file), "x").unwrap();
    }
    m
}

#[test]
fn an_update_keeps_an_engine_s_chrome_and_an_uninstall_removes_it() {
    let (_h, f) = folders("engine");
    let m = engine(&f);
    let staged = stage(&f, "2-e", "fuxx-chromium");
    commit(&f, &staged, &m, &repo("o", "c"), &tag("v2"), 2).unwrap();
    let data = f.data_of("chromium");
    assert!(data.join("chrome/159.0.1.2/Chrome").exists());
    assert!(data.join("profile/Cookies").exists());
    uninstall(&f, "chromium").unwrap();
    assert!(!data.exists());
}

#[test]
fn launch_cleanup_removes_a_part_of_an_engine_s_download() {
    let (_h, f) = folders("engine-part");
    engine(&f);
    let helper = f.data_of("helper").join("getting");
    let mut other = manifest("helper");
    other.zsh = vec!["a.zsh".into()];
    let staged = stage(&f, "2-h", "a.zsh");
    commit(&f, &staged, &other, &repo("o", "b"), &tag("v1"), 2).unwrap();
    std::fs::create_dir_all(&helper).unwrap();
    launch_cleanup(&f);
    let data = f.data_of("chromium");
    assert!(!data.join("getting").exists());
    assert!(data.join("chrome/159.0.1.2/Chrome").exists());
    assert!(data.join("profile/Cookies").exists());
    assert!(helper.exists(), "another plugin's folder is its own");
}
