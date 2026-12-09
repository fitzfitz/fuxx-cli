//! The agent's question card (batch 3, chore 8): what it shows and what each key does, one
//! question at a time. Pure and GPUI-free; `agent_ask_view` draws it and `agent_tab` wires it.

use std::time::{Duration, Instant};

use crate::agent_conversation::Reply;
use crate::providers::{QAnswer, Question};

/// Keys this soon after the card appears are ignored: what you were typing doesn't answer it.
pub const GUARD: Duration = Duration::from_millis(250);
/// How long Esc keeps Skip armed (the designer: a second Esc within it skips).
pub const SKIP_ARM: Duration = Duration::from_millis(2000);
/// The preview well's most lines.
pub const PREVIEW_MAX_LINES: usize = 12;
/// The summary line's most characters (its row truncates again to its width).
pub const SUMMARY_CHARS: usize = 140;

/// A key the card takes (key context `AgentAsk`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AskKey {
    /// 1–9: pick that option; one past the options is Other.
    Digit(usize),
    Up,
    Down,
    /// ← / →: the question before or after.
    Prev,
    Next,
    Space,
    Enter,
    Tab,
    /// A letter: the box's (it isn't bound in `AgentAsk`, so the box types it itself); kept so
    /// the rule is said once, here.
    #[allow(dead_code)]
    Letter(char),
    Esc,
}

/// What the tab does after a key.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Nothing changed (or the key came too soon).
    None,
    /// The card changed: draw it again.
    Moved,
    /// The keyboard goes to the box (its text is "Other"), with this character typed there.
    ToBox(Option<char>),
    /// Send these answers (one per question, in order).
    Send(Vec<QAnswer>),
    Skip,
}

/// The open card's state.
#[derive(Clone, Debug)]
pub struct AskUi {
    pub id: String,
    pub questions: Vec<Question>,
    /// The question shown.
    pub step: usize,
    /// The row under the cursor: an option, or (one past them) Other.
    pub cursor: usize,
    /// Each question's picked options, in the options' order (single-select: at most one).
    pub picks: Vec<Vec<usize>>,
    /// Each question's words of your own (from the box).
    pub other: Vec<Option<String>>,
    shown_at: Instant,
    /// Esc armed Skip then (a second Esc within `SKIP_ARM` skips).
    armed: Option<Instant>,
    /// The review's Enter lit a missing answer: the next sends anyway.
    anyway: bool,
    /// The question shown was opened from the review: Enter (or a pick) goes back to it.
    from_review: bool,
}

impl AskUi {
    pub fn new(id: String, questions: Vec<Question>, now: Instant) -> Self {
        let n = questions.len();
        let mut ui = AskUi {
            id,
            questions,
            step: 0,
            cursor: 0,
            picks: vec![Vec::new(); n],
            other: vec![None; n],
            shown_at: now,
            armed: None,
            anyway: false,
            from_review: false,
        };
        ui.cursor = ui.start_cursor(0);
        ui
    }

    /// When the card appeared (the palette answers the oldest first).
    pub fn shown_at(&self) -> Instant {
        self.shown_at
    }

    /// How many steps: the questions, and (two or more) the review.
    pub fn steps(&self) -> usize {
        let n = self.questions.len();
        n + usize::from(n >= 2)
    }

    /// The review step is shown (the user's UX bar, 2026-11-23).
    pub fn on_review(&self) -> bool {
        self.step >= self.questions.len()
    }

    /// The review's rows: each question's header and its answer (None: not answered), the
    /// picks' shown labels and your own words in quotes (the designer).
    pub fn review(&self) -> Vec<(String, Option<String>)> {
        self.questions
            .iter()
            .enumerate()
            .map(|(q, question)| {
                let a = self.answer_of(q);
                let mut parts: Vec<String> = a
                    .labels
                    .iter()
                    .map(|l| shown_label(l).to_string())
                    .collect();
                if let Some(o) = a.other.as_deref().map(str::trim).filter(|o| !o.is_empty()) {
                    parts.push(format!("\u{201c}{o}\u{201d}"));
                }
                (
                    header_of(question, q),
                    (!parts.is_empty()).then(|| parts.join(", ")),
                )
            })
            .collect()
    }

