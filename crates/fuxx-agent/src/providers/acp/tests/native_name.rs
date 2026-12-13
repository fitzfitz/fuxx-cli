//! M11ax Task 1: the ACP side is called Native wherever a user sees or types it; the old `acp` words and ids still
//! read.

use super::*;

/// M11ax Task 1: the setting says `native`; an old `acp` (the word v0.13.17–v0.13.18 wrote) still reads, silently.
#[test]
fn the_toggle_reads_native_and_the_old_acp() {
    assert_eq!(
        protocol::from_entries(&[entry("agent-protocol", "native")]),
        (Protocol::Acp, vec![])
    );
    assert_eq!(
        protocol::from_entries(&[entry("agent-protocol", "acp")]),
        (Protocol::Acp, vec![])
    );
    assert_eq!(
        protocol::from_entries(&[entry("agent-protocol.agy", "native")]).0,
        Protocol::Acp
    );
}

/// A restore file or layout written before M11ax names a tab `claude+acp`: it opens as the same Native tab, and is
/// written back as `claude+native`.
#[test]
fn an_old_acp_tab_id_restores_as_native() {
    assert_eq!(protocol::split("claude+acp"), ("claude", Protocol::Acp));
    assert_eq!(protocol::split("claude+native"), ("claude", Protocol::Acp));
    assert_eq!(
        protocol::tab_provider("claude", Protocol::Acp),
        "claude+native"
    );
    let old = crate::providers::by_name("agy+acp").expect("an old id resolves");
    assert_eq!(old.catalog_key(), "agy+native");
    assert!(crate::providers::by_name("claude+native").is_some());
}
