use super::{PickerRow, chosen_target, filter_rows, move_selection, tmux_for};
use fuxx_term::ssh_target::SshTarget;

fn host(name: &str, tmux: bool) -> SshTarget {
    SshTarget {
        host: name.to_string(),
        tmux,
        tmux_name: None,
    }
}

#[test]
fn filter_rows_matches_and_offers_typed_host() {
    let rows = [
        host("build-box", true),
        host("Prod-Web", false),
        host("dev", false),
    ];
    // No query: every row, in order, and nothing typed.
    assert_eq!(
        filter_rows(&rows, ""),
        rows.iter()
            .cloned()
            .map(PickerRow::Host)
            .collect::<Vec<_>>()
    );
    // Case-insensitive substring; the typed host comes last.
    assert_eq!(
        filter_rows(&rows, "WEB"),
        [
            PickerRow::Host(host("Prod-Web", false)),
            PickerRow::Typed("WEB".to_string()),
        ]
    );
    // Exactly a row's host: no typed row.
    assert_eq!(
        filter_rows(&rows, "dev"),
        [PickerRow::Host(host("dev", false))]
    );
    // Nothing matches: only the typed host, trimmed.
    assert_eq!(
        filter_rows(&rows, " me@10.0.0.7 "),
        [PickerRow::Typed("me@10.0.0.7".to_string())]
    );
}

#[test]
fn filter_rows_never_offers_an_invalid_host() {
    let rows = [host("dev", false)];
    assert!(filter_rows(&rows, "-oProxyCommand=x").is_empty());
    assert!(filter_rows(&rows, "a b").is_empty());
    assert!(filter_rows(&rows, "   ").len() == 1, "blank is no query");
    assert_eq!(
        filter_rows(&rows, "de\tv"),
        Vec::<PickerRow>::new(),
        "a control character"
    );
}

#[test]
fn selection_wraps() {
    assert_eq!(move_selection(0, 3, 1), 1);
    assert_eq!(move_selection(2, 3, 1), 0);
    assert_eq!(move_selection(0, 3, -1), 2);
    assert_eq!(move_selection(1, 3, -1), 0);
    assert_eq!(
        move_selection(5, 3, 0),
        2,
        "a stale index is brought back in range"
    );
    assert_eq!(move_selection(0, 0, 1), 0);
    assert_eq!(move_selection(0, 0, -1), 0);
}

#[test]
fn a_recent_row_s_tmux_choice_yields_to_the_option() {
    let recent = PickerRow::Host(host("box", true));
    let plain = PickerRow::Host(host("dev", false));
    let typed = PickerRow::Typed("me@new".to_string());
    // Untouched, the option follows the row.
    assert!(tmux_for(Some(&recent), None));
    assert!(!tmux_for(Some(&plain), None));
    assert!(!tmux_for(Some(&typed), None));
    assert!(!tmux_for(None, None));
    // Set by the user, it wins.
    assert!(!tmux_for(Some(&recent), Some(false)));
    assert!(tmux_for(Some(&typed), Some(true)));
    // ⌥Enter always asks for tmux; the session makes its own tmux name.
    assert_eq!(
        chosen_target(&recent, Some(false), false),
        host("box", false)
    );
    assert_eq!(chosen_target(&plain, None, true), host("dev", true));
    assert_eq!(chosen_target(&typed, None, false), host("me@new", false));
}
