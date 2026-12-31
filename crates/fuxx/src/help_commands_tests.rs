use super::*;
use crate::cli;

fn parsed() -> Reference {
    parse_usage(cli::USAGE)
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn forty_five_entries_and_the_first_is_ls() {
    let r = parsed();
    assert_eq!(r.entries.len(), 45);
    assert_eq!(r.entries[0].usage, strs(&["ls"]));
    assert_eq!(
        r.entries[0].description,
        "list sessions (#N* focused, #N+ on screen), then agent tabs"
    );
}

#[test]
fn new_has_two_usage_lines_and_a_joined_description() {
    let r = parsed();
    let e = r
        .entries
        .iter()
        .find(|e| e.usage[0].starts_with("new "))
        .unwrap();
    assert_eq!(
        e.usage,
        strs(&[
            "new [--folder DIR] [--preset NAME] [--run CMD] [--name NAME]",
            "[--split right|down | --tab [--of TARGET]] [--background]"
        ])
    );
    assert_eq!(
        e.description,
        "open a session in a workspace of its own (--split: a pane beside TARGET's, --tab: a tab in it); prints its id"
    );
}

/// What an agent does to a page is one entry, on three lines.
#[test]
fn a_page_s_acts_are_one_entry() {
    let r = parsed();
    let mut acts = r
        .entries
        .iter()
        .filter(|e| e.usage[0].starts_with("browser click"));
    let e = acts.next().unwrap();
    assert_eq!(e.usage.len(), 3);
    assert_eq!(e.usage[2], "scroll [REF] [--by PAGES]");
    assert!(
        e.description.starts_with("act on the page (refs from"),
        "{}",
        e.description
    );
}

/// Auto-opens' command (chore after M11ar): beside the browser commands, its notes joined.
#[test]
fn link_open_sits_with_the_browser_commands() {
    let r = parsed();
    let e = r
        .entries
        .iter()
        .find(|e| e.usage[0].starts_with("link "))
        .unwrap();
    assert_eq!(e.usage, strs(&["link open URL"]));
    assert_eq!(e.group, "Browser");
    assert!(
        e.description
            .starts_with("open URL as a clicked link in your terminal or agent tab")
            && e.description
                .ends_with("call it for a program's own browser opening"),
        "{}",
        e.description
    );
}

#[test]
fn progress_splits_at_its_overflowing_description() {
    let r = parsed();
    let e = r
        .entries
        .iter()
        .find(|e| e.usage[0].starts_with("progress"))
        .unwrap();
    assert_eq!(
        e.usage,
        strs(&["progress [TARGET] 0-100 [--label TEXT] | --clear"])
    );
    assert_eq!(e.description, "a progress bar under the row");
}

#[test]
fn wait_has_two_usage_lines_and_its_notes() {
    let r = parsed();
    let e = r
        .entries
        .iter()
        .find(|e| e.usage[0].starts_with("wait "))
        .unwrap();
    assert_eq!(e.usage.len(), 2);
    assert!(
        e.description
            .starts_with("block until the condition holds (at once if it already does;"),
        "{}",
        e.description
    );
}

#[test]
fn footer_is_the_closing_lines() {
    assert_eq!(
        parsed().footer,
        strs(&[
            "Every browser command takes --session TARGET (default: your session).",
            "Every one that acts takes --expect-url PART: nothing is done when the page is elsewhere.",
            "Every command but daemon takes --json. TARGET is s4, #2 or a session name.",
            "status, question, answer and wait also take an agent tab: a2 (see ls).",
            "Exit codes: 0 ok, 1 refused or nothing to show, 2 bad arguments, 3 fuxx not reachable, 124 wait timed out."
        ])
    );
}

#[test]
fn every_command_has_an_entry() {
    let r = parsed();
    for (name, _) in cli::COMMANDS {
        let mut words = name.split_whitespace();
        let first = words.next().unwrap();
        let rest: Vec<&str> = words.collect();
        let found = r.entries.iter().any(|e| {
            let mut u = e.usage[0].split_whitespace();
            u.next() == Some(first) && {
                let all: Vec<&str> = e.usage.iter().flat_map(|l| l.split_whitespace()).collect();
                rest.iter().all(|w| all.contains(w))
            }
        });
        assert!(found, "no entry for {name}");
    }
}

#[test]
fn groups_come_in_order() {
    let r = reference(Path::new("/A/fuxx"));
    let mut seen: Vec<&str> = Vec::new();
    for e in &r.entries {
        if seen.last() != Some(&e.group) {
            seen.push(e.group);
        }
    }
    assert_eq!(
        seen,
        [
            "Sessions",
            "Driving a session",
            "Sidebar and banners",
            "Layout",
            "Browser",
            "fuxx itself",
            "MCP setup"
        ]
    );
    assert_eq!(r.entries.last().unwrap().group, "MCP setup");
}

#[test]
fn groups_follow_the_first_word() {
    let r = parsed();
    let group_of = |w: &str| {
        r.entries
            .iter()
            .find(|e| e.usage[0].split_whitespace().next() == Some(w))
            .unwrap()
            .group
    };
    assert_eq!(group_of("close"), "Sessions");
    assert_eq!(group_of("events"), "Driving a session");
    assert_eq!(group_of("notify"), "Sidebar and banners");
    assert_eq!(group_of("presets"), "Layout");
    assert_eq!(group_of("daemon"), "fuxx itself");
}

#[test]
fn mcp_entry_names_the_exe() {
    let e = mcp_entry(Path::new("/A/fuxx"));
    assert_eq!(e.group, "MCP setup");
    assert_eq!(e.usage, strs(&["claude mcp add fuxx -- /A/fuxx"]));
    assert_eq!(
        e.description,
        "Lets Claude Code drive fuxx (scripting needs fuxx running)."
    );
}

#[test]
fn mcp_entry_quotes_a_path_with_spaces() {
    let e = mcp_entry(Path::new("/My Apps/fuxx"));
    assert_eq!(e.usage, strs(&["claude mcp add fuxx -- '/My Apps/fuxx'"]));
    let q = mcp_entry(Path::new("/It's/fuxx"));
    assert_eq!(q.usage, strs(&["claude mcp add fuxx -- '/It'\\''s/fuxx'"]));
}

#[test]
fn matching_ignores_case_and_looks_at_group() {
    let r = parsed();
    let browser: Vec<_> = r.entries.iter().filter(|e| e.group == "Browser").collect();
    assert_eq!(browser.len(), 18);
    assert!(browser.iter().all(|e| entry_matches(e, "browser")));
    let snap: Vec<_> = r
        .entries
        .iter()
        .filter(|e| entry_matches(e, "SNAPSHOT"))
        .collect();
    assert!(
        snap.iter()
            .any(|e| e.usage[0].starts_with("browser snapshot"))
    );
    assert!(!r.entries.iter().any(|e| entry_matches(e, "zzz")));
    assert!(entry_matches(&r.entries[0], "sessions"));
}

#[test]
fn an_unknown_command_does_not_panic() {
    let r = parse_usage("usage: x\n\n  frobnicate [A]      does things\n");
    assert_eq!(r.entries.len(), 1);
    assert_eq!(r.entries[0].group, "fuxx itself");
}
