use super::*;

fn asset(name: &str, sha: Option<&str>) -> ReleaseAsset {
    ReleaseAsset {
        name: name.into(),
        url: format!("https://example.com/{name}"),
        sha256: sha.map(String::from),
    }
}
fn release(assets: Vec<ReleaseAsset>) -> LatestRelease {
    LatestRelease {
        tag: "v1.2".into(),
        tarball_url: "https://example.com/tarball".into(),
        assets,
    }
}

#[test]
fn links() {
    let r = Repo {
        owner: "fitzfitz".into(),
        name: "sunset".into(),
    };
    for ok in [
        "https://github.com/fitzfitz/sunset",
        "http://github.com/fitzfitz/sunset/",
        " github.com/fitzfitz/sunset.git ",
        "www.github.com/fitzfitz/sunset",
        "fitzfitz/sunset",
    ] {
        assert_eq!(parse_link(ok), Some(r.clone()), "{ok}");
    }
    for bad in [
        "",
        "sunset",
        "github.com/fitzfitz",
        "github.com/o/r/tree/main",
        "git@github.com:o/r.git",
        "https://gist.github.com/o/abc",
        "https://gitlab.com/o/r",
        "o/r/x",
        "../x/y",
        "https://gitlab.com/o",
        "https://example.com/repo",
        "www.foo/bar",
    ] {
        assert_eq!(parse_link(bad), None, "{bad}");
    }
}

#[test]
fn repo_urls() {
    let r = Repo {
        owner: "o".into(),
        name: "r".into(),
    };
    assert_eq!(r.slug(), "o/r");
    assert_eq!(r.page(), "https://github.com/o/r");
    assert_eq!(
        r.release_api(),
        "https://api.github.com/repos/o/r/releases/latest"
    );
    assert_eq!(
        r.head_api(),
        "https://api.github.com/repos/o/r/commits/HEAD"
    );
}

#[test]
fn picks_the_asset_for_this_chip() {
    let hex_a = "a".repeat(64);
    let r = release(vec![
        asset("fuxx-plugin-macos-arm64.zip", Some(&hex_a)),
        asset("fuxx-plugin-macos-x86_64.zip", None),
        asset("fuxx-plugin-macos.zip", None),
    ]);
    let d = from_release(&r, "arm64");
    assert_eq!(d.url, "https://example.com/fuxx-plugin-macos-arm64.zip");
    assert_eq!(d.kind, ArchiveKind::Zip);
    assert_eq!(d.sha256, Some(hex_a));
    assert_eq!(d.installed, Installed::Tag("v1.2".into()));
    let d = from_release(&r, "x86_64");
    assert_eq!(d.url, "https://example.com/fuxx-plugin-macos-x86_64.zip");
    let only_universal = release(vec![
        asset("fuxx-plugin-macos.zip", None),
        asset("other.zip", None),
    ]);
    let d = from_release(&only_universal, "arm64");
    assert_eq!(d.url, "https://example.com/fuxx-plugin-macos.zip");
    assert_eq!(d.kind, ArchiveKind::Zip);
    let none = release(vec![]);
    let d = from_release(&none, "arm64");
    assert_eq!(d.url, "https://example.com/tarball");
    assert_eq!(d.kind, ArchiveKind::Tarball);
    assert_eq!(d.sha256, None);
    assert_eq!(d.installed, Installed::Tag("v1.2".into()));
}

#[test]
fn head_is_a_commit_tarball() {
    let d = from_head(
        &Repo {
            owner: "o".into(),
            name: "r".into(),
        },
        "abc1234def",
    );
    assert_eq!(d.url, "https://api.github.com/repos/o/r/tarball/abc1234def");
    assert_eq!(d.kind, ArchiveKind::Tarball);
    assert_eq!(d.sha256, None);
    assert_eq!(d.installed, Installed::Commit("abc1234def".into()));
    assert_eq!(d.installed.label(), "abc1234");
    assert_eq!(Installed::Tag("v1".into()).label(), "v1");
}

#[test]
fn parses_githubs_json() {
    let hex = "ab".repeat(32);
    let body = format!(
        r#"{{"tag_name":"v2.0","tarball_url":"https://api.github.com/repos/o/r/tarball/v2.0",
            "assets":[{{"name":"fuxx-plugin-macos.zip","browser_download_url":"https://github.com/o/r/releases/download/v2.0/fuxx-plugin-macos.zip","digest":"sha256:{hex}"}},
            {{"name":"notes.txt","browser_download_url":"https://github.com/o/r/x"}}]}}"#
    );
    let r = parse_release(&body).unwrap();
    assert_eq!(r.tag, "v2.0");
    assert_eq!(
        r.tarball_url,
        "https://api.github.com/repos/o/r/tarball/v2.0"
    );
    assert_eq!(r.assets.len(), 2);
    assert_eq!(r.assets[0].name, "fuxx-plugin-macos.zip");
    assert_eq!(r.assets[0].sha256, Some(hex));
    assert_eq!(r.assets[1].sha256, None);
    assert_eq!(
        parse_head(r#"{"sha":"abc123","commit":{}}"#),
        Ok("abc123".to_string())
    );
    assert_eq!(
        parse_release(r#"{"message":"Not Found"}"#),
        Err("Not Found".to_string())
    );
    assert_eq!(
        parse_head(r#"{"message":"Not Found"}"#),
        Err("Not Found".to_string())
    );
    assert!(parse_release("nope").is_err());
    assert!(parse_head("{}").is_err());
}

#[test]
fn newer_means_different() {
    assert!(is_newer(
        &Installed::Tag("v1".into()),
        &Installed::Tag("v2".into())
    ));
    assert!(!is_newer(
        &Installed::Tag("v1".into()),
        &Installed::Tag("v1".into())
    ));
    assert!(is_newer(
        &Installed::Commit("a".into()),
        &Installed::Tag("v1".into())
    ));
}

#[test]
fn installed_round_trips() {
    let t = Installed::Tag("v1".into());
    assert_eq!(serde_json::to_string(&t).unwrap(), r#"{"tag":"v1"}"#);
    let c = Installed::Commit("abc".into());
    assert_eq!(serde_json::to_string(&c).unwrap(), r#"{"commit":"abc"}"#);
    for i in [t, c] {
        let back: Installed = serde_json::from_str(&serde_json::to_string(&i).unwrap()).unwrap();
        assert_eq!(back, i);
    }
}

#[test]
fn chip_is_known() {
    assert!(["arm64", "x86_64"].contains(&chip()));
}