    /// The steps row's counter: "2 of 3" on a question; on the review "1 of 3 answered",
    /// standing out (true) while some aren't.
    pub fn counter(&self) -> (String, bool) {
        let n = self.questions.len();
        if self.on_review() {
            let k = (0..n).filter(|&q| self.answered(q)).count();
            (format!("{k} of {n} answered"), k < n)
        } else {
            (format!("{} of {n}", self.step + 1), false)
        }
    }

    /// The box's placeholder while it is the card's Other: it names the question; on the
    /// review, Enter sends (the ⏎ last: the caret sits at the start).
    pub fn placeholder(&self) -> String {
        match self.current() {
            Some(q) if !q.header.trim().is_empty() => {
                format!("Other answer for {}\u{2026}", q.header.trim())
            }
            Some(_) => "Other answer\u{2026}".to_string(),
            None => "Send your answers with \u{23ce}".to_string(),
        }
    }

    /// Show step `step` (a step chip clicked, ← / →).
    pub fn go_to(&mut self, step: usize) {
        self.step = step.min(self.steps().saturating_sub(1));
        self.cursor = self.start_cursor(self.step);
        self.from_review = false;
    }

    /// A review row opened (clicked, or Space on it): its question, Enter coming back here.
    pub fn open_from_review(&mut self, q: usize) {
        if q < self.questions.len() {
            self.go_to(q);
            self.from_review = true;
        }
    }

    /// Esc armed Skip, and it is still armed at `now` (the button says "Esc again to skip").
    pub fn skip_armed(&self, now: Instant) -> bool {
        self.armed
            .is_some_and(|at| now.saturating_duration_since(at) < SKIP_ARM)
    }

    /// The review's first Enter lit a missing answer: the next sends anyway.
    pub fn send_anyway(&self) -> bool {
        self.anyway
    }

    /// Option `option` clicked: as its number key, at once (no guard for a click).
    pub fn click(&mut self, option: usize, now: Instant) -> Effect {
        let Some(q) = self.current() else {
            return Effect::None;
        };
        if option >= q.options.len() {
            return Effect::None;
        }
        self.pick(option, now)
    }

    /// Key `key` at `now`.
    pub fn key(&mut self, key: AskKey, now: Instant) -> Effect {
        if self.too_soon(now) {
            return Effect::None;
        }
        if key == AskKey::Esc {
            if self.skip_armed(now) {
                return Effect::Skip;
            }
            self.armed = Some(now);
            return Effect::Moved;
        }
        // Any other key disarms Skip.
        let was_armed = self.armed.take().is_some();
        let effect = self.take_key(key, now);
        if was_armed && effect == Effect::None {
            Effect::Moved
        } else {
            effect
        }
    }

    fn take_key(&mut self, key: AskKey, now: Instant) -> Effect {
        match key {
            AskKey::Esc => Effect::Skip,
            AskKey::Tab => Effect::ToBox(None),
            AskKey::Letter(c) => Effect::ToBox(Some(c)),
            AskKey::Prev => self.step_to(self.step.checked_sub(1)),
            AskKey::Next => self.step_to(Some(self.step + 1)),
            _ if self.on_review() => match key {
                AskKey::Enter => {
                    let missing = (0..self.questions.len()).find(|&q| !self.answered(q));
                    match missing {
                        Some(q) if !self.anyway => {
                            self.anyway = true;
                            self.cursor = q;
                            Effect::Moved
                        }
                        _ => Effect::Send(self.answers()),
                    }
                }
                AskKey::Up | AskKey::Down => {
                    let last = self.questions.len().saturating_sub(1);
                    let to = if key == AskKey::Up {
                        self.cursor.saturating_sub(1)
                    } else {
                        (self.cursor + 1).min(last)
                    };
                    if to == self.cursor {
                        return Effect::None;
                    }
                    self.cursor = to;
                    Effect::Moved
                }
                AskKey::Space => {
                    self.open_from_review(self.cursor);
                    Effect::Moved
                }
                _ => Effect::None,
            },
            AskKey::Digit(d) => {
                let n = self.current().map_or(0, |q| q.options.len());
                match d {
                    _ if (1..=n).contains(&d) => self.pick(d - 1, now),
                    _ if d == n + 1 => Effect::ToBox(None),
                    _ => Effect::ToBox(char::from_digit(d as u32, 10)),
                }
            }
            AskKey::Up => self.move_cursor(-1),
            AskKey::Down => self.move_cursor(1),
            AskKey::Space => {
                let Some(q) = self.current() else {
                    return Effect::None;
                };
                if self.cursor >= q.options.len() {
                    return Effect::ToBox(None);
                }
                if q.multi {
                    self.toggle(self.cursor);
                } else {
                    self.picks[self.step] = vec![self.cursor];
                    self.other[self.step] = None;
                }
                Effect::Moved
            }
            AskKey::Enter => {
                let Some(q) = self.current() else {
                    return Effect::None;
                };
                if self.cursor >= q.options.len() {
                    return Effect::ToBox(None);
                }
                if q.multi {
                    if !self.answered(self.step) {
                        return Effect::None;
                    }
                } else if self.other_of(self.step).is_none() {
                    // Your own words stay the answer; otherwise the row under the cursor is it.
                    self.picks[self.step] = vec![self.cursor];
                }
                self.advance()
            }
        }
    }

