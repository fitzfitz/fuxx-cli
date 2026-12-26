use super::*;

#[test]
fn the_newest_version_is_read_from_the_answer() {
    let body = r#"{"name":"@openai/codex","version":"0.180.0","dist":{"fileCount":3}}"#;
    assert_eq!(latest_in(body), Some(Version(0, 180, 0)));
    assert_eq!(latest_in(r#"{"version":"1.0.0-beta.1"}"#), None);
    assert_eq!(latest_in("<html>"), None);
}

#[test]
fn the_address_holds_only_the_package() {
    let url = latest_url("@openai/codex");
    assert_eq!(url, "https://registry.npmjs.org/@openai/codex/latest");
}
