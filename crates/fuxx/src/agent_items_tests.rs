use super::*;
use crate::agent_conversation::Answer;

fn tool(id: &str, parent: Option<&str>, running: bool) -> Item {
    Item::Tool {
        id: id.into(),
        name: "Bash".into(),
        summary: String::new(),
        parent: parent.map(String::from),
        running,
        ok: None,
        result: String::new(),
        detail: None,
        output: None,
        dropped_lines: 0,
        activity: None,
    }
}

fn asking(id: &str) -> Item {
    Item::Permission {
        id: id.into(),
        tool: "Bash".into(),
        what: "ls".into(),
        detail: String::new(),
        always: None,
        about: None,
        answer: None,
        by: None,
        plan: None,
    }
}

/// Running calls, open permissions, items and calls under "a", the items under it, the
/// relays, and message "m"'s open block.
type Indexes = (
    Vec<usize>,
    Vec<usize>,
    usize,
    usize,
    Vec<usize>,
    Vec<usize>,
    Option<usize>,
);

/// The indexes as a full scan finds them.
fn scan(items: &Items) -> Indexes {
    let running = items
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i, Item::Tool { running: true, .. }))
        .map(|(ix, _)| ix)
        .collect();
    let open = items
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i, Item::Permission { answer: None, .. }))
        .map(|(ix, _)| ix)
        .collect();
    let kids = items.iter().filter(|i| parent_of(i) == Some("a")).count();
    let steps = items
        .iter()
        .filter(|i| matches!(i, Item::Tool { parent: Some(p), .. } if p == "a"))
        .count();
    let at = |f: &dyn Fn(&Item) -> bool| -> Vec<usize> {
        (0..items.len()).filter(|&ix| f(&items[ix])).collect()
    };
    let under = at(&|i| parent_of(i) == Some("a"));
    let relays = at(&|i| matches!(i, Item::You { to: Some(_), .. }));
    let text = items
        .iter()
        .rposition(|i| matches!(i, Item::Agent { message, done: false, .. } if message == "m"));
    (running, open, kids, steps, under, relays, text)
}

fn indexed(items: &Items) -> Indexes {
    (
        items.running().iter().copied().collect(),
        items.open_permissions().iter().copied().collect(),
        items.kids("a"),
        items.steps("a"),
        items
            .under("a")
            .map(|u| u.iter().copied().collect())
            .unwrap_or_default(),
        items.relays().iter().copied().collect(),
        items.open_text("m"),
    )
}

#[test]
fn a_change_bumps_its_version_and_marks_the_lowest_index() {
    let mut items = Items::default();
    items.push(tool("a", None, true));
    items.push(Item::Notice("n".into()));
    assert_eq!(items.take_dirty(), Some(0));
    assert_eq!(items.take_dirty(), None, "taken");
    let (v0, v1) = (items.version(0), items.version(1));
    if let Item::Notice(t) = &mut *items.get_mut(1) {
        t.push('!');
    }
    assert_ne!(items.version(1), v1);
    assert_eq!(items.version(0), v0, "the other one keeps its version");
    assert_eq!(items.take_dirty(), Some(1));
    items.truncate(1);
    items.push(Item::Notice("n".into()));
    assert_ne!(
        items.version(1),
        v1,
        "a new item at an old index: a new version"
    );
    assert_eq!(items.take_dirty(), Some(1));
}

#[test]
fn the_indexes_follow_every_change() {
    let mut items = Items::default();
    items.push(tool("a", None, true));
    items.push(tool("s1", Some("a"), true));
    items.push(asking("p"));
    items.push(Item::Agent {
        message: "m".into(),
        text: "t".into(),
        done: false,
        parent: Some("a".into()),
        ends_turn: false,
    });
    assert_eq!(indexed(&items), scan(&items));
    assert!(items.has_tool("s1") && !items.has_tool("p"));
    if let Item::Tool { running, .. } = &mut *items.get_mut(1) {
        *running = false;
    }
    if let Item::Permission { answer, .. } = &mut *items.get_mut(2) {
        *answer = Some(Answer::Allowed);
    }
    assert_eq!(indexed(&items), scan(&items));
    items.push(Item::You {
        text: "pass it on".into(),
        attachments: Vec::new(),
        id: None,
        taken: false,
        to: Some(crate::agent_conversation::Relay {
            lane: "a".into(),
            about: false,
            state: crate::agent_conversation::RelayState::Sent,
            settled_at: None,
        }),
    });
    assert_eq!(indexed(&items), scan(&items));
    if let Item::Agent { done, .. } = &mut *items.get_mut(3) {
        *done = true;
    }
    assert_eq!(indexed(&items), scan(&items), "a finished block isn't open");
    items.insert(0, asking("q"));
    assert_eq!(indexed(&items), scan(&items));
    items.remove(1);
    assert_eq!(indexed(&items), scan(&items));
    assert!(!items.has_tool("a"));
    let cut = items.split_off(1);
    assert_eq!(indexed(&items), scan(&items));
    items.extend(cut);
    assert_eq!(indexed(&items), scan(&items));
    items.clear();
    assert_eq!(indexed(&items), scan(&items));
    assert_eq!(items.take_dirty(), Some(0));
}
