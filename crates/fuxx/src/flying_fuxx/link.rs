//! The two threads between fuxx and Telegram. `flying-fuxx-poll` long-polls for updates (dropping what waited first;
//! backing off 1 → 60 s on failures; marking the first batch after a gap of over two minutes, when the Mac slept or
//! was offline) and stops for good on a failure retrying can't fix. `flying-fuxx-send` runs each `Out` in order
//! (renames of one topic queued together collapse to the last; Telegram's "slow down" is waited out), remembers each
//! card's message for its edits, and reports topics made, posts that hit a closed or deleted topic, and failures.
//! Both report to the UI thread over one channel. Dropping the `Link` stops the poller; the sender finishes its
//! queue and ends.

use futures::channel::mpsc::UnboundedSender;
use fuxx_base::ids::TabId;
use fuxx_remote::{
    Bot, CardId, ChatId, CurlApi, Done, Incoming, Out, RemoteError, Sent, TopicId, TopicState,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A gap between good polls longer than this (seconds) means the Mac was away.
const GAP: u64 = 120;
const BACKOFF_MAX: Duration = Duration::from_secs(60);
/// How often a sleeping poller looks at its stop flag.
const STOP_CHECK: Duration = Duration::from_millis(250);

/// What the threads tell the UI thread.
#[derive(Debug)]
pub(super) enum Event {
    Polled {
        incoming: Vec<Incoming>,
        gap: bool,
        clock_offset: Option<i64>,
    },
    TopicMade {
        tab: TabId,
        topic: TopicId,
    },
    PostFailed {
        out: Out,
        why: TopicState,
    },
    Fatal(RemoteError),
}

/// The running threads.
pub(super) struct Link {
    stop: Arc<AtomicBool>,
    out: Sender<(ChatId, Out)>,
    paired: Arc<Mutex<Option<ChatId>>>,
}

impl Link {
    pub(super) fn send(&self, chat: ChatId, outs: Vec<Out>) {
        for out in outs {
            let _ = self.out.send((chat, out));
        }
    }

    /// The group the poller treats as paired (none while pairing).
    pub(super) fn set_paired(&self, chat: Option<ChatId>) {
        *self.paired.lock().unwrap_or_else(|e| e.into_inner()) = chat;
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Starts both threads.
pub(super) fn start(
    bot: Arc<Bot<CurlApi>>,
    paired: Option<ChatId>,
    events: UnboundedSender<Event>,
) -> Link {
    let stop = Arc::new(AtomicBool::new(false));
    let paired = Arc::new(Mutex::new(paired));
    let (out, queue) = channel();
    let (poll_bot, poll_stop, poll_paired, poll_events) =
        (bot.clone(), stop.clone(), paired.clone(), events.clone());
    let _ = std::thread::Builder::new()
        .name("flying-fuxx-poll".into())
        .spawn(move || poll(&poll_bot, &poll_stop, &poll_paired, &poll_events));
    let _ = std::thread::Builder::new()
        .name("flying-fuxx-send".into())
        .spawn(move || send(&bot, &queue, &events));
    Link { stop, out, paired }
}

fn poll(
    bot: &Bot<CurlApi>,
    stop: &AtomicBool,
    paired: &Mutex<Option<ChatId>>,
    events: &UnboundedSender<Event>,
) {
    if let Err(e) = bot.drop_waiting()
        && fatal(&e)
    {
        let _ = events.unbounded_send(Event::Fatal(e));
        return;
    }
    let (mut offset, mut failures, mut last_good) = (0, 0, fuxx_base::clock::now_unix());
    while !stop.load(Ordering::Relaxed) {
        let chat = *paired.lock().unwrap_or_else(|e| e.into_inner());
        match bot.poll(offset, chat) {
            Ok(polled) => {
                let now = fuxx_base::clock::now_unix();
                let gap = is_gap(last_good, now);
                (offset, failures, last_good) = (polled.next, 0, now);
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                let event = Event::Polled {
                    incoming: polled.incoming,
                    gap,
                    clock_offset: polled.clock_offset,
                };
                let _ = events.unbounded_send(event);
            }
            Err(e) if fatal(&e) => {
                let _ = events.unbounded_send(Event::Fatal(e));
                return;
            }
            Err(_) => {
                failures += 1;
                sleep_unless_stopped(backoff(failures), stop);
            }
        }
    }
}

fn send(bot: &Bot<CurlApi>, queue: &Receiver<(ChatId, Out)>, events: &UnboundedSender<Event>) {
    let mut sent: HashMap<CardId, Sent> = HashMap::new();
    while let Ok(first) = queue.recv() {
        let mut batch = vec![first];
        batch.extend(queue.try_iter());
        for (chat, out) in coalesce(batch) {
            if let Some(event) = run_one(bot, chat, out, &mut sent) {
                let _ = events.unbounded_send(event);
            }
        }
    }
}

/// Runs `out` (waiting out "slow down"), and what the UI thread should hear of it.
fn run_one(
    bot: &Bot<CurlApi>,
    chat: ChatId,
    out: Out,
    sent: &mut HashMap<CardId, Sent>,
) -> Option<Event> {
    loop {
        return match bot.run(chat, &out, |card| sent.get(&card).copied()) {
            Ok(Done::TopicMade(topic)) => match &out {
                Out::MakeTopic { tab, .. } => Some(Event::TopicMade { tab: *tab, topic }),
                _ => None,
            },
            Ok(Done::Posted(Some(card), message)) => {
                sent.insert(card, message);
                None
            }
            Ok(_) => None,
            Err(RemoteError::TooFast { wait }) => {
                std::thread::sleep(Duration::from_secs(u64::from(wait)));
                continue;
            }
            Err(RemoteError::TopicClosed) => Some(Event::PostFailed {
                out,
                why: TopicState::Closed,
            }),
            Err(RemoteError::TopicGone) => Some(Event::PostFailed {
                out,
                why: TopicState::Gone,
            }),
            Err(e) if fatal(&e) => Some(Event::Fatal(e)),
            Err(e) => {
                eprintln!("[fuxx] flying fuxx: {e}");
                None
            }
        };
    }
}

/// Runs `outs` now, each topic's on a thread of its own, giving up at `deadline`: the topics whose close didn't
/// go. For quitting, when the sender won't get to them.
pub(super) fn run_before(
    bot: &Arc<Bot<CurlApi>>,
    chat: ChatId,
    outs: Vec<Out>,
    deadline: Instant,
) -> Vec<TopicId> {
    let mut per_topic: Vec<Vec<Out>> = vec![Vec::new()];
    for out in outs {
        let closes = matches!(out, Out::CloseTopic { .. });
        if let Some(open) = per_topic.last_mut() {
            open.push(out);
        }
        if closes {
            per_topic.push(Vec::new());
        }
    }
    let mut closing: Vec<TopicId> = per_topic
        .iter()
        .filter_map(|outs| match outs.last() {
            Some(Out::CloseTopic { topic }) => Some(*topic),
            _ => None,
        })
        .collect();
    let (done, finished) = channel();
    for outs in per_topic.into_iter().filter(|o| !o.is_empty()) {
        let (bot, done) = (bot.clone(), done.clone());
        std::thread::spawn(move || {
            for out in &outs {
                let _ = bot.run(chat, out, |_| None);
            }
            if let Some(Out::CloseTopic { topic }) = outs.last() {
                let _ = done.send(*topic);
            }
        });
    }
    drop(done);
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match finished.recv_timeout(left) {
            Ok(topic) => closing.retain(|t| *t != topic),
            Err(_) => break,
        }
    }
    closing
}

/// A failure retrying won't fix: the token, the group or the bot's place in it changed, or another program polls.
pub(super) fn fatal(e: &RemoteError) -> bool {
    matches!(
        e,
        RemoteError::TokenRevoked
            | RemoteError::Kicked
            | RemoteError::Moved(_)
            | RemoteError::Conflict
    )
}

/// The wait after `failures` failures in a row: 1 s, doubling, at most 60 s.
pub(super) fn backoff(failures: u32) -> Duration {
    let secs = 1u64 << failures.saturating_sub(1).min(6);
    Duration::from_secs(secs).min(BACKOFF_MAX)
}

/// Whether more than `GAP` seconds passed between two good polls.
pub(super) fn is_gap(last_good: u64, now: u64) -> bool {
    now.saturating_sub(last_good) > GAP
}

/// A queued batch with each topic's renames but the last dropped.
pub(super) fn coalesce(batch: Vec<(ChatId, Out)>) -> Vec<(ChatId, Out)> {
    let last_rename: HashMap<TopicId, usize> = batch
        .iter()
        .enumerate()
        .filter_map(|(i, (_, out))| match out {
            Out::RenameTopic { topic, .. } => Some((*topic, i)),
            _ => None,
        })
        .collect();
    batch
        .into_iter()
        .enumerate()
        .filter(|(i, (_, out))| match out {
            Out::RenameTopic { topic, .. } => last_rename.get(topic) == Some(i),
            _ => true,
        })
        .map(|(_, item)| item)
        .collect()
}

fn sleep_unless_stopped(wait: Duration, stop: &AtomicBool) {
    let until = Instant::now() + wait;
    while Instant::now() < until && !stop.load(Ordering::Relaxed) {
        std::thread::sleep(STOP_CHECK.min(until.saturating_duration_since(Instant::now())));
    }
}