    /// Enter in the box with `text`: it is the current question's Other, and the card moves on
    /// (empty: the card's own Enter). On the review, text is left in the box.
    pub fn box_enter(&mut self, text: &str, now: Instant) -> Effect {
        if text.trim().is_empty() {
            return self.key(AskKey::Enter, now);
        }
        if self.too_soon(now) || self.on_review() {
            return Effect::None;
        }
        self.other[self.step] = Some(text.trim().to_string());
        if !self.questions[self.step].multi {
            self.picks[self.step].clear();
        }
        self.advance()
    }

    /// Whether question `q` has an answer (a pick, or words of your own).
    pub fn answered(&self, q: usize) -> bool {
        !self.answer_of(q).is_empty()
    }

    /// The answers, one per question.
    pub fn answers(&self) -> Vec<QAnswer> {
        (0..self.questions.len())
            .map(|q| self.answer_of(q))
            .collect()
    }

    /// The question shown (None on the review).
    pub fn current(&self) -> Option<&Question> {
        self.questions.get(self.step)
    }

    fn too_soon(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.shown_at) < GUARD
    }

    fn other_of(&self, q: usize) -> Option<&str> {
        self.other
            .get(q)?
            .as_deref()
            .map(str::trim)
            .filter(|o| !o.is_empty())
    }

    fn answer_of(&self, q: usize) -> QAnswer {
        let Some(question) = self.questions.get(q) else {
            return QAnswer::default();
        };
        QAnswer {
            labels: self.picks[q]
                .iter()
                .filter_map(|&i| question.options.get(i).map(|o| o.label.clone()))
                .collect(),
            other: self.other_of(q).map(String::from),
        }
    }

    /// Where the cursor starts on step `step`: its first pick, else a recommended option, else
    /// the first.
    fn start_cursor(&self, step: usize) -> usize {
        let Some(q) = self.questions.get(step) else {
            return 0;
        };
        self.picks[step]
            .first()
            .copied()
            .or_else(|| {
                q.options
                    .iter()
                    .position(|o| recommended(&o.label).is_some())
            })
            .unwrap_or(0)
    }

    fn step_to(&mut self, step: Option<usize>) -> Effect {
        match step.filter(|&s| s < self.steps()) {
            Some(s) if s != self.step => {
                self.go_to(s);
                Effect::Moved
            }
            _ => Effect::None,
        }
    }

    fn move_cursor(&mut self, by: isize) -> Effect {
        let rows = self.current().map_or(0, |q| q.options.len() + 1);
        let to = self
            .cursor
            .saturating_add_signed(by)
            .min(rows.saturating_sub(1));
        if to == self.cursor {
            return Effect::None;
        }
        self.cursor = to;
        Effect::Moved
    }

    fn toggle(&mut self, option: usize) {
        let picks = &mut self.picks[self.step];
        match picks.iter().position(|&p| p == option) {
            Some(at) => {
                picks.remove(at);
            }
            None => {
                picks.push(option);
                picks.sort_unstable();
            }
        }
    }

    /// Option `option` picked (its number, or a click): a multi-select toggles it; a
    /// single-select takes it and moves on, except on its last question.
    fn pick(&mut self, option: usize, _now: Instant) -> Effect {
        let multi = self.current().is_some_and(|q| q.multi);
        self.cursor = option;
        if multi {
            self.toggle(option);
            return Effect::Moved;
        }
        self.picks[self.step] = vec![option];
        self.other[self.step] = None;
        if self.from_review {
            self.go_to(self.questions.len());
        } else if self.step + 1 < self.questions.len() {
            self.go_to(self.step + 1);
        }
        Effect::Moved
    }

    /// On to the next step (a question, then the review); from the last, send.
    fn advance(&mut self) -> Effect {
        if self.from_review {
            self.go_to(self.questions.len());
            return Effect::Moved;
        }
        if self.step + 1 < self.steps() {
            self.go_to(self.step + 1);
            Effect::Moved
        } else {
            Effect::Send(self.answers())
        }
    }
}

