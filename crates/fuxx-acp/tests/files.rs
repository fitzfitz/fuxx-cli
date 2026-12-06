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
