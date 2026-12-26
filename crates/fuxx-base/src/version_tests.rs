use super::*;

#[test]
fn a_version_is_read_from_what_a_program_prints() {
    assert_eq!(version_in("codex-cli 0.180.0\n"), Some(Version(0, 180, 0)));
    assert_eq!(version_in("1.6.4\n"), Some(Version(1, 6, 4)));
    assert_eq!(version_in("tool v2.0.1 (abc)"), Some(Version(2, 0, 1)));
    assert_eq!(version_in("command not found"), None);
}

#[test]
fn a_preview_is_not_a_version() {
    assert_eq!(version_in("codex-cli 0.181.0-alpha.2"), None);
}

#[test]
fn versions_order_by_number_not_by_letter() {
    assert!(parse_version("0.9.0") < parse_version("0.10.0"));
}
