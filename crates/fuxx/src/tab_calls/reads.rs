//! `read_tab` on a tab whose chat isn't in yet (chore, 2026-12-30): a resting one starts, and the answer comes with the
//! chat. Must not: wait without a limit.

use std::time::Duration;

use fuxx_calls::transcript::{self, Much};
use fuxx_wire::scripting::{ApiError, reply};
use fuxx_workspace::model::TabId;
use gpui::{Context, Task};
use serde_json::{Value, json};

use crate::api_server::Conn;
use crate::workspace::Workspace;

/// The longest a chat is waited for.
const LONGEST: Duration = Duration::from_secs(60);

struct Read {
    id: u64,
    tab: TabId,
    much: Much,
    request: Option<u64>,
    conn: Conn,
    _limit: Task<()>,
}

#[derive(Default)]
pub(super) struct Reads {
    waiting: Vec<Read>,
    last: u64,
}

impl Reads {
    /// `tab` closed: its chat won't come.
    pub(super) fn close(&mut self, tab: TabId) {
        for read in self.waiting.extract_if(.., |read| read.tab == tab) {
            answer(&read, Err(ApiError::unavailable("that tab was closed")));
        }
    }

    fn waited_out(&mut self, id: u64) {
        for read in self.waiting.extract_if(.., |read| read.id == id) {
            let why = "that tab is still starting, and its chat isn't in yet; try again later";
            answer(&read, Err(ApiError::unavailable(why)));
        }
    }
}

fn answer(read: &Read, result: Result<Value, ApiError>) {
    read.conn.send_line(&reply(read.request, result));
}

impl Workspace {
    /// `tab`'s chat, `much` of it; none: answered once it is in.
    pub(super) fn read_tab(
        &mut self,
        tab: TabId,
        much: Much,
        request: Option<u64>,
        conn: &Conn,
        cx: &mut Context<Self>,
    ) -> Result<Option<Value>, ApiError> {
        let view = (self.agents.slot(tab))
            .map(|slot| slot.view.clone())
            .ok_or_else(|| ApiError::unavailable("that tab isn't ready yet"))?;
        view.update(cx, |view, cx| view.open(cx));
        if view.read(cx).chat_in() {
            return Ok(Some(self.chat_text(tab, much, cx)));
        }
        let reads = &mut self.calls.reads;
        reads.last += 1;
        let id = reads.last;
        let limit = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LONGEST).await;
            this.update(cx, |this, _| this.calls.reads.waited_out(id))
                .ok();
        });
        reads.waiting.push(Read {
            id,
            tab,
            much,
            request,
            conn: conn.clone(),
            _limit: limit,
        });
        Ok(None)
    }

    /// `tab`'s chat is in.
    pub(super) fn answer_reads(&mut self, tab: TabId, cx: &mut Context<Self>) {
        let due = self.calls.reads.waiting.extract_if(.., |r| r.tab == tab);
        for read in due.collect::<Vec<_>>() {
            answer(&read, Ok(self.chat_text(tab, read.much, cx)));
        }
    }

    fn chat_text(&self, tab: TabId, much: Much, cx: &Context<Self>) -> Value {
        let slot = self.agents.known(tab);
        json!({ "text": transcript::read(slot.view.read(cx).chat_lines(), much) })
    }
}
