//! End-to-end plugin tests (Arch 2a): a plugin fetched, installed and loaded by the real shell integration,
//! or its themes read by the app. They need app code (`shell_integration`, `appearance`), so they live
//! here rather than beside the plugin modules.

use fuxx_plugins::fetch::{FetchError, latest, remove_work, stage};
use fuxx_plugins::shell::write;
use fuxx_plugins::store::Folders;
use fuxx_plugins::test_support::{FakeNet, rec, tmp, value, with_settings};
use std::fs;
use std::process::Command;

#[test]
fn example_plugin_installs_and_uninstalls_cleanly() {
    use fuxx_plugins::source::Repo;
    use fuxx_plugins::store::{self as plugin_store, Folders};
    use fuxx_plugins::themes as plugin_themes;

    let dir = tmp("example");
    let wrap = dir.join("src").join("owner-repo-sha");
    let example = crate::repo_root().join("examples/plugins/sunset-themes");
    std::fs::create_dir_all(&wrap).unwrap();
    let ok = Command::new("/bin/cp")
        .arg("-R")
        .arg(format!("{}/.", example.display()))
        .arg(&wrap)
        .status()
        .unwrap();
    assert!(ok.success());
    let tar = dir.join("a.tar.gz");
    let ok = Command::new("/usr/bin/tar")
        .arg("-czf")
        .arg(&tar)
        .arg("-C")
        .arg(dir.join("src"))
        .arg("owner-repo-sha")
        .status()
        .unwrap();
    assert!(ok.success());

    let repo = Repo {
        owner: "owner".into(),
        name: "repo".into(),
    };
    let mut net = FakeNet::default();
    net.gets
        .insert(repo.release_api(), Err(FetchError::Status(404)));
    net.gets
        .insert(repo.head_api(), Ok(r#"{"sha":"abc1234def"}"#.to_string()));
    let tarball_url = "https://api.github.com/repos/owner/repo/tarball/abc1234def";
    net.files.insert(tarball_url.into(), tar);

    let download = latest(&net, &repo, "arm64").unwrap();
    assert_eq!(download.url, tarball_url);
    let home = dir.join("home");
    let folders = Folders::under(&home);
    let staged = stage(&net, &download, &folders.staging()).unwrap();
    fuxx_plugins::manifest::accept(&staged.manifest, false).unwrap();
    assert_eq!(staged.manifest.id, "sunset-themes");
    let record = plugin_store::commit(
        &folders,
        &staged.plugin_dir,
        &staged.manifest,
        &repo,
        &staged.installed,
        1,
    )
    .unwrap();
    remove_work(&staged.work);
    assert_eq!(record.themes.len(), 2);

    let records = plugin_store::load(&folders);
    let themes = plugin_themes::list(&folders, &records, &[]);
    let names: Vec<&str> = themes.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Sunset", "Sunset Light"]);
    for name in names {
        let text = crate::appearance::read_theme_text(name, None, &themes).unwrap();
        assert!(text.contains("background ="), "{name} reads as a theme");
    }

    plugin_store::uninstall(&folders, "sunset-themes").unwrap();
    assert!(!folders.plugin("sunset-themes").exists());
    assert!(!folders.data_of("sunset-themes").exists());
    assert!(plugin_store::load(&folders).is_empty());
    let left: Vec<String> = std::fs::read_dir(&folders.plugins)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n != "plugins.json" && n != ".staging")
        .collect();
    assert!(left.is_empty(), "left behind: {left:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn helper_plugin_loads_and_uninstalls_cleanly() {
    use fuxx_plugins::source::Repo;
    use fuxx_plugins::store::{self as plugin_store, Folders};
    use fuxx_term::shell_integration::test_zsh::{run, screen_text, spawn};

    let dir = tmp("helper");
    let wrap = dir.join("src").join("owner-repo-sha");
    let example = crate::repo_root().join("examples/plugins/hello-helper");
    std::fs::create_dir_all(&wrap).unwrap();
    // `cp -R` keeps the executable bit, as a GitHub tarball does.
    let ok = Command::new("/bin/cp")
        .arg("-R")
        .arg(format!("{}/.", example.display()))
        .arg(&wrap)
        .status()
        .unwrap();
    assert!(ok.success());
    let tar = dir.join("a.tar.gz");
    let ok = Command::new("/usr/bin/tar")
        .arg("-czf")
        .arg(&tar)
        .arg("-C")
        .arg(dir.join("src"))
        .arg("owner-repo-sha")
        .status()
        .unwrap();
    assert!(ok.success());

    let repo = Repo {
        owner: "owner".into(),
        name: "repo".into(),
    };
    let mut net = FakeNet::default();
    net.gets
        .insert(repo.release_api(), Err(FetchError::Status(404)));
    net.gets
        .insert(repo.head_api(), Ok(r#"{"sha":"abc1234def"}"#.to_string()));
    let tarball_url = "https://api.github.com/repos/owner/repo/tarball/abc1234def";
    net.files.insert(tarball_url.into(), tar);

    let download = latest(&net, &repo, "arm64").unwrap();
    let home = dir.join("home");
    let folders = Folders::under(&home);
    let staged = stage(&net, &download, &folders.staging()).unwrap();
    fuxx_plugins::manifest::accept(&staged.manifest, true).unwrap();
    assert_eq!(staged.manifest.id, "hello-helper");
    let record = plugin_store::commit(
        &folders,
        &staged.plugin_dir,
        &staged.manifest,
        &repo,
        &staged.installed,
        1,
    )
    .unwrap();
    remove_work(&staged.work);
    assert!(record.runs_code());

    let si = dir.join("si");
    fuxx_term::shell_integration::install(&si).unwrap();
    let load = || {
        fuxx_plugins::shell::write(&si, &folders, &plugin_store::load(&folders), &[]).unwrap();
        let (core, _rx) = spawn(&home, None, &si, true, true);
        // Short output: the screen wraps at 80 columns.
        run(
            &core,
            "print -r -- \"[$(fuxx-hello 2>&1 | head -c 20)][${FUXX_HELLO-none}][${FUXX_HELLO_DATA:h:t}/${FUXX_HELLO_DATA:t}]\"",
        );
        screen_text(&core)
    };
    let screen = load();
    assert!(
        screen.contains("[hello from a fuxx pl][1][plugin-data/hello-helper]"),
        "screen:\n{screen}"
    );

    plugin_store::set_enabled(&folders, "hello-helper", false).unwrap();
    let screen = load();
    assert!(
        screen.contains("[zsh: command not fou][none][./]"),
        "screen:\n{screen}"
    );

    plugin_store::uninstall(&folders, "hello-helper").unwrap();
    fuxx_plugins::shell::write(&si, &folders, &plugin_store::load(&folders), &[]).unwrap();
    let script = std::fs::read_to_string(si.join("zsh/plugins.zsh")).unwrap();
    assert_eq!(script.lines().count(), 1, "only the header: {script}");
    assert!(!folders.plugin("hello-helper").exists());
    assert!(!folders.data_of("hello-helper").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plugins_load_under_odd_zsh_options_and_aliases() {
    use fuxx_term::shell_integration::test_zsh::{run, screen_text, spawn};
    let root = fuxx_base::test_temp::dir("fuxx-ps-odd");
    let _ = fs::remove_dir_all(&root);
    let (plugins, data, si, home) = (
        root.join("plugins"),
        root.join("data"),
        root.join("si"),
        root.join("home"),
    );
    fs::create_dir_all(plugins.join("odd/bin")).unwrap();
    fs::write(plugins.join("odd/a.zsh"), "SAW=$FUXX_PLUGIN_DIR\n").unwrap();
    fs::create_dir_all(home.join("sp ace")).unwrap();
    fs::write(
            home.join(".zshrc"),
            format!(
                "setopt ksh_arrays sh_word_split\nalias export='echo HIJACK'\nPATH=\"{}/sp ace:$PATH\"\n",
                home.display()
            ),
        )
        .unwrap();
    let f = Folders { plugins, data };
    let records = [rec("odd", true, Some("bin"), &["a.zsh"])];
    fuxx_term::shell_integration::install(&si).unwrap();
    write(&si, &f, &records, &[]).unwrap();
    let (core, _rx) = spawn(&home, None, &si, true, true);
    // Short answers, so the terminal's wrapping can't split them.
    let first = f.plugin("odd").join("bin").display().to_string();
    let own = f.plugin("odd").display().to_string();
    run(
        &core,
        &format!(
            "print -r -- \"R[$([[ ${{path[@]:0:1}} == '{first}' ]] && echo first)][$([[ $PATH == */usr/bin* ]] && echo usr)][$([[ $PATH == *'/sp ace:'* ]] && echo spaced)][$([[ $SAW == '{own}' ]] && echo saw)][${{FUXX_PLUGIN_DIR-unset}}]\""
        ),
    );
    let screen = screen_text(&core);
    assert!(
        screen.contains("R[first][usr][spaced][saw][unset]"),
        "screen:\n{screen}"
    );
    assert!(!screen.contains("HIJACK"), "screen:\n{screen}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_broken_plugin_does_not_stop_the_next() {
    use fuxx_term::shell_integration::test_zsh::{run, screen_text, spawn};
    let root = fuxx_base::test_temp::dir("fuxx-ps-broken");
    let _ = fs::remove_dir_all(&root);
    let (plugins, data, si, home) = (
        root.join("plugins"),
        root.join("data"),
        root.join("si"),
        root.join("home"),
    );
    for (id, text) in [
        ("bad", "${undefined_fuxx_var?boom}\nP1=after\n"),
        ("good", "P2=two\n"),
    ] {
        fs::create_dir_all(plugins.join(id)).unwrap();
        fs::write(plugins.join(id).join("a.zsh"), text).unwrap();
    }
    fs::create_dir_all(&home).unwrap();
    let f = Folders { plugins, data };
    let records = [
        rec("bad", true, None, &["a.zsh"]),
        rec("good", true, None, &["a.zsh"]),
    ];
    fuxx_term::shell_integration::install(&si).unwrap();
    write(&si, &f, &records, &[]).unwrap();
    let (core, _rx) = spawn(&home, None, &si, true, true);
    run(&core, "print -r -- \"[$P2][${FUXX_PLUGIN_DIR-unset}]\"");
    let screen = screen_text(&core);
    assert!(screen.contains("[two][unset]"), "screen:\n{screen}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_plugin_sees_its_changed_settings_only_while_it_loads() {
    use fuxx_term::shell_integration::test_zsh::{run, screen_text, spawn};
    let root = fuxx_base::test_temp::dir("fuxx-ps-settings");
    let _ = fs::remove_dir_all(&root);
    let (plugins, data, si, home) = (
        root.join("plugins"),
        root.join("data"),
        root.join("si"),
        root.join("home"),
    );
    fs::create_dir_all(plugins.join("fc")).unwrap();
    fs::write(
            plugins.join("fc/a.zsh"),
            "SEEN=\"${FUXX_PLUGIN_SETTING_LIST-x}/${FUXX_PLUGIN_SETTING_LIST_DELAY-x}/${FUXX_PLUGIN_SETTING_LIST_SIZE-x}\"\n",
        )
        .unwrap();
    fs::create_dir_all(&home).unwrap();
    let f = Folders { plugins, data };
    let records = [with_settings(rec("fc", true, None, &["a.zsh"]))];
    let values = [
        value("plugin.fc.list", "off"),
        value("plugin.fc.list_delay", "1.5"),
    ];
    fuxx_term::shell_integration::install(&si).unwrap();
    write(&si, &f, &records, &values).unwrap();
    let (core, _rx) = spawn(&home, None, &si, true, true);
    run(
        &core,
        "print -r -- \"S[$SEEN][${FUXX_PLUGIN_SETTING_LIST-unset}]\"",
    );
    let screen = screen_text(&core);
    // list_size wasn't changed, so it isn't set; after loading, none is.
    assert!(screen.contains("S[off/1.5/x][unset]"), "screen:\n{screen}");
    let _ = fs::remove_dir_all(&root);
}
