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
        (
            &format!("http://a.test/reset/{JWT}/now"),
            "http://a.test/reset/•••/now".into(),
        ),
        (
            "http://a.test/?maps_key=Zx81Zx81Zx81Zx81&pass=a",
            "http://a.test/?maps_key=•••&pass=•••".into(),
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
        // An address in any attribute, one of several in one, one after a delay.
        (
            r#"<div data-url="/x?token=abc&amp;page=2">x</div>"#,
            r#"<div data-url="/x?token=•••&amp;page=2">x</div>"#,
        ),
        (
            r#"<img srcset="/a.png?sig=1&amp;token=abc 1x, /b.png?token=abc 2x">"#,
            r#"<img srcset="/a.png?sig=1&amp;token=••• 1x, /b.png?token=••• 2x">"#,
        ),
        (
            r#"<meta http-equiv="refresh" content="0;url=http://me:pw@a.test/?token=abc">"#,
            r#"<meta http-equiv="refresh" content="0;url=http://•••@a.test/?token=•••">"#,
        ),
        // A framework's properties, as JSON.
        (
            r#"<div data-props="{&quot;apiKey&quot;:&quot;abc&quot;, &quot;n&quot;:1,&quot;at&quot;: &quot;/x?token=abc&quot;}">x</div>"#,
            r#"<div data-props="{&quot;apiKey&quot;:&quot;•••&quot;, &quot;n&quot;:1,&quot;at&quot;: &quot;/x?token=•••&quot;}">x</div>"#,
        ),
        (
            r#"<div data-p="{&quot;password&quot;: &quot;a\&quot;b&quot;}">x</div>"#,
            r#"<div data-p="{&quot;password&quot;: &quot;•••&quot;}">x</div>"#,
        ),
        // By its shape, in the middle of words.
        (
            r#"<p title="Yours: sk-abcd1234abcd1234, keep it">x</p>"#,
            r#"<p title="Yours: •••, keep it">x</p>"#,
        ),
        (
            r#"<div data-maps-key="Zx81Zx81Zx81Zx81">x</div>"#,
            r#"<div data-maps-key="•••">x</div>"#,
        ),
        (
            r#"<input type="text" name="pass" value="abc">"#,
            r#"<input type="text" name="pass" value="•••">"#,
        ),
        // What a script holds isn't what is seen of an element.
        (
            r#"<div><script id="data">{"token":"abc"}</script><b>1</b><script src="/a.js"></script></div>"#,
            r#"<div><script id="data">…</script><b>1</b><script src="/a.js"></script></div>"#,
        ),
        (r#"<div><SCRIPT>let token = "a<b"#, r#"<div><SCRIPT>…"#),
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
        r#"<i class="sk-circle-fade-wrapper bg-[#fff] w-1/2" data-key="row-7" style="color: red; margin: 0"></i>"#,
        r#"<div data-props="{&quot;name&quot;:&quot;Ana&quot;,&quot;mail&quot;:&quot;ana@a.test&quot;}">x</div>"#,
        "a < b && c > d",
        "<!-- note --><br>",
        "",
    ] {
        assert_eq!(html(same), same);
    }
}

#[test]
fn a_token_in_a_selector_is_hidden() {
    let id = format!("#t-{}", JWT.replace('.', "\\."));
    for (from, told) in [
        (format!("#{} > p", JWT.replace('.', "\\.")), "#••• > p"),
        (
            r#"[data-testid="ghp_abcd1234abcd1234"] > b"#.to_string(),
            r#"[data-testid="•••"] > b"#,
        ),
        (
            "main > div:nth-of-type(2)".into(),
            "main > div:nth-of-type(2)",
        ),
    ] {
        assert_eq!(tokens(&from), told, "{from}");
    }
    assert!(!tokens(&id).contains("c2lnbmF0dXJl"), "{}", tokens(&id));
}

proptest::proptest! {
    #[test]
    fn whatever_a_page_holds_never_panics(text in "[<>=\"' a-zé&;/?#@:•-]{0,80}") {
        html(&text);
        address(&text);
        tokens(&text);
    }
}
