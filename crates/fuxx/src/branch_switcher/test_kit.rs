//! The popup in a test's window: made up, or on a repository of its own.
//!
//! Must not: be used by the app.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use fuxx_git::branch_list::{Head, LocalRef, RemoteRef, Track};
use fuxx_git::branches::Snapshot;
use fuxx_git::run::{find_git, run_git};
use fuxx_ui::typeface::Typeface;
use gpui::{
    AnyWindowHandle, Bounds, Context, Focusable, Modifiers, MouseButton, MouseDownEvent, Pixels,
    Point, TestAppContext, VisualTestContext, WeakEntity, WindowHandle, point, px, size,
};

use super::act::Facts;
use super::around::{Tabs, gather};
use super::job::Job;
use super::measure::ROW;
use super::{BranchSwitcher, BranchSwitcherEvent, Line, RepoAt};
use crate::worktrees::Making;

pub(super) fn branch(name: &str) -> LocalRef {
    LocalRef {
        name: name.into(),
        upstream: None,
        track: Track::None,
        date: 0,
        subject: "Work".into(),
        commit: format!("c-{name}"),
        worktree: None,
        linked: false,
    }
}

pub(super) fn on_origin(name: &str) -> RemoteRef {
    RemoteRef {
        name: name.into(),
        date: 0,
        subject: "Work".into(),
        author: "Ann".into(),
    }
}

/// On `head`, a clean tree, an origin with nothing on it.
pub(super) fn snapshot(head: &str, local: &[&str]) -> Snapshot {
    Snapshot {
        root: "/r".into(),
        head: Head::Branch(head.into()),
        local: local.iter().map(|name| branch(name)).collect(),
        origin: Vec::new(),
        pushed: Default::default(),
        has_origin: true,
        dirty: Default::default(),
        orphans: 0,
    }
}

/// What the popup told its window.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Told {
    Switched,
    GoTo,
    Open(Job),
    Cancel,
}

pub(super) struct Kit {
    cx: VisualTestContext,
    window: WindowHandle<BranchSwitcher>,
    told: Rc<RefCell<Vec<Told>>>,
}

impl Kit {
    fn open(
        make: impl FnOnce(&mut gpui::Window, &mut Context<BranchSwitcher>) -> BranchSwitcher + 'static,
    ) -> Self {
        let mut app = TestAppContext::single();
        app.update(|cx| {
            cx.bind_keys(crate::key_bindings());
            cx.set_reduce_motion(true);
            let typeface = Typeface::read(cx, &[]);
            cx.set_global(typeface);
        });
        let window = app.add_window(make);
        let told: Rc<RefCell<Vec<Told>>> = Rc::default();
        let keep = told.clone();
        let popup = window.root(&mut app).expect("the popup");
        app.update(|cx| {
            cx.subscribe(&popup, move |_, event, _| {
                keep.borrow_mut().push(match event {
                    BranchSwitcherEvent::Switched { .. } => Told::Switched,
                    BranchSwitcherEvent::GoTo(_) => Told::GoTo,
                    BranchSwitcherEvent::Open(job) => Told::Open(job.clone()),
                    BranchSwitcherEvent::Cancel => Told::Cancel,
                    BranchSwitcherEvent::Refocus => return,
                });
            })
            .detach();
        });
        let mut cx = VisualTestContext::from_window(AnyWindowHandle::from(window), &app);
        cx.simulate_resize(size(px(1000.0), px(700.0)));
        window
            .update(&mut cx, |popup, window, cx| {
                window.activate_window();
                popup.focus_handle(cx).focus(window, cx);
            })
            .expect("focus it");
        cx.run_until_parked();
        Self { cx, window, told }
    }

    /// No git runs.
    pub(super) fn seeded(snapshot: Snapshot) -> Self {
        let mut kit = Self::unread(false);
        kit.update(|p, _| p.set_snapshot(snapshot));
        kit
    }

    /// Nothing read yet; `live`: git may run.
    pub(super) fn unread(live: bool) -> Self {
        Self::on("/r".into(), live)
    }

    fn on(dir: PathBuf, live: bool) -> Self {
        let git = find_git().unwrap_or_else(|| "git".into());
        let repo = RepoAt {
            git,
            dir,
            label: "~/r".into(),
        };
        Self::open(move |window, cx| BranchSwitcher::make(repo, Vec::new(), live, window, cx))
    }

    /// On the repository at `root`, read and looked round.
    pub(super) fn real(root: &Path) -> Self {
        let mut kit = Self::on(root.into(), true);
        kit.update(|p, cx| p.read_again(cx));
        kit.look();
        kit
    }

    /// The look round for the current read, with no tabs open.
    pub(super) fn look(&mut self) {
        self.update(|p, cx| {
            let folders = p.folders();
            let git = p.repo.git.clone();
            let root = p.snapshot.as_ref().expect("read").root.clone();
            let (around, facts) = gather(&git, &root, folders, Vec::new(), &Making::default());
            p.looked(around, facts, cx);
        });
    }

