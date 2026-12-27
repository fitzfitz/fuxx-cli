//! The agent tab's rows (moved out of `agent_tab.rs` for M11ar, Task 0; no change): an item's
//! row, its body by kind, tool rows, diffs, the permission card and your message's text.

use super::*;

impl AgentTab {
    /// Row `k` of the shown view's list (M11ar: each view has its own rows: `agent_chat::rows_of`).
    pub(super) fn item_row(&self, k: usize, look: &Rc<Look>) -> AnyElement {
        self.chat_row(k, look, false)
    }

    /// Row `k`, in the chat or (`boxed`) inside its opened turn's box: there only its body on
    /// the turn's rail (the box's row in the chat has the column).
    pub(super) fn chat_row(&self, k: usize, look: &Rc<Look>, boxed: bool) -> AnyElement {
        use crate::agent_chat::{agent_side, avatar_top, chat, gap_before_at, shows_avatar_at};
        let items = self.conversation.items();
        let pane = self.pane();
        // A lane's view: its task first ("from Main"), how it ended last (M11ar).
        if pane.head && k == 0 {
            return self.lane_head_row(look);
        }
        let k = k - pane.head as usize;
        let order = pane.cache.order();
        let Some(&ix) = order.get(k) else {
            return self.lane_end_row(look);
        };
        let item = &items[ix];
        let c = &look.c;
        // A call inside a busy step is drawn by the step's first row (the agent activity chore).
        let cached = pane.rows.get(k + pane.head as usize);
        let role = cached.and_then(|r| r.role.as_ref());
        // Chore 56: inside an opened turn every call is its own plain row (no step card).
        let open_turn = self.in_open_turn(k);
        if role == Some(&crate::agent_steps::Role::Inside) && !open_turn {
            return self.card_alone(k, look);
        }
        // Chore 52: a turn folds to one line on its first row; the rows it hides build nothing
        // (folded, all but the answer it keeps; opened, all: its box draws them).
        let turn = self.turn_fold(k);
        if turn
            .as_ref()
            .is_some_and(|t| t.turn.head != k && if t.opened { !boxed } else { t.turn.hides(k) })
        {
            return div().into_any_element();
        }
        // Chore 49: a done run of tool rows folds to one line (its first row draws it; the
        // rest build nothing); opened, its first row carries a header that folds it. Not inside
        // an opened turn: its calls show as they are.
        let fold = if turn.is_some() {
            None
        } else {
            self.run_fold(k, order, items)
        };
        if fold.as_ref().is_some_and(|f| !f.opened && f.run.start != k) {
            return self.card_alone(k, look);
        }
        // A step's tracks that end the list are its last row.
        let last = k + 1 == order.len()
            || matches!(role, Some(crate::agent_steps::Role::Tracks(calls))
                if calls.last() == order.last());
        // Read from what the conversation keeps (the running calls, the status): no scan.
        let thinking = last && pane.cache.thinking_now(&self.conversation, &self.view);
        // Its text's pieces are keyed by this row (chat selection, chore after M11ar).
        if let Some((select, _)) = &look.draw.select {
            select.begin_row(k);
        }
        // A busy step's first row draws its tracks; a readable tool row its cached words.
        let body = match (cached.and_then(|r| r.tracks.clone()), &fold) {
            (Some(tracks), _) if !open_turn => self.tracks(ix, &tracks, look),
            (None, Some(f)) if f.run.start == k => {
                let line = self.fold_line(
                    ("agent-run-fold", ix),
                    super::tracks::fold_words(&f.counts, f.failed, None, c),
                    f.opened,
                    f.lead.clone(),
                    look,
                );
                if f.opened {
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(self.marked("run-head", line))
                        .child(self.item_body(
                            k,
                            ix,
                            item,
                            cached.and_then(|r| r.words.clone()),
                            look,
                        ))
                        .into_any_element()
                } else {
                    self.marked("run-folded", line).into_any_element()
                }
            }
            _ => self.item_body(k, ix, item, cached.and_then(|r| r.words.clone()), look),
        };
        // The turn's line on its first row: alone while folded, over the row opened. Chore 56:
        // an opened turn's rows hang off a rail, their gap inside it so the line runs on (a
        // message a little apart, the calls close).
        let rail_gap = if matches!(item, Item::Tool { .. }) {
            2.
        } else {
            8.
        };
        let body = match &turn {
            Some(t) if t.turn.head == k && boxed => self.turn_rail(body, 4., look),
            Some(t) if t.turn.head == k => {
                let line = self.turn_line(t, ix, look);
                if t.opened {
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .child(self.marked("turn-head", line))
                        .child(self.turn_box(t, look))
                        .into_any_element()
                } else {
                    self.marked("turn-folded", line).into_any_element()
                }
            }
            _ if open_turn => self.turn_rail(body, rail_gap, look),
            _ => body,
        };
        if boxed {
            return body;
        }
        let text_column = chat::AVATAR + chat::AVATAR_GAP;
        let column = div().w_full().max_w(px(chat::COLUMN_MAX));
        let column = if agent_side(item) {
            let gutter = div()
                .flex_none()
                .w(px(chat::AVATAR))
                .when(shows_avatar_at(items, order, k), |d| {
                    d.pt(px(avatar_top(item))).child(self.avatar(look))
                });
            column
                .flex()
                .flex_row()
                .gap(px(chat::AVATAR_GAP))
                .child(self.marked("column", gutter))
                .child(div().flex_1().min_w(px(0.)).child(body))
        } else if matches!(item, Item::Notice(_) | Item::Error(_)) {
            column.pl(px(text_column)).child(body)
        } else {
            column.child(body)
        };
        // "Cultivating…" under the last row while the turn works and nothing else moves (spec
        // B-B): after your message with the avatar, else in the text column; fading in late,
        // so short gaps never flash it.
        let thinking = thinking.then(|| {
            let after_you = matches!(item, Item::You { .. });
            let gap = match item {
                Item::You { .. } => chat::GAP_TURN,
                Item::Tool { .. } => chat::GAP_TEXT_TOOL,
                _ => chat::GAP_ITEM,
            };
            let slot = div()
                .flex_none()
                .w(px(chat::AVATAR))
                .flex()
                .justify_center()
                .when(after_you, |d| d.child(self.avatar(look)));
            div()
                .w_full()
                .max_w(px(chat::COLUMN_MAX))
                .pt(px(gap))
                .h(px(gap + chat::THINKING_H))
                .flex()
                .items_center()
                .gap(px(chat::AVATAR_GAP))
                .child(slot)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(text::META))
                        .text_color(hsla(c.dim))
                        .child(self.thinking_mark.clone())
                        .child(crate::agent_chat::THINKING_WORD),
                )
                .with_animation(
                    ("agent-thinking", ix),
                    Animation::new(Duration::from_millis(chat::THINKING_FADE_MS)),
                    |d, t| d.opacity(crate::agent_chat::thinking_opacity(t)),
                )
        });
        div()
            // Your message's hover actions show over its whole row (batch 3, chore 2).
            .when(matches!(item, Item::You { .. }), |d| {
                d.group(rewind::YOU_ROW)
            })
            .w_full()
            .px(px(AREA_X))
            .pt(px(
                if open_turn && turn.as_ref().is_some_and(|t| t.turn.head != k) {
                    0.
                } else {
                    gap_before_at(items, order, k)
                },
            ))
            .when(last, |d| d.pb(px(chat::LAST_BOTTOM)))
            // The column centred in the tab (the box under it too: `box_area`).
            .flex()
            .flex_col()
            .text_size(px(chat::BODY))
            .line_height(relative(chat::BODY_LINE))
            .child(centred(column))
            .children(self.card_at(k, look).map(centred))
            .children(thinking.map(centred))
            .into_any_element()
    }

    /// The agent's avatar (spec B-A): its logo bare, else its letters on its colour.
    pub(super) fn avatar(&self, look: &Look) -> AnyElement {
        use crate::agent_chat::chat;
        match look.logo_image.clone() {
            Some(logo) => div()
                .flex_none()
                .size(px(chat::AVATAR))
                .flex()
                .items_center()
                .justify_center()
                .child(gpui::img(logo).size(px(chat::LOGO)))
                .into_any_element(),
            None => div()
                .flex_none()
                .size(px(chat::AVATAR))
                .rounded(px(6.))
                .bg(hsla(Rgb {
                    r: (look.badge_rgb >> 16) as u8,
                    g: (look.badge_rgb >> 8) as u8,
                    b: look.badge_rgb as u8,
                }))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(text::META))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(gpui::white())
                .child(look.badge.clone())
                .into_any_element(),
        }
    }

    /// An item's own look in its row `k` of the shown view (`words`: a readable tool row's,
    /// cached on the row).
    pub(super) fn item_body(
        &self,
        k: usize,
        ix: usize,
        item: &Item,
        words: Option<Rc<crate::agent_step_words::RowWords>>,
        look: &Look,
    ) -> AnyElement {
        use crate::agent_chat::chat;
        let c = &look.c;
        match item {
            // Your message (spec B-B): a bubble in the colours of the box you typed it in, its
            // tail at the bottom right; attachments as chips under the text.
            Item::You {
                text,
                attachments,
                to,
                taken,
                ..
            } => {
                // A message for a subagent (the lanes chore): in Main a chip names it; in its
                // lane a caption says where it is, quieter while Main hasn't read it.
                let in_lane = self.view != fuxx_agent::agent_lanes::View::Main;
                // Another tab's call (M11bf): a chip names it, over its message.
                let from = fuxx_calls::words::marked(text)
                    .map(|(from, _)| super::pending::from_chip(from, c));
                let text = super::called::said_in(text);
                let relay_chip = to
                    .as_ref()
                    .filter(|_| !in_lane)
                    .map(|r| self.relay_chip(ix, r, look));
                let held = in_lane
                    && to.as_ref().is_some_and(|r| {
                        r.state == fuxx_agent::agent_conversation::RelayState::Sent
                    })
                    && !taken;
                let fill = if held { c.queued_fill } else { c.you_fill };
                let row = div().w_full().flex().justify_end().child(
                    div().w(relative(0.78)).flex().justify_end().child(
                        div()
                            .relative()
                            .flex()
                            .max_w(px(520.))
                            // Free to shrink below its text's one-line width, so the text wraps
                            // in a narrow pane (the 2026-11-25 chores: "user's chat not as
                            // responsive"; it ran off the column's left edge).
                            .min_w(px(0.))
                            .child(
                                self.flashed_you(
                                    self.marked("you-bubble", div())
                                        .max_w(px(520.))
                                        .min_w(px(0.))
                                        .px(px(14.))
                                        .py(px(9.))
                                        .rounded(px(chat::R_BUBBLE))
                                        .rounded_br(px(chat::R_TAIL))
                                        .bg(hsla(fill))
                                        .border_1()
                                        .border_color(hsla(c.you_edge))
                                        // The rewind pick's message (batch 3, chore 2): a 2 px focus
                                        // ring, its padding a point less so nothing moves.
                                        .when(self.picked(ix), |d| {
                                            d.border_2()
                                                .border_color(hsla(c.focus_ring))
                                                .px(px(13.))
                                                .py(px(8.))
                                        })
                                        .text_color(hsla(c.you_text))
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.))
                                        .children(relay_chip)
                                        .children(from)
                                        .child(self.you_text(ix, text, look))
                                        .when(!attachments.is_empty(), |d| {
                                            d.child(div().flex().flex_wrap().gap(px(6.)).children(
                                                attachments.iter().enumerate().map(|(j, a)| {
                                                    // An image this tab has opens in the viewer.
                                                    let image = self
                                                        .images
                                                        .contains_key(a)
                                                        .then(|| a.clone());
                                                    // A path pill's chip (batch 3, chore 5): the
                                                    // file icon; its file opens, its path is its
                                                    // tooltip.
                                                    let pill = self.sent_pill(a).cloned();
                                                    // Its file's logo (the icons chore, 2026-12-04).
                                                    let mark = super::pills::chip_icon(
                                                        pill.as_ref(),
                                                        12.,
                                                        hsla(c.you_dim),
                                                        &look.files,
                                                    );
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "you-chip-{ix}-{j}"
                                                        )))
                                                        .when_some(image, |d, name| {
                                                            d.cursor_pointer()
                                                                .hover(move |s| {
                                                                    s.text_color(hsla(c.you_text))
                                                                })
                                                                .on_click(on_tab(
                                                                    &look.view,
                                                                    move |this, cx| {
                                                                        this.view_image(&name, cx)
                                                                    },
                                                                ))
                                                        })
                                                        .when_some(pill, |d, pill| {
                                                            let tip: SharedString = pill
                                                                .path
                                                                .display()
                                                                .to_string()
                                                                .into();
                                                            d.cursor_pointer()
                                                                .hover(move |s| {
                                                                    s.text_color(hsla(c.you_text))
                                                                })
                                                                .tooltip(move |_, cx| {
                                                                    cx.new(|_| {
                                                                        fuxx_ui::components::tip::Tip(
                                                                            tip.clone(),
                                                                        )
                                                                    })
                                                                    .into()
                                                                })
                                                                .on_click(on_tab(
                                                                    &look.view,
                                                                    move |this, cx| {
                                                                        this.open_pill(
                                                                            pill.clone(),
                                                                            cx,
                                                                        )
                                                                    },
                                                                ))
                                                        })
                                                        .h(px(22.))
                                                        .px(px(8.))
                                                        .rounded(px(chat::R_CHIP))
                                                        .bg(hsla(c.chip_fill))
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.))
                                                        .text_size(px(text::META))
                                                        .text_color(hsla(c.you_dim))
                                                        .child(mark)
                                                        .child(SharedString::from(
                                                            a.lines()
                                                                .next()
                                                                .unwrap_or("")
                                                                .to_string(),
                                                        ))
                                                }),
                                            ))
                                        }),
                                    ix,
                                    c,
                                ),
                            )
                            .children(self.you_actions(ix, item, look)),
                    ),
                );
                match to.as_ref().filter(|_| in_lane) {
                    Some(r) => div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap(px(4.))
                        .child(self.relay_caption(ix, item, r, look))
                        .child(row)
                        .into_any_element(),
                    None => row.into_any_element(),
                }
            }
            Item::Resumed {
                lane,
                ended,
                said,
                run,
            } => self.resumed_row(lane, ended, said.as_deref(), *run, look),
            Item::Agent { .. } => {
                let blocks = self.blocks_at(k, ix).unwrap_or_default();
                // Chore 52: inside an opened turn its messages head the steps, quieter.
                let narration = self.in_open_turn(k);
                div()
                    .w_full()
                    .max_w(px(chat::COLUMN_MAX - 32.))
                    .text_color(hsla(if narration { c.dim } else { c.text }))
                    .when(narration, |d| d.text_size(px(text::META)))
                    .child(md_preview::column(&blocks, ix, &look.draw))
                    .into_any_element()
            }
            Item::Tool { .. } => self.tool(k, ix, item, words, look),
            // The todo list (spec B-B): a card with its count and a still meter, then the tasks.
            Item::Todo(list) => {
                let done = list.iter().filter(|t| t.state == TodoState::Done).count();
                let meter = crate::agent_top::meter_fill(
                    (done * 100).checked_div(list.len()).unwrap_or(0) as u8,
                    crate::agent_top::METER_W,
                );
                div()
                    .w_full()
                    .px(px(14.))
                    .py(px(10.))
                    .rounded(px(chat::R_CARD))
                    .bg(hsla(c.panel))
                    .border_1()
                    .border_color(hsla(c.panel_border))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(20.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(text::META))
                            .child(icon(Icon::ListChecks, px(12.), hsla(c.panel_dim)))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(hsla(c.panel_text))
                                    .child("Tasks"),
                            )
                            .child(div().flex_1())
                            .child(
                                div()
                                    .font_features(fuxx_ui::components::figures::tabular())
                                    .text_color(hsla(c.panel_dim))
                                    .child(SharedString::from(format!("{done} of {}", list.len()))),
                            )
                            .child(
                                div()
                                    .ml(px(2.))
                                    .relative()
                                    .w(px(crate::agent_top::METER_W))
                                    .h(px(crate::agent_top::METER_H))
                                    .rounded(px(2.))
                                    .bg(hsla(c.todo_track))
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .top_0()
                                            .h_full()
                                            .w(px(meter))
                                            .rounded(px(2.))
                                            .bg(hsla(c.tool_ok)),
                                    ),
                            ),
                    )
                    .child(div().my(px(8.)).h(px(1.)).bg(hsla(c.tool_divider)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .text_size(px(13.))
                            .line_height(relative(1.45))
                            .children(list.iter().map(|t| {
                                let (glyph, ink, words, medium) = match t.state {
                                    TodoState::Done => (Icon::Check, c.tool_ok, c.panel_dim, false),
                                    TodoState::Active => {
                                        (Icon::CircleDot, c.todo_active, c.panel_text, true)
                                    }
                                    TodoState::Pending => {
                                        (Icon::Circle, c.panel_dim, c.panel_text, false)
                                    }
                                };
                                div()
                                    .flex()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .flex_none()
                                            .w(px(14.))
                                            .h(px(13. * 1.45))
                                            .flex()
                                            .items_center()
                                            .child(icon(glyph, px(12.), hsla(ink))),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .text_color(hsla(words))
                                            .when(medium, |d| d.font_weight(FontWeight::MEDIUM))
                                            .child(SharedString::from(t.text.clone())),
                                    )
                            })),
                    )
                    .into_any_element()
            }
            // A plan to approve (the 2026-11-25 chores): its own card.
            Item::Permission {
                id,
                answer,
                plan: Some(plan),
                ..
            } => self.plan_card(k, ix, id, plan, answer.as_ref(), look),
            Item::Permission {
                id,
                tool,
                what,
                detail,
                always,
                about,
                answer,
                by,
                ..
            } => {
                match answer {
                    // Answered (spec B-B): one quiet line, a check or a cross before it.
                    Some(answer) => {
                        let allowed = answer.allows();
                        let withdrawn = *answer == Answer::Withdrawn;
                        // Withdrawn (the agent stopped waiting): the question's "Not answered"
                        // look, a dim circle and why on hover.
                        let (glyph, ink) = if allowed {
                            (Icon::Check, c.tool_ok)
                        } else if withdrawn {
                            (Icon::Circle, c.dim)
                        } else {
                            (Icon::Stop, c.failed)
                        };
                        let tip = format!("{} stopped waiting before you answered.", look.label);
                        // A long command shows its first line with "…" until opened (chore 23:
                        // its other lines spilled over the rows round it).
                        let (first, more) = crate::agent_tab::command_line(what);
                        let open = more && self.command_open.contains(id);
                        let words = format!(
                            "{} \u{b7} {tool} {}",
                            answer_line(answer),
                            if open { what.trim() } else { first.as_str() }
                        );
                        // Block text (not a flex row), so it cuts with "…" closed and wraps open.
                        let text = div().flex_1().min_w(px(0.)).line_height(px(22.));
                        let text = if open { text } else { text.truncate() };
                        let toggle = {
                            let id = id.clone();
                            on_tab(&look.view, move |this, cx| this.toggle_command(&id, ix, cx))
                        };
                        self.marked("permission-answer", div())
                            .id(SharedString::from(format!("permission-answer-{ix}")))
                            .when(withdrawn, |d| {
                                d.tooltip(move |_, cx| {
                                    cx.new(|_| fuxx_ui::components::tip::Tip(tip.clone().into()))
                                        .into()
                                })
                            })
                            .when(more, |d| {
                                d.cursor_pointer()
                                    .hover(move |s| s.text_color(hsla(c.text)))
                                    .on_click(toggle)
                            })
                            .w_full()
                            .min_h(px(22.))
                            .flex()
                            .items_start()
                            .gap(px(6.))
                            .text_size(px(text::META))
                            .text_color(hsla(c.dim))
                            .child(
                                div()
                                    .flex_none()
                                    .h(px(22.))
                                    .flex()
                                    .items_center()
                                    .child(icon(glyph, px(12.), hsla(ink))),
                            )
                            .child(
                                self.marked(
                                    "permission-answer-text",
                                    text.child(
                                        self.marked("permission-answer-words", div())
                                            .child(SharedString::from(words)),
                                    ),
                                ),
                            )
                            .into_any_element()
                    }
                    // An older ask goes first (the design review): this one waits, quiet and
                    // not interactive, until it is the oldest.
                    None if self.conversation.oldest_ask() != Some(ix) => {
                        let label = match by.as_deref().and_then(|b| self.conversation.lane(b)) {
                            Some(lane) => lane.label.clone(),
                            None => look.label.to_string(),
                        };
                        let line = if what.trim().is_empty() {
                            format!("Next \u{b7} {label} wants to run {tool}")
                        } else {
                            let (first, _) = crate::agent_tab::command_line(what);
                            format!("Next \u{b7} {label} wants to run {tool}: {first}")
                        };
                        self.queued_line(ix, line, look)
                    }
                    None => self.permission_card(
                        permission_card::Ask {
                            ix,
                            id,
                            tool,
                            what,
                            detail,
                            about: about.as_deref(),
                            always: always.as_deref(),
                            by: by.as_deref(),
                        },
                        look,
                    ),
                }
            }
            // The agent's question (batch 3, chore 8): its card while open, else its summary.
            Item::Question {
                id,
                questions,
                reply,
                ..
            } => self.question_row(ix, id, questions, reply.as_ref(), look),
            // A fork's first row (batch 3, chore 2).
            Item::Notice(t) if self.fork_row(ix, t, look).is_some() => self
                .fork_row(ix, t, look)
                .unwrap_or_else(|| div().into_any_element()),
            // A notice (spec B-B): an info mark and the words, quiet, on the text's column.
            Item::Notice(t) => self
                .marked("notice", div())
                .w_full()
                .flex()
                .gap(px(6.))
                .text_size(px(text::META))
                .text_color(hsla(c.dim))
                .child(
                    div()
                        .flex_none()
                        .h(px(text::META * 1.5))
                        .flex()
                        .items_center()
                        .child(icon(Icon::Info, px(12.), hsla(c.dim))),
                )
                .child(match self.notice_action(ix, t, look) {
                    // "Stopped · Rewind to edit your message", "Rewound · Undo" (batch 3, chore 2).
                    Some(action) => div()
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(4.))
                        .child(SharedString::from(t.clone()))
                        .child(action),
                    None => div()
                        .flex_1()
                        .min_w(px(0.))
                        .child(SharedString::from(t.clone())),
                })
                // The compaction line breathes while it runs (the compaction chore); no other notice animates.
                .map(|row| match t == fuxx_agent::agent_compaction::COMPACTING {
                    true => row
                        .with_animation(
                            ("agent-compacting", ix),
                            Animation::new(Duration::from_millis(
                                fuxx_agent::agent_compaction::PULSE_MS,
                            ))
                            .repeat(),
                            |d, p| d.opacity(fuxx_agent::agent_compaction::pulse_opacity(p)),
                        )
                        .into_any_element(),
                    false => row.into_any_element(),
                }),
            Item::Error(t) => {
                let classic = self.provider.is_some() && self.conversation_id().is_some();
                let closable = self.provider.is_none();
                let log_in = self.login_needed(t);
                // An error (spec B-B): a card washed with the failure's colour, its octagon,
                // the message in the body's colour (readable), its buttons under it.
                self.marked("error", div())
                    .w_full()
                    .px(px(14.))
                    .py(px(12.))
                    .rounded(px(chat::R_CARD))
                    .bg(hsla(c.error_fill))
                    .border_1()
                    .border_color(hsla(c.error_edge))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_none()
                                    .h(px(chat::BODY * chat::BODY_LINE))
                                    .flex()
                                    .items_center()
                                    .child(icon(Icon::Octagon, px(14.), hsla(c.error_mark))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_color(hsla(c.error_text))
                                    .child(SharedString::from(t.clone())),
                            ),
                    )
                    .when(classic || closable || log_in, |d| {
                        d.child(
                            div()
                                .flex()
                                .gap(px(6.))
                                .text_size(px(text::META + 0.5))
                                // M11aw: the sign-in in a terminal tab; the message goes once it worked.
                                .when(log_in, |d| {
                                    d.child(
                                        button(("agent-log-in", ix), "Log in", true, c).on_click(
                                            on_tab(&look.view, |this, cx| this.log_in(cx)),
                                        ),
                                    )
                                })
                                .when(classic, |d| {
                                    d.child(
                                        button(
                                            ("agent-classic", ix),
                                            "Open in classic view",
                                            false,
                                            c,
                                        )
                                        .on_click(on_tab(&look.view, |this, cx| {
                                            this.open_classic(cx)
                                        })),
                                    )
                                })
                                .when(closable, |d| {
                                    d.child(
                                        button(("agent-close", ix), "Close", false, c).on_click(
                                            on_tab(&look.view, |_, cx| {
                                                cx.emit(AgentTabEvent::Close)
                                            }),
                                        ),
                                    )
                                }),
                        )
                    })
                    .into_any_element()
            }
        }
    }

    /// A tool call's row (spec B-B): its status (an arc while it runs, a dot once done), name,
    /// target and result, and a chevron when it has more to show; a run of tool rows draws as one
    /// group (`tool_shell`). A click opens its detail in the modal (spec A). A subagent's call
    /// is its lane's row (`lane_row`).
    fn tool(
        &self,
        k: usize,
        ix: usize,
        item: &Item,
        words: Option<Rc<crate::agent_step_words::RowWords>>,
        look: &Look,
    ) -> AnyElement {
        use crate::agent_chat::chat;
        let Item::Tool {
            id, running, ok, ..
        } = item
        else {
            return div().into_any_element();
        };
        if let Some(lane) = self.conversation.lane(id) {
            return self.lane_row(k, ix, lane, look);
        }
        let c = &look.c;
        let items = self.conversation.items();
        let steps = self.conversation.kids(id);
        // Main's SendMessage that delivered a relay (the lanes chore): "Passed on to Explore",
        // opening the lane; its green dot says it went (the lanes review: no ✓ in the name's
        // ink, no raw "Sent." on the right).
        let passed = self
            .conversation
            .passed_on(id)
            .and_then(|l| self.conversation.lane(l))
            .map(|l| (l.id.clone(), format!("Passed on to {}", l.label)));
        let openable = crate::agent_tool_modal::openable(items, ix);
        // The row's words (the agent activity chore, approach A): what it did in plain words,
        // the command as a dim trace, and its outcome chips; a "Passed on" row as before.
        let activity = fuxx_agent::agent_activity::of(item).unwrap_or_default();
        let words = match (&passed, words) {
            (Some((_, said)), _) => Rc::new(crate::agent_step_words::RowWords {
                title: said.clone(),
                trace: None,
                chips: Vec::new(),
            }),
            (None, Some(words)) => words,
            (None, None) => Rc::new(crate::agent_step_words::row_words(item)),
        };
        // A Bash that started a background shell still running (chore 16): it reads "running in
        // the background · 4:12", under the Working arc, until the shell ends.
        let shell = self.conversation.shells().running_for_call(id);
        let right: (String, Rgb) = if let Some(shell) = shell {
            (
                fuxx_agent::agent_shells::row_words(shell.elapsed(look.now)),
                c.panel_dim,
            )
        } else if *running {
            let since = self.tool_times.get(id).map_or(Duration::ZERO, |(t, _)| {
                look.now.saturating_duration_since(*t)
            });
            (fuxx_agent::agent_lanes::clock(since), c.panel_dim)
        } else if activity.real_failure() {
            (words.chips.join(" · "), c.failed_panel)
        } else {
            (words.chips.join(" · "), c.panel_dim)
        };
        // Its status: running, the Working arc; a real failure, a red dot; a failure the agent
        // announced, a red ring; ok, a dot; else (stopped, denied) a ring.
        let dot = |fill: Rgb| {
            div()
                .size(px(chat::TOOL_DOT))
                .rounded_full()
                .bg(hsla(fill))
                .into_any_element()
        };
        let ring = |edge: Rgb| {
            div()
                .size(px(chat::TOOL_DOT))
                .rounded_full()
                .border_1()
                .border_color(hsla(edge))
                .into_any_element()
        };
        use crate::agent_step_words::{RowMark, row_mark};
        let status: AnyElement = match row_mark(*running || shell.is_some(), *ok, &activity) {
            RowMark::Running => match self.tool_marks.get(id) {
                Some(mark) => mark.clone().into_any_element(),
                None => dot(c.todo_active),
            },
            RowMark::Failed => dot(c.failed_panel),
            RowMark::Planned => ring(c.failed_panel),
            RowMark::Unknown => ring(c.panel_dim),
            RowMark::Ok => dot(c.tool_ok),
        };
        let tool = self
            .tool_shell(
                k,
                ix,
                c.panel,
                (openable || passed.is_some()).then_some(c.row_hover),
                look,
            )
            .child(self.marked("tool-mark", status_slot(status)))
            .child(
                self.marked(
                    "tool-title",
                    // Chore 48: it shrinks (with the words on the right) so the chevron stays in.
                    div()
                        .flex_shrink(1.0)
                        .min_w(px(0.))
                        .max_w(relative(0.6))
                        .truncate()
                        .text_color(hsla(c.tool_name))
                        .font_weight(FontWeight::MEDIUM)
                        .child(SharedString::from(words.title.clone())),
                ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .font_family(look.mono.clone())
                    .text_color(hsla(c.panel_dim))
                    .when_some(words.trace.clone(), |d, trace| {
                        d.child(SharedString::from(trace))
                    }),
            )
            .when(steps > 0, |d| {
                d.child(
                    div()
                        .flex_none()
                        .text_color(hsla(c.panel_dim))
                        .child(SharedString::from(format!("{steps} steps"))),
                )
            })
            .child(right_words(right.0, right.1))
            .child(self.marked(
                "tool-chevron",
                tool_chevron(openable, c.panel_dim, c.panel_text),
            ));
        // A relay's passing on opens the lane.
        if let Some((lane_id, _)) = passed {
            let view = look.view.clone();
            let to = fuxx_agent::agent_lanes::View::Lane(lane_id);
            return tool
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    let to = to.clone();
                    view.update(cx, |this, cx| this.show_view(to, cx)).ok();
                })
                .into_any_element();
        }
        // The whole row opens the tool's detail (spec A §A): a modal, never inline.
        let tool = if openable {
            let view = look.view.clone();
            let id = id.clone();
            tool.on_mouse_down(MouseButton::Left, move |_, _, cx| {
                cx.stop_propagation();
                let id = id.clone();
                view.update(cx, |this, cx| this.open_tool(id, cx)).ok();
            })
        } else {
            tool
        };
        self.marked("tool-row", tool).into_any_element()
    }

    /// A tool group's row shell (spec B-B), shared by a tool's row and a subagent's: `fill`,
    /// the group's edges and corners by where row `ix` sits in its run (`group_shape_at`), the
    /// line under it from the name's column (none under a group's last), and `hover` (with a
    /// pointing hand) when it can be clicked. Its contents are the caller's.
    pub(super) fn tool_shell(
        &self,
        k: usize,
        ix: usize,
        fill: Rgb,
        hover: Option<Rgb>,
        look: &Look,
    ) -> Stateful<gpui::Div> {
        use crate::agent_chat::{Shape, chat, group_shape};
        let c = &look.c;
        let items = self.conversation.items();
        // Its shape in its drawn group, as its row's role says (the agent activity chore: a
        // busy step's tracks are a group of their own); elsewhere (a tool's detail) by the items.
        let pane = self.pane();
        let shape = (pane.cache.order().get(k) == Some(&ix))
            .then(
                || match pane.rows.get(k + pane.head as usize)?.role.as_ref()? {
                    crate::agent_steps::Role::Row(shape) => Some(*shape),
                    _ => None,
                },
            )
            .flatten()
            .or_else(|| group_shape(items, ix, &|_| false))
            .unwrap_or(Shape::Solo);
        let (top, bottom) = match shape {
            Shape::Solo => (true, true),
            Shape::First => (true, false),
            Shape::Middle => (false, false),
            Shape::Last => (false, true),
        };
        // Chore 56: inside an opened turn, a plain row: no card, its hover only.
        if pane.cache.order().get(k) == Some(&ix) && self.in_open_turn(k) {
            return div()
                .id(("agent-tool", ix))
                .group("agent-tool-row")
                .relative()
                .w_full()
                .h(px(PLAIN_ROW))
                .px(px(6.))
                .ml(px(-6.))
                .rounded(px(5.))
                .flex()
                .items_center()
                .gap(px(chat::TOOL_GAP))
                .text_size(px(text::META))
                .when_some(hover, |d, hover| {
                    d.cursor_pointer().hover(move |s| s.bg(hsla(hover)))
                });
        }
        div()
            .id(("agent-tool", ix))
            .group("agent-tool-row")
            .relative()
            .w_full()
            .h(px(chat::TOOL_ROW))
            .px(px(chat::TOOL_PAD_X))
            .flex()
            .items_center()
            .gap(px(chat::TOOL_GAP))
            .bg(hsla(fill))
            .border_color(hsla(c.panel_border))
            .border_l_1()
            .border_r_1()
            .when(top, |d| d.border_t_1().rounded_t(px(chat::R_GROUP)))
            .when(bottom, |d| d.border_b_1().rounded_b(px(chat::R_GROUP)))
            .text_size(px(text::META))
            // The line between a group's rows, from the name's column (spec B-B).
            .when(!bottom, |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left(px(chat::TOOL_DIVIDER_INSET))
                        .right_0()
                        .h(px(1.))
                        .bg(hsla(c.tool_divider)),
                )
            })
            .when_some(hover, |d, hover| {
                d.cursor_pointer().hover(move |s| s.bg(hsla(hover)))
            })
    }

    /// An edit's diff, coloured as the file tab colours its diff rows.
    pub(super) fn diff_block(&self, d: &fuxx_text::diff::rows::Parsed, look: &Look) -> AnyElement {
        let c = &look.c;
        let lines: Vec<&str> = d.text.split('\n').collect();
        div()
            .w_full()
            .py(px(4.))
            .rounded(px(5.))
            .bg(hsla(c.page))
            .font_family(look.mono.clone())
            .text_size(px(BODY - 1.5))
            .flex()
            .flex_col()
            .children(d.rows.iter().zip(lines).map(|(row, line)| {
                let (fill, sign, ink) = match row.kind {
                    RowKind::Added => (Some(look.diff.added_fill), "+", look.diff.added_ink),
                    RowKind::Removed => (Some(look.diff.removed_fill), "−", look.diff.removed_ink),
                    RowKind::Same | RowKind::Gap => (None, " ", c.dim),
                };
                div()
                    .flex()
                    .px(px(8.))
                    .when_some(fill, |d, f| d.bg(hsla(f)))
                    .child(
                        div()
                            .flex_none()
                            .w(px(14.))
                            .text_color(hsla(ink))
                            .child(sign),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_color(hsla(c.text))
                            .child(SharedString::from(line.to_string())),
                    )
            }))
            .into_any_element()
    }

    /// The right button: Stop while the turn runs, "Stopping…" until it ends, then Force stop.
    pub(crate) fn stop_label(&self) -> Option<&'static str> {
        match (self.stopping.is_some(), self.force) {
            (true, true) => Some("Force stop"),
            (true, false) => Some("Stopping…"),
            (false, _) if self.status() == Status::Working => Some("■ Stop  esc"),
            _ => None,
        }
    }

    /// Your message's text, its pasted images' markers drawn as pills (the brackets clear, the
    /// name on the chip fill) that open the image when clicked.
    fn you_text(&self, ix: usize, text: &str, look: &Look) -> AnyElement {
        let c = &look.c;
        let marks = marker_ranges(text, self.images.keys());
        if marks.is_empty() {
            let shown = SharedString::from(text.to_string());
            let styled = gpui::StyledText::new(shown.clone());
            let layout = styled.layout().clone();
            return div()
                .child(selectable(look, shown, layout, styled.into_any_element()))
                .into_any_element();
        }
        // Each marker on the chip fill, its brackets drawn as spaces (the pill's padding; the
        // same length, so the ranges hold).
        let pill = gpui::HighlightStyle {
            color: Some(hsla(c.you_text)),
            background_color: Some(hsla(c.chip_fill)),
            ..Default::default()
        };
        let highlights: Vec<(std::ops::Range<usize>, gpui::HighlightStyle)> =
            marks.iter().map(|(r, _)| (r.clone(), pill)).collect();
        let mut shown = text.to_string();
        for (r, _) in &marks {
            shown.replace_range(r.start..r.start + 1, " ");
            shown.replace_range(r.end - 1..r.end, " ");
        }
        let names: Vec<String> = marks.iter().map(|(_, n)| n.clone()).collect();
        let view = look.view.clone();
        let shown = SharedString::from(shown);
        let styled = gpui::StyledText::new(shown.clone()).with_highlights(highlights);
        let layout = styled.layout().clone();
        let pills = gpui::InteractiveText::new(("you-text", ix), styled)
            .on_click(
                marks.into_iter().map(|(r, _)| r).collect(),
                move |i, _, cx| {
                    if let Some(name) = names.get(i).cloned() {
                        view.update(cx, |this, cx| this.view_image(&name, cx)).ok();
                    }
                },
            )
            .into_any_element();
        selectable(look, shown, layout, pills)
    }
}

