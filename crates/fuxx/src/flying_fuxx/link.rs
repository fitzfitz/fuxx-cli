//! The two threads between fuxx and Telegram. `flying-fuxx-poll` long-polls for updates (dropping what waited first;
//! backing off 1 → 60 s on failures; marking the first batch after a gap of over two minutes, when the Mac slept or
//! was offline) and stops for good on a failure retrying can't fix. `flying-fuxx-send` runs each `Out` in order
//! (renames of one topic queued together collapse to the last; offline and "slow down" are waited out), remembers
//! each card's message for its edits, and reports topics made or not made, posts that hit a closed or deleted topic,
//! and failures. Only a failure in the paired group stops anything: a call to another chat (leaving it, a refusal
//! while pairing) never does. Every event carries its link's generation, so a link that was replaced (Cancel, then
//! Pair) is never heard again. Dropping the `Link` stops the poller; the sender finishes its queue and ends.

use futures::channel::mpsc::UnboundedSender;
use fuxx_base::ids::TabId;
use fuxx_remote::{
    CardId, ChatApp, ChatId, Done, Incoming, Out, Place, RemoteError, Sent, ThreadId, ThreadState,
};
use std::collections::{HashMap, HashSet};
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
    ThreadMade {
        tab: TabId,
        thread: ThreadId,
    },
    /// Its topic couldn't be made (not offline: refused).
    TopicFailed {
        tab: TabId,
    },
    PostFailed {
        out: Out,
        why: ThreadState,
    },
    Fatal(RemoteError),
}

/// Events, each with its link's generation.
pub(super) type Events = UnboundedSender<(u64, Event)>;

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

/// What both threads share.
struct Shared {
    bot: Arc<dyn ChatApp>,
    stop: Arc<AtomicBool>,
    paired: Arc<Mutex<Option<ChatId>>>,
    events: Events,
    generation: u64,
}

impl Shared {
    fn paired(&self) -> Option<ChatId> {
        *self.paired.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Tells the UI thread, unless this link was stopped (a replaced link is never heard).
    fn tell(&self, event: Event) {
        if !self.stopped() {
            let _ = self.events.unbounded_send((self.generation, event));
        }
    }
}

/// Starts both threads, generation `generation`.
pub(super) fn start(
    bot: Arc<dyn ChatApp>,
    paired: Option<ChatId>,
    events: Events,
    generation: u64,
) -> Link {
    let stop = Arc::new(AtomicBool::new(false));
    let paired = Arc::new(Mutex::new(paired));
    let (out, queue) = channel();
    let shared = || Shared {
        bot: bot.clone(),
        stop: stop.clone(),
        paired: paired.clone(),
        events: events.clone(),
        generation,
    };
    let (polling, sending) = (shared(), shared());
    let _ = std::thread::Builder::new()
        .name("flying-fuxx-poll".into())
        .spawn(move || poll(&polling));
    let _ = std::thread::Builder::new()
        .name("flying-fuxx-send".into())
        .spawn(move || send(&sending, &queue));
    Link { stop, out, paired }
}

fn poll(s: &Shared) {
    if let Err(e) = s.bot.drop_waiting()
        && fatal(&e)
    {
        s.tell(Event::Fatal(e));
        return;
    }
    let (mut offset, mut failures, mut last_good) = (0, 0, fuxx_base::clock::now_unix());
    while !s.stopped() {
        match s.bot.poll(offset, s.paired()) {
            // Replaced while this poll ran: what it read goes back for the next link's poll.
            Ok(polled) if s.stopped() => return s.bot.unread(polled.incoming),
            Ok(polled) => {
                let now = fuxx_base::clock::now_unix();
                let gap = is_gap(last_good, now);
                (offset, failures, last_good) = (polled.next, 0, now);
                s.tell(Event::Polled {
                    incoming: polled.incoming,
                    gap,
                    clock_offset: polled.clock_offset,
                });
            }
            Err(e) if fatal(&e) => {
                s.tell(Event::Fatal(e));
                return;
            }
            Err(_) => {
                failures += 1;
                sleep_unless_stopped(backoff(failures), &s.stop);
            }
        }
    }
}

fn send(s: &Shared, queue: &Receiver<(ChatId, Out)>) {
    let mut sent: HashMap<CardId, Sent> = HashMap::new();
    while let Ok(first) = queue.recv() {
        let mut batch = vec![first];
        batch.extend(queue.try_iter());
        for (chat, out) in coalesce(batch) {
            if let Some(event) = run_one(s, chat, out, &mut sent) {
                s.tell(event);
            }
        }
    }
}

/// Runs `out` (waiting out offline and "slow down"), and what the UI thread should hear of it.
fn run_one(s: &Shared, chat: ChatId, out: Out, sent: &mut HashMap<CardId, Sent>) -> Option<Event> {
    let mut tries = 0;
    loop {
        let e = match s.bot.run(chat, &out, &|card| sent.get(&card).copied()) {
            Ok(Done::ThreadMade(thread)) => {
                return match &out {
                    Out::MakeThread { tab, .. } => Some(Event::ThreadMade { tab: *tab, thread }),
                    _ => None,
                };
            }
            Ok(Done::Posted(Some(card), message)) => {
                sent.insert(card, message);
                return None;
            }
            Ok(_) => return None,
            Err(e) if !retries(&out) => {
                eprintln!("[fuxx] flying fuxx: {e}");
                return None;
            }
            Err(e) => e,
        };
        tries += 1;
        // Offline is waited out while the link lives; a stopped link gives up what it couldn't send.
        if let Some(wait) = retry_wait(&e, tries).filter(|_| !s.stopped()) {
            sleep_unless_stopped(wait, &s.stop);
            continue;
        }
        return match e {
            RemoteError::ThreadClosed => Some(Event::PostFailed {
                out,
                why: ThreadState::Closed,
            }),
            RemoteError::ThreadGone => Some(Event::PostFailed {
                out,
                why: ThreadState::Gone,
            }),
            e if fatal_in(&e, chat, s.paired()) => Some(Event::Fatal(e)),
            e => match out {
                Out::MakeThread { tab, .. } => Some(Event::TopicFailed { tab }),
                _ => {
                    eprintln!("[fuxx] flying fuxx: {e}");
                    None
                }
            },
        };
    }
}

/// Runs `outs` now, each topic's on a thread of its own, giving up at `deadline`: the topics whose close didn't
/// go. For quitting, when the sender won't get to them.
pub(super) fn run_before(
    bot: &Arc<dyn ChatApp>,
    chat: ChatId,
    outs: Vec<Out>,
    deadline: Instant,
) -> Vec<ThreadId> {
    let mut per_topic: Vec<Vec<Out>> = vec![Vec::new()];
    for out in outs {
        let closes = matches!(out, Out::CloseThread { .. });
        if let Some(open) = per_topic.last_mut() {
            open.push(out);
        }
        if closes {
            per_topic.push(Vec::new());
        }
    }
    let mut closing: Vec<ThreadId> = per_topic
        .iter()
        .filter_map(|outs| match outs.last() {
            Some(Out::CloseThread { thread }) => Some(*thread),
            _ => None,
        })
        .collect();
    let (done, finished) = channel();
    for outs in per_topic.into_iter().filter(|o| !o.is_empty()) {
        let (bot, done) = (bot.clone(), done.clone());
        std::thread::spawn(move || {
            for out in &outs {
                let _ = bot.run(chat, out, &|_| None);
            }
            if let Some(Out::CloseThread { thread }) = outs.last() {
                let _ = done.send(*thread);
            }
        });
    }
    drop(done);
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match finished.recv_timeout(left) {
            Ok(thread) => closing.retain(|t| *t != thread),
            Err(_) => break,
        }
    }
    closing
}