/// How the docked copy is drawn (the designer): the whole card, a compact one (the question
/// clamped, labels only, no well), or (a short chat) its head row only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockKind {
    Full,
    Compact,
    Tiny,
}

/// The tiny dock's height (its head row in the card's padding).
pub const TINY_DOCK_H: f32 = 44.0;

/// The dock's kind and height for a card `card_h` tall (None: not measured) in a chat
/// `view_h` tall: whole while it fits `DOCK_MAX` (and 45 % of the chat), else compact at that
/// height; under `TINY_DOCK_BELOW`, tiny.
pub fn dock_kind(card_h: Option<f32>, view_h: f32) -> (DockKind, f32) {
    use crate::ui_tokens::ask::{DOCK_MAX, DOCK_SHARE, TINY_DOCK_BELOW};
    if view_h < TINY_DOCK_BELOW {
        return (DockKind::Tiny, TINY_DOCK_H);
    }
    let max = DOCK_MAX.min(DOCK_SHARE * view_h);
    match card_h {
        Some(h) if h <= max => (DockKind::Full, h),
        _ => (DockKind::Compact, max),
    }
}

/// Whether the docked copy shows: the in-chat card's top (`top`; None when it isn't laid out,
/// `below` then saying whether it is under the view) sits lower than the chat's `bottom` less
/// the last row's padding and the dock's height `dock_h`. Nothing before the chat is laid out.
pub fn dock_shows(top: Option<f32>, below: bool, bottom: f32, dock_h: f32, laid_out: bool) -> bool {
    if !laid_out {
        return false;
    }
    match top {
        Some(t) => t > bottom - crate::ui_tokens::chat::LAST_BOTTOM - dock_h,
        None => below,
    }
}

/// Of the questions waiting (`asks`: whose, and since when), the oldest's.
pub fn oldest<T: Copy>(asks: &[(T, Instant)]) -> Option<T> {
    asks.iter().min_by_key(|(_, at)| *at).map(|(t, _)| *t)
}

/// `label` without its "(Recommended)" mark, when it has one: Claude's " (Recommended)" after
/// it, or agy's "(Recommended) " before it.
pub fn recommended(label: &str) -> Option<&str> {
    label
        .strip_suffix("(Recommended)")
        .map(str::trim_end)
        .or_else(|| label.strip_prefix("(Recommended)").map(str::trim_start))
        .filter(|l| !l.is_empty())
}

/// Your answers as the message an agent that `questions_by_message` gets (agy, 2026-11-24;
/// the line it took in the recording): "My answers to your questions:" and a line per answered
/// question, "- ⟨its words⟩ → ⟨the labels, your own words⟩", the Recommended mark left out. An
/// unanswered question is left out; none answered: None (nothing to send).
pub fn answer_message(questions: &[Question], answers: &[QAnswer]) -> Option<String> {
    let lines: Vec<String> = questions
        .iter()
        .zip(answers)
        .filter(|(_, a)| !a.is_empty())
        .map(|(q, a)| {
            let mut parts: Vec<&str> = a.labels.iter().map(|l| shown_label(l)).collect();
            if let Some(o) = a.other.as_deref().map(str::trim).filter(|o| !o.is_empty()) {
                parts.push(o);
            }
            format!("- {} \u{2192} {}", q.text.trim(), parts.join(", "))
        })
        .collect();
    (!lines.is_empty()).then(|| format!("My answers to your questions:\n{}", lines.join("\n")))
}

/// An option's label as the card shows it: without " (Recommended)" (a tag says it instead).
pub fn shown_label(label: &str) -> &str {
    recommended(label).unwrap_or(label)
}

/// How many characters of a question's words stand for a missing header.
const HEADER_CHARS: usize = 40;

/// The words question `i` goes by in the review, the summary and the tooltips: its header,
/// else its own words, cut (the design review: "Question N" said nothing).
pub fn header_of(q: &Question, _i: usize) -> String {
    if q.header.trim().is_empty() {
        cut_words(q.text.trim(), HEADER_CHARS)
    } else {
        q.header.trim().to_string()
    }
}

