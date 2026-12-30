use super::*;

/// Chore 35: a page on disk, made a `file://` address (as a person or a program's `open`
/// names it): every byte but the safe ones and `/` written `%XX`.
#[test]
fn a_page_on_disk_becomes_its_file_address() {
    use std::path::Path;
    assert_eq!(percent_encode("a b/c~é", b"/"), "a%20b/c~%C3%A9");
    assert_eq!(
        page_url(Path::new("/tmp/my app/caf\u{e9} #1.html")).as_deref(),
        Some("file:///tmp/my%20app/caf%C3%A9%20%231.html")
    );
    assert_eq!(
        page_url(Path::new("/x/my-app/INDEX.HTM")).as_deref(),
        Some("file:///x/my-app/INDEX.HTM")
    );
    for no in [
        "my-app/index.html",
        "/x/report.pdf",
        "/x/my-app",
        "/x/page.html.txt",
    ] {
        assert_eq!(page_url(Path::new(no)), None, "{no}");
    }
}

/// The review's finding (chores 33–35): a page may go anywhere but to a file that isn't a
/// page, so a local page's tab can't be steered to read other files.
#[test]
fn a_page_may_go_to_no_file_but_a_page() {
    for yes in [
        "https://example.com/a",
        "about:blank",
        "file:///x/my-app/index.html",
        "FILE:///x/my-app/about.HTM#team",
    ] {
        assert!(may_navigate(yes), "{yes}");
    }
    for no in [
        "file:///Users/me/.ssh/id_ed25519",
        "FILE:///etc/hosts",
        "file:///x/my-app/",
        "file:///x/report.pdf?a=.html",
    ] {
        assert!(!may_navigate(no), "{no}");
    }
}

#[test]
fn a_local_page_is_a_file_address_to_an_html_file() {
    for yes in [
        "file:///x/page.html",
        "FILE:///x/Page.HTM",
        "file:///x/page.html?a=1#b",
        "file:///x/my%20app/page.htm#top",
    ] {
        assert!(is_local_page(yes), "{yes}");
    }
    for no in [
        "file:///etc/hosts",
        "file:///x/report.pdf",
        "file:///x/",
        "file://",
        "http://x/page.html",
        "/x/page.html",
        "file:///x/page.html.pdf",
        "file:///x/report.pdf?x=.html",
    ] {
        assert!(!is_local_page(no), "{no}");
    }
}

/// Chore 2026-12-30: an agent opens the page it just changed as `page.html?v=3` or `page.html#part`: still that file.
#[test]
fn a_local_page_is_the_same_whatever_follows_its_file() {
    let page = "file:///x/my%20app/page.html";
    for same in [
        page,
        "file:///x/my%20app/page.html?v=3",
        "file:///x/my%20app/page.html#at=c&n=5",
        "file:///x/my%20app/page.html?v=5#at=c",
        "FILE:///x/my app/page.html",
    ] {
        assert!(same_local_page(page, same), "{same}");
        assert!(same_local_page(same, page), "{same}");
    }
    for other in [
        "file:///x/my%20app/other.html",
        "file:///x/page.html",
        "https://x/my%20app/page.html",
        "",
    ] {
        assert!(!same_local_page(page, other), "{other}");
    }
    // A web page isn't one, even the very same.
    assert!(!same_local_page(
        "http://localhost:3000/a.html",
        "http://localhost:3000/a.html"
    ));
}

#[test]
fn localhost_and_ips_get_http() {
    assert_eq!(
        normalize_url("localhost:3000").unwrap(),
        "http://localhost:3000"
    );
    assert_eq!(normalize_url("LocalHost").unwrap(), "http://LocalHost");
    assert_eq!(
        normalize_url("127.0.0.1:8080/x").unwrap(),
        "http://127.0.0.1:8080/x"
    );
    assert_eq!(normalize_url("[::1]:5173").unwrap(), "http://[::1]:5173");
    assert_eq!(
        normalize_url("app.localhost").unwrap(),
        "http://app.localhost"
    );
}