impl AgentTab {
    /// Chore 49: row `k`'s run of tool rows when it is done: the run (view rows), whether it is
    /// opened, and its words ((counts, failed), lead call id). None while it runs, or for a row
    /// that isn't a readable tool row.
    pub(super) fn run_fold(&self, k: usize, order: &[usize], items: &[Item]) -> Option<RunFold> {
        use crate::agent_steps::Role;
        let pane = self.pane();
        let head = pane.head as usize;
        let is_row = |j: usize| {
            matches!(
                pane.rows.get(j + head).and_then(|r| r.role.as_ref()),
                Some(Role::Row(_))
            )
        };
        let run = crate::agent_steps::row_run(&is_row, order.len(), k)?;
        let (mut actions, mut subagents, mut failed, mut running) = (0, 0, 0, false);
        let mut lead = None;
        for &i in &order[run.clone()] {
            let Item::Tool {
                id, running: r, ok, ..
            } = &items[i]
            else {
                continue;
            };
            lead.get_or_insert_with(|| id.clone());
            match self.conversation.lane(id) {
                Some(lane) => {
                    subagents += 1;
                    running |= lane.status.live();
                }
                None => {
                    actions += 1;
                    running |= *r;
                    failed += usize::from(*ok == Some(false));
                }
            }
        }
        let lead = lead?;
        let moved_on = run.end < order.len();
        if !crate::agent_steps::fold_ready(running, moved_on, self.view_busy()) {
            return None;
        }
        Some(RunFold {
            run,
            opened: self.tracks_open.contains(&lead),
            counts: crate::agent_step_words::run_counts(actions, subagents),
            failed,
            lead,
        })
    }
}

