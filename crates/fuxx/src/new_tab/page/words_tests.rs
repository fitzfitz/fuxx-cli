use super::*;
use crate::new_tab::last::{LastRow, LastThing};
use crate::new_tab::model::tests::four;
use crate::new_tab::model::{AgentRow, NewKind, NewTabPlan};
use crate::new_tab::page::tab_item::Whereabouts;
use fuxx_term::ssh_target::SshTarget;

fn claude(model: Option<&str>, effort: Option<&str>) -> Origin {
    let mut origin = Origin::at(None, Whereabouts::default(), true);
    origin.plan = NewTabPlan::Agent {
        provider: "claude",
        cwd: "/Users/me/code/fuxx-cli".into(),
        model: model.map(Into::into),
        effort: effort.map(Into::into),
    };
    origin.folder = Some("/Users/me/code/fuxx-cli".into());
    origin
}

/// The line as read, and its bold words.
fn said(lit: Option<Lit>, agents: Vec<AgentRow>, origin: &Origin) -> (String, String) {
    let model = MenuModel::on_page(agents, &origin.plan);
    let parts = words(lit.as_ref(), &model, origin);
    let bold = parts.iter().filter(|(_, bold)| *bold);
    (
        parts.iter().map(|(text, _)| text.as_str()).collect(),
        bold.map(|(text, _)| text.as_str()).collect(),
    )
}

fn line(lit: Lit, origin: &Origin) -> String {
    said(Some(lit), four(), origin).0
}

#[test]
fn each_kind_says_what_enter_does() {
    let here = claude(Some("opus"), Some("high"));
    let terminal = said(Some(Lit::Icon(NewKind::Terminal)), four(), &here);
    assert_eq!(
        terminal,
        ("New terminal in fuxx-cli".into(), "terminal".into())
    );
    assert_eq!(line(Lit::Icon(NewKind::Browser), &here), "New browser tab");
    assert_eq!(
        line(Lit::Icon(NewKind::File), &here),
        "Open a file in a tab"
    );
    let mut far = here;
    far.ssh = Some(SshTarget {
        host: "devbox".into(),
        tmux: false,
        tmux_name: None,
    });
    assert_eq!(
        line(Lit::Icon(NewKind::Terminal), &far),
        "New terminal on devbox"
    );
}

#[test]
fn only_the_agent_you_came_from_names_its_model() {
    let agents = four();
    let of = |name: &str| {
        let row = agents.iter().find(|a| a.name == name).expect("a preset");
        Lit::Agent(row.preset)
    };
    let here = claude(Some("claude-opus-5-6"), Some("high"));
    assert_eq!(
        said(Some(of("claude")), four(), &here),
        (
            "New claude chat in fuxx-cli, Opus at high effort".into(),
            "claude".into()
        )
    );
    assert_eq!(line(of("agy"), &here), "New agy chat in fuxx-cli");
    assert_eq!(
        line(of("claude"), &claude(Some("opus"), None)),
        "New claude chat in fuxx-cli, Opus"
    );
    assert_eq!(
        line(of("claude"), &claude(None, None)),
        "New claude chat in fuxx-cli"
    );
}

#[test]
fn the_agent_you_came_from_stays_in_its_own_folder() {
    // Its pane's terminal is somewhere else: ⌘T's agent goes where that agent is, the others where the terminal is.
    let mut here = claude(None, None);
    here.folder = Some("/Users/me/code/api".into());
    let agents = four();
    assert_eq!(
        line(Lit::Agent(agents[0].preset), &here),
        "New claude chat in fuxx-cli"
    );
    assert_eq!(
        line(Lit::Agent(agents[1].preset), &here),
        "New agy chat in api"
    );
    assert_eq!(
        said(None, Vec::new(), &here).0,
        "New claude chat in fuxx-cli"
    );
}

#[test]
fn no_folder_no_in() {
    let mut nowhere = Origin::at(None, Whereabouts::default(), true);
    assert_eq!(line(Lit::Icon(NewKind::Terminal), &nowhere), "New terminal");
    nowhere.project = Some("/Users/me/code/api".into());
    assert_eq!(
        line(Lit::Icon(NewKind::Terminal), &nowhere),
        "New terminal in api",
        "else its project's"
    );
}

#[test]
fn an_agent_with_no_preset_is_named_too() {
    let here = claude(Some("opus"), Some("high"));
    let (text, bold) = said(None, Vec::new(), &here);
    assert_eq!(text, "New claude chat in fuxx-cli, Opus at high effort");
    assert_eq!(bold, "claude");
}

#[test]
fn going_on_says_with_what() {
    let here = claude(None, None);
    let mut model = MenuModel::on_page(four(), &here.plan);
    let row = |thing| LastRow {
        thing,
        when: "Just now".into(),
    };
    model.set_last(vec![
        row(LastThing::Chat {
            agent: "claude".into(),
            cwd: "/Users/me/code/fuxx-cli".into(),
            id: "a".into(),
            title: "Browser 2 review".into(),
            seen: 2,
        }),
        row(LastThing::Page {
            url: "https://docs.rs/gpui".into(),
            title: "gpui - Rust".into(),
            seen: 1,
        }),
    ]);
    let said = |at| -> Vec<(String, bool)> { words(Some(&Lit::Last(at)), &model, &here) };
    let part = |text: &str, bold| (text.to_string(), bold);
    assert_eq!(
        said(0),
        [
            part("Continue ", false),
            part("Browser 2 review", true),
            part(" with claude", false)
        ]
    );
    assert_eq!(
        said(1),
        [
            part("Open ", false),
            part("gpui - Rust", true),
            part(" again", false)
        ]
    );
    assert!(said(2).is_empty());
}
