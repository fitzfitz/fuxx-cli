//! Which Chrome is found first, on made-up app folders.

use std::os::unix::fs::PermissionsExt;

use super::*;

fn app(folder: &Path, browser: usize, version: &str) -> PathBuf {
    let (name, program) = BROWSERS[browser];
    let app = folder.join(format!("{name}.app/Contents"));
    let program = app.join("MacOS").join(program);
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::fs::write(&program, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).unwrap();
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>\
         <key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>"
    );
    std::fs::write(app.join("Info.plist"), plist).unwrap();
    program
}

fn folders(name: &str) -> [PathBuf; 2] {
    let dir = fuxx_base::test_temp::dir(&format!("chromium-find-{name}"));
    [dir.join("Applications"), dir.join("home/Applications")]
}

fn names(found: &[Found]) -> Vec<(&str, &str, bool)> {
    let each = found.iter();
    each.map(|f| (f.name.as_str(), f.version.as_str(), f.old))
        .collect()
}

#[test]
fn a_better_known_browser_goes_before_a_nearer_folder() {
    let [all, own] = folders("order");
    app(&all, 3, "159.1.0.0");
    app(&all, 2, "159.0.0.2");
    app(&own, 1, "150.0.0.0");
    let chrome = app(&own, 0, "159.0.0.1");
    let found = find(&[all, own], None);
    assert_eq!(
        names(&found),
        [
            ("Google Chrome", "159.0.0.1", false),
            ("Chromium", "150.0.0.0", false),
            ("Microsoft Edge", "159.0.0.2", false),
            ("Brave Browser", "159.1.0.0", false),
        ]
    );
    assert_eq!(found[0].path, chrome.to_string_lossy());
}

#[test]
fn both_folders_are_looked_in_and_the_mac_s_goes_first() {
    let [all, own] = folders("both");
    app(&own, 0, "159.0.0.1");
    app(&all, 0, "158.0.0.1");
    let found = find(&[all, own], None);
    assert_eq!(
        names(&found),
        [
            ("Google Chrome", "158.0.0.1", false),
            ("Google Chrome", "159.0.0.1", false)
        ]
    );
}

#[test]
fn one_that_is_too_old_says_so() {
    let [all, own] = folders("old");
    app(&all, 0, "131.0.6778.265");
    app(&own, 2, "132.0.2957.115");
    assert_eq!(
        names(&find(&[all, own], None)),
        [
            ("Google Chrome", "131.0.6778.265", true),
            ("Microsoft Edge", "132.0.2957.115", false)
        ]
    );
}

#[test]
fn a_broken_app_is_none() {
    let [all, own] = folders("broken");
    std::fs::remove_file(app(&all, 0, "159.0.0.1")).unwrap();
    let program = app(&all, 1, "159.0.0.1");
    std::fs::set_permissions(&program, PermissionsExt::from_mode(0o644)).unwrap();
    app(&own, 2, "no version");
    assert_eq!(find(&[all, own], None), []);
}

#[test]
fn the_one_fuxx_downloaded_is_last_and_the_newest_of_them() {
    let [all, data] = folders("own");
    app(&all, 3, "159.1.0.0");
    for version in ["99.0.0.0", "159.0.1.2", "159.0.1.10"] {
        let program = data.join("chrome").join(version).join(OWN_PROGRAM);
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).unwrap();
    }
    let newest = data.join("chrome/159.0.1.10").join(OWN_PROGRAM);
    let found = find(&[all], Some(&data));
    assert_eq!(
        names(&found),
        [
            ("Brave Browser", "159.1.0.0", false),
            ("Chrome for Testing", "159.0.1.10", false)
        ]
    );
    // Once it runs, the ones before it are of no use to anyone.
    drop_older(&newest);
    let left = std::fs::read_dir(data.join("chrome")).unwrap().count();
    assert_eq!((left, newest.exists()), (1, true));
}

#[test]
fn running_an_installed_one_removes_nothing() {
    let [all, _] = folders("installed");
    let chrome = app(&all, 0, "159.0.0.1");
    app(&all, 1, "100.0.0.1");
    drop_older(&chrome);
    assert_eq!(std::fs::read_dir(&all).unwrap().count(), 2);
}