/// A call's plain row inside an opened turn (chore 56).
const PLAIN_ROW: f32 = 24.0;

/// A done run of tool rows (chore 49): its rows (the view's), whether it is opened, its words
/// (counts, how many failed) and its first call (what opens it).
pub(super) struct RunFold {
    pub run: std::ops::Range<usize>,
    pub opened: bool,
    pub counts: String,
    pub failed: usize,
    pub lead: String,
}

/// A row's column (`w_full`, at most `COLUMN_MAX`) centred in the row. In a flex row, so its
/// height is measured at its clamped width: taffy sizes a flex column's child (its flex basis)
/// at its `w_full` width, not clamped by `max_w`, so text that wraps would be measured on wider
/// lines than it's drawn on and the next row would draw over its last lines (the notice-overlap
/// bug, 2026-11-24).
pub(crate) fn centred(column: impl IntoElement) -> gpui::Div {
    div().w_full().flex().justify_center().child(column)
}

/// Your message's text made selectable (chore after M11ar), as the agent's is in `md_preview`.
fn selectable(
    look: &Look,
    text: SharedString,
    layout: gpui::TextLayout,
    child: AnyElement,
) -> AnyElement {
    match &look.draw.select {
        Some((state, wash)) => fuxx_ui::components::text_select::SelectableText::new(
            state.clone(),
            text,
            layout,
            child,
            *wash,
        )
        .into_any_element(),
        None => child,
    }
}

