use super::*;

fn command(name: &str, kind: CommandKind, aliases: &[&str]) -> AgentCommand {
    AgentCommand {
        name: name.into(),
        about: format!("About {name}"),
        kind,
        aliases: aliases.iter().map(|a| a.to_string()).collect(),
    }
}

#[test]
fn slash_rows_put_fuxx_first() {
    use CommandKind::{Command, Skill};
    let list = vec![
        command("compact", Command, &[]),
        command("commit", Skill, &[]),
    ];
    let rows = slash_rows(&[Shared::Clear, Shared::Compact], &list, "c", 8);
    assert_eq!(
        rows,
        vec![
            SlashRow::Heading(SlashSection::Fuxx),
            SlashRow::Shared {
                which: Shared::Clear,
                positions: vec![0]
            },
            SlashRow::Shared {
                which: Shared::Compact,
                positions: vec![0]
            },
            SlashRow::Heading(SlashSection::Kind(Skill)),
            SlashRow::Item {
                ix: 1,
                positions: vec![0]
            },
        ],
        "the agent's own /compact is hidden by fuxx's"
    );
    // Best first, so Return on a whole name runs that one: `/mode` before `/model`.
    assert!(matches!(
        slash_rows(&Shared::ALL, &[], "mode", 8)[1],
        SlashRow::Shared {
            which: Shared::Mode,
            ..
        }
    ));
    // The fuxx section is not cut by the limit; no shared match leaves it out.
    assert_eq!(
        slash_rows(&Shared::ALL, &[], "", 2).len(),
        1 + Shared::ALL.len()
    );
    assert!(slash_rows(&Shared::ALL, &[], "zzz", 8).is_empty());
}

#[test]
fn slash_rows_group_and_filter() {
    use CommandKind::{Agent, Command, Skill};
    let list = vec![
        command("model", Command, &[]),
        command("example-skill", Skill, &[]),
        command("compact", Command, &["squeeze"]),
        command("example-agent", Agent, &[]),
        command("clear", Command, &["reset"]),
        command("example-review", Skill, &[]),
    ];
    let item = |ix: usize| SlashRow::Item {
        ix,
        positions: Vec::new(),
    };
    let ix_of = |rows: &[SlashRow]| -> Vec<usize> {
        rows.iter()
            .filter_map(|r| match r {
                SlashRow::Item { ix, .. } => Some(*ix),
                _ => None,
            })
            .collect()
    };
    // No query: every group in the order Commands, Skills, Agents, each in the list's order.
    let all = slash_rows(&[], &list, "", 8);
    assert_eq!(
        all,
        vec![
            SlashRow::Heading(SlashSection::Kind(Command)),
            item(0),
            item(2),
            item(4),
            SlashRow::Heading(SlashSection::Kind(Skill)),
            item(1),
            item(5),
            SlashRow::Heading(SlashSection::Kind(Agent)),
            item(3),
        ]
    );
    // A query keeps what matches (the name's letters are marked); a group with none has
    // no heading.
    let c = slash_rows(&[], &list, "cl", 8);
    assert_eq!(
        c,
        vec![
            SlashRow::Heading(SlashSection::Kind(Command)),
            SlashRow::Item {
                ix: 4,
                positions: vec![0, 1]
            },
        ]
    );
    // An alias matches too (nothing of the name is marked).
    let by_alias = slash_rows(&[], &list, "reset", 8);
    assert_eq!(ix_of(&by_alias), [4]);
    assert_eq!(by_alias[1], item(4));
    // Best first: the exact name leads.
    let best = slash_rows(&[], &list, "exa", 8);
    assert_eq!(ix_of(&best), [1, 5, 3]);
    // At most `limit` of a group.
    assert_eq!(ix_of(&slash_rows(&[], &list, "", 2)), [0, 2, 1, 5, 3]);
    // Nothing matches: no rows at all.
    assert!(slash_rows(&[], &list, "zzz", 8).is_empty());
    assert!(slash_rows(&[], &[], "", 8).is_empty());
}

#[test]
fn a_row_reads_as_it_is_inserted() {
    use fuxx_agent::providers::by_name;
    let list = vec![
        command("tidy", CommandKind::Skill, &[]),
        command("review", CommandKind::Command, &[]),
    ];
    let label = |row: &SlashRow, agent: &str| slash_label(row, &list, by_name(agent).unwrap());
    let skill = SlashRow::Item {
        ix: 0,
        positions: Vec::new(),
    };
    let own = SlashRow::Item {
        ix: 1,
        positions: Vec::new(),
    };
    let shared = SlashRow::Shared {
        which: Shared::Model,
        positions: Vec::new(),
    };
    assert_eq!(label(&skill, "codex").as_deref(), Some("$tidy"));
    assert_eq!(label(&skill, "claude").as_deref(), Some("/tidy"));
    assert_eq!(label(&own, "codex").as_deref(), Some("/review"));
    assert_eq!(label(&shared, "codex").as_deref(), Some("/model"));
    assert_eq!(label(&SlashRow::Heading(SlashSection::Fuxx), "codex"), None);
}