/// Question `i`'s step chip: its header, else its first three words and "…".
pub fn chip_of(q: &Question, i: usize) -> String {
    if !q.header.trim().is_empty() {
        return header_of(q, i);
    }
    let words: Vec<&str> = q.text.split_whitespace().collect();
    if words.len() <= 3 {
        words.join(" ")
    } else {
        format!("{}\u{2026}", words[..3].join(" "))
    }
}

/// Who asks, as the card's head says it: a lane's subagent type (`kind`), else its label; and
/// its task after it when that says more (the design review: "Explore is waiting…  · Read the
/// test setup").
pub fn asker(kind: &str, label: &str) -> (String, Option<String>) {
    let kind = kind.trim();
    let label = label.trim();
    if kind.is_empty() {
        return (label.to_string(), None);
    }
    let task = (!label.is_empty() && label != kind).then(|| label.to_string());
    (kind.to_string(), task)
}

/// The card's width in a chat `view_w` wide: the centred column (its sides' padding off, at
/// most `COLUMN_MAX`) less the avatar's gutter.
pub fn card_width(view_w: f32) -> f32 {
    use crate::agent_box::AREA_X;
    use crate::ui_tokens::chat::{AVATAR, AVATAR_GAP, COLUMN_MAX};
    ((view_w - 2.0 * AREA_X).min(COLUMN_MAX) - AVATAR - AVATAR_GAP).max(0.0)
}

/// How a card `card_w` wide is laid out (the design review).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardLayout {
    /// The preview well beside the options (else under them).
    pub side_by_side: bool,
    /// The options column's width when side by side.
    pub options_w: f32,
    /// Only the current step chip (and "2 of 3"): no chip cut mid-word.
    pub narrow_steps: bool,
    /// The footer's key hint shows.
    pub hint: bool,
    /// The preview well's text width (inside its padding).
    pub well_text_w: f32,
}

pub fn layout_for(card_w: f32) -> CardLayout {
    use crate::ui_tokens::ask::{
        HINT_BELOW, NARROW_STEPS_BELOW, PAD_X, SIDE_FROM, SIDE_GAP, SIDE_MIN, SIDE_SHARE,
        WELL_PAD_X,
    };
    // Inside its padding and its 1 pt edge.
    let inner = card_w - 2.0 * PAD_X - 2.0;
    let side_by_side = inner >= SIDE_FROM;
    let options_w = (inner * SIDE_SHARE).max(SIDE_MIN);
    let well_w = if side_by_side {
        inner - options_w - SIDE_GAP
    } else {
        inner
    };
    CardLayout {
        side_by_side,
        options_w,
        narrow_steps: card_w < NARROW_STEPS_BELOW,
        hint: card_w >= HINT_BELOW,
        well_text_w: well_w - 2.0 * WELL_PAD_X,
    }
}

/// A monospace character's advance in the preview well (12.5 pt text): about 0.6 em.
pub const MONO_ADVANCE: f32 = 12.5 * 0.6;

/// Whether a line of `preview` (as the well shows it: its first lines) runs past `text_w`
/// (the well then fades at its right edge).
pub fn preview_overflows(preview: &str, text_w: f32) -> bool {
    preview
        .lines()
        .take(PREVIEW_MAX_LINES)
        .any(|l| l.chars().count() as f32 * MONO_ADVANCE > text_w)
}

/// Whether the latest-prompt strip would cover the open ask's head: its row is in sight
/// (`bounds`: its top and bottom, None when not laid out in the view) and its top is under the
/// strip, which covers `cover` from the chat's top `view_top`.
pub fn strip_covers_card(bounds: Option<(f32, f32)>, view_top: f32, cover: f32) -> bool {
    bounds.is_some_and(|(top, bottom)| bottom > view_top && top < view_top + cover)
}

/// "⟨Label⟩ asks: ⟨the first question⟩", and " (+N more)" with more (`question()`, the banner,
/// the sidebar's line two).
pub fn asks_line(label: &str, questions: &[Question]) -> String {
    let first = questions.first().map_or("", |q| q.text.trim());
    match questions.len() {
        0 | 1 => format!("{label} asks: {first}"),
        n => format!("{label} asks: {first} (+{} more)", n - 1),
    }
}