/// A failure retrying won't fix: the token, the group (Discord: the channel) or the bot's place in it changed, a
/// Discord intent or permission is off, or another program polls.
pub(super) fn fatal(e: &RemoteError) -> bool {
    matches!(
        e,
        RemoteError::TokenRevoked
            | RemoteError::Kicked
            | RemoteError::Moved(_)
            | RemoteError::Conflict
            | RemoteError::IntentsOff
            | RemoteError::ChannelGone
            | RemoteError::MissingPermission(_)
            // Discord's Gateway closing with 4010–4013 (a bad shard, intents or API version): retrying won't help.
            | RemoteError::Api { code: 4010..=4013, .. }
    )
}

/// Whether a call to `chat` failing with `e` stops remote: only in the paired group (a call to another chat — leaving
/// it, a refusal while pairing — never does), and also when the bot lost its admin rights there.
pub(super) fn fatal_in(e: &RemoteError, chat: ChatId, paired: Option<ChatId>) -> bool {
    paired == Some(chat) && (fatal(e) || matches!(e, RemoteError::NotAdmin))
}

/// How long to wait before trying a call again after its `tries`-th failure; `None` when trying again won't help.
pub(super) fn retry_wait(e: &RemoteError, tries: u32) -> Option<Duration> {
    match e {
        RemoteError::Offline => Some(backoff(tries)),
        RemoteError::TooFast { wait } => Some(Duration::from_secs(u64::from(*wait))),
        _ => None,
    }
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

/// A queued batch with each topic's renames but the last dropped, and a typing sign dropped when its topic gets a
/// post in the same batch (the post ends the sign anyway).
pub(super) fn coalesce(batch: Vec<(ChatId, Out)>) -> Vec<(ChatId, Out)> {
    let posted: HashSet<ThreadId> = batch
        .iter()
        .filter_map(|(_, out)| match out {
            Out::Post {
                to: Place::Thread(thread),
                ..
            } => Some(*thread),
            _ => None,
        })
        .collect();
    let last_rename: HashMap<ThreadId, usize> = batch
        .iter()
        .enumerate()
        .filter_map(|(i, (_, out))| match out {
            Out::RenameThread { thread, .. } => Some((*thread, i)),
            _ => None,
        })
        .collect();
    // Signs that queued while the sender waited (offline, "slow down"): one per topic, the last.
    let last_typing: HashMap<ThreadId, usize> = batch
        .iter()
        .enumerate()
        .filter_map(|(i, (_, out))| match out {
            Out::Typing { thread } => Some((*thread, i)),
            _ => None,
        })
        .collect();
    batch
        .into_iter()
        .enumerate()
        .filter(|(i, (_, out))| match out {
            Out::RenameThread { thread, .. } => last_rename.get(thread) == Some(i),
            Out::Typing { thread } => {
                !posted.contains(thread) && last_typing.get(thread) == Some(i)
            }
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

/// Whether a failed `out` is tried again (offline, "slow down"); a typing sign never is.
pub(super) fn retries(out: &Out) -> bool {
    !matches!(out, Out::Typing { .. })
}

#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
