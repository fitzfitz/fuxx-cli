//! Each `Out` as the Bot API call it becomes (checked on a fake API that records them), the group check, polling.

use super::*;
use crate::telegram::curl::classify;
use crate::{Button, CardId, ChatId, MessageId, Out, Place, RemoteError, ThreadId};
use fuxx_base::ids::TabId;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

const CHAT: ChatId = ChatId(-1_001_234_567_890);
const MESSAGE: &str = r#"{"ok":true,"result":{"message_id":11,"date":1,"chat":{"id":-1001234567890,"type":"supergroup"}}}"#;

/// Records each call (method, params as JSON, and any file's text at the time) and answers from `replies`.
#[derive(Default)]
struct Fake {
    replies: HashMap<&'static str, String>,
    /// Answers given once, before `replies`.
    first: RefCell<HashMap<&'static str, String>>,
    calls: RefCell<Vec<(String, Value, Vec<String>)>>,
    time: Option<u64>,
}

impl Fake {
    fn answering(pairs: &[(&'static str, &str)]) -> Fake {
        Fake {
            replies: pairs.iter().map(|(m, r)| (*m, r.to_string())).collect(),
            ..Fake::default()
        }
    }

    fn answer<O: serde::de::DeserializeOwned>(&self, method: &str) -> Result<O, RemoteError> {
        let once = self.first.borrow_mut().remove(method);
        let reply = once.as_deref().unwrap_or_else(|| {
            self.replies
                .get(method)
                .map_or(r#"{"ok":true,"result":true}"#, String::as_str)
        });
        match reply.strip_prefix("ERR ") {
            Some(rest) => {
                let (code, body) = rest.split_once(' ').expect("code and body");
                Err(classify(code.parse().expect("a code"), body))
            }
            None => Ok(serde_json::from_str(reply).expect("a reply")),
        }
    }
}

impl frankenstein::TelegramApi for Fake {
    type Error = RemoteError;

    fn request<P: serde::Serialize + std::fmt::Debug, O: serde::de::DeserializeOwned>(
        &self,
        method: &str,
        params: Option<P>,
    ) -> Result<O, RemoteError> {
        let params = params.map_or(Value::Null, |p| serde_json::to_value(p).expect("json"));
        self.calls
            .borrow_mut()
            .push((method.into(), params, Vec::new()));
        self.answer(method)
    }

    fn request_with_form_data<
        P: serde::Serialize + std::fmt::Debug,
        O: serde::de::DeserializeOwned,
    >(
        &self,
        method: &str,
        params: P,
        files: Vec<(&str, PathBuf)>,
    ) -> Result<O, RemoteError> {
        let texts = files
            .iter()
            .map(|(_, path)| std::fs::read_to_string(path).expect("the file"))
            .collect();
        self.calls.borrow_mut().push((
            method.into(),
            serde_json::to_value(params).expect("json"),
            texts,
        ));
        self.answer(method)
    }
}

impl Clocked for Fake {
    fn server_time(&self) -> Option<u64> {
        self.time
    }
}

fn bot(fake: Fake) -> Bot<Fake> {
    Bot::new(fake, 123_456_789, fuxx_base::test_temp::dir("flying-bot"))
}

fn call(b: &Bot<Fake>, i: usize) -> (String, Value, Vec<String>) {
    b.api().calls.borrow()[i].clone()
}

fn no_cards(_: CardId) -> Option<Sent> {
    None
}

fn post(to: Place, buttons: Vec<Vec<Button>>, file: Option<(&str, &str)>) -> Out {
    Out::Post {
        to,
        text: "All green.".into(),
        file: file.map(|(n, b)| (n.into(), b.into())),
        buttons,
        card: Some(CardId(3)),
    }
}

#[test]
fn make_topic() {
    let b = bot(Fake::answering(&[(
        "createForumTopic",
        r#"{"ok":true,"result":{"message_thread_id":9,"name":"x","icon_color":0}}"#,
    )]));
    let out = Out::MakeThread {
        tab: TabId(1),
        name: "✈ api-refactor · claude".into(),
    };
    assert_eq!(
        b.run(CHAT, &out, no_cards),
        Ok(Done::ThreadMade(ThreadId(9)))
    );
    assert_eq!(
        call(&b, 0).1,
        json!({"chat_id": -1_001_234_567_890_i64, "name": "✈ api-refactor · claude"})
    );
}

#[test]
fn rename_close_and_reopen_topic() {
    let b = bot(Fake::default());
    let thread = ThreadId(7);
    b.run(
        CHAT,
        &Out::RenameThread {
            thread,
            name: "✈ docs · codex".into(),
        },
        no_cards,
    )
    .expect("renamed");
    b.run(CHAT, &Out::CloseThread { thread }, no_cards)
        .expect("closed");
    b.run(CHAT, &Out::ReopenThread { thread }, no_cards)
        .expect("reopened");
    let methods: Vec<String> = b.api().calls.borrow().iter().map(|c| c.0.clone()).collect();
    assert_eq!(
        methods,
        ["editForumTopic", "closeForumTopic", "reopenForumTopic"]
    );
    assert_eq!(call(&b, 0).1["message_thread_id"], 7);
    assert_eq!(call(&b, 0).1["name"], "✈ docs · codex");
}

#[test]
fn post_in_a_topic_sets_message_thread_id() {
    let b = bot(Fake::answering(&[("sendMessage", MESSAGE)]));
    let done = b.run(
        CHAT,
        &post(Place::Thread(ThreadId(7)), Vec::new(), None),
        no_cards,
    );
    assert_eq!(
        done,
        Ok(Done::Posted(
            Some(CardId(3)),
            Sent {
                message: MessageId(11),
                file: false,
                to: Place::Thread(ThreadId(7)),
            }
        ))
    );
    let (method, params, _) = call(&b, 0);
    assert_eq!(method, "sendMessage");
    assert_eq!(params["message_thread_id"], 7);
    assert_eq!(params["text"], "All green.");
    assert_eq!(params["parse_mode"], "HTML");
    let b = bot(Fake::answering(&[("sendMessage", MESSAGE)]));
    b.run(CHAT, &post(Place::Main, Vec::new(), None), no_cards)
        .expect("posted");
    assert!(call(&b, 0).1.get("message_thread_id").is_none());
}

#[test]
fn formatting_refused_sends_plain_once() {
    let fake = Fake::answering(&[("sendMessage", MESSAGE)]);
    fake.first.borrow_mut().insert(
        "sendMessage",
        r#"ERR 400 {"ok":false,"error_code":400,"description":"Bad Request: can't parse entities: Unexpected end tag"}"#
            .into(),
    );
    let b = bot(fake);
    let mut out = post(Place::Thread(ThreadId(7)), Vec::new(), None);
    if let Out::Post { text, .. } = &mut out {
        *text = "**All** green.".into();
    }
    b.run(CHAT, &out, no_cards).expect("posted");
    assert_eq!(b.api().calls.borrow().len(), 2);
    assert_eq!(call(&b, 0).1["text"], "<b>All</b> green.");
    let (method, params, _) = call(&b, 1);
    assert_eq!(method, "sendMessage");
    assert_eq!(params["text"], "All green.");
    assert!(params.get("parse_mode").is_none());
}

#[test]
fn other_failures_are_not_sent_again_as_plain() {
    let b = bot(Fake::answering(&[(
        "sendMessage",
        r#"ERR 400 {"ok":false,"error_code":400,"description":"Bad Request: message is too long"}"#,
    )]));
    assert!(
        b.run(CHAT, &post(Place::Main, Vec::new(), None), no_cards)
            .is_err()
    );
    assert_eq!(b.api().calls.borrow().len(), 1);
}

#[test]
fn typing_is_a_chat_action_in_the_topic() {
    let b = bot(Fake::default());
    let done = b.run(
        CHAT,
        &Out::Typing {
            thread: ThreadId(7),
        },
        no_cards,
    );
    assert_eq!(done, Ok(Done::Nothing));
    let (method, params, _) = call(&b, 0);
    assert_eq!(method, "sendChatAction");
    assert_eq!(params["message_thread_id"], 7);
    assert_eq!(params["action"], "typing");
}

#[test]
fn tap_buttons_carry_card_and_choice_and_links_are_urls() {
    let b = bot(Fake::answering(&[("sendMessage", MESSAGE)]));
    let buttons = vec![
        vec![
            Button::Tap {
                label: "Allow".into(),
                card: CardId(3),
                choice: 0,
            },
            Button::Tap {
                label: "Deny".into(),
                card: CardId(3),
                choice: 1,
            },
        ],
        vec![Button::Link {
            label: "✈ docs".into(),
            url: "https://t.me/c/1234567890/7".into(),
        }],
    ];
    b.run(
        CHAT,
        &post(Place::Thread(ThreadId(7)), buttons, None),
        no_cards,
    )
    .expect("posted");
    assert_eq!(
        call(&b, 0).1["reply_markup"],
        json!({"inline_keyboard": [
            [{"text": "Allow", "callback_data": "3:0"}, {"text": "Deny", "callback_data": "3:1"}],
            [{"text": "✈ docs", "url": "https://t.me/c/1234567890/7"}]
        ]})
    );
}

#[test]
fn a_post_with_a_file_sends_a_document_and_cleans_up() {
    let b = bot(Fake::answering(&[("sendDocument", MESSAGE)]));
    let done = b.run(
        CHAT,
        &post(
            Place::Thread(ThreadId(7)),
            Vec::new(),
            Some(("plan.md", "# Plan")),
        ),
        no_cards,
    );
    assert_eq!(
        done,
        Ok(Done::Posted(
            Some(CardId(3)),
            Sent {
                message: MessageId(11),
                file: true,
                to: Place::Thread(ThreadId(7)),
            }
        ))
    );
    let (method, params, files) = call(&b, 0);
    assert_eq!(method, "sendDocument");
    assert_eq!(params["caption"], "All green.");
    assert_eq!(params["parse_mode"], "HTML");
    assert_eq!(files, ["# Plan"]);
    let left = std::fs::read_dir(fuxx_base::test_temp::dir("flying-bot")).map_or(0, |d| d.count());
    assert_eq!(left, 0, "the file is removed after sending");
}

#[test]
fn edit_card_clears_buttons() {
    let b = bot(Fake::default());
    let edit = Out::EditCard {
        card: CardId(3),
        text: "Permission: rm\n\nAllowed from the phone".into(),
        buttons: Vec::new(),
    };
    b.run(CHAT, &edit, |_| {
        Some(Sent {
            message: MessageId(11),
            file: false,
            to: Place::Main,
        })
    })
    .expect("edited");
    let (method, params, _) = call(&b, 0);
    assert_eq!(method, "editMessageText");
    assert_eq!(params["message_id"], 11);
    assert_eq!(params["parse_mode"], "HTML");
    assert!(params.get("reply_markup").is_none());
    b.run(CHAT, &edit, |_| {
        Some(Sent {
            message: MessageId(12),
            file: true,
            to: Place::Main,
        })
    })
    .expect("edited");
    assert_eq!(call(&b, 1).0, "editMessageCaption");
    assert_eq!(b.run(CHAT, &edit, no_cards), Ok(Done::Nothing));
    assert_eq!(b.api().calls.borrow().len(), 2);
}

#[test]
fn ack_and_leave() {
    let b = bot(Fake::default());
    b.run(
        CHAT,
        &Out::Ack {
            tap: "cb1".into(),
            text: Some("Already answered: Allowed".into()),
        },
        no_cards,
    )
    .expect("acked");
    b.run(
        CHAT,
        &Out::Leave {
            chat: ChatId(-1009),
        },
        no_cards,
    )
    .expect("left");
    assert_eq!(
        call(&b, 0).1,
        json!({"callback_query_id": "cb1", "text": "Already answered: Allowed"})
    );
    assert_eq!(
        (call(&b, 1).0, call(&b, 1).1),
        ("leaveChat".to_string(), json!({"chat_id": -1009}))
    );
}

const ADMIN: &str = r#"{"ok":true,"result":{"status":"administrator","user":{"id":123456789,"is_bot":true,"first_name":"fuxx"},
    "can_be_edited":false,"is_anonymous":false,"can_manage_chat":true,"can_delete_messages":true,"can_manage_video_chats":true,
    "can_restrict_members":true,"can_promote_members":false,"can_change_info":true,"can_invite_users":true,
    "can_post_stories":false,"can_edit_stories":false,"can_delete_stories":false,"can_send_welcome_messages":false,
    "can_manage_topics":true}}"#;

#[test]
fn a_group_of_three_is_not_alone() {
    let b = bot(Fake::answering(&[
        ("getChatMember", ADMIN),
        ("getChatMemberCount", r#"{"ok":true,"result":3}"#),
    ]));
    assert_eq!(b.check_group(CHAT), Err(RemoteError::NotAlone));
    let b = bot(Fake::answering(&[
        ("getChatMember", ADMIN),
        ("getChatMemberCount", r#"{"ok":true,"result":2}"#),
    ]));
    assert_eq!(b.check_group(CHAT), Ok(()));
    assert_eq!(
        call(&b, 0).1,
        json!({"chat_id": -1_001_234_567_890_i64, "user_id": 123_456_789})
    );
}

#[test]
fn a_bot_without_manage_topics_is_not_admin() {
    let member = r#"{"ok":true,"result":{"status":"member","user":{"id":123456789,"is_bot":true,"first_name":"fuxx"}}}"#;
    let b = bot(Fake::answering(&[("getChatMember", member)]));
    assert_eq!(b.check_group(CHAT), Err(RemoteError::NotAdmin));
    let no_topics = ADMIN.replace(
        r#""can_manage_topics":true"#,
        r#""can_manage_topics":false"#,
    );
    let b = bot(Fake::answering(&[("getChatMember", &no_topics)]));
    assert_eq!(b.check_group(CHAT), Err(RemoteError::NotAdmin));
}

#[test]
fn me_and_drop_waiting() {
    let b = bot(Fake::answering(&[(
        "getMe",
        r#"{"ok":true,"result":{"id":123456789,"is_bot":true,"first_name":"fuxx","username":"my_fuxx_bot",
            "can_join_groups":true,"can_read_all_group_messages":false,"supports_guest_queries":false,
            "supports_inline_queries":false,"needs_inline_query_location":false,"can_connect_to_business":false,
            "has_main_web_app":false,"has_topics_enabled":false,"allows_users_to_create_topics":false,
            "has_topic_sidebar":false,"can_manage_bots":false,"supports_join_request_queries":false}}"#,
    )]));
    assert_eq!(b.me(), Ok((123_456_789, "my_fuxx_bot".to_string())));
    b.drop_waiting().expect("dropped");
    assert_eq!(
        (call(&b, 1).0, call(&b, 1).1),
        (
            "deleteWebhook".to_string(),
            json!({"drop_pending_updates": true})
        )
    );
}

#[test]
fn poll_reads_updates_and_the_next_offset() {
    let updates = r#"{"ok":true,"result":[
        {"update_id":5,"message":{"message_id":1,"from":{"id":42,"is_bot":false,"first_name":"Me"},"date":2000000,
         "chat":{"id":-1001234567890,"type":"supergroup","is_forum":true},"text":"hi"}},
        {"update_id":6,"message":{"message_id":2,"date":2000001,"chat":{"id":-1001234567890,"type":"supergroup"},"forum_topic_closed":{}}}
    ]}"#;
    let mut fake = Fake::answering(&[("getUpdates", updates)]);
    fake.time = Some(fuxx_base::clock::now_unix() + 600);
    let b = bot(fake);
    let polled = b.poll(4, Some(CHAT)).expect("polled");
    assert_eq!(polled.incoming.len(), 1);
    assert_eq!(polled.next, 7);
    let offset = polled.clock_offset.expect("an offset");
    assert!((598..=602).contains(&offset), "{offset}");
    assert_eq!(
        call(&b, 0).1,
        json!({"offset": 4, "timeout": 25, "allowed_updates": ["message", "edited_message", "callback_query", "my_chat_member", "chat_member"]})
    );
}

