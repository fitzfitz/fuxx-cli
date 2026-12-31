use super::*;

#[test]
fn parses_the_theme_example() {
    let m = parse(
        "format = 1\nid = sunset-themes\nname = Sunset Themes\nversion = 1.0.0\n\
             description = Warm themes.\ntheme = themes/Sunset\ntheme = themes/Sunset Light\n",
    )
    .unwrap();
    assert_eq!(m.id, "sunset-themes");
    assert_eq!(m.themes, ["themes/Sunset", "themes/Sunset Light"]);
    assert_eq!(m.theme_names(), ["Sunset", "Sunset Light"]);
    assert!(!m.runs_code());
}

#[test]
fn refusals() {
    assert_eq!(
        parse("id = a1\nname = n\nversion = 1"),
        Err(ManifestError::Missing("format"))
    );
    assert_eq!(
        parse("format = 3\nid = ab\nname = n\nversion = 1"),
        Err(ManifestError::NewerFormat(3))
    );
    assert_eq!(
        parse("format = one\nid = ab\nname = n\nversion = 1"),
        Err(ManifestError::BadFormat("one".into()))
    );
    assert_eq!(
        parse("format = 1\nid = A_b\nname = n\nversion = 1"),
        Err(ManifestError::BadId("A_b".into()))
    );
}

#[test]
fn an_empty_name_or_version_is_missing() {
    assert_eq!(
        parse("format = 1\nid = ab\nname =\nversion = 1"),
        Err(ManifestError::Missing("name"))
    );
    assert_eq!(
        parse("format = 1\nid = ab\nname = n\nversion ="),
        Err(ManifestError::Missing("version"))
    );
}

#[test]
fn ids() {
    assert!(valid_id("ab"));
    assert!(valid_id("fuxx-completes"));
    assert!(valid_id(&"a".repeat(40)));
    assert!(!valid_id("a"));
    assert!(!valid_id(&"a".repeat(41)));
    assert!(!valid_id("Ab"));
    assert!(!valid_id("a/b"));
    assert!(!valid_id(".."));
}

#[test]
fn declared_settings_keep_the_manifest_valid() {
    let m = manifest_with(
        "zsh = a.zsh\nsetting.list = bool on  Show a suggestion list when you pause\n\
             setting.list_delay = number 3 Seconds of pause\nsetting.bad = colour red Nope\n",
    );
    let names: Vec<&str> = m.settings.iter().map(|s| s.name.as_str()).collect();
    // The malformed line is skipped; the plugin still parses.
    assert_eq!(names, ["list", "list_delay"]);
    assert_eq!(m.settings[1].kind, crate::settings::Kind::Number);
    assert!(manifest_with("").settings.is_empty());
}

#[test]
fn unknown_keys_are_ignored() {
    assert!(parse("format = 1\nid = ab\nname = n\nversion = 1\nscreen = x").is_ok());
}

#[test]
fn code_plugins_are_accepted_now() {
    let m = parse("format = 1\nid = ab\nname = n\nversion = 1\nzsh = a.zsh").unwrap();
    assert!(m.runs_code());
    assert_eq!(accept(&m, CODE_ALLOWED), Ok(()));
    // The refusal still works for a build that turns code off.
    assert_eq!(accept(&m, false), Err(ManifestError::RunsCode));
}

