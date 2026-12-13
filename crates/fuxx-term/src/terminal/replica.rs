//! A daemon session's replica (Arch 2b split): its snapshot, then its numbered `Output` and
//! `Resized` frames applied in order, a gap or a `Resync` re-attaching.

use super::*;

/// What the replica thread does after a frame.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    Continue,
    /// Out of step with the daemon: ask for a fresh snapshot.
    Reattach,
    /// A snapshot was applied: ask for the status.
    Snapshotted,
    /// The session ended.
    End,
}

/// Feeds a Daemon backend's replica Term from its session's frames, on its own thread.
pub(super) struct Replica {
    pub(super) id: u64,
    pub(super) listener: Listener,
    pub(super) events: UnboundedSender<TermEvent>,
    /// To the pump, for re-attaching.
    pub(super) commands: PumpSender,
    /// Set once the first snapshot is in the Term.
    pub(super) drawn: Arc<AtomicBool>,
    /// The seq the next `Output` or `Resized` must carry; `None` while waiting for a snapshot.
    pub(super) next: Option<u64>,
    pub(super) title: Option<String>,
    pub(super) status: Option<Status>,
    /// From `ExitCode`, for the `Exited` that follows.
    pub(super) exit_code: Option<u32>,
    /// The working-folder reports in the session's output (a snapshot has none), and the last.
    pub(super) reports: CwdReports,
    pub(super) cwd: Arc<CwdCell>,
}

impl Replica {
    pub(super) fn run(
        mut self,
        stream: &SessionStream,
        shared: &FairMutex<Shared>,
        client: &DaemonClient,
    ) {
        while let Ok(frame) = stream.recv() {
            match self.apply(frame, shared) {
                Step::Continue => {}
                // Through the pump, so it stays in order with a `Detach`.
                Step::Reattach => {
                    // Out of step: where typing starts at the prompt is no longer known (so no
                    // rerun) until the next prompt after the new snapshot.
                    let mut guard = shared.lock();
                    guard.tagger = Tagger::new();
                    guard.marks = MarkScanner::new();
                    drop(guard);
                    self.commands.send(Command::Attach);
                }
                // Status frames from before the snapshot (or dropped with an overflowed
                // stream) never arrive: ask. Asked after the snapshot came, so the answer is at
                // least as new as it, and the frames after it apply on top.
                Step::Snapshotted => {
                    self.drawn.store(true, Ordering::Release);
                    self.refresh_status(client);
                }
                Step::End => return,
            }
        }
        // The stream ended without `Exited`: detached (no one is listening any more) or the
        // connection to the daemon is gone. Not an exit: the session may still run there.
        self.emit(TermEvent::DaemonLost);
    }

