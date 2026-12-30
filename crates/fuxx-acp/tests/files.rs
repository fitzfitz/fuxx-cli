//! `@` files as real file references (M11ay Task 4): each file goes as a `resource_link` after the text (a baseline
//! prompt block — Task 0); the text keeps the paths as before.

mod common;

use common::*;
use fuxx_acp::AcpAction;
use serde_json::json;
use std::path::PathBuf;

#[test]
fn files_go_as_resource_links() {
    let mut c = ready();
    let out = c
        .act(AcpAction::Send {
            text: "read src/main.rs and my notes.md".into(),
            images: Vec::new(),
            files: vec![
                PathBuf::from("/repo/src/main.rs"),
                PathBuf::from("/repo/my notes.md"),
            ],
            tag: None,
        })
        .lines;
    assert_eq!(
        parse(&out[0])["params"]["prompt"],
        json!([
            {"type": "text", "text": "read src/main.rs and my notes.md"},
            {"type": "resource_link", "uri": "file:///repo/src/main.rs", "name": "main.rs"},
            {"type": "resource_link", "uri": "file:///repo/my%20notes.md", "name": "my notes.md"},
        ])
    );
}

#[test]
fn a_file_link_escapes_what_a_uri_cant_hold() {
    let link = |path: &str| {
        let mut c = ready();
        let out = c
            .act(AcpAction::Send {
                text: "read it".into(),
                images: Vec::new(),
                files: vec![PathBuf::from(path)],
                tag: None,
            })
            .lines;
        parse(&out[0])["params"]["prompt"][1]["uri"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    for (path, uri) in [
        ("/repo/café.md", "file:///repo/caf%C3%A9.md"),
        ("/repo/100%.md", "file:///repo/100%25.md"),
        ("/repo/#1.md", "file:///repo/%231.md"),
        ("/repo/why?.md", "file:///repo/why%3F.md"),
        ("/repo/日本.rs", "file:///repo/%E6%97%A5%E6%9C%AC.rs"),
        ("/repo/a-b_c~d.rs", "file:///repo/a-b_c~d.rs"),
    ] {
        assert_eq!(link(path), uri, "{path}");
    }
}
