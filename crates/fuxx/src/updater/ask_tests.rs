use super::*;
use crate::update_release::{Asset, Version};

const TAGGED: &str = "https://github.com/fitzfitz/fuxx-cli/releases/tag/v0.22.2";

fn at(secs: i64) -> String {
    format!("<{secs}>")
}

#[test]
fn reads_curls_answer_by_its_status() {
    let failed = |words: &str| Answer::Failed(words.into());
    assert_eq!(
        curl_answer(true, "{\"a\":1}\n200 59 1798867250"),
        Answer::Json("{\"a\":1}".into())
    );
    // An older curl knows nothing of the headers.
    for out in ["{\"a\":1}\n200", "{\"a\":1}\n200 header{x} header{y}"] {
        assert_eq!(curl_answer(true, out), Answer::Json("{\"a\":1}".into()));
    }
    assert_eq!(
        curl_answer(false, "\n404 12 1798867250"),
        failed("GitHub answered 404")
    );
    // No answer at all: curl couldn't connect (or timed out first).
    for out in ["\n000  ", "\n000", "", "junk"] {
        assert_eq!(
            curl_answer(false, out),
            failed("offline or unreachable"),
            "{out:?}"
        );
    }
    // A 200 that curl gave up on part-way (the 20 s limit) isn't an answer.
    assert_eq!(
        curl_answer(false, "{\"a\"\n200 59 1798867250"),
        failed("offline or unreachable")
    );
}

/// Your 403, 2027-01-02: no question left from your network for that hour.
#[test]
fn githubs_limit_is_told_apart_and_says_until_when() {
    assert_eq!(
        curl_answer(false, "\n403 0 1798867250"),
        Answer::Limit(Some(1798867250))
    );
    // Too many at once: the hour's limit has nothing to do with it, so neither has its end.
    assert_eq!(
        curl_answer(false, "\n429 31 1798867250"),
        Answer::Limit(None)
    );
    for unsaid in ["\n403", "\n403  ", "\n403 header{x} header{y}"] {
        assert_eq!(
            curl_answer(false, unsaid),
            Answer::Limit(None),
            "{unsaid:?}"
        );
    }
}

#[test]
fn the_release_page_stands_in_while_the_limit_lasts() {
    let found = read(Answer::Limit(Some(5)), || Some(TAGGED.into()), at).unwrap();
    assert_eq!(found.version, Version(0, 22, 2));
    assert_eq!(found.page_url, TAGGED);
    // It says nothing of the zip's checksum: fuxx doesn't install that one itself.
    assert_eq!((found.zip, found.notes.as_str()), (None, ""));

    let limit = |until| read(Answer::Limit(until), || None, at).unwrap_err();
    assert_eq!(
        limit(Some(5)),
        "GitHub's limit for your network is reached. Try again after <5>."
    );
    assert_eq!(
        limit(None),
        "GitHub's limit for your network is reached. Try again later."
    );
}

#[test]
fn only_the_limit_asks_the_page() {
    let never = || -> Option<String> { panic!("asked the page") };
    let json = r#"{"tag_name":"v0.22.2","html_url":"p","assets":[{"name":"fuxx-0.22.2.zip",
        "browser_download_url":"https://x/fuxx.zip"}]}"#;
    let found = read(Answer::Json(json.into()), never, at).unwrap();
    assert_eq!(
        found.zip,
        Some(Asset {
            url: "https://x/fuxx.zip".into(),
            sha256: None
        })
    );
    assert_eq!(
        read(Answer::Failed("offline or unreachable".into()), never, at),
        Err("offline or unreachable".into())
    );
}

#[test]
fn only_a_page_of_fuxxs_own_names_a_version() {
    for other in [
        "",
        "https://github.com/login",
        "https://github.com/fitzfitz/fuxx-cli/releases",
        "https://github.com/fitzfitz/fuxx-cli/releases/tag/nightly",
        "https://example.com/fitzfitz/fuxx-cli/releases/tag/v9.0.0",
    ] {
        assert_eq!(from_page(other), None, "{other:?}");
    }
}

#[test]
fn asks_github_for_the_latest_release() {
    assert_eq!(
        API_URL,
        "https://api.github.com/repos/fitzfitz/fuxx-cli/releases/latest"
    );
    assert_eq!(
        api_args(),
        [
            "-fsSL",
            "--max-time",
            "20",
            "-H",
            "Accept: application/vnd.github+json",
            "-w",
            "\n%{http_code} %header{x-ratelimit-remaining} %header{x-ratelimit-reset}",
            API_URL,
        ]
    );
    // Not followed: where it leads is the answer.
    assert_eq!(
        page_args(),
        [
            "-fsSI",
            "--max-time",
            "20",
            "-o",
            "/dev/null",
            "-w",
            "%{redirect_url}",
            "https://github.com/fitzfitz/fuxx-cli/releases/latest",
        ]
    );
}