    /// The look has landed, and found `facts`.
    pub(super) fn know(&mut self, facts: Facts) {
        self.update(|p, cx| {
            let around = std::mem::take(&mut p.around);
            p.looked(around, facts, cx);
        });
    }

    /// As in a window: choices wait for the look round.
    pub(super) fn with_tabs(&mut self) {
        self.update(|p, _| {
            p.live = true;
            p.tabs = Some(Tabs {
                own: WeakEntity::new_invalid(),
                programs: Vec::new(),
            });
        });
    }

    pub(super) fn update<R>(
        &mut self,
        f: impl FnOnce(&mut BranchSwitcher, &mut Context<BranchSwitcher>) -> R,
    ) -> R {
        let done = self.window.update(&mut self.cx, |popup, _, cx| {
            cx.notify();
            f(popup, cx)
        });
        self.cx.run_until_parked();
        done.expect("the popup")
    }

    pub(super) fn read<R>(&mut self, f: impl FnOnce(&BranchSwitcher) -> R) -> R {
        self.window
            .update(&mut self.cx, |popup, _, _| f(popup))
            .expect("the popup")
    }

    pub(super) fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
    }

    pub(super) fn write(&mut self, text: &str) {
        self.cx.simulate_input(text);
    }

    pub(super) fn click(&mut self, at: Point<Pixels>, modifiers: Modifiers) {
        self.cx.simulate_click(at, modifiers);
    }

    pub(super) fn right_click(&mut self, at: Point<Pixels>) {
        self.cx.simulate_event(MouseDownEvent {
            button: MouseButton::Right,
            position: at,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        });
    }

    /// Where the row of branch `name` is.
    pub(super) fn row(&mut self, name: &str) -> Bounds<Pixels> {
        self.read(|p| {
            let named = |line: &Line| matches!(line, Line::Row(i) if p.rows[*i].label == name);
            let at = p.lines.iter().position(named).expect("its row");
            let list = p.scroll.bounds();
            let top = list.top() + p.scroll.offset().y + px(p.heights.tops[at]);
            Bounds::new(point(list.left(), top), size(list.size.width, px(ROW)))
        })
    }

    /// Whether the line at `at` was drawn.
    pub(super) fn drawn(&mut self, at: &'static str) -> bool {
        self.cx.debug_bounds(at).is_some()
    }

    /// Each line as it reads.
    pub(super) fn lines(&mut self) -> Vec<String> {
        self.read(|p| {
            let said = |line: &Line| match line {
                Line::Row(i) => p.rows[*i].label.clone(),
                Line::Heading(group) => format!("[{}]", group.words()),
                Line::New(name) => format!("+ {name}"),
                Line::Typed(name) => format!("? {name}"),
            };
            p.lines.iter().map(said).collect()
        })
    }

    /// The lit line's branch.
    pub(super) fn lit(&mut self) -> Option<String> {
        self.read(|p| {
            let target = p.line_target(*p.selectable.get(p.selected)?)?;
            Some(target.name().to_string())
        })
    }

    /// What the foot says that is news or a refusal.
    pub(super) fn said(&mut self) -> Option<String> {
        self.read(|p| p.note.as_ref().map(|said| said.words().to_string()))
    }

    pub(super) fn events(&self) -> Vec<Told> {
        self.told.borrow().clone()
    }

    pub(super) fn copied(&self) -> Option<String> {
        self.cx.read_from_clipboard()?.text()
    }
}

/// A repository on `main` with one commit, `a.txt` in it; none: no git on this Mac.
pub(super) struct Repo {
    git: PathBuf,
    pub root: PathBuf,
}

impl Repo {
    pub(super) fn new(name: &str) -> Option<Self> {
        let git = find_git()?;
        let root = fuxx_base::test_temp::dir(&format!("branch-popup-{name}"));
        std::fs::create_dir_all(&root).expect("make the repo");
        let root = std::fs::canonicalize(&root).expect("just made");
        let repo = Self { git, root };
        repo.git(&["init", "-q", "-b", "main"]);
        for (key, value) in [("user.name", "t"), ("user.email", "t@t")] {
            repo.git(&["config", key, value]);
        }
        repo.git(&["config", "commit.gpgsign", "false"]);
        repo.commit("a.txt", "one\n");
        Some(repo)
    }

    pub(super) fn git(&self, args: &[&str]) -> String {
        run_git(&self.git, &self.root, args).unwrap_or_else(|| panic!("git {args:?}"))
    }

    pub(super) fn commit(&self, file: &str, text: &str) {
        std::fs::write(self.root.join(file), text).expect("write a file");
        self.git(&["add", "."]);
        self.git(&["commit", "-q", "-m", "work"]);
    }

    pub(super) fn branches(&self) -> Vec<String> {
        let all = self.git(&["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"]);
        all.lines().map(str::to_string).collect()
    }

    pub(super) fn on(&self) -> String {
        self.git(&["symbolic-ref", "--short", "HEAD"]).trim().into()
    }
}