/// A tool group row's status slot (the mark column the group's dots line up in).
pub(super) fn status_slot(mark: AnyElement) -> gpui::Div {
    div()
        .flex_none()
        .size(px(fuxx_ui::theme::tokens::chat::TOOL_STATUS))
        .flex()
        .items_center()
        .justify_center()
        .child(mark)
}

/// A tool group row's words on the right (a result, a time), in `ink`.
pub(super) fn right_words(words: String, ink: Rgb) -> gpui::Div {
    // Chore 48: it shrinks, so a long title and long words never push the chevron out.
    div()
        .flex_shrink(1.0)
        .min_w(px(0.))
        .max_w(relative(0.4))
        .truncate()
        .font_features(fuxx_ui::components::figures::tabular())
        .text_color(hsla(ink))
        .child(SharedString::from(words))
}

/// A tool group row's chevron slot: the chevron when the row opens something, `rest`, `hover`
/// under the pointer on the row.
pub(super) fn tool_chevron(openable: bool, rest: Rgb, hover: Rgb) -> gpui::Div {
    div()
        .flex_none()
        .size(px(fuxx_ui::components::panel_kit::CHEVRON))
        .when(openable, |d| {
            let (rest, hover) = (hsla(rest), hsla(hover));
            d.child(
                icon(
                    Icon::ChevronRight,
                    px(fuxx_ui::components::panel_kit::CHEVRON),
                    rest,
                )
                .group_hover("agent-tool-row", move |s| s.text_color(hover)),
            )
        })
}
