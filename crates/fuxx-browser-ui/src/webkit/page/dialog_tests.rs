//! Each of WebKit's blocks is called once, whatever becomes of the question.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;

type Heard = Rc<RefCell<Vec<String>>>;

fn held(asks: Asks) -> (Held, Heard) {
    let heard = Heard::default();
    let said = heard.clone();
    let block = match asks {
        Asks::Alert => Block::Alert(RcBlock::new(move || said.borrow_mut().push("ok".into()))),
        Asks::Confirm => Block::Confirm(RcBlock::new(move |yes: Bool| {
            said.borrow_mut().push(yes.as_bool().to_string());
        })),
        Asks::Prompt { .. } => Block::Prompt(RcBlock::new(move |text: *mut NSString| {
            // SAFETY: nil, or a text that lives as long as the call.
            let text = unsafe { text.as_ref() }.map(ToString::to_string);
            said.borrow_mut().push(format!("{text:?}"));
        })),
    };
    let dialog = Dialog::new("a.test", "Sure?", asks, false);
    let block = Some(block);
    (
        Held {
            id: 1,
            dialog,
            block,
        },
        heard,
    )
}

#[test]
fn an_answer_reaches_the_page_once() {
    let prompt = || Asks::Prompt { text: "Ada".into() };
    let typed = |text: &str| Reply::Accept(Some(text.into()));
    for (asks, reply, said) in [
        (Asks::Alert, Reply::Accept(None), "ok"),
        (Asks::Alert, Reply::Dismiss, "ok"),
        (Asks::Confirm, Reply::Accept(None), "true"),
        (Asks::Confirm, Reply::Dismiss, "false"),
        (Asks::Confirm, Reply::Stop, "false"),
        (prompt(), typed("Grace"), "Some(\"Grace\")"),
        (prompt(), typed(""), "Some(\"\")"),
        (prompt(), Reply::Accept(None), "Some(\"Ada\")"),
        (prompt(), Reply::Dismiss, "None"),
    ] {
        let (mut question, heard) = held(asks.clone());
        question.answer(&reply);
        question.answer(&Reply::Accept(None));
        drop(question);
        assert_eq!(*heard.borrow(), [said], "{asks:?} {reply:?}");
    }
}

#[test]
fn a_question_nobody_answers_is_a_no() {
    for (asks, said) in [
        (Asks::Alert, "ok"),
        (Asks::Confirm, "false"),
        (Asks::Prompt { text: "Ada".into() }, "None"),
    ] {
        let (question, heard) = held(asks);
        drop(question);
        assert_eq!(*heard.borrow(), [said]);
    }
}
