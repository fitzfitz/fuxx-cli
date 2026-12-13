use super::*;
use crate::manifest::ManifestError;
use crate::test_support::{FakeNet, tmp};

fn conf(extra: &str) -> String {
    format!("format = 1\nid = demo\nname = Demo\nversion = 1.0\n{extra}")
}

/// A GitHub-style tarball: one wrapper folder holding the plugin files.
fn tarball(dir: &Path, files: &[(&str, &str)]) -> PathBuf {
    let wrap = dir.join("src").join("owner-repo-abc");
    for (name, text) in files {
        let p = wrap.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    let out = dir.join("a.tar.gz");
    let ok = Command::new("/usr/bin/tar")
        .arg("-czf")
        .arg(&out)
        .arg("-C")
        .arg(dir.join("src"))
        .arg("owner-repo-abc")
        .status()
        .unwrap();
    assert!(ok.success());
    out
}

fn download(kind: ArchiveKind, sha: Option<&str>) -> Download {
    Download {
        url: "https://x/a".into(),
        kind,
        sha256: sha.map(str::to_string),
        installed: Installed::Tag("v1".into()),
    }
}

fn net_with(file: &Path) -> FakeNet {
    let mut n = FakeNet::default();
    n.files.insert("https://x/a".into(), file.to_path_buf());
    n
}

fn repo() -> Repo {
    Repo {
        owner: "o".into(),
        name: "r".into(),
    }
}

#[test]
fn answer_reads_curl_output() {
    assert_eq!(answer(true, "{}\n200"), Ok("{}".to_string()));
    assert_eq!(answer(false, "\n404"), Err(FetchError::Status(404)));
    assert_eq!(answer(false, "\n403"), Err(FetchError::Status(403)));
    assert_eq!(answer(false, "\n000"), Err(FetchError::Offline));
    assert_eq!(answer(false, ""), Err(FetchError::Offline));
    assert_eq!(answer(false, "x\n200"), Err(FetchError::Offline));
}

#[test]
fn release_first_then_head_then_no_repo() {
    let r = repo();
    let mut n = FakeNet::default();
    n.gets.insert(
        r.release_api(),
        Ok(r#"{"tag_name":"v2","tarball_url":"https://t/v2","assets":[]}"#.into()),
    );
    let d = latest(&n, &r, "arm64").unwrap();
    assert_eq!(d.url, "https://t/v2");

    let mut n = FakeNet::default();
    n.gets.insert(r.release_api(), Err(FetchError::Status(404)));
    n.gets.insert(r.head_api(), Ok(r#"{"sha":"abc"}"#.into()));
    let d = latest(&n, &r, "arm64").unwrap();
    assert_eq!(d, plugin_source::from_head(&r, "abc"));

    let mut n = FakeNet::default();
    n.gets.insert(r.release_api(), Err(FetchError::Status(404)));
    n.gets.insert(r.head_api(), Err(FetchError::Status(404)));
    assert_eq!(
        latest(&n, &r, "arm64"),
        Err("There's no public repo at github.com/o/r.".to_string())
    );
}

#[test]
fn other_failures_use_friendly_text() {
    let r = repo();
    let mut n = FakeNet::default();
    n.gets.insert(r.release_api(), Err(FetchError::Status(403)));
    assert_eq!(
        latest(&n, &r, "arm64"),
        Err(error_text(&FetchError::Status(403)))
    );
    let mut n = FakeNet::default();
    n.gets
        .insert(r.release_api(), Ok(r#"{"message":"Boom"}"#.into()));
    assert!(latest(&n, &r, "arm64").unwrap_err().contains("Boom"));
}

#[test]
fn friendly_errors() {
    assert_eq!(
        error_text(&FetchError::Offline),
        "fuxx couldn't reach GitHub. Check your connection and try again."
    );
    assert_eq!(
        error_text(&FetchError::Status(403)),
        "GitHub is limiting requests from this Mac for now. Try again in an hour."
    );
    assert_eq!(
        error_text(&FetchError::Status(429)),
        error_text(&FetchError::Status(403))
    );
    assert_eq!(
        error_text(&FetchError::Status(500)),
        "GitHub answered 500. Try again later."
    );
    assert_eq!(
        error_text(&FetchError::TooBig),
        "This plugin is over 100 MB, so fuxx won't download it."
    );
}

#[test]
fn stages_a_real_tarball() {
    let dir = tmp("tar");
    let t = tarball(
        &dir,
        &[
            (MANIFEST, &conf("theme = Sunset\n")),
            ("Sunset", "background = #000000\n"),
        ],
    );
    let staging = dir.join("staging");
    let s = stage(
        &net_with(&t),
        &download(ArchiveKind::Tarball, None),
        &staging,
    )
    .unwrap();
    assert!(s.plugin_dir.ends_with("owner-repo-abc"));
    assert_eq!(s.manifest.id, "demo");
    assert_eq!(s.installed, Installed::Tag("v1".into()));
    assert!(s.work.starts_with(&staging));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stages_a_real_zip_with_files_at_its_root() {
    let dir = tmp("zip");
    let folder = dir.join("plug");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(MANIFEST), conf("")).unwrap();
    let zip = dir.join("a.zip");
    let ok = Command::new("/usr/bin/ditto")
        .args(["-c", "-k"])
        .arg(&folder)
        .arg(&zip)
        .status()
        .unwrap();
    assert!(ok.success());
    let staging = dir.join("staging");
    let s = stage(&net_with(&zip), &download(ArchiveKind::Zip, None), &staging).unwrap();
    assert_eq!(s.plugin_dir, s.work.join("unpacked"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_repo_without_a_manifest_is_not_a_plugin() {
    let dir = tmp("nomf");
    let t = tarball(&dir, &[("README.md", "hi")]);
    let staging = dir.join("staging");
    let e = stage(
        &net_with(&t),
        &download(ArchiveKind::Tarball, None),
        &staging,
    )
    .unwrap_err();
    assert_eq!(
        e,
        "This repo isn't a fuxx plugin (it has no fuxx-plugin.conf)."
    );
    assert_eq!(std::fs::read_dir(&staging).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_checksum_mismatch_is_refused() {
    let dir = tmp("sum");
    let t = tarball(&dir, &[(MANIFEST, &conf(""))]);
    let staging = dir.join("staging");
    let zeros = "0".repeat(64);
    let e = stage(
        &net_with(&t),
        &download(ArchiveKind::Tarball, Some(&zeros)),
        &staging,
    )
    .unwrap_err();
    assert_eq!(
        e,
        "The download didn't match its checksum, so fuxx didn't install it."
    );
    assert_eq!(std::fs::read_dir(&staging).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_matching_checksum_passes_in_any_case() {
    let dir = tmp("sumok");
    let t = tarball(&dir, &[(MANIFEST, &conf(""))]);
    let sum = sha256_of(&t).unwrap().to_uppercase();
    let staging = dir.join("staging");
    let s = stage(
        &net_with(&t),
        &download(ArchiveKind::Tarball, Some(&sum)),
        &staging,
    );
    assert!(s.is_ok(), "{s:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn too_big_is_refused() {
    let dir = tmp("big");
    let staging = dir.join("staging");
    let n = FakeNet {
        sparse: true,
        ..Default::default()
    };
    let e = stage(&n, &download(ArchiveKind::Tarball, None), &staging).unwrap_err();
    assert_eq!(e, error_text(&FetchError::TooBig));
    assert_eq!(std::fs::read_dir(&staging).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn manifest_errors_come_through() {
    let dir = tmp("fmt");
    let t = tarball(
        &dir,
        &[(
            MANIFEST,
            "format = 2\nid = demo\nname = Demo\nversion = 1\n",
        )],
    );
    let staging = dir.join("staging");
    let e = stage(
        &net_with(&t),
        &download(ArchiveKind::Tarball, None),
        &staging,
    )
    .unwrap_err();
    assert_eq!(e, ManifestError::NewerFormat(2).message());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_broken_archive_cannot_be_unpacked() {
    let dir = tmp("bad");
    let junk = dir.join("junk");
    std::fs::write(&junk, "not an archive").unwrap();
    let staging = dir.join("staging");
    let e = stage(
        &net_with(&junk),
        &download(ArchiveKind::Tarball, None),
        &staging,
    )
    .unwrap_err();
    assert_eq!(e, "fuxx couldn't unpack this plugin.");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tar_listing_sizes_add_up() {
    let listing = "drwxr-xr-x  0 me staff       0 Nov 13 05:44 p/\n\
                       -rw-r--r--  0 me staff       5 Nov 13 05:44 p/a\n\
                       lrwxr-xr-x  0 me staff       0 Nov 13 05:44 p/link -> a\n\
                       -rw-r--r--  0 me staff      10 Nov 13 05:44 p/sub/b c\n";
    assert_eq!(tar_listing_size(listing), Some(15));
    assert_eq!(tar_listing_size(""), Some(0));
    assert_eq!(tar_listing_size("not a listing\n"), None);
}

#[test]
fn zipinfo_total_reads_the_uncompressed_bytes() {
    let out = "8 files, 668 bytes uncompressed, 364 bytes compressed:  45.5%\n";
    assert_eq!(zipinfo_total(out), Some(668));
    assert_eq!(zipinfo_total("nonsense"), None);
}

#[test]
fn the_unpacked_size_is_read_before_unpacking() {
    let dir = tmp("unpacked-size");
    let body = "x".repeat(600);
    let tgz = tarball(
        &dir,
        &[("fuxx-plugin.conf", &conf("")), ("big", body.as_str())],
    );
    let size = unpacked_size(&tgz, ArchiveKind::Tarball).unwrap();
    assert!((600..2000).contains(&size), "{size}");
    assert!(too_big_unpacked(&tgz, ArchiveKind::Tarball, 1000).is_ok());
    assert_eq!(
        too_big_unpacked(&tgz, ArchiveKind::Tarball, 500),
        Err(UNPACKS_TOO_BIG.to_string())
    );
    // A zip is measured too.
    let zip = dir.join("a.zip");
    let ok = Command::new("/usr/bin/ditto")
        .args(["-c", "-k", "--norsrc"])
        .arg(dir.join("src").join("owner-repo-abc"))
        .arg(&zip)
        .status()
        .unwrap();
    assert!(ok.success());
    assert!(unpacked_size(&zip, ArchiveKind::Zip).unwrap() >= 600);
    assert_eq!(
        too_big_unpacked(&zip, ArchiveKind::Zip, 500),
        Err(UNPACKS_TOO_BIG.to_string())
    );
    // Something that can't be listed is refused as unpackable.
    let junk = dir.join("junk");
    std::fs::write(&junk, "not an archive").unwrap();
    assert_eq!(
        too_big_unpacked(&junk, ArchiveKind::Tarball, MAX_UNPACKED),
        Err("fuxx couldn't unpack this plugin.".to_string())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_unpacked_cap_is_500_mb() {
    assert_eq!(MAX_UNPACKED, 500 * 1024 * 1024);
    assert_eq!(
        UNPACKS_TOO_BIG,
        "This plugin unpacks to over 500 MB, so fuxx won't install it."
    );
}

#[test]
fn a_read_only_folder_is_still_cleaned_up() {
    let dir = tmp("ro");
    let wrap = dir.join("src").join("owner-repo-abc");
    std::fs::create_dir_all(wrap.join("locked")).unwrap();
    std::fs::write(wrap.join("locked/f"), "x").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(wrap.join("locked"), std::fs::Permissions::from_mode(0o555)).unwrap();
    let t = dir.join("a.tar.gz");
    let ok = Command::new("/usr/bin/tar")
        .arg("-czf")
        .arg(&t)
        .arg("-C")
        .arg(dir.join("src"))
        .arg("owner-repo-abc")
        .status()
        .unwrap();
    assert!(ok.success());
    std::fs::set_permissions(wrap.join("locked"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let staging = dir.join("staging");
    let e = stage(
        &net_with(&t),
        &download(ArchiveKind::Tarball, None),
        &staging,
    )
    .unwrap_err();
    assert!(e.starts_with("This repo isn't a fuxx plugin"));
    assert_eq!(std::fs::read_dir(&staging).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

fn tar_of(dir: &Path, entry: &str) -> PathBuf {
    let out = dir.join("a.tar.gz");
    let ok = Command::new("/usr/bin/tar")
        .arg("-czf")
        .arg(&out)
        .arg("-C")
        .arg(dir.join("src"))
        .arg(entry)
        .status()
        .unwrap();
    assert!(ok.success());
    out
}

#[test]
fn a_symlinked_plugin_folder_is_refused() {
    let dir = tmp("lnkdir");
    let outside = dir.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join(MANIFEST), conf("")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::os::unix::fs::symlink(&outside, dir.join("src/owner-repo-abc")).unwrap();
    let t = tar_of(&dir, "owner-repo-abc");
    let staging = dir.join("staging");
    let e = stage(
        &net_with(&t),
        &download(ArchiveKind::Tarball, None),
        &staging,
    )
    .unwrap_err();
    assert_eq!(
        e,
        "This repo isn't a fuxx plugin (it has no fuxx-plugin.conf)."
    );
    assert_eq!(std::fs::read_dir(&staging).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_symlinked_manifest_is_refused() {
    let dir = tmp("lnkconf");
    let outside = dir.join("real.conf");
    std::fs::write(&outside, conf("")).unwrap();
    let wrap = dir.join("src").join("owner-repo-abc");
    std::fs::create_dir_all(&wrap).unwrap();
    std::os::unix::fs::symlink(&outside, wrap.join(MANIFEST)).unwrap();
    let t = tar_of(&dir, "owner-repo-abc");
    let staging = dir.join("staging");
    let e = stage(
        &net_with(&t),
        &download(ArchiveKind::Tarball, None),
        &staging,
    )
    .unwrap_err();
    assert_eq!(
        e,
        "This repo isn't a fuxx plugin (it has no fuxx-plugin.conf)."
    );
    assert_eq!(std::fs::read_dir(&staging).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn curl_cap_outlasts_curl_max_time() {
    use std::ffi::OsString;
    use std::time::Duration;
    assert!(CURL_CAP > Duration::from_secs(60));
    let to = Path::new("/tmp/x.tar.gz");
    for args in [
        curl_args("https://e.x", None),
        curl_args("https://e.x", Some(to)),
    ] {
        let at = args
            .iter()
            .position(|a| a == "--max-time")
            .expect("--max-time");
        assert_eq!(args[at + 1], OsString::from("60"));
    }
}

/// An unpack that hangs (a huge or crafted archive, a stuck disk) is stopped at its cap and the
/// install fails saying so, instead of waiting forever (your cap: 2 minutes).
#[test]
fn a_hung_unpack_is_stopped_at_the_cap() {
    assert_eq!(UNPACK_CAP, std::time::Duration::from_secs(120));
    let started = std::time::Instant::now();
    let e = run_unpack(
        "/bin/sleep",
        vec!["10".into()],
        std::time::Duration::from_millis(200),
    )
    .unwrap_err();
    assert_eq!(e, UNPACK_TOO_SLOW);
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    assert_eq!(
        run_unpack("/usr/bin/false", Vec::new(), UNPACK_CAP).unwrap_err(),
        CANT_UNPACK
    );
    assert!(run_unpack("/usr/bin/true", Vec::new(), UNPACK_CAP).is_ok());
}
