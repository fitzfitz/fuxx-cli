use super::*;

fn you(id: Option<&str>, taken: bool) -> Item {
    Item::You {
        text: "note".into(),
        attachments: Vec::new(),
        id: id.map(str::to_string),
        taken,
        to: None,
    }
}

#[test]
fn only_an_unread_named_message_can_be_taken_back_and_only_by_an_agent_that_can() {
    assert_eq!(cancel_id(&you(Some("u1"), false), true), Some("u1"));
    assert_eq!(cancel_id(&you(Some("u1"), true), true), None, "read");
    assert_eq!(cancel_id(&you(None, false), true), None, "no id");
    assert_eq!(cancel_id(&you(Some("u1"), false), false), None, "agy");
    assert_eq!(cancel_id(&Item::Notice("x".into()), true), None);
}
