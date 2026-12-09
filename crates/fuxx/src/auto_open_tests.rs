use super::*;
use std::process::Command;

const URL: &str = "http://localhost:5173";
const BROWSER: &str = "/x/shims/fuxx-browser";

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn target(a: &[&str]) -> Option<String> {
    auto_open_target(&args(a), BROWSER, Path::new("/nonexistent"))
}

#[test]
fn a_lone_web_address_is_taken_over() {
    assert_eq!(target(&[URL]).as_deref(), Some(URL));
    assert_eq!(
        target(&["HTTPS://example.com/a?b=c"]).as_deref(),
        Some("HTTPS://example.com/a?b=c")
    );
    assert_eq!(target(&["-u", URL]).as_deref(), Some(URL));
    assert_eq!(target(&["--url", URL]).as_deref(), Some(URL));
}

#[test]
fn our_own_browser_shim_as_the_app_is_taken_over() {
    assert_eq!(target(&["-a", BROWSER, URL]).as_deref(), Some(URL));
    assert_eq!(target(&["-a", "fuxx-browser", URL]).as_deref(), Some(URL));
    assert_eq!(target(&["-a", "Safari", URL]), None);
}

#[test]
fn anything_else_goes_to_the_real_open() {
    for a in [
        &[][..],
        &["file:///tmp/code/my-app/report.pdf"],
        &["code/my-app/index.html"],
        &["code/my-app"],
        &["mailto:team@example.com"],
        &["http://"],
        &["https://"],
        &["httpx://example.com"],
        &[URL, URL],
        &["-R", URL],
        &["-a", "Safari", URL],
        &["-u", "file:///etc/hosts"],
        &["--", URL],
        &["-n", "-u", URL],
    ] {
        assert_eq!(target(a), None, "{a:?}");
    }
}

/// Chore 35: what `link open` takes from a shim: a web address, or a local page's.
#[test]
fn link_open_takes_a_web_address_or_a_local_page() {
    assert!(takes(URL) && takes("file:///x/my-app/index.html"));
    for no in [
        "file:///etc/hosts",
        "/x/my-app/index.html",
        "mailto:team@example.com",
    ] {
        assert!(!takes(no), "{no}");
    }
}

#[test]
fn the_shim_folder_follows_the_dev_split() {
    let home = Path::new("/Users/me");
    assert_eq!(
        shims_path_for(home, false),
        Path::new("/Users/me/.local/share/fuxx/shims")
    );
    assert_eq!(
        shims_path_for(home, true),
        Path::new("/Users/me/.local/share/fuxx-dev/shims")
    );
}

/// A tool that splits `$BROWSER` on spaces (gh) must still run it: neither the folder nor
/// `BROWSER` holds any whitespace, and `BROWSER` is the folder's `fuxx-browser`.
#[test]
fn the_shim_folder_and_browser_have_no_whitespace() {
    let home = Path::new("/Users/me");
    for dev in [false, true] {
        let dir = shims_path_for(home, dev);
        let text = dir.display().to_string();
        assert!(!text.contains(char::is_whitespace), "{text}");
        let vars = shim_vars(&dir);
        let browser = vars.iter().find(|(k, _)| k == "BROWSER").map(|(_, v)| v);
        assert_eq!(
            browser.map(String::as_str),
            dir.join("fuxx-browser").to_str()
        );
        assert!(!browser.unwrap().contains(char::is_whitespace));
    }
}

/// The folder an earlier build wrote (under "Application Support") goes at start, only when
/// it holds nothing but shims; anything else of yours keeps it.
#[test]
fn the_old_shim_folder_goes_only_when_it_holds_just_shims() {
    let home = Path::new("/Users/me");
    assert_eq!(
        old_shims_paths_for(home),
        [
            Path::new("/Users/me/Library/Application Support/fuxx/shims"),
            Path::new("/Users/me/Library/Application Support/fuxx/shims-dev"),
        ]
    );
    let t = fuxx_base::test_temp::dir("auto-open-old");
    let ours = t.join("shims");
    install(&ours, Path::new("/x/fuxx")).unwrap();
    assert!(remove_old_shims(&ours), "just our three files: removed");
    assert!(!ours.exists());
    assert!(!remove_old_shims(&ours), "gone already: nothing to do");
    let mixed = t.join("shims-dev");
    install(&mixed, Path::new("/x/fuxx")).unwrap();
    fs::write(mixed.join("notes.txt"), "mine").unwrap();
    assert!(!remove_old_shims(&mixed), "a file of yours: kept");
    assert!(mixed.join("notes.txt").exists() && mixed.join("open").exists());
    let _ = fs::remove_dir_all(&t);
}

