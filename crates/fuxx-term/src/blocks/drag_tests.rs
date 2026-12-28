use super::*;

#[test]
fn with_command_formats() {
    assert_eq!(with_command("ls", "a\nb"), "$ ls\na\nb");
    assert_eq!(with_command("echo hi", "hi"), "$ echo hi\nhi");
    assert_eq!(with_command("true", ""), "$ true\n");
}

#[test]
fn attachment_text_formats_and_caps() {
    let out = "x".repeat(100 * 1024);
    let t = attachment_text(Some("npm test"), Outcome::Failed(1), &out);
    assert!(t.starts_with("$ npm test\n(exit 1)\n… (earlier output cut)\n"));
    assert!(t.len() <= ATTACH_CAP + 64);
    assert_eq!(attachment_text(None, Outcome::Unknown, "ok"), "ok");
    // The tail is what's kept.
    let out = format!("{}END", "a".repeat(ATTACH_CAP));
    assert!(attachment_text(None, Outcome::Unknown, &out).ends_with("aEND"));
    // Exit 0 has its line; a running block (or an unreported code) has none.
    assert_eq!(
        attachment_text(Some("ls"), Outcome::Ok, "a"),
        "$ ls\n(exit 0)\na"
    );
    assert_eq!(
        attachment_text(Some("sleep 9"), Outcome::Running, "one"),
        "$ sleep 9\none"
    );
    assert_eq!(attachment_text(None, Outcome::Failed(2), ""), "(exit 2)\n");
    // The cut lands on a character boundary (a 3-byte character straddles it).
    let out = format!("{}{}", "é".repeat(10), "€".repeat(ATTACH_CAP / 3 + 1));
    let t = attachment_text(None, Outcome::Unknown, &out);
    assert!(t.starts_with("… (earlier output cut)\n€"));
    assert!(t.len() <= ATTACH_CAP + 64);
}