#[test]
fn errors_come_back_sorted() {
    let b = bot(Fake::answering(&[(
        "sendMessage",
        r#"ERR 400 {"ok":false,"error_code":400,"description":"Bad Request: TOPIC_CLOSED"}"#,
    )]));
    assert_eq!(
        b.run(
            CHAT,
            &post(Place::Thread(ThreadId(7)), Vec::new(), None),
            no_cards
        ),
        Err(RemoteError::ThreadClosed)
    );
}

#[test]
fn group_name_reads_the_chat_title() {
    let chat = r#"{"ok":true,"result":{"id":-1001234567890,"type":"supergroup","title":"fuxx remote",
        "accepted_gift_types":{"unlimited_gifts":false,"limited_gifts":false,"unique_gifts":false,
        "premium_subscription":false,"gifts_from_channels":false}}}"#;
    let b = bot(Fake::answering(&[("getChat", chat)]));
    assert_eq!(b.group_name(CHAT), Ok("fuxx remote".to_string()));
    assert_eq!(call(&b, 0).1, json!({"chat_id": -1_001_234_567_890_i64}));
}

#[test]
fn set_commands_scopes_the_menu_to_the_group() {
    let b = bot(Fake::default());
    assert_eq!(b.set_commands(CHAT), Ok(()));
    let (method, params, _) = call(&b, 0);
    assert_eq!(method, "setMyCommands");
    assert_eq!(params["scope"], json!({"type": "chat", "chat_id": CHAT.0}));
    assert_eq!(
        params["commands"][0],
        json!({"command": "status", "description": crate::MENU[0].1})
    );
    assert_eq!(params["commands"].as_array().map(Vec::len), Some(9));
}

#[test]
fn clear_commands_deletes_the_groups_menu() {
    let b = bot(Fake::default());
    assert_eq!(b.clear_commands(CHAT), Ok(()));
    let (method, params, _) = call(&b, 0);
    assert_eq!(method, "deleteMyCommands");
    assert_eq!(params["scope"], json!({"type": "chat", "chat_id": CHAT.0}));
}