    fn apply(&mut self, frame: Frame, shared: &FairMutex<Shared>) -> Step {
        match frame {
            Frame::Snapshot(snap) => {
                let dims = wire_dims(snap.dims.cols, snap.dims.rows);
                {
                    // A fresh Term and parser: an old parser could be inside a synchronized
                    // update (DEC 2026) or an escape sequence, and would swallow the snapshot.
                    let mut guard = shared.lock();
                    guard.term = Term::new(term_config(), &dims, self.listener.clone());
                    guard.processor = Processor::new();
                    guard.clears.bump();
                    // The snapshot carries the service's tags; what the shell is doing between
                    // marks is unknown until its next prompt (so no rerun until then). An
                    // unfinished mark at the snapshot's end is finished by the next output.
                    guard.tagger = Tagger::new();
                    guard.marks = MarkScanner::new();
                    let Shared {
                        term,
                        processor,
                        tagger,
                        marks,
                        ..
                    } = &mut *guard;
                    // What ran is not known any more, and a replay never starts a name.
                    let _ = blocks::advance(processor, term, tagger, marks, &snap.vt_bytes);
                }
                self.emit(TermEvent::Command(CommandMark::Unknown));
                self.next = Some(snap.seq + 1);
                self.set_title(snap.title);
                self.emit(TermEvent::Output { notifications: 0 });
                return Step::Snapshotted;
            }
            Frame::Output {
                seq,
                notifications,
                bytes,
                ..
            } => {
                if let Err(step) = self.take_seq(seq) {
                    return step;
                }
                let command_marks;
                {
                    let mut guard = shared.lock();
                    let Shared {
                        term,
                        processor,
                        first_output,
                        clears,
                        tagger,
                        marks,
                    } = &mut *guard;
                    first_output.get_or_insert_with(Instant::now);
                    // The same bytes, split the same way, as the service's Term: tagged alike.
                    command_marks = blocks::advance(processor, term, tagger, marks, &bytes);
                    clears.feed(&bytes);
                }
                for mark in command_marks {
                    self.emit(TermEvent::Command(mark));
                }
                if let Some(dir) = self.reports.feed(&bytes) {
                    self.cwd.store(dir);
                }
                let notifications = usize::try_from(notifications).unwrap_or(usize::MAX);
                self.emit(TermEvent::Output { notifications });
            }
            Frame::Resized(r) => {
                if let Err(step) = self.take_seq(r.seq) {
                    return step;
                }
                // Emptying a live prompt first as the daemon's session did (`blocks::resize`).
                let mut guard = shared.lock();
                let s = &mut *guard;
                crate::blocks::resize(&mut s.term, &mut s.tagger, wire_dims(r.cols, r.rows));
                drop(guard);
                self.emit(TermEvent::Term(Event::Wakeup));
            }
            // Protocol 2: comes right before `Exited`, even while waiting for a snapshot.
            Frame::ExitCode { code, .. } => self.exit_code = code,
            Frame::Exited { .. } => {
                self.emit(TermEvent::Exited {
                    code: self.exit_code,
                });
                return Step::End;
            }
            // Until the snapshot, the rest belongs to the old stream: the snapshot brings the
            // title and `refresh_status` the status.
            _ if self.next.is_none() => {}
            Frame::Resync { .. } => {
                self.next = None;
                return Step::Reattach;
            }
            Frame::Status { status, .. } => {
                if let Some(status) = Status::parse(&status) {
                    self.set_status(status);
                }
            }
            Frame::Title { title, .. } => self.set_title(title),
            // `Bell` (the daemon's status tracker has it), and anything newer.
            _ => {}
        }
        Step::Continue
    }

    /// Accept numbered frame `seq` if it is the next one. Otherwise: while waiting for a
    /// snapshot, drop it; after a gap, re-attach.
    fn take_seq(&mut self, seq: u64) -> Result<(), Step> {
        match self.next {
            Some(next) if next == seq => {
                self.next = Some(next + 1);
                Ok(())
            }
            Some(_) => {
                self.next = None;
                Err(Step::Reattach)
            }
            None => Err(Step::Continue),
        }
    }

    fn refresh_status(&mut self, client: &DaemonClient) {
        match client.list() {
            Ok(sessions) => {
                let status = sessions
                    .iter()
                    .find(|s| s.id == self.id)
                    .and_then(|s| Status::parse(&s.status));
                if let Some(status) = status {
                    self.set_status(status);
                }
            }
            Err(e) => eprintln!("[fuxx] s{}: no status from the daemon: {e}", self.id),
        }
    }

    fn set_status(&mut self, status: Status) {
        if self.status != Some(status) {
            self.status = Some(status);
            self.emit(TermEvent::Status(status));
        }
    }

    fn set_title(&mut self, title: Option<String>) {
        if self.title != title {
            self.title.clone_from(&title);
            self.emit(TermEvent::Term(match title {
                Some(title) => Event::Title(title),
                None => Event::ResetTitle,
            }));
        }
    }

    fn emit(&self, event: TermEvent) {
        let _ = self.events.unbounded_send(event);
    }
}

/// A wire size as cells, at least 1x1.
pub(super) fn wire_dims(cols: u16, rows: u16) -> TermDims {
    TermDims {
        cols: usize::from(cols).max(1),
        rows: usize::from(rows).max(1),
    }
}