#[test]
fn the_shim_folder_is_first_on_path_once() {
    let dir = Path::new("/a b/shims");
    assert_eq!(
        with_shims(Some(OsStr::new("/usr/bin:/a b/shims:/bin")), dir),
        "/a b/shims:/usr/bin:/bin"
    );
    assert_eq!(
        with_shims(Some(OsStr::new("/a b/shims:/usr/bin")), dir),
        "/a b/shims:/usr/bin"
    );
    assert_eq!(with_shims(None, dir), "/a b/shims");
    assert_eq!(with_shims(Some(OsStr::new("")), dir), "/a b/shims");
}

#[test]
fn an_agent_gets_the_socket_its_tab_and_the_shims() {
    let dir = Path::new("/s");
    let env = agent_env(
        Some(Path::new("/ours.sock")),
        3,
        Some(dir),
        Some(OsStr::new("/usr/bin")),
    );
    let get = |k: &str| {
        env.iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.as_str())
    };
    assert_eq!(get("FUXX_SOCKET"), Some("/ours.sock"));
    assert_eq!(get("FUXX_AGENT_TAB"), Some("a3"));
    assert_eq!(get("FUXX_SESSION"), Some(""));
    assert_eq!(get("PATH"), Some("/s:/usr/bin"));
    assert_eq!(get("BROWSER"), Some("/s/fuxx-browser"));
    assert_eq!(get("FUXX_SHIMS"), Some("/s"));
    // No shims: no PATH or BROWSER; no socket: nothing.
    let bare = agent_env(Some(Path::new("/ours.sock")), 3, None, None);
    assert!(bare.iter().all(|(k, _)| k != "PATH" && k != "BROWSER"));
    assert!(agent_env(None, 3, Some(dir), None).is_empty());
}

