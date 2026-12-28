//! Each way a wait can end.

use serde_json::{Value, json};

use super::*;

#[test]
fn timeouts_answer_with_the_exact_text() {
    use futures::executor::block_on;
    // A script WebKit never answers (its sender is kept, never used) and a limit that has
    // passed.
    let (_never, answer) = oneshot::channel::<Result<Value, String>>();
    let late = block_on(answer_before(
        answer,
        future::ready(()),
        Duration::from_secs(10),
    ));
    assert_eq!(late, Err("the page didn't answer in 10 s".to_string()));
    assert_eq!(
        didnt_answer(Duration::from_secs(30)),
        "the page didn't answer in 30 s"
    );
    // An answer that came first wins, even when the limit has passed too.
    let (tx, answer) = oneshot::channel();
    tx.send(Ok(json!(1))).unwrap();
    let first = block_on(answer_before(
        answer,
        future::ready(()),
        Duration::from_secs(10),
    ));
    assert_eq!(first, Ok(json!(1)));
    // The request dropped unanswered: the browser is gone.
    let (tx, answer) = oneshot::channel::<Result<Value, String>>();
    drop(tx);
    let gone = block_on(answer_before(
        answer,
        future::pending(),
        Duration::from_secs(10),
    ));
    assert_eq!(gone, Err(CLOSED.to_string()));
}
