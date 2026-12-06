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
