//! The tab's side of the shared commands (M11ay): how a picked skill is written.

use super::super::at_insertion;
use super::command_text;
use std::path::Path;

#[test]
fn picked_skill_uses_the_agents_form() {
    use crate::agent_box::AtRow;
    use crate::providers::{AgentCommand, CommandKind, by_name};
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