/// "⟨who⟩ asked: ⟨the first question⟩", and " (+N more)" with more: a question the agent
/// didn't wait on (`questions_by_message`), for the banner and the sidebar's line two.
pub fn asked_line(who: &str, questions: &[Question]) -> String {
    let first = questions.first().map_or("", |q| q.text.trim());
    match questions.len() {
        0 | 1 => format!("{who} asked: {first}"),
        n => format!("{who} asked: {first} (+{} more)", n - 1),
    }
}

/// `text` cut to `max` characters at most, the last an ellipsis after the last whole character
/// kept (no space before it).
fn cut_words(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let kept: String = text.chars().take(max - 1).collect();
    format!("{}\u{2026}", kept.trim_end())
}

/// `text` cut to `max` characters, the last an ellipsis (shared: the activity view's titles,
/// traces and chips).
pub(crate) fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut t: String = text.chars().take(max - 1).collect();
    t.push('…');
    t
}

/// `answer` as words: the picks' shown labels and your own, joined by ", ".
fn answer_words(answer: &QAnswer) -> String {
    let mut parts: Vec<&str> = answer.labels.iter().map(|l| shown_label(l)).collect();
    if let Some(o) = answer
        .other
        .as_deref()
        .map(str::trim)
        .filter(|o| !o.is_empty())
    {
        parts.push(o);
    }
    parts.join(", ")
}

/// The line an answered, skipped or expired card leaves: how it ended, then (answered here)
/// each header and its answer, else the headers; at most `SUMMARY_CHARS`.
#[cfg(test)]
pub fn summary_line(questions: &[Question], reply: &Reply) -> String {
    let (head, rest) = summary_parts(questions, reply);
    cut(&format!("{head} \u{b7} {rest}"), SUMMARY_CHARS)
}

/// `summary_line`'s two parts: how it ended ("Answered", "Skipped", "Not answered") and the
/// rest ("Test runner: Vitest · CI: Lint", or "Test runner, CI").
#[cfg(test)]
pub fn summary_parts(questions: &[Question], reply: &Reply) -> (&'static str, String) {
    let (head, rest, _) = summary_spans(questions, reply);
    (head, rest)
}

/// `summary_parts` with the byte ranges of the answers in the rest (the line draws them
/// brighter). A label ending a sentence ("?", "." or "!", a question's own words standing in
/// for its header) is joined to its answer by a space, else by ": ".
pub fn summary_spans(
    questions: &[Question],
    reply: &Reply,
) -> (&'static str, String, Vec<std::ops::Range<usize>>) {
    let headers = || {
        questions
            .iter()
            .enumerate()
            .map(|(i, q)| header_of(q, i))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut spans = Vec::new();
    let (head, rest) = match reply {
        Reply::Answered(a) if a.iter().any(|a| !a.is_empty()) => {
            let mut rest = String::new();
            for (i, q) in questions.iter().enumerate() {
                let Some(a) = a.get(i).filter(|a| !a.is_empty()) else {
                    continue;
                };
                if !rest.is_empty() {
                    rest.push_str(" \u{b7} ");
                }
                let label = header_of(q, i);
                rest.push_str(&label);
                rest.push_str(if label.ends_with(['?', '.', '!']) {
                    " "
                } else {
                    ": "
                });
                let from = rest.len();
                rest.push_str(&answer_words(a));
                spans.push(from..rest.len());
            }
            ("Answered", rest)
        }
        Reply::Answered(_) => ("Answered", headers()),
        Reply::Skipped => ("Skipped", headers()),
        Reply::Expired => ("Not answered", headers()),
    };
    let shown = cut(&rest, SUMMARY_CHARS);
    // Cut short: the ranges end where the kept words do (before the ellipsis).
    let kept = if shown.len() == rest.len() {
        rest.len()
    } else {
        shown.len() - '\u{2026}'.len_utf8()
    };
    let spans = spans
        .into_iter()
        .map(|r| r.start..r.end.min(kept))
        .filter(|r| r.start < r.end)
        .collect();
    (head, shown, spans)
}

/// The preview well's height in lines for `q`: its tallest preview, at most
/// `PREVIEW_MAX_LINES`; none for a multi-select or a question with no previews.
pub fn preview_lines(q: &Question) -> usize {
    if q.multi {
        return 0;
    }
    q.options
        .iter()
        .filter_map(|o| o.preview.as_deref())
        .map(|p| p.lines().count().max(1))
        .max()
        .unwrap_or(0)
        .min(PREVIEW_MAX_LINES)
}

#[cfg(test)]
#[path = "agent_ask_tests.rs"]
mod tests;
