//! The tab's side of the shared commands (M11ay): how a picked skill is written.

use super::super::at_insertion;
use super::{command_text, file_refs};
use std::path::Path;

#[test]
fn picked_skill_uses_the_agents_form() {
    use crate::agent_box::AtRow;
    use fuxx_agent::providers::{AgentCommand, CommandKind, by_name};
    let commands = vec![AgentCommand {
        name: "tidy".into(),
        about: String::new(),
        kind: CommandKind::Skill,
        aliases: Vec::new(),
    }];
    let root = Path::new("/tmp/fx");
    let row = AtRow::Named {
        ix: 0,
        positions: Vec::new(),
    };
    let insert =
        |agent: &str| at_insertion(&row, &[], &commands, root, root, by_name(agent).unwrap());
    assert_eq!(insert("codex").as_deref(), Some("$tidy "));
    assert_eq!(insert("claude").as_deref(), Some("/tidy "));
    assert_eq!(
        command_text(&commands[0], by_name("codex").unwrap()),
        "$tidy"
    );
}

#[test]
fn missing_file_sends_no_reference() {
    let dir = fuxx_base::test_temp::dir("m11ay-at-files");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let here = dir.join("src/main.rs");
    std::fs::write(&here, "fn main() {}").unwrap();
    let picked = vec![
        ("src/main.rs".to_string(), here.clone()),
        ("src/gone.rs".to_string(), dir.join("src/gone.rs")),
        ("src/lib.rs".to_string(), here.clone()),
    ];
    // Only a pick still in the text, whose file is there.
    assert_eq!(
        file_refs("read src/main.rs and src/gone.rs", &picked),
        vec![here]
    );
}
