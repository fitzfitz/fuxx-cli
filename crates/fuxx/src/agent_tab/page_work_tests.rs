use fuxx_agent::providers::LaneEnd;

use super::*;

fn lane(name: &str) -> Option<String> {
    (!name.is_empty()).then(|| name.to_string())
}

fn starts(id: &str, name: &str, by: &str) -> Event {
    Event::ToolStarted {
        id: id.into(),
        name: name.into(),
        summary: "what it does".into(),
        parent: lane(by),
        detail: None,
        writes: Vec::new(),
        texts: Vec::new(),
    }
}

fn ends(id: &str) -> Event {
    Event::ToolFinished {
        id: id.into(),
        ok: true,
        summary: String::new(),
        output: None,
    }
}

fn writes(text: &str, by: &str) -> Event {
    Event::TextDelta {
        message: "m".into(),
        text: text.into(),
        parent: lane(by),
    }
}

fn wrote(text: &str, by: &str) -> Event {
    Event::MessageDone {
        message: "m".into(),
        text: text.into(),
        parent: lane(by),
    }
}

fn heard(work: &mut PageWork, events: &[Event]) -> Vec<Option<Doing>> {
    events.iter().map(|e| work.hears(e)).collect()
}

#[test]
fn another_tool_is_work_elsewhere() {
    let mut work = PageWork::default();
    let events = [
        starts("1", "Browser", ""),
        ends("1"),
        starts("2", "Bash", ""),
        ends("2"),
        starts("3", "Browser", ""),
        starts("4", "Bash", ""),
        // Its step is over, the command isn't.
        ends("3"),
        ends("4"),
    ];
    let gone = Some(Doing::Elsewhere);
    let want = [None, None, gone, None, None, gone, gone, None];
    assert_eq!(heard(&mut work, &events), want);
}

/// An agent that uses the page with `fuxx browser` in a shell has no browser call of its own.
#[test]
fn a_command_counts_without_a_browser_call_before_it() {
    let mut work = PageWork::default();
    let command = starts("1", "Bash", "");
    assert_eq!(work.hears(&command), Some(Doing::Elsewhere));
}

#[test]
fn only_the_one_on_the_page_counts() {
    let mut work = PageWork::default();
    let events = [
        starts("1", "Browser", "sub"),
        starts("2", "Bash", ""),
        writes("Meanwhile", ""),
        starts("3", "Bash", "other"),
        starts("4", "Read", "sub"),
        starts("5", "Browser", ""),
        ends("5"),
    ];
    let gone = Some(Doing::Elsewhere);
    let want = [None, None, None, None, gone, None, None];
    assert_eq!(heard(&mut work, &events), want);
}

#[test]
fn words_count_once_and_blanks_don_t() {
    let mut work = PageWork::default();
    let events = [
        starts("1", "Browser", ""),
        ends("1"),
        writes("\n", ""),
        writes("The page", ""),
        writes(" says", ""),
        starts("2", "Browser", ""),
        ends("2"),
        writes("Done", ""),
    ];
    let says = Some(Doing::Writes);
    let want = [None, None, None, says, None, None, None, says];
    assert_eq!(heard(&mut work, &events), want);
}

/// A line, then one that came whole, then an answer.
#[test]
fn words_end_with_their_message() {
    let mut work = PageWork::default();
    let events = [
        starts("1", "Browser", ""),
        ends("1"),
        writes("Now the", ""),
        wrote("Now the form", ""),
        wrote("And then", ""),
        writes("It", ""),
    ];
    let (says, said) = (Some(Doing::Writes), Some(Doing::Wrote));
    assert_eq!(
        heard(&mut work, &events),
        [None, None, says, said, None, says]
    );
}

/// The main agent goes on with its own work once the subagent that used the page is done.
#[test]
fn a_subagent_that_ends_leaves_the_page() {
    let mut work = PageWork::default();
    let over = |id: &str| Event::SubagentEnded {
        id: id.into(),
        end: LaneEnd::Done,
    };
    let events = [
        starts("1", "Browser", "sub"),
        ends("1"),
        over("other"),
        over("sub"),
        starts("2", "Bash", ""),
    ];
    let gone = Some(Doing::Elsewhere);
    assert_eq!(heard(&mut work, &events), [None, None, None, gone, gone]);
}

#[test]
fn a_permission_is_yours_to_answer() {
    let asks = Event::Permission {
        id: "1".into(),
        tool: "Browser".into(),
        what: "click e1".into(),
        detail: String::new(),
        always: None,
        about: None,
        by: None,
        plan: None,
    };
    assert_eq!(PageWork::default().hears(&asks), Some(Doing::Asks));
}
