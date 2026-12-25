use super::*;
use crate::accounts::AccountId;
use crate::layout_model::{Model, TabKind};
use fuxx_workspace::tab::SavedTab;

fn data(m: &Model, tab: crate::layout_model::TabId) -> AgentData {
    agent_of(&m.tab(tab).expect("known").kind)
        .expect("an agent tab")
        .clone()
}

/// An agent tab's classic view's session and its account live in its own data: the file saves them from there
/// (System unwritten), a restore reads them back (no account: System), and they go with the tab.
#[test]
fn agent_classic_and_account_save_from_the_tab() {
    let mut m = Model::new();
    let a = m.new_workspace(0, TabKind::Terminal(1)).unwrap();
    let g = m
        .add_tab(a.pane, AgentData::new("claude", "/w".into()).kind())
        .unwrap();
    let work = AccountId::from_file("a1");
    assert!(m.set_agent_classic(g.tab, Some(7)));
    assert!(m.set_agent_account(g.tab, Some(work.clone())));
    assert_eq!(data(&m, g.tab).classic, Some(7));
    assert_eq!(data(&m, g.tab).account, Some(work.clone()));
    let (saved, _) = m.to_saved(|_| Some(0));
    let json = serde_json::to_string(&saved).unwrap();
    assert!(
        json.contains(
            r#"{"kind":"agent","provider":"claude","cwd":"/w","classic":7,"account":"a1"}"#
        ),
        "{json}"
    );
    assert!(m.set_agent_account(g.tab, Some(AccountId::system())));
    let (saved, _) = m.to_saved(|_| Some(0));
    let json = serde_json::to_string(&saved).unwrap();
    assert!(!json.contains("account"), "System is not written: {json}");
    let old: SavedTab =
        serde_json::from_str(r#"{"kind":"agent","provider":"claude","cwd":"/w"}"#).unwrap();
    let back = load(&old.data).expect("it reads");
    let back = fuxx_workspace::tab::data_as::<AgentData>(back.as_ref()).expect("an agent's");
    assert_eq!(
        back.account,
        Some(AccountId::system()),
        "a tab from before runs on System"
    );
    assert_eq!(back.classic, None);
}

/// What the bar shows for an agent tab follows its slot as `set_agent_status` leaves it (whatever pane has the focus):
/// its mark and since when, its tooltip's words (asleep: Idle), a fork's line; before its view, its provider's look.
#[test]
fn agent_status_change_shows_in_facts() {
    use fuxx_term::status::Status;
    let agent = AgentData::new("claude", "/w".into());
    let before = agent_facts(&agent, None, None);
    assert_eq!((before.status, before.since), (Status::Idle, None));
    let since = std::time::Instant::now();
    let look = AgentLook {
        id: 4,
        label: "Claude Code".into(),
        badge: "CC",
        rgb: 0x7a4a2a,
        logo: None,
        status: Status::Waiting,
        since,
        asleep: false,
        attachable: false,
    };
    let waiting = agent_facts(&agent, Some(&look), Some("Forked from fix tests"));
    assert_eq!(waiting.title.as_ref(), "Claude Code");
    assert_eq!(
        (waiting.status, waiting.worded),
        (Status::Waiting, Status::Waiting)
    );
    assert_eq!(waiting.since, Some(since));
    assert_eq!(waiting.note.as_deref(), Some("Forked from fix tests"));
    let asleep = AgentLook {
        status: Status::Done,
        asleep: true,
        ..look
    };
    let done = agent_facts(&agent, Some(&asleep), None);
    assert_eq!((done.status, done.worded), (Status::Done, Status::Idle));
    let titled = AgentData {
        title: Some("fix tests".into()),
        ..agent
    };
    assert_eq!(
        agent_facts(&titled, Some(&asleep), None).title.as_ref(),
        "fix tests"
    );
}

/// The chrome's other questions, as an agent tab answers them: the palette's agent rows; the right sidebar follows its
/// folder; Open in Classic View only with a conversation; its mark is its slot's `aN` (none before its view); it
/// attaches while its slot says so; it never pops out.
#[test]
fn agent_facts_answer_the_chrome_questions() {
    use crate::palette_items::Focused;
    use crate::right_sidebar::Follow;
    use fuxx_term::status::Status;
    let agent = AgentData::new("claude", "/w/api".into());
    let before = agent_facts(&agent, None, None);
    assert_eq!(before.scope, Focused::Agent);
    assert_eq!(before.follow, Follow::Folder("/w/api".into()));
    assert_eq!(before.classic, Some(false));
    assert!(!before.pops_out && !before.attachable);
    assert_eq!(before.mark, None);
    let look = AgentLook {
        id: 4,
        label: "Claude Code".into(),
        badge: "CC",
        rgb: 0x7a4a2a,
        logo: None,
        status: Status::Working,
        since: std::time::Instant::now(),
        asleep: false,
        attachable: true,
    };
    let talked = AgentData {
        conversation: Some("c1".into()),
        ..agent
    };
    let now = agent_facts(&talked, Some(&look), None);
    assert_eq!(now.classic, Some(true));
    assert!(now.attachable);
    assert_eq!(now.mark, Some((crate::sidebar::AGENT_MARK, 4)));
}