#[test]
fn install_writes_once_and_again_when_changed() {
    let dir = fuxx_base::test_temp::dir("auto-open-install");
    let fuxx = Path::new("/Applications/fuxx's app/fuxx");
    assert!(install(&dir, fuxx).unwrap(), "first write");
    assert!(!install(&dir, fuxx).unwrap(), "unchanged: not written");
    for name in SHIMS {
        let mode = fs::metadata(dir.join(name)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755, "{name}");
    }
    fs::write(dir.join("open"), "edited").unwrap();
    assert!(install(&dir, fuxx).unwrap(), "an edit is replaced");
    assert!(
        install(&dir, Path::new("/other/fuxx")).unwrap(),
        "a new program"
    );
    let text = fs::read_to_string(dir.join("xdg-open")).unwrap();
    assert!(text.contains("fuxx='/other/fuxx'"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

/// A folder with the shims for a fake `fuxx` that logs its arguments (one per line) to
/// `fuxx.log` and exits with `$FAKE_FUXX_EXIT`, and a stub real `open` that logs to
/// `open.log`.
struct Rig {
    dir: PathBuf,
}

impl Rig {
    fn new(name: &str) -> Self {
        let dir = fuxx_base::test_temp::dir(name);
        fs::create_dir_all(&dir).unwrap();
        let fake = |file: &str, log: &str, exit: &str| {
            let path = dir.join(file);
            let body = format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > {}\nexit {exit}\n",
                sh_quote(&dir.join(log).display().to_string())
            );
            write_script(&path, &body).unwrap();
            path
        };
        let fuxx = fake("fake-fuxx", "fuxx.log", "\"${FAKE_FUXX_EXIT:-0}\"");
        fake("stub-open", "open.log", "0");
        install(&dir.join("shims"), &fuxx).unwrap();
        // Chore 35's files: two pages, a PDF, a folder named like a page.
        for page in ["page.html", "site/index.HTM", "report.pdf"] {
            let path = dir.join(page);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "<p>my-app</p>").unwrap();
        }
        fs::create_dir_all(dir.join("folder.html")).unwrap();
        Rig { dir }
    }

    /// The folder the shims run in, as `sh`'s `$PWD` reads it (symbolic links resolved).
    fn here(&self) -> PathBuf {
        fs::canonicalize(&self.dir).unwrap()
    }

    /// Run shim `shim` through `sh` with `args`; (what fuxx got, what the real open got),
    /// each `None` when it wasn't run.
    fn run(&self, shim: &str, args: &[&str], env: &[(&str, &str)]) -> [Option<String>; 2] {
        let logs = ["fuxx.log", "open.log"].map(|l| self.dir.join(l));
        for log in &logs {
            let _ = fs::remove_file(log);
        }
        let status = Command::new("/bin/sh")
            .arg(self.dir.join("shims").join(shim))
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env(REAL_OPEN_VAR, self.dir.join("stub-open"))
            .envs(env.iter().copied())
            .current_dir(&self.dir)
            .status()
            .expect("sh runs");
        assert!(status.success(), "{shim} {args:?}: {status}");
        logs.map(|l| fs::read_to_string(l).ok())
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

const IN_FUXX: &[(&str, &str)] = &[("FUXX_SOCKET", "/x/fuxx.sock"), ("FUXX_SESSION", "s4")];

fn lines(a: &[&str]) -> Option<String> {
    Some(a.iter().map(|l| format!("{l}\n")).collect())
}

#[test]
fn the_open_shim_hands_a_web_address_to_fuxx() {
    let rig = Rig::new("auto-open-shim-take");
    let to_fuxx = [lines(&["link", "open", URL]), None];
    assert_eq!(rig.run("open", &[URL], IN_FUXX), to_fuxx);
    assert_eq!(rig.run("open", &["-u", URL], IN_FUXX), to_fuxx);
    assert_eq!(rig.run("open", &["--url", URL], IN_FUXX), to_fuxx);
    let browser = rig.dir.join("shims/fuxx-browser").display().to_string();
    assert_eq!(rig.run("open", &["-a", &browser, URL], IN_FUXX), to_fuxx);
    assert_eq!(rig.run("xdg-open", &[URL], IN_FUXX), to_fuxx);
    assert_eq!(rig.run("fuxx-browser", &[URL], IN_FUXX), to_fuxx);
    // An odd address reaches fuxx as it is, and runs nothing.
    let odd = "https://example.com/a b'c\"$(touch pwned)`touch pwned2`;x=1&y=*";
    assert_eq!(
        rig.run("open", &[odd], IN_FUXX),
        [lines(&["link", "open", odd]), None]
    );
    assert!(!rig.dir.join("pwned").exists() && !rig.dir.join("pwned2").exists());
}

/// Every case of the Rust rule, run through the real script: fuxx gets exactly what the
/// rule picks, and the real open exactly the arguments the rule leaves.
#[test]
fn the_script_mirrors_auto_open_target() {
    let rig = Rig::new("auto-open-shim-mirror");
    let browser = rig.dir.join("shims/fuxx-browser").display().to_string();
    let cases: Vec<Vec<&str>> = vec![
        vec![URL],
        vec!["HtTpS://example.com"],
        vec!["-u", URL],
        vec!["--url", URL],
        vec!["-a", &browser, URL],
        vec!["-a", "fuxx-browser", URL],
        vec!["-a", "Safari", URL],
        vec!["-a", &browser, "code/my-app"],
        vec!["http://"],
        vec!["httpx://example.com"],
        vec!["file:///tmp/code/my-app/index.html"],
        vec!["FILE:///x/Page.HTM?a=1#b"],
        vec!["file:///x/report.pdf"],
        vec!["-u", "file:///x/page.html"],
        vec!["page.html"],
        vec!["./site/index.HTM"],
        vec!["missing.html"],
        vec!["report.pdf"],
        vec!["folder.html"],
        vec!["-R", "page.html"],
        vec!["page.html", "site/index.HTM"],
        vec!["code/my-app"],
        vec![URL, URL],
        vec!["-R", URL],
        vec!["--", URL],
        vec!["-n", "-u", URL],
        vec!["-u", "mailto:team@example.com"],
    ];
    for case in cases {
        let owned = args(&case);
        let rule = auto_open_target(&owned, &browser, &rig.here());
        let got = rig.run("open", &case, IN_FUXX);
        let want = match rule {
            Some(url) => [lines(&["link", "open", &url]), None],
            None => [None, lines(&case)],
        };
        assert_eq!(got, want, "{case:?}");
    }
}

#[test]
fn the_open_shim_passes_everything_else_through_untouched() {
    let rig = Rig::new("auto-open-shim-pass");
    for a in [
        &["code/my-app"][..],
        &["file:///tmp/code/my-app/report.pdf"],
        &["-a", "Safari", URL],
        &["-R", "code/my-app"],
        &[URL, "http://localhost:5174"],
        &["mailto:team@example.com"],
        &["-u", "file:///etc/hosts"],
    ] {
        assert_eq!(rig.run("open", a, IN_FUXX), [None, lines(a)], "{a:?}");
    }
    // No arguments (the stub's printf writes one empty line for none).
    assert_eq!(rig.run("open", &[], IN_FUXX), [None, lines(&[""])]);
    // A lone address with the arguments as they were when fuxx can't take it: outside fuxx,
    // or when `fuxx link open` fails (not reachable, scripting off).
    assert_eq!(rig.run("open", &[URL], &[]), [None, lines(&[URL])]);
    let failing = [IN_FUXX, &[("FAKE_FUXX_EXIT", "3")]].concat();
    assert_eq!(
        rig.run("open", &["-u", URL], &failing),
        [lines(&["link", "open", URL]), lines(&["-u", URL])]
    );
}

/// Chore 35: a lone page on disk (relative to where the program runs, or absolute) or a
/// `file://` page address goes to `fuxx link open`, as a web address does.
#[test]
fn the_open_shim_hands_a_local_page_to_fuxx() {
    let rig = Rig::new("auto-open-shim-page");
    let here = rig.here().display().to_string();
    let to_fuxx = |url: &str| [lines(&["link", "open", url]), None];
    let page = format!("{here}/page.html");
    assert_eq!(rig.run("open", &["page.html"], IN_FUXX), to_fuxx(&page));
    assert_eq!(
        rig.run("open", &["./site/index.HTM"], IN_FUXX),
        to_fuxx(&format!("{here}/./site/index.HTM"))
    );
    assert_eq!(rig.run("open", &[&page], IN_FUXX), to_fuxx(&page));
    for url in [
        "file:///x/page.html",
        "FILE:///x/Page.HTM",
        "file:///x/page.html?a=1#b",
    ] {
        assert_eq!(rig.run("open", &[url], IN_FUXX), to_fuxx(url), "{url}");
        assert_eq!(rig.run("open", &["-u", url], IN_FUXX), to_fuxx(url));
    }
    assert_eq!(rig.run("xdg-open", &["page.html"], IN_FUXX), to_fuxx(&page));
    assert_eq!(
        rig.run("fuxx-browser", &["page.html"], IN_FUXX),
        to_fuxx(&page)
    );
}

/// PDFs, folders, missing files, other files' addresses, flags and more than one file: the
/// real open, untouched; a page too, outside fuxx or when fuxx can't take it.
#[test]
fn the_open_shim_leaves_other_files_to_the_real_open() {
    let rig = Rig::new("auto-open-shim-files");
    for a in [
        &["missing.html"][..],
        &["report.pdf"],
        &["folder.html"],
        &["folder.html/"],
        &["file:///x/report.pdf"],
        &["file:///x/"],
        &["-R", "page.html"],
        &["page.html", "site/index.HTM"],
    ] {
        assert_eq!(rig.run("open", a, IN_FUXX), [None, lines(a)], "{a:?}");
    }
    assert_eq!(
        rig.run("open", &["page.html"], &[]),
        [None, lines(&["page.html"])]
    );
    let failing = [IN_FUXX, &[("FAKE_FUXX_EXIT", "3")]].concat();
    let page = format!("{}/page.html", rig.here().display());
    assert_eq!(
        rig.run("open", &["page.html"], &failing),
        [lines(&["link", "open", &page]), lines(&["page.html"])]
    );
}