fn put_executable(path: &Path, bytes: &[u8]) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, bytes).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_bin_needs_a_program_for_this_mac() {
    let root = fuxx_base::test_temp::dir("fuxx-manifest-chip");
    let _ = std::fs::remove_dir_all(&root);
    let check = |name: &str, fill: &dyn Fn(&Path)| {
        let dir = root.join(name);
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        fill(&dir.join("bin"));
        check_files(&dir, &manifest_with("bin = bin\n"))
    };
    let none = Err(ManifestError::NoProgramForThisMac);

    // Only a file without an execute bit.
    assert_eq!(
        check("plain", &|b| std::fs::write(b.join("tool"), "#!/bin/sh\n")
            .unwrap()),
        none
    );
    // An empty folder.
    assert_eq!(check("empty", &|_| {}), none);
    // An executable script.
    assert_eq!(
        check("script", &|b| put_executable(
            &b.join("tool"),
            b"#!/bin/sh\necho hi\n"
        )),
        Ok(())
    );
    // An executable that is neither a script nor a Mach-O.
    assert_eq!(
        check("junk", &|b| put_executable(&b.join("tool"), b"hello world")),
        none
    );
    // A link to a script does not count.
    assert_eq!(
        check("link", &|b| {
            put_executable(&root.join("link/real"), b"#!/bin/sh\n");
            std::os::unix::fs::symlink(root.join("link/real"), b.join("tool")).unwrap();
        }),
        none
    );
    // A Mach-O built for this chip: the test program itself.
    let me = std::env::current_exe().unwrap();
    assert_eq!(
        check("this-chip", &|b| {
            std::fs::copy(&me, b.join("tool")).unwrap();
        }),
        Ok(())
    );
    // /usr/bin/true holds an x86_64 slice, which is "the other chip" on an arm64 Mac.
    let other = if crate::source::chip() == "arm64" {
        "x86_64"
    } else {
        "arm64"
    };
    let thinned = root.join("thin-other");
    let made = std::process::Command::new("/usr/bin/lipo")
        .args(["/usr/bin/true", "-thin", other, "-output"])
        .arg(&thinned)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    // If lipo can't cut that slice out here, there is nothing to assert.
    if made {
        assert_eq!(
            check("other-chip", &|b| {
                put_executable(&b.join("tool"), &std::fs::read(&thinned).unwrap());
            }),
            none
        );
        // A universal binary holding this chip and the other one.
        let universal = root.join("universal-bin");
        let both = std::process::Command::new("/usr/bin/lipo")
            .args(["-create"])
            .arg(&me)
            .arg(&thinned)
            .arg("-output")
            .arg(&universal)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if both {
            assert_eq!(
                check("universal", &|b| {
                    put_executable(&b.join("tool"), &std::fs::read(&universal).unwrap());
                }),
                Ok(())
            );
        }
    }
    // One good program among bad ones is enough.
    assert_eq!(
        check("mixed", &|b| {
            put_executable(&b.join("a"), b"junk");
            put_executable(&b.join("b"), b"#!/bin/sh\n");
        }),
        Ok(())
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn messages_are_the_fixed_copy() {
    assert_eq!(
        ManifestError::Missing("id").message(),
        "This plugin's fuxx-plugin.conf has no `id`."
    );
    assert_eq!(
        ManifestError::RunsCode.message(),
        "This plugin runs a program. fuxx can install those from a later version."
    );
    assert_eq!(
        ManifestError::NoProgramForThisMac.message(),
        "This plugin has no program for this Mac."
    );
}

fn manifest_with(extra: &str) -> Manifest {
    parse(&format!(
        "format = 1\nid = ab\nname = n\nversion = 1\n{extra}"
    ))
    .unwrap()
}

#[test]
fn files_must_exist_inside_the_folder() {
    let root = fuxx_base::test_temp::dir("fuxx-manifest-files");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("themes")).unwrap();
    std::fs::create_dir_all(root.join("tools")).unwrap();
    std::fs::write(root.join("themes/Sunset"), "background = 000000\n").unwrap();
    std::fs::write(root.join("a.zsh"), "").unwrap();
    put_executable(&root.join("tools/run"), b"#!/bin/sh\n");
    let outside = fuxx_base::test_temp::dir("fuxx-manifest-out");
    std::fs::write(&outside, "x").unwrap();
    std::os::unix::fs::symlink(&outside, root.join("themes/Link")).unwrap();
    let outside_dir = fuxx_base::test_temp::dir("fuxx-manifest-outdir");
    std::fs::create_dir_all(&outside_dir).unwrap();
    std::fs::write(outside_dir.join("Sunset"), "x").unwrap();
    std::os::unix::fs::symlink(&outside_dir, root.join("linked")).unwrap();

    let check = |extra: &str| check_files(&root, &manifest_with(extra));
    assert_eq!(check("theme = themes/Sunset\n"), Ok(()));
    assert_eq!(
        check("theme = ../x\n"),
        Err(ManifestError::PathOutside("../x".into()))
    );
    assert_eq!(
        check("theme = /etc/hosts\n"),
        Err(ManifestError::PathOutside("/etc/hosts".into()))
    );
    assert_eq!(
        check("theme = themes/Nope\n"),
        Err(ManifestError::FileMissing("themes/Nope".into()))
    );
    assert_eq!(
        check("theme = themes/Link\n"),
        Err(ManifestError::PathOutside("themes/Link".into()))
    );
    assert_eq!(
        check("theme = linked/Sunset\n"),
        Err(ManifestError::PathOutside("linked/Sunset".into()))
    );
    assert_eq!(check("bin = tools\nzsh = a.zsh\n"), Ok(()));
    assert_eq!(
        check("bin = a.zsh\n"),
        Err(ManifestError::FileMissing("a.zsh".into()))
    );
    assert_eq!(
        check("zsh = ../a.zsh\n"),
        Err(ManifestError::PathOutside("../a.zsh".into()))
    );
    assert_eq!(
        check("zsh = tools\n"),
        Err(ManifestError::FileMissing("tools".into()))
    );

    // A bin folder with nothing this Mac can run is refused.
    std::fs::create_dir_all(root.join("empty-bin")).unwrap();
    assert_eq!(
        check("bin = empty-bin\n"),
        Err(ManifestError::NoProgramForThisMac)
    );

    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_file(&outside);
    let _ = std::fs::remove_dir_all(&outside_dir);
}

/// A manifest of format 2, `more` added.
fn engine_with(more: &str) -> Result<Manifest, ManifestError> {
    parse(&format!(
        "format = 2\nid = chromium\nname = Chromium\nversion = 1\n{more}"
    ))
}

#[test]
fn an_engine_is_a_program_that_no_terminal_runs() {
    let m = engine_with("engine = bin/fuxx-chromium\n").unwrap();
    assert_eq!(m.engine.as_deref(), Some("bin/fuxx-chromium"));
    assert!(m.runs_code());
    assert!(!m.in_terminals());
    assert_eq!(m.bin, None, "it isn't on PATH");
    assert!(manifest_with("zsh = a.zsh\n").in_terminals());
}

#[test]
fn an_engine_needs_format_2() {
    let old = parse("format = 1\nid = chromium\nname = n\nversion = 1\nengine = bin/x");
    assert_eq!(old, Err(ManifestError::NeedsFormat("engine", 2)));
    assert_eq!(
        ManifestError::NeedsFormat("engine", 2).message(),
        "This plugin's fuxx-plugin.conf has `engine`, which needs `format = 2`."
    );
}

#[test]
fn an_engine_is_a_program_of_the_plugin_s_own() {
    let root = fuxx_base::test_temp::dir("fuxx-manifest-engine");
    std::fs::create_dir_all(root.join("bin")).unwrap();
    let check = |engine: &str| {
        let m = engine_with(&format!("engine = {engine}\n")).unwrap();
        check_files(&root, &m)
    };
    let outside = |p: &str| Err(ManifestError::PathOutside(p.to_string()));
    assert_eq!(check("/bin/sh"), outside("/bin/sh"));
    assert_eq!(check("../sh"), outside("../sh"));
    assert_eq!(
        check("bin/none"),
        Err(ManifestError::FileMissing("bin/none".into()))
    );
    std::os::unix::fs::symlink("/bin/sh", root.join("bin/link")).unwrap();
    assert_eq!(check("bin/link"), outside("bin/link"));
    std::fs::write(root.join("bin/plain"), "#!/bin/sh\n").unwrap();
    assert_eq!(check("bin/plain"), Err(ManifestError::NoProgramForThisMac));
    put_executable(&root.join("bin/engine"), b"#!/bin/sh\n");
    assert_eq!(check("bin/engine"), Ok(()));
}
