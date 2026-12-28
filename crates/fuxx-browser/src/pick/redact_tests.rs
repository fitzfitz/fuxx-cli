use super::*;

const JWT: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJl";

#[test]
fn an_addresss_secrets_are_hidden() {
    for (url, told) in [
        (
            "http://a.test/?token=abc&page=2",
            "http://a.test/?token=•••&page=2".to_string(),
        ),
        (
            "http://a.test/cb#access_token=abc&expires=9",
            "http://a.test/cb#access_token=•••&expires=9".into(),
        ),
        (
            "http://a.test/#/reset?resetToken=abc",
            "http://a.test/#/reset?resetToken=•••".into(),
        ),
        (
            "http://me:pw@a.test:3000/x@y",
            "http://•••@a.test:3000/x@y".into(),
        ),
        (
            &format!("http://a.test/?next={JWT}"),
            "http://a.test/?next=•••".into(),
        ),
        (
            "http://a.test/cb?code=4/0AbCdEfGhIjKlMnOp",
            "http://a.test/cb?code=•••".into(),
        ),
    ] {
        assert_eq!(address(url), told, "{url}");
    }
    // Nothing secret in these.
    for url in [
        "http://localhost:3000/login",
        "http://a.test/?code=SAVE20&key=name&author=ana&page=2#part",
        "http://a.test/?token=",
        "about:blank",
        "",
    ] {
        assert_eq!(address(url), url);
    }
}

#[test]
fn an_elements_secrets_are_hidden() {
    for (from, told) in [
        (
            r#"<div data-api-key="abc">x</div>"#,
            r#"<div data-api-key="•••">x</div>"#,
        ),
        (
            r#"<div data-user="NAMED">x</div>"#,
            r#"<div data-user="•••">x</div>"#,
        ),
        (
            r#"<input type="password" value="hunter2">"#,
            r#"<input type="password" value="•••">"#,
        ),
        (
            r#"<input value="v1" type="hidden" name="id">"#,
            r#"<input value="•••" type="hidden" name="id">"#,
        ),
        (
            r#"<meta name="csrf-token" content="abc">"#,
            r#"<meta name="csrf-token" content="•••">"#,
        ),
        (
            r#"<a href="/x?token=abc">y</a>"#,
            r#"<a href="/x?token=•••">y</a>"#,
        ),
        (
            r#"<img src="data:image/png;base64,iVBORw0KGgo=">"#,
            r#"<img src="data:image/png,…">"#,
        ),
        // Inside another element, after a `>` in a value, with a quote in one.
        (
            r#"<p title="a > b &quot;c&quot;"><b data-session="z">1 < 2</b></p>"#,
            r#"<p title="a > b &quot;c&quot;"><b data-session="•••">1 < 2</b></p>"#,
        ),
        // Cut short in the middle of a secret.
        (
            r#"<b></b><i data-token="abc"#,
            r#"<b></b><i data-token="•••""#,
        ),
    ] {
        let from = from.replace("NAMED", JWT);
        assert_eq!(html(&from), told, "{from}");
    }
}

#[test]
fn what_only_names_a_secret_stays() {
    for same in [
        r#"<input type="text" data-testid="password-field" autocomplete="current-password" aria-label="API token">"#,
        r#"<button type="submit" disabled="" class="btn btn-primary">Sign in</button>"#,
        r#"<div data-author="Ana">by Ana</div>"#,
        r#"<input type="text" name="city" value="Oslo">"#,
        "a < b && c > d",
        "<!-- note --><br>",
        "",
    ] {
        assert_eq!(html(same), same);
    }
}

proptest::proptest! {
    #[test]
    fn whatever_a_page_holds_never_panics(text in "[<>=\"' a-zé&;/?#@:•-]{0,80}") {
        html(&text);
        address(&text);
    }
}
