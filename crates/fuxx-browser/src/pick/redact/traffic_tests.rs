use super::*;

const JWT: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJl";

#[test]
fn a_header_s_secrets_are_hidden() {
    for (name, value, told) in [
        ("Authorization", "Bearer abc.def", "Bearer •••"),
        ("authorization", "Basic dXNlcjpwdw==", "Basic •••"),
        ("authorization", "abcdef", "•••"),
        ("Proxy-Authorization", "Basic x", "Basic •••"),
        (
            "Cookie",
            "sid=abc; theme=dark; flag",
            "sid=•••; theme=•••; •••",
        ),
        (
            "set-cookie",
            "sid=abc=; Path=/; HttpOnly\nb=2; Max-Age=9",
            "sid=•••; Path=/; HttpOnly\nb=•••; Max-Age=9",
        ),
        ("X-Api-Key", "k", "•••"),
        ("X-CSRF-Token", "k", "•••"),
        ("Location", "/cb?token=abc&page=2", "/cb?token=•••&page=2"),
        (
            "Link",
            "<http://a.test/?token=abc&page=2>; rel=next",
            "<http://a.test/?token=•••&page=2>; rel=next",
        ),
        ("X-Next", JWT, "•••"),
        ("Content-Type", "application/json", "application/json"),
        ("X-Author", "ana", "ana"),
    ] {
        assert_eq!(header(name, value), told, "{name}: {value}");
    }
}

#[test]
fn a_body_s_secrets_are_hidden() {
    let json = "application/json; charset=utf-8";
    let form = "application/x-www-form-urlencoded";
    let parts = "multipart/form-data; boundary=x";
    for (kind, text, told) in [
        (
            json,
            r#"{"user": "ana", "password" : "hunter2","next":"/x?token=abc"}"#,
            r#"{"user": "ana", "password" : "•••","next":"/x?token=•••"}"#,
        ),
        // A quote in it, a backslash at an end, and one cut short.
        (
            json,
            r#"{"password":"a\"b","dir":"C:\\","apiKey":"abc"}"#,
            r#"{"password":"•••","dir":"C:\\","apiKey":"•••"}"#,
        ),
        (json, r#"{"token":"abc"#, r#"{"token":"•••"#),
        (
            form,
            "user=ana&password=hunter2&page=2",
            "user=ana&password=•••&page=2",
        ),
        (
            parts,
            "--x\r\nContent-Disposition: form-data; name=\"user\"\r\n\r\nana\r\n--x\r\nContent-Disposition: form-data; \
             name=\"password\"\r\n\r\nhunter2\r\n--x--\r\n",
            "--x\r\nContent-Disposition: form-data; name=\"user\"\r\n\r\nana\r\n--x\r\nContent-Disposition: form-data; \
             name=\"password\"\r\n\r\n•••\r\n--x--\r\n",
        ),
        (
            "text/html",
            r#"<input type="password" value="hunter2"><p>Hi</p>"#,
            r#"<input type="password" value="•••"><p>Hi</p>"#,
        ),
        (
            "text/plain",
            "key sk-abcd1234abcd1234\n  kept",
            "key •••\n  kept",
        ),
        ("", "a = b", "a = b"),
    ] {
        assert_eq!(body(kind, text), told, "{kind}: {text}");
    }
}

proptest::proptest! {
    #[test]
    fn whatever_a_server_says_never_panics(text in "[<>=\"' a-zé&;/?#@:{}\\\\\r\n•-]{0,80}") {
        for kind in ["application/json", "multipart/form-data", "application/x-www-form-urlencoded", "text/html", ""] {
            body(kind, &text);
        }
        for name in ["cookie", "set-cookie", "authorization", "x"] {
            header(name, &text);
        }
    }
}
