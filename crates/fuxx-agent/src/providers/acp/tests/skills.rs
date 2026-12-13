//! Codex's skills reach the tab (M11ay Task 3): its catalog lists them with its own commands, and `Event::Skills`
//! names them so the `/` list files them under Skills.

use super::{decode, start, translator};
use crate::providers::Event;

#[test]
fn codex_skills_arrive_as_skills() {
    let mut codex = translator("codex", &start(None));
    // initialize (1) answered, then thread/start (4); limits (5) and skills (6) are asked as it opens.
    decode(
        &mut codex,
        "{\"id\":1,\"result\":{}}\n{\"id\":4,\"result\":{\"thread\":{\"id\":\"t1\"}}}",
    );
    let skills = r#"{"id":6,"result":{"data":[{"cwd":"/tmp","skills":[{"name":"tidy","description":"Tidy the code","path":"/tmp/.agents/skills/tidy/SKILL.md","enabled":true}]}]}}"#;
    let (events, _) = decode(&mut codex, skills);
    assert!(
        events.contains(&Event::Skills(vec!["tidy".into()])),
        "{events:?}"
    );
    let names: Vec<String> = events
        .iter()
        .find_map(|e| match e {
            Event::Catalog(c) => Some(c.commands.iter().map(|c| c.name.clone()).collect()),
            _ => None,
        })
        .expect("a catalog");
    assert_eq!(names, ["review", "goal", "tidy"]);
}

#[test]
fn codex_skills_stay_skills_in_a_later_catalog() {
    use crate::providers::{Action, CommandKind};
    let mut codex = translator("codex", &start(None));
    decode(
        &mut codex,
        "{\"id\":1,\"result\":{}}\n{\"id\":4,\"result\":{\"thread\":{\"id\":\"t1\"}}}",
    );
    let skills = r#"{"id":6,"result":{"data":[{"cwd":"/tmp","skills":[{"name":"tidy","description":"Tidy the code","path":"/tmp/.agents/skills/tidy/SKILL.md","enabled":true}]}]}}"#;
    decode(&mut codex, skills);
    // A mode change gives a new catalog (the review's #4): its skill rows are still skills.
    codex.encode(&Action::SetMode {
        mode: "read-only".into(),
    });
    let (events, _) = decode(
        &mut codex,
        r#"{"method":"thread/tokenUsage/updated","params":{}}"#,
    );
    let catalog = events
        .iter()
        .find_map(|e| match e {
            Event::Catalog(c) => Some(c.clone()),
            _ => None,
        })
        .expect("a catalog");
    let tidy = catalog
        .commands
        .iter()
        .find(|c| c.name == "tidy")
        .expect("tidy");
    assert_eq!(tidy.kind, CommandKind::Skill);
}