#[test]
fn other_hosts_get_https() {
    assert_eq!(normalize_url("example.com").unwrap(), "https://example.com");
    assert_eq!(
        normalize_url("docs.rs/objc2").unwrap(),
        "https://docs.rs/objc2"
    );
    // Not an IPv4 address: a number over 255, or too few parts.
    assert_eq!(normalize_url("256.1.1.1").unwrap(), "https://256.1.1.1");
    assert_eq!(normalize_url("1.2.3").unwrap(), "https://1.2.3");
    assert_eq!(
        normalize_url("notlocalhost.com").unwrap(),
        "https://notlocalhost.com"
    );
}

#[test]
fn explicit_schemes_are_kept() {
    assert_eq!(
        normalize_url("http://example.com/A?b=C#D").unwrap(),
        "http://example.com/A?b=C#D"
    );
    assert_eq!(
        normalize_url("HTTPS://Example.com").unwrap(),
        "https://Example.com"
    );
    assert_eq!(normalize_url("  https://a.b  ").unwrap(), "https://a.b");
    assert_eq!(normalize_url("about:blank").unwrap(), "about:blank");
}

#[test]
fn other_schemes_are_refused() {
    for bad in [
        "javascript:alert(1)",
        "file:///etc/passwd",
        "data:text/html,x",
        "ftp://h",
        "about:config",
    ] {
        assert_eq!(
            normalize_url(bad).unwrap_err(),
            "only http and https addresses can be opened",
            "{bad}"
        );
    }
}

#[test]
fn a_scheme_with_nothing_after_it_is_refused() {
    // Read as a bare host, these would be `https://javascript:` and so on.
    for bad in ["javascript:", "about:", "data:", "http:/x", "localhost:"] {
        assert_eq!(
            normalize_url(bad).unwrap_err(),
            "only http and https addresses can be opened",
            "{bad}"
        );
    }
}

#[test]
fn only_a_leading_scheme_counts_as_one() {
    // A `://` in the path or query isn't the address's scheme.
    assert_eq!(
        normalize_url("example.com/go?to=http://x").unwrap(),
        "https://example.com/go?to=http://x"
    );
    assert_eq!(
        normalize_url("localhost:3000/#/http://x").unwrap(),
        "http://localhost:3000/#/http://x"
    );
    // Nor does it smuggle another scheme through.
    assert_eq!(
        normalize_url("javascript:/x?http://y").unwrap_err(),
        "only http and https addresses can be opened"
    );
}

#[test]
fn the_named_risks() {
    for bad in [
        "JaVaScRiPt:alert(1)",
        "JAVASCRIPT://x",
        "https:\\\\x",
        "http:/x",
    ] {
        assert_eq!(
            normalize_url(bad).unwrap_err(),
            "only http and https addresses can be opened",
            "{bad}"
        );
    }
    // No host at all.
    assert_eq!(
        normalize_url("//host").unwrap_err(),
        "an address needs a host"
    );
    assert_eq!(normalize_url("/x").unwrap_err(), "an address needs a host");
    // A leading tab is trimmed like a space: what follows decides.
    assert_eq!(normalize_url("\thttps://a.b").unwrap(), "https://a.b");
    assert_eq!(
        normalize_url("\tjavascript:alert(1)").unwrap_err(),
        "only http and https addresses can be opened"
    );
    // Credentials stay (the spec keeps them); WebKit shows the real host, `evil`.
    assert_eq!(normalize_url("http://a@evil").unwrap(), "http://a@evil");
}

#[test]
fn blank_and_spaces_are_refused() {
    assert!(normalize_url("").is_err());
    assert!(normalize_url("   ").is_err());
    assert!(normalize_url("exa mple.com").is_err());
    assert!(normalize_url("http://a.b/x y").is_err());
    assert!(normalize_url("a.b\u{7}").is_err());
}
