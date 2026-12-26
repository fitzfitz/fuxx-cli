use super::*;

fn user(s: &str) -> Line {
    Line::User(s.into())
}
fn agent(s: &str) -> Line {
    Line::Agent(s.into())
}
fn step(s: &str, ok: Option<bool>) -> Line {
    Line::Step { text: s.into(), ok }
}

#[test]
fn reads_oldest_first_with_steps_as_lines() {
    let newest_first = vec![
        agent("Done."),
        step("Bash cargo test", Some(false)),
        step("Read src/a.rs", Some(true)),
        user("fix it"),
    ];
    assert_eq!(
        read(newest_first.into_iter(), Much::All),
        "User: fix it\n\n- Read src/a.rs\n- Bash cargo test (failed)\n\nAgent: Done."
    );
}

#[test]
fn stops_at_the_turns_asked_for() {
    let lines = [agent("two"), user("second"), agent("one"), user("first")].into_iter();
    let past = std::iter::from_fn(|| panic!("walked past what was asked for"));
    assert_eq!(
        read(lines.take(2).chain(past), Much::Turns(1)),
        "(the last turn; more with `turns` or `all`)\n\nUser: second\n\nAgent: two"
    );
}

#[test]
fn cut_from_the_old_end() {
    let lines = vec![
        agent("new"),
        user(&"é".repeat(crate::words::MAX_CHARS)),
        agent("old"),
    ];
    let said = read(lines.into_iter(), Much::All);
    assert!(
        said.starts_with("(the earlier part is left out)"),
        "{}",
        &said[..60]
    );
    assert!(said.ends_with("Agent: new"));
    assert!(!said.contains("old"));
    assert!(said.chars().count() <= crate::words::MAX_CHARS + 100);
}

#[test]
fn a_running_step_and_an_empty_chat() {
    assert_eq!(
        read([step("Bash sleep", None)].into_iter(), Much::All),
        "- Bash sleep (running)"
    );
    assert_eq!(
        read(std::iter::empty(), Much::default()),
        "Nothing has been said in this tab yet."
    );
}
