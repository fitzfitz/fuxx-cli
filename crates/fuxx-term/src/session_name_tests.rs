use super::*;

#[test]
fn auto_name_prefers_user_then_title_then_command_then_preset() {
    let all = |u, t, c, p| auto_name(u, t, c, p);
    assert_eq!(
        all(Some("api"), Some("vim"), Some("pnpm dev"), Some("claude")),
        "api"
    );
    assert_eq!(
        all(Some("  "), Some(" vim "), Some("pnpm dev"), Some("claude")),
        "vim"
    );
    assert_eq!(
        all(None, Some("vim"), Some("pnpm dev"), Some("claude")),
        "vim"
    );
    assert_eq!(
        all(None, None, Some("pnpm dev"), Some("claude")),
        "pnpm dev"
    );
    assert_eq!(all(None, None, Some("  "), Some("claude")), "claude");
    assert_eq!(all(None, None, None, Some("claude")), "claude");
    assert_eq!(all(None, None, None, None), "╭∩╮");
}
