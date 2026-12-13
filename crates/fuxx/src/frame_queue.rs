//! A daemon session's subscribers (Arch 2b split, out of `daemon_session`): each one's bounded
//! queue of frames, its byte budget, and the receiving end its connection drains.

use std::collections::VecDeque;
use std::sync::mpsc::{RecvError, RecvTimeoutError, TryRecvError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use fuxx_wire::daemon::Frame;

/// Frames a subscriber may have queued before it is cut off with `Resync`.
#[allow(dead_code)] // used by the daemon from M10a Task 4
pub const QUEUE_CAPACITY: usize = 1024;
/// Output bytes a subscriber may have queued before it is cut off with `Resync`, whichever
/// cap comes first. Frames carry up to `pty::BATCH_MAX` (64 KiB), so the frame cap alone would
/// allow 64 MiB; this keeps the bound the frame cap gave before, when macOS returned about
/// 1 KiB per PTY read (1024 frames × about 1 KiB ≈ 1 MiB).
pub const QUEUE_BYTES: usize = 1 << 20;

/// The sending half of one client's queue for one session: bounded, and never blocks.
pub struct Subscriber {
    pub(crate) id: u64,
    queue: Arc<Queue>,
}

/// The receiving half: the client sends the attach snapshot first, then these frames in order.
/// It ends (`Disconnected`) once the session lets go: after `detach`, after a `Resync`, or when
/// the session is dropped.
pub struct FrameReceiver {
    queue: Arc<Queue>,
}

pub(crate) struct Queue {
    capacity: usize,
    inner: Mutex<QueueInner>,
    ready: Condvar,
}

#[derive(Default)]
pub(crate) struct QueueInner {
    frames: VecDeque<Frame>,
    /// Output bytes in `frames` (see `QUEUE_BYTES`).
    bytes: usize,
    /// The session let go of this subscriber: nothing more will come.
    closed: bool,
    /// The receiver was dropped: the session should let go.
    receiver_gone: bool,
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, QueueInner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl QueueInner {
    fn pop(&mut self) -> Option<Frame> {
        let frame = self.frames.pop_front()?;
        self.bytes -= output_len(&frame);
        Some(frame)
    }
}

/// The output bytes `frame` carries, which is what `QUEUE_BYTES` counts.
pub(crate) fn output_len(frame: &Frame) -> usize {
    match frame {
        Frame::Output { bytes, .. } => bytes.len(),
        _ => 0,
    }
}

/// A subscriber queue holding at most `capacity` frames and `QUEUE_BYTES` of output, identified
/// by `id` (unique per session; attaching again with the same id replaces the old one).
#[allow(dead_code)] // used by the daemon from M10a Task 4
pub fn subscriber(id: u64, capacity: usize) -> (Subscriber, FrameReceiver) {
    let queue = Arc::new(Queue {
        capacity: capacity.max(1),
        inner: Mutex::default(),
        ready: Condvar::new(),
    });
    (
        Subscriber {
            id,
            queue: queue.clone(),
        },
        FrameReceiver { queue },
    )
}

impl Subscriber {
    #[allow(dead_code)] // used by the daemon from M10a Task 4
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Queue `frame`. False when this subscriber is done: its receiver is gone, or the queue was
    /// full (`QUEUE_CAPACITY` frames or `QUEUE_BYTES` of output, whichever first), in which
    /// case the backlog was dropped and replaced by `Resync{session}` (the client re-attaches
    /// for a fresh snapshot, so memory stays bounded and a flood skips frames).
    pub(crate) fn push(&self, frame: Frame, session: u64) -> bool {
        let mut q = self.queue.lock();
        if q.receiver_gone {
            return false;
        }
        let len = output_len(&frame);
        let keep = q.frames.len() < self.queue.capacity && q.bytes + len <= QUEUE_BYTES;
        if keep {
            q.bytes += len;
            q.frames.push_back(frame);
        } else {
            q.frames.clear();
            q.bytes = 0;
            q.frames.push_back(Frame::Resync { id: session });
        }
        self.queue.ready.notify_all();
        keep
    }
}

impl Drop for Subscriber {
    fn drop(&mut self) {
        self.queue.lock().closed = true;
        self.queue.ready.notify_all();
    }
}

#[allow(dead_code)] // used by the daemon from M10a Task 4
impl FrameReceiver {
    pub fn recv(&self) -> Result<Frame, RecvError> {
        let mut q = self.queue.lock();
        loop {
            if let Some(frame) = q.pop() {
                return Ok(frame);
            }
            if q.closed {
                return Err(RecvError);
            }
            q = self
                .queue
                .ready
                .wait(q)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Result<Frame, RecvTimeoutError> {
        let Some(deadline) = Instant::now().checked_add(timeout) else {
            return self.recv().map_err(|_| RecvTimeoutError::Disconnected);
        };
        let mut q = self.queue.lock();
        loop {
            if let Some(frame) = q.pop() {
                return Ok(frame);
            }
            if q.closed {
                return Err(RecvTimeoutError::Disconnected);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(RecvTimeoutError::Timeout);
            }
            q = self
                .queue
                .ready
                .wait_timeout(q, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    pub fn try_recv(&self) -> Result<Frame, TryRecvError> {
        let mut q = self.queue.lock();
        match q.pop() {
            Some(frame) => Ok(frame),
            None if q.closed => Err(TryRecvError::Disconnected),
            None => Err(TryRecvError::Empty),
        }
    }
}

impl Drop for FrameReceiver {
    fn drop(&mut self) {
        self.queue.lock().receiver_gone = true;
    }
}
