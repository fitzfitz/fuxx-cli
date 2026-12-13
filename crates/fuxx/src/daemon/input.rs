//! Keystrokes for the service's sessions (Arch 2b split): each session's input queue, its
//! backlog cap, and delivering it to the session.

use super::*;

/// A connection's input threads, by session id.
pub(super) type Inputs = Mutex<HashMap<u64, Arc<InputQueue>>>;

/// What `InputQueue::pop` found.
pub(super) enum Popped {
    Input(bool, Vec<u8>),
    /// Nothing within the timeout.
    Idle,
    /// Closed and empty.
    Closed,
}

/// One connection's input for one session (`Input` and `Write`, in order), byte-bounded.
#[derive(Default)]
pub(super) struct InputQueue {
    inner: Mutex<InputQueued>,
    ready: Condvar,
}

#[derive(Default)]
pub(super) struct InputQueued {
    /// `(typing, bytes)`: `Input` is typing, `Write` isn't.
    items: VecDeque<(bool, Vec<u8>)>,
    bytes: usize,
    /// The connection is gone: deliver what is queued without waiting, then stop.
    closed: bool,
}

impl InputQueue {
    /// Queue input, waiting while the queue holds `SESSION_INPUT_QUEUE` bytes (one item always
    /// fits). Only the connection's reader calls it.
    pub(super) fn push(&self, typing: bool, bytes: Vec<u8>) {
        let mut q = lock(&self.inner);
        while !q.items.is_empty() && q.bytes + bytes.len() > SESSION_INPUT_QUEUE && !q.closed {
            q = self.ready.wait(q).unwrap_or_else(PoisonError::into_inner);
        }
        q.bytes += bytes.len();
        q.items.push_back((typing, bytes));
        self.ready.notify_all();
    }

    /// The next input, waiting up to `timeout` for one.
    fn pop(&self, timeout: Duration) -> Popped {
        let deadline = Instant::now() + timeout;
        let mut q = lock(&self.inner);
        loop {
            if let Some((typing, bytes)) = q.items.pop_front() {
                q.bytes -= bytes.len();
                self.ready.notify_all();
                return Popped::Input(typing, bytes);
            }
            if q.closed {
                return Popped::Closed;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Popped::Idle;
            }
            q = self
                .ready
                .wait_timeout(q, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        lock(&self.inner).items.is_empty()
    }

    pub(super) fn close(&self) {
        lock(&self.inner).closed = true;
        self.ready.notify_all();
    }

    pub(super) fn closed(&self) -> bool {
        lock(&self.inner).closed
    }
}

/// Hand a connection's input to one session (`id`) in order. Backpressure is per session:
/// while the session holds more than `INPUT_BACKLOG_MAX` unwritten bytes, wait (this queue then
/// fills, and only then the connection's reader). The wait ends early if the session ends, the
/// daemon exits or the connection closes. Nothing is dropped while the session lives.
///
/// Returns once the session has ended (checked every `INPUT_IDLE_CHECK` while idle) or the
/// queue is closed and empty, taking its entry out of `inputs`: threads never pile up on a
/// long-lived connection.
pub(super) fn deliver_input(
    queue: &Arc<InputQueue>,
    session: &Weak<DaemonSession>,
    shared: &Shared,
    inputs: &Inputs,
    id: u64,
) {
    let live = || session.upgrade().filter(|s| s.info().alive);
    loop {
        let (typing, bytes) = match queue.pop(INPUT_IDLE_CHECK) {
            Popped::Input(typing, bytes) => (typing, bytes),
            Popped::Closed => break,
            Popped::Idle if live().is_some() => continue,
            Popped::Idle => break,
        };
        let Some(session) = live() else {
            break; // ended: nothing can take it
        };
        while session.input_backlog() > INPUT_BACKLOG_MAX
            && !shared.closing()
            && !queue.closed()
            && session.info().alive
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        deliver_now(&session, typing, &bytes);
    }
    // A push racing this sees the queue closed and starts over (`queue_input`).
    queue.close();
    let mut inputs = lock(inputs);
    if inputs.get(&id).is_some_and(|q| Arc::ptr_eq(q, queue)) {
        inputs.remove(&id);
    }
}

/// Input straight to the session: `Input` counts as typing, `Write` doesn't.
pub(super) fn deliver_now(session: &DaemonSession, typing: bool, bytes: &[u8]) {
    if typing {
        session.input(bytes);
    } else {
        session.write(bytes);
    }
}
