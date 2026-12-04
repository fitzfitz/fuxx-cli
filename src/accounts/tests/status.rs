//! The status parsers (Task 1) over what each agent printed in Task 0 (`src/accounts/fixtures/`, note 97), plus a few
//! made-up variants the fixtures don't cover (marked).

use crate::accounts::status;
use crate::accounts::{How, Status};

fn fixture(name: &str) -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/accounts/fixtures/");
    std::fs::read_to_string(format!("{path}{name}")).unwrap()
}

fn logged_in(who: Option<&str>, how: How) -> Status {
    Status::LoggedIn {
        who: who.map(String::from),
        how,
    }
}

#[test]
fn claude_logged_in_with_a_subscription_names_the_email() {
    let s = status::claude(&fixture("claude-status-logged-in.json"));
    assert_eq!(s, logged_in(Some("you@example.com"), How::Subscription));
}

#[test]
fn claude_logged_out() {
    assert_eq!(
        status::claude(&fixture("claude-status-logged-out.json")),
        Status::LoggedOut
    );
}

#[test]
fn claude_console_login_and_an_environment_key_differ() {
    // Made up from Claude Code 2.1.335's status code (note 97): `api_key` with the key fuxx's Console login stored, or
    // one from the environment.
    let console = r#"{"loggedIn":true,"authMethod":"api_key","apiKeySource":"/login managed key","email":"you@example.com"}"#;
    assert_eq!(
        status::claude(console),
        logged_in(Some("you@example.com"), How::Console)
    );
    let env = r#"{"loggedIn":true,"authMethod":"api_key","apiKeySource":"ANTHROPIC_API_KEY"}"#;
    assert_eq!(status::claude(env), logged_in(None, How::ApiKey));
    let other = r#"{"loggedIn":true,"authMethod":"oauth_token"}"#;
    assert_eq!(status::claude(other), logged_in(None, How::Other));
}

#[test]
fn claude_output_that_is_not_its_json_is_unknown() {
    assert_eq!(
        status::claude("error: unknown command 'auth'"),
        Status::Unknown
    );
}

#[test]
fn codex_logged_in_with_chatgpt() {
    let s = status::codex(&fixture("codex-status-logged-in.txt"));
    assert_eq!(s, logged_in(None, How::Subscription));
}

#[test]
fn codex_logged_out() {
    assert_eq!(
        status::codex(&fixture("codex-status-logged-out.txt")),
        Status::LoggedOut
    );
}

#[test]
fn codex_api_key_and_other_logins() {
    // Made up from codex 0.174.0's strings (note 97).
    assert_eq!(
        status::codex("Logged in using an API key - sk-***\n"),
        logged_in(None, How::ApiKey)
    );
    assert_eq!(
        status::codex("Logged in using personal access token\n"),
        logged_in(None, How::Other)
    );
    assert_eq!(status::codex("thread 'main' panicked"), Status::Unknown);
}

#[test]
fn opencode_with_credentials_names_their_providers() {
    let s = status::opencode(&fixture("opencode-auth-list-logged-in.txt"));
    assert_eq!(s, logged_in(Some("OpenCode"), How::ApiKey));
}

#[test]
fn opencode_with_none_is_logged_out() {
    assert_eq!(
        status::opencode(&fixture("opencode-auth-list-logged-out.txt")),
        Status::LoggedOut
    );
}

#[test]
fn opencode_oauth_and_mixed_logins() {
    // Made up in opencode 1.19.6's list shape (note 97).
    let oauth = "\u{1b}[0m\n┌  Credentials \u{1b}[90m~/.local/share/opencode/auth.json\n│\n●  Anthropic \u{1b}[90moauth\n│\n└  1 credentials\n";
    assert_eq!(
        status::opencode(oauth),
        logged_in(Some("Anthropic"), How::Subscription)
    );
    let mixed = "┌  Credentials x\n●  Anthropic \u{1b}[90moauth\n●  OpenAI \u{1b}[90mapi\n└  2 credentials\n";
    assert_eq!(
        status::opencode(mixed),
        logged_in(Some("Anthropic, OpenAI"), How::Other)
    );
    assert_eq!(status::opencode("Error: something broke"), Status::Unknown);
}

#[test]
fn gemini_with_an_api_key_chosen() {
    let settings = fixture("gemini-settings-api-key.json");
    let s = status::gemini(Some(&settings), false, None);
    assert_eq!(s, logged_in(None, How::ApiKey));
}

#[test]
fn gemini_google_login_needs_its_credentials_file() {
    let settings = r#"{"security":{"auth":{"selectedType":"oauth-personal"}}}"#;
    let accounts = r#"{"active":"you@example.com","old":[]}"#;
    assert_eq!(
        status::gemini(Some(settings), true, Some(accounts)),
        logged_in(Some("you@example.com"), How::Subscription)
    );
    assert_eq!(
        status::gemini(Some(settings), false, Some(accounts)),
        Status::LoggedOut
    );
}

#[test]
fn gemini_with_no_choice_is_logged_out() {
    assert_eq!(status::gemini(None, false, None), Status::LoggedOut);
    assert_eq!(status::gemini(Some("{}"), false, None), Status::LoggedOut);
    let vertex = r#"{"security":{"auth":{"selectedType":"vertex-ai"}}}"#;
    assert_eq!(
        status::gemini(Some(vertex), false, None),
        logged_in(None, How::Other)
    );
    assert_eq!(
        status::gemini(Some("{ broken"), false, None),
        Status::Unknown
    );
}

#[test]
fn agy_can_not_say() {
    assert_eq!(status::agy(), Status::Unknown);
}
