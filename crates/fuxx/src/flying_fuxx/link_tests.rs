//! The poll thread: what a poll read after its link was replaced goes back to the bot, for the next link's poll.

use super::start;
use futures::channel::mpsc::unbounded;
use fuxx_remote::{
    CardId, ChatApp, ChatId, ChatKind, Done, Incoming, Kind, Out, Pairing, Polled, RemoteError,
    Sent, UserId,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A bot whose poll waits until `release`, then reads one message; what it is handed back is kept.
#[derive(Default)]
struct HeldPoll {
    polling: AtomicBool,
    release: AtomicBool,
    handed_back: Mutex<Vec<Incoming>>,
}

fn message() -> Incoming {
    Incoming {
        chat: ChatId(4000),
        user: UserId(222),
        thread: None,
        date: 0,
        threads_on: true,
        kind: Kind::Text("FLY-0001".into()),
    }
}

impl ChatApp for HeldPoll {
    fn kind(&self) -> ChatKind {
        ChatKind::Discord
    }
    fn me(&self) -> Result<(u64, String), RemoteError> {
        unreachable!()
    }
    fn set_pairing(&self, _: Option<Pairing>) -> Result<(), RemoteError> {
        Ok(())
    }
    fn check_place(&self, _: ChatId) -> Result<(), RemoteError> {
        unreachable!()
    }
    fn place_name(&self, _: ChatId) -> Result<String, RemoteError> {
        unreachable!()
    }
    fn leave(&self, _: ChatId) -> Result<(), RemoteError> {
        unreachable!()
    }
    fn set_commands(&self, _: ChatId) -> Result<(), RemoteError> {
        unreachable!()
    }
    fn clear_commands(&self, _: ChatId) -> Result<(), RemoteError> {
        unreachable!()
    }
    fn drop_waiting(&self) -> Result<(), RemoteError> {
        Ok(())
    }
    fn poll(&self, _: i64, _: Option<ChatId>) -> Result<Polled, RemoteError> {
        self.polling.store(true, Ordering::Relaxed);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !self.release.load(Ordering::Relaxed) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(Polled {
            incoming: vec![message()],
            next: 1,
            clock_offset: None,
        })
    }
    fn unread(&self, incoming: Vec<Incoming>) {
        self.handed_back.lock().expect("kept").extend(incoming);
    }
    fn run(
        &self,
        _: ChatId,
        _: &Out,
        _: &dyn Fn(CardId) -> Option<Sent>,
    ) -> Result<Done, RemoteError> {
        unreachable!()
    }
}

#[test]
fn what_a_replaced_links_poll_read_goes_back_to_the_bot() {
    let bot = Arc::new(HeldPoll::default());
    let (events, _heard) = unbounded();
    let link = start(bot.clone(), None, events, 1);
    wait_for(|| bot.polling.load(Ordering::Relaxed));
    drop(link);
    bot.release.store(true, Ordering::Relaxed);
    wait_for(|| !bot.handed_back.lock().expect("kept").is_empty());
    assert_eq!(*bot.handed_back.lock().expect("kept"), [message()]);
}

/// Waits up to 5 s for `done`.
fn wait_for(done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
}
