use super::*;
use crate::agent_tab::{Attachment, wire_text};
use fuxx_term::status::Status;

#[test]
fn only_a_tab_query_lists_tabs() {
    assert_eq!(tab_query("tab:"), Some(""));
    assert_eq!(tab_query("tab:retry"), Some("retry"));
    assert_eq!(tab_query("tab"), None);
    assert_eq!(tab_query("table:x"), None);
    assert_eq!(tab_query(""), None);
}

fn open(tab: u64, handle: &str) -> TabLine {
    TabLine {
        tab: TabId(tab),
        handle: handle.into(),
        agent: "Codex".into(),
        title: None,
        folder: "~/proj/api".into(),
        status: Status::Idle,
    }
}

/// Each tab named gets one line after the message, once; a tab that closed gets none, its name is just text.
#[test]
fn the_agent_is_told_of_each_tab_named_once() {
    let pills = HashMap::from([
        ("@tab:fix-retry".to_string(), TabId(2)),
        ("@tab:docs".to_string(), TabId(3)),
        ("@tab:gone".to_string(), TabId(4)),
    ]);
    let tabs = [open(2, "fix-retry"), open(3, "docs")];
    let text = "ask @tab:docs and @tab:fix-retry, then @tab:docs again, not @tab:gone";
    let named = named_in(text, &pills, &tabs);
    let wire = wire_text(text, &named, true, std::path::Path::new("/w"));
    let note = |handle| fuxx_calls::words::note(handle, "Codex", "~/proj/api");
    assert_eq!(
        wire,
        format!("{text}\n\n{}\n\n{}", note("docs"), note("fix-retry"))
    );
    assert_eq!(
        named_in("no tab here", &pills, &tabs),
        Vec::<Attachment>::new()
    );
}
