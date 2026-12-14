use super::*;
use std::path::PathBuf;

fn todo(text: &str, state: TodoState) -> TodoItem {
    TodoItem {
        text: text.into(),
        state,
    }
}

fn done(t: &PlanTask) -> bool {
    matches!(t.state, TaskState::Done { .. })
}

/// The tasks commits name ("Task 3:"), then the next one in progress, as `mark_done` reads
/// subjects.
fn match_commits(tasks: &mut [PlanTask], commits: &[(String, String)]) {
    match_named(tasks, commits);
    mark_building(tasks);
}

#[test]
fn todos_become_tasks() {
    let tasks = from_todos(&[
        todo("Write the test", TodoState::Done),
        todo("Make it pass", TodoState::Active),
        todo("Commit", TodoState::Pending),
    ]);
    assert_eq!(tasks.len(), 3);
    assert!(done(&tasks[0]));
    assert_eq!(tasks[1].state, TaskState::Building);
    assert_eq!(tasks[2].state, TaskState::Next);
    assert_eq!(counts(&tasks), (1, 3));
}

#[test]
fn a_checklist_becomes_tasks() {
    let md = "# Plan\n- [x] Task 1\n- [ ] Task 2\n";
    let tasks = from_checklist(md);
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0].title, "Task 1");
    assert!(done(&tasks[0]));
    assert_eq!(tasks[1].title, "Task 2");
    assert_eq!(tasks[1].state, TaskState::Next);
}

#[test]
fn a_plans_headings_are_its_tasks() {
    let md = "\
### Task 1: The model
- [x] **Step 1: test**
- [x] **Step 2: code**
### Task 2: The view
- [x] **Step 1: test**
- [ ] **Step 2: code**
### Task 3: Docs
- [ ] **Step 1: write**
";
    let tasks = from_checklist(md);
    assert_eq!(
        tasks.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(),
        ["Task 1: The model", "Task 2: The view", "Task 3: Docs"]
    );
    assert!(done(&tasks[0]));
    assert_eq!(tasks[1].state, TaskState::Building);
    assert_eq!(tasks[2].state, TaskState::Next);
}

#[test]
fn a_commit_named_task_3_marks_task_3() {
    let mut tasks =
        from_checklist("### Task 1: A\n- [ ] x\n### Task 2: B\n- [ ] x\n### Task 3: C\n- [ ] x\n");
    match_commits(
        &mut tasks,
        &[
            ("abc1234".into(), "Task 3: C, built".into()),
            ("def5678".into(), "Task 1: A".into()),
        ],
    );
    assert_eq!(
        tasks[0].state,
        TaskState::Done {
            commit: Some("def5678".into())
        }
    );
    assert_eq!(
        tasks[2].state,
        TaskState::Done {
            commit: Some("abc1234".into())
        }
    );
    // "Task 13" is not "Task 1".
    let mut one = from_checklist("### Task 1: A\n- [ ] x\n### Task 2: B\n- [ ] x\n");
    match_commits(&mut one, &[("1111111".into(), "Task 13: other".into())]);
    assert!(!done(&one[0]));
}

/// The 2026-11-25 chores (your pick): a plan still being discussed shows no task in progress.
#[test]
fn nothing_started_shows_nothing_building() {
    let mut tasks =
        from_checklist("### Task 1: A\n- [ ] x\n### Task 2: B\n- [ ] x\n### Task 3: C\n- [ ] x\n");
    match_commits(&mut tasks, &[]);
    assert!(
        tasks.iter().all(|t| t.state == TaskState::Next),
        "{tasks:?}"
    );
}

#[test]
fn after_a_done_task_the_next_is_building() {
    let mut tasks =
        from_checklist("### Task 1: A\n- [ ] x\n### Task 2: B\n- [ ] x\n### Task 3: C\n- [ ] x\n");
    match_commits(
        &mut tasks,
        &[("abc1234".into(), "Chore (Task 1): A".into())],
    );
    assert!(done(&tasks[0]));
    assert_eq!(tasks[1].state, TaskState::Building);
    assert_eq!(tasks[2].state, TaskState::Next);
}

#[test]
fn a_ticked_step_is_building() {
    let tasks =
        from_checklist("### Task 1: A\n- [x] x\n- [ ] y\n- [ ] z\n### Task 2: B\n- [ ] x\n");
    assert_eq!(tasks[0].state, TaskState::Building);
}

/// Chore 14 (the 2026-11-25 batch: the tab vanished when a turn wrote a progress note): the
/// first file that is a plan wins; a written `.md` with no tasks, or a read one with no
/// `### Task N` headings, is passed over.
#[test]
fn the_first_real_plan_wins() {
    let note = "# SDD ledger\nTask 1: complete\n";
    let plan = "### Task 1: A\n- [ ] x\n### Task 2: B\n- [ ] y\n";
    let readme = "# Readme\n- [ ] a\n- [ ] b\n";
    let checklist = "- [ ] a\n- [x] b\n";
    assert_eq!(first_plan(&[(true, note), (false, plan)]), Some(1));
    assert_eq!(first_plan(&[(false, readme), (false, plan)]), Some(1));
    assert_eq!(first_plan(&[(true, checklist), (false, plan)]), Some(0));
    assert_eq!(first_plan(&[(true, note), (false, readme)]), None);
}

/// Chore 14: the turn's own files first (newest first), then the plan already shown, so a
/// turn that never touches it keeps it.
#[test]
fn the_shown_plan_is_the_last_resort() {
    let p = |s: &str| PathBuf::from(s);
    let turn = [(p("/w/note.md"), true), (p("/w/plan.md"), false)];
    let kept = (p("/w/old-plan.md"), true);
    assert_eq!(
        plan_candidates(&turn, Some(&kept)),
        [
            (p("/w/note.md"), true),
            (p("/w/plan.md"), false),
            kept.clone()
        ]
    );
    let same = (p("/w/plan.md"), true);
    assert_eq!(
        plan_candidates(&turn, Some(&same)),
        [(p("/w/note.md"), true), (p("/w/plan.md"), false)],
        "each once"
    );
    assert_eq!(plan_candidates(&[], Some(&kept)), [kept]);
}

/// Chore 15 (the ☰ tab never moved while a plan in another repo was built): each task's
/// planned commit message, from its commit step's backticks.
#[test]
fn a_task_names_its_planned_commit() {
    let md = "### Task 1: Icons\n- [ ] Step 3: commit `Lucide icons for every faked icon`.\n\
                  ### Task 2: Intro\n- [ ] Step 3: browser check. Commit `A first-load intro`.\n\
                  ### Task 3: Ship\n- [ ] Push.\n";
    assert_eq!(
        planned_subjects(md),
        [
            Some("Lucide icons for every faked icon".to_string()),
            Some("A first-load intro".to_string()),
            None
        ]
    );
}

/// A commit whose subject starts with a task's planned message marks it done, with that
/// commit; then the next is in progress.
#[test]
fn a_planned_commit_marks_its_task() {
    let md = "### Task 1: Icons\n- [ ] commit `Lucide icons`\n### Task 2: Intro\n- [ ] commit `A first-load intro`\n";
    let mut tasks = from_checklist(md);
    let commits = [(
        "06c04f3".to_string(),
        "Lucide icons for every faked icon".to_string(),
    )];
    match_planned(&mut tasks, &commits, &planned_subjects(md));
    match_commits(&mut tasks, &commits);
    assert_eq!(
        tasks[0].state,
        TaskState::Done {
            commit: Some("06c04f3".into())
        }
    );
    assert_eq!(tasks[1].state, TaskState::Building);
}

/// Chore 16's plan (docs/superpowers/plans/2026-11-25-background-shells.md), its task
/// sections' lines that name files, verbatim.
const CHORE_16_PLAN: &str = "\
### Task 1: Events, Claude's reading and the stop
**Files:**
- Modify: `src/providers/mod.rs` (Event, Action), `src/providers/claude.rs` (system/user/assistant/encode + tests), `src/providers/agy.rs` (encode arm)
- Create: `src/providers/fixtures/claude-background-shells.jsonl` (recorded: `scripts/record-agent-fixture.py claude background-shells`; scenario added)
- [ ] Tests (`claude.rs`): `background_shells_fixture` (2 starts with descriptions, commands and `.output` paths; one `Done`, one `Stopped`); `stop_shell_writes_stop_task`. Run `cargo test --bin fuxx shell` → FAIL, implement, → PASS.
### Task 2: The shells' state
**Files:** Create `src/agent_shells.rs` (pure); modify `src/agent_conversation.rs` (field, apply, `you_to`, `process_gone`/`process_ended`), `src/main.rs` (mod).
- [ ] Tests (`agent_shells.rs`): counts/tone through start → end Done; header \"1 of 3 done · 2 running\"; `last_line` skips trailing blank lines and `\\r` progress; `gone` stops running ones.
### Task 3: The tab and its popover
**Files:** Create `src/agent_shells_view.rs` (impl AgentTab: `shells_tab`, `shells_popover`, `toggle_shells`, `stop_shell`, `open_shell_output`, `poll_shell_lines`); modify `src/agent_box.rs` (corner group: `folder_tab` takes the corner pills + popover; shared `corner_pill`; `BoxMenu::Shells`), `src/agent_box_menus.rs` (plan popover hung from the group; Shells closes on press-out), `src/agent_tab.rs` (fields: `shell_poll: Option<Task<()>>`), `src/main.rs`.
- [ ] Gates; GUI checked in Task 5's scenes.
### Task 4: The chat row, the ticking and the banner
**Files:** `src/agent_rows.rs` (a Bash row whose call has a running shell: the arc and \"running in the background · M:SS\"), `src/agent_tab.rs` (`keep_ticking` counts running shells and splices their rows; on `ShellEnded`, emit `AgentTabEvent::ShellEnded { title, failed }`), `src/workspace_agent.rs` (not looking: the 🔔 entry and the banner, through a shared tail of `notify_agent`).
- [ ] Tests: `row_words` above; the workspace's looking rule is the existing `focused_tab && window_active`.
### Task 5: Scenes, docs, commits
**Files:** Create `src/ui_shots/agent_shells.rs` (scenes `agent-shells-with-plan`, `agent-shells-alone`, `agent-shells-done`, `agent-shells-failed`, `agent-shells-popover`); register in `registry.rs` (AREAS, ORDER) and `mod.rs`; note 93 chore 16 + Progress Log.
- [ ] Assertions: the tab's words (`1/3`, `3/3 ✓`, `1/2 ✕`), a row click → `OpenFile`, ■ → a `stop_task` written.
- [ ] `scripts/ui-shots.sh --changed master`; look at the new PNGs; commit by name; `scripts/prune-target.sh`.
";

/// Chore 16's commits on master (newest first): subject and the files each touched.
fn chore_16_commits() -> Vec<(String, String, Vec<String>)> {
    let c = |hash: &str, subject: &str, files: &[&str]| {
        (
            hash.to_string(),
            subject.to_string(),
            files.iter().map(|f| f.to_string()).collect::<Vec<_>>(),
        )
    };
    vec![
        c(
            "a9eb5f2",
            "docs: chore 16 (background shells) in note 93 and the Progress Log; its design and plan",
            &[
                "docs/04-Development/93 - Milestone 11ar - Subagents.md",
                "docs/06-Progress-Log/60 - Progress Log.md",
                "docs/superpowers/plans/2026-11-25-background-shells.md",
                "docs/superpowers/specs/2026-11-25-background-shells-design.md",
            ],
        ),
        c(
            "25ae2a3",
            "Chore 16 review fixes: a crash or restart stops the Bash row's 'running in the background'; the shells popover closes when your message takes its tab",
            &[
                "src/agent_conversation.rs",
                "src/agent_shells.rs",
                "src/agent_shells_view.rs",
                "src/agent_tab.rs",
                "src/ui_shots/agent_shells.rs",
                "src/ui_shots/registry.rs",
            ],
        ),
        c(
            "c5e6861",
            "Chore 16: scenes for the shells tab (with the plan, alone, done, failed) and its popover; a background check has no outcome until it ends; the corner tabs keep the plan tab's old layout",
            &[
                "src/agent_box.rs",
                "src/agent_box_menus.rs",
                "src/agent_conversation.rs",
                "src/agent_shells_view.rs",
                "src/agent_tab.rs",
                "src/providers/claude.rs",
                "src/providers/claude/shells.rs",
                "src/ui_shots/agent_activity.rs",
                "src/ui_shots/agent_shells.rs",
                "src/ui_shots/mod.rs",
                "src/ui_shots/registry.rs",
            ],
        ),
        c(
            "9bf9010",
            "Chore 16: the shells tab beside the plan tab, its popover (time, command, last line, stop, open the output), the chat's 'running in the background' row, and a banner when one ends",
            &[
                "src/agent_box.rs",
                "src/agent_box_menus.rs",
                "src/agent_rows.rs",
                "src/agent_shells_view.rs",
                "src/agent_tab.rs",
                "src/workspace_agent.rs",
            ],
        ),
        c(
            "7a2753f",
            "Chore 16: the background shells' state — counts, tone, rows that drop off, the last line, kept in the conversation",
            &[
                "src/agent_conversation.rs",
                "src/agent_shells.rs",
                "src/main.rs",
            ],
        ),
        c(
            "37a70c3",
            "Chore 16: Claude's background shells as events — ShellStarted/ShellEnded from backgrounded local_bash tasks, StopShell as stop_task (recorded fixture)",
            &[
                "scripts/record-agent-fixture.py",
                "src/agent_conversation.rs",
                "src/providers/agy.rs",
                "src/providers/claude.rs",
                "src/providers/claude/shells.rs",
                "src/providers/fixtures/claude-background-shells.jsonl",
                "src/providers/mod.rs",
            ],
        ),
    ]
}

/// Chore 20 (the plan tab said "Plan · 0 of 5" for chore 16's built plan): its commits say
/// "Chore 16: …", not "Task N", and the plan names no commit messages; what each task
/// shares with its commits is the files it names.
#[test]
fn chore_16s_plan_is_ticked_by_its_files() {
    let all = chore_16_commits();
    let subjects: Vec<(String, String)> =
        all.iter().map(|(h, s, _)| (h.clone(), s.clone())).collect();
    let touched: Vec<(String, Vec<String>)> =
        all.iter().map(|(h, _, f)| (h.clone(), f.clone())).collect();
    // The bug, as it was: nothing marks a task.
    let mut before = from_checklist(CHORE_16_PLAN);
    match_planned(&mut before, &subjects, &planned_subjects(CHORE_16_PLAN));
    match_commits(&mut before, &subjects);
    assert_eq!(counts(&before), (0, 5));
    // With the files: all five, each with the commit that touched the most of its files.
    let mut tasks = from_checklist(CHORE_16_PLAN);
    match_planned(&mut tasks, &subjects, &planned_subjects(CHORE_16_PLAN));
    match_files(&mut tasks, &touched, &task_files(CHORE_16_PLAN));
    match_commits(&mut tasks, &subjects);
    assert_eq!(counts(&tasks), (5, 5), "{tasks:?}");
    let commit = |t: &PlanTask| match &t.state {
        TaskState::Done { commit } => commit.clone(),
        _ => None,
    };
    assert_eq!(commit(&tasks[0]).as_deref(), Some("37a70c3"));
    assert_eq!(commit(&tasks[1]).as_deref(), Some("7a2753f"));
    // 9bf9010 and the later c5e6861 touch as many of its files: the first one built it.
    assert_eq!(commit(&tasks[2]).as_deref(), Some("9bf9010"));
    assert_eq!(commit(&tasks[3]).as_deref(), Some("9bf9010"));
    assert_eq!(commit(&tasks[4]).as_deref(), Some("c5e6861"));
}

/// A task's files: backticked paths in its section, each once (`:line` cut off); not
/// commands, globs of words or names without an extension.
#[test]
fn a_task_names_its_files() {
    let files = task_files(CHORE_16_PLAN);
    assert_eq!(files.len(), 5);
    assert_eq!(
        files[1],
        [
            "src/agent_shells.rs",
            "src/agent_conversation.rs",
            "src/main.rs"
        ],
        "a bare name a path of the section ends in is that file, once"
    );
    assert_eq!(
        files[4],
        ["src/ui_shots/agent_shells.rs", "registry.rs", "mod.rs"],
        "a script the task only runs (`scripts/prune-target.sh`, in a step) isn't one it changes"
    );
    assert_eq!(
        task_files(
            "### Task 1: A\n**Files:**\n- Modify: `src/retry.rs:12-40`, `Icon::Bot`, `c.todo_active`, `.output`\n"
        ),
        [vec!["src/retry.rs".to_string()]]
    );
}

/// Chores 17–22's plan (docs/superpowers/plans/2026-11-26-chores-17-21.md), its tasks'
/// `**Files:**` lines, verbatim.
const CHORES_17_22_PLAN: &str = "\
### Task 1: Chore 20 — commits that touched a task's files tick it
**Files:** Modify `src/plan_progress.rs` (+ tests), `src/agent_tab.rs` (`refresh_plan`, `recent_commits`).
### Task 2: Chore 17 — one working mark
**Files:** `src/agent_tab.rs` (`status_line_shown`, `status_line_now`, `status_pill`), `src/agent_box.rs` (the status slot keeps the ledger popover without the pill), `src/ui_shots/agent_activity.rs` (`agent-ledger-running`).
### Task 3: Chore 18 — the left step meets the box's line
**Files:** `src/agent_box.rs` (`corner_tabs`: the step painted after the tab, in a wrapper with the step's 15 pt in flow), `src/ui_shots/agent_activity.rs` (`plan_scene`).
### Task 4: Chore 19 — the subagents corner tab and the breadcrumb
**Files:** Create `src/agent_subagents_view.rs` (impl AgentTab: `subagents_tab`, `subagents_popover`, `toggle_subagents`, `open_subagent`); create `src/ui_shots/agent_subagents.rs` (scenes); modify `src/agent_box.rs` (`BoxMenu::Subagents`, `corner_tabs` order: shells, plan, subagents), `src/agent_box_menus.rs` (plan popover: tasks only; Subagents closes on press-out), `src/agent_lanes_view.rs` (strip removed; `lane_header` → breadcrumb row), `src/agent_lanes.rs` (strip-only helpers removed, a pure `subagent_counts`/`tab_words`), `src/agent_tab.rs` (fields, render), `src/ui_shots/agent_lanes.rs` + registry.
### Task 5: Chore 21 — no empty band
**Files:** `src/agent_tab.rs` (`top_line` keeps only its width probe, no height; the scrims from the top), `src/agent_lanes_view.rs` (the breadcrumb row `pt(chat::FIRST_TOP − (row − pill)/2)`), scenes.
### Task 6: Chore 22 — the counts become chips on the status row's right
**Files:** `src/agent_ledger.rs` (`Ledger::checking`: a running call is a check), `src/agent_status_line.rs` (`Chip`, `ChipKind`, `ChipState`, `chips(ledger)`; `status_line` returns the main line only), `src/agent_tab.rs` (`status_strip`: one row, the main line truncating, the chips pinned right; `ledger_part`; the ledger popover hung from the chips), `src/agent_box.rs` (the status slot holds only the mark again), `src/agent_box_menus.rs` (`ledger_menu` shows the clicked chip's section), `src/ui_shots/agent_activity.rs`.
### Task 7: Whole change
- [ ] `scripts/ui-shots.sh --changed 5103f17`; one Opus review; `scripts/prune-target.sh`.
";

/// The review of chores 17–22 (finding 1): replaying that plan's own commits one by one,
/// each commit ticks its own task only — a later task whose files an earlier task's commit
/// touched waits for a commit of its own. Task 7 names no files it changes (chore 32): the
/// first commit after Task 6's ticks it, 7 of 7.
#[test]
fn a_plan_replayed_commit_by_commit_ticks_one_task_at_a_time() {
    let all: [(&str, &[&str]); 7] = [
        (
            "e178869",
            &[
                "docs/superpowers/plans/2026-11-26-chores-17-21.md",
                "src/agent_tab.rs",
                "src/plan_progress.rs",
            ],
        ),
        (
            "cfcda49",
            &[
                "src/agent_box.rs",
                "src/agent_tab.rs",
                "src/ui_shots/agent_activity.rs",
            ],
        ),
        (
            "25521df",
            &["src/agent_box.rs", "src/ui_shots/agent_activity.rs"],
        ),
        (
            "9bcdd46",
            &[
                "src/agent_box.rs",
                "src/agent_box_menus.rs",
                "src/agent_lane_row.rs",
                "src/agent_lanes.rs",
                "src/agent_lanes_view.rs",
                "src/agent_shells_view.rs",
                "src/agent_subagents.rs",
                "src/agent_subagents_view.rs",
                "src/agent_tab.rs",
                "src/icons.rs",
                "src/main.rs",
                "src/ui_shots/agent_lanes.rs",
                "src/ui_shots/agent_subagents.rs",
                "src/ui_shots/mod.rs",
                "src/ui_shots/registry.rs",
            ],
        ),
        (
            "5d7ebd6",
            &[
                "src/agent_lanes_view.rs",
                "src/agent_tab.rs",
                "src/ui_shots/agent.rs",
                "src/ui_shots/agent_subagents.rs",
            ],
        ),
        (
            "8b52ed1",
            &[
                "docs/superpowers/plans/2026-11-26-chores-17-21.md",
                "src/agent_box.rs",
                "src/agent_box_menus.rs",
                "src/agent_ledger.rs",
                "src/agent_status_line.rs",
                "src/agent_status_view.rs",
                "src/agent_tab.rs",
                "src/ui_shots/agent_activity.rs",
            ],
        ),
        (
            "cd13597",
            &["docs/04-Development/93 - Milestone 11ar - Subagents.md"],
        ),
    ];
    for landed in 1..=all.len() {
        // Newest first, as git gives them.
        let touched: Vec<(String, Vec<String>)> = all[..landed]
            .iter()
            .rev()
            .map(|(h, f)| (h.to_string(), f.iter().map(|p| p.to_string()).collect()))
            .collect();
        let mut tasks = from_checklist(CHORES_17_22_PLAN);
        match_files(&mut tasks, &touched, &task_files(CHORES_17_22_PLAN));
        let done: Vec<usize> = (0..tasks.len()).filter(|&i| done(&tasks[i])).collect();
        assert_eq!(
            done,
            (0..landed).collect::<Vec<_>>(),
            "after {}",
            all[landed - 1].0
        );
    }
}

/// The review focus: a plan nobody has built ticks nothing by its files, nor does a commit
/// that touched one of a task's three files.
#[test]
fn untouched_files_tick_nothing() {
    let md = "### Task 1: A\n**Files:** Modify `src/retry.rs`, `src/agent_tab.rs`, `src/main.rs`\n\
                  ### Task 2: B\n**Files:** Create `src/backoff.rs`\n";
    let mut tasks = from_checklist(md);
    match_files(&mut tasks, &[], &task_files(md));
    assert_eq!(counts(&tasks), (0, 2));
    let one = [("abc1234".to_string(), vec!["src/agent_tab.rs".to_string()])];
    match_files(&mut tasks, &one, &task_files(md));
    assert_eq!(counts(&tasks), (0, 2), "1 of 3 files is not the task");
}

#[test]
fn the_first_unfinished_is_building() {
    let mut tasks = from_checklist("- [x] a\n- [ ] b\n- [ ] c\n");
    match_commits(&mut tasks, &[]);
    assert_eq!(tasks[1].state, TaskState::Building);
    assert_eq!(tasks[2].state, TaskState::Next);
}

#[test]
fn the_status_line_names_the_task_being_built() {
    let tasks = from_checklist("- [x] a\n- [x] b\n- [ ] c\n");
    let mut tasks = tasks;
    match_commits(&mut tasks, &[]);
    assert_eq!(building(&tasks), Some((3, 3)));
    assert_eq!(building(&from_checklist("- [x] a\n- [x] b\n")), None);
    assert_eq!(
        building(&from_checklist("- [ ] only one")),
        None,
        "no tab, no task"
    );
}

#[test]
fn only_a_headed_file_is_a_plan() {
    assert!(has_task_headings("### Task 1: A\n- [ ] x\n"));
    assert!(has_task_headings("## Task 2: B"));
    assert!(!has_task_headings("# Readme\n- [ ] item\n- [x] other\n"));
}

fn git(hash: &str, subject: &str, at: i64, files: &[&str]) -> GitCommit {
    GitCommit {
        hash: hash.into(),
        subject: subject.into(),
        at,
        files: files.iter().map(|f| f.to_string()).collect(),
    }
}

#[test]
fn old_commits_mark_nothing() {
    let commits = [
        git("new1", "Task 1: A", 200, &[]),
        git("old9", "M11au Task 2: x", 50, &[]),
    ];
    assert_eq!(commits_since(&commits, 100), [commits[0].clone()]);
}

/// The log the tab reads: a record per commit, its paths under its header.
#[test]
fn a_log_with_names_parses() {
    let out = "\u{1e}9bf9010\t1795662889\tChore 16: the shells tab\n\nsrc/agent_box.rs\nsrc/agent_rows.rs\n\
                   \u{1e}7a2753f\t1795662544\tChore 16: the state\n\nsrc/main.rs\n";
    assert_eq!(
        parse_log(out),
        [
            git(
                "9bf9010",
                "Chore 16: the shells tab",
                1795662889,
                &["src/agent_box.rs", "src/agent_rows.rs"]
            ),
            git(
                "7a2753f",
                "Chore 16: the state",
                1795662544,
                &["src/main.rs"]
            ),
        ]
    );
}

/// Chore 20 end to end: the real log's records through `mark_done` tick all five.
#[test]
fn mark_done_reads_files_too() {
    let commits: Vec<GitCommit> = chore_16_commits()
        .into_iter()
        .map(|(hash, subject, files)| GitCommit {
            hash,
            subject,
            at: 0,
            files,
        })
        .collect();
    let mut tasks = from_checklist(CHORE_16_PLAN);
    mark_done(&mut tasks, CHORE_16_PLAN, &commits, None);
    assert_eq!(counts(&tasks), (5, 5));
}

#[test]
fn a_finished_plan_stays_hidden_until_its_list_changes() {
    let finished = from_checklist("- [x] a\n- [x] b\n");
    let mut done = Some(finished.clone());
    assert!(after_done(&mut done, finished.clone()).is_empty());
    assert!(done.is_some(), "still held");
    let next = from_checklist("- [x] a\n- [x] b\n- [ ] c\n");
    assert_eq!(after_done(&mut done, next.clone()), next);
    assert!(done.is_none(), "forgotten once the list changed");
    let mut none = None;
    assert_eq!(after_done(&mut none, finished.clone()), finished);
}

#[test]
fn no_list_no_burger() {
    assert!(!shows(&from_checklist("just prose, no boxes")));
    assert!(!shows(&from_checklist("- [ ] only one")));
    assert!(shows(&from_checklist("- [ ] one\n- [ ] two")));
}

#[test]
fn all_done_counts_6_of_6() {
    let md = (1..=6)
        .map(|n| format!("- [x] step {n}\n"))
        .collect::<String>();
    assert_eq!(counts(&from_checklist(&md)), (6, 6));
}

/// Chore 36, chores 33–35's plan: Task 3 showed ◐ because its first check was ticked early,
/// Task 2 ○ though its files were changing. A task is ◐ while uncommitted changes touch the
/// files its `**Files:**` block names; some boxes ticked and none of its files changing is ○.
const BUILDING_PLAN: &str = "\
# Chores Implementation Plan

### Task 1: The send button

**Files:** Modify `src/agent_tab.rs`, `src/ui_shots/agent_box.rs`.

- [x] Test first.
- [x] Implement.

### Task 2: Corner tabs

**Files:** Modify `src/agent_box.rs`, `src/corner_tabs.rs`, `src/agent_tab.rs`.

- [ ] Test first.
- [ ] Implement.

### Task 3: Local pages

**Files:** Modify `src/auto_open.rs`, `src/agent_tab.rs`.

- [x] First, the check.
- [ ] Implement.

### Task 4: Docs

**Files:** Modify `docs/plan.md`.

- [ ] Review.
";

fn states(dirty: Option<&[&str]>) -> Vec<TaskState> {
    let dirty: Option<Vec<String>> = dirty.map(|d| d.iter().map(|p| p.to_string()).collect());
    let mut tasks = from_checklist(BUILDING_PLAN);
    mark_done(&mut tasks, BUILDING_PLAN, &[], dirty.as_deref());
    tasks.into_iter().map(|t| t.state).collect()
}

#[test]
fn the_task_being_built_follows_its_files() {
    use TaskState::{Building, Next};
    let done = TaskState::Done { commit: None };
    assert_eq!(
        states(Some(&["src/corner_tabs.rs"])),
        [done.clone(), Building, Next, Next],
        "Task 2's files change"
    );
    assert_eq!(
        states(Some(&[])),
        [done.clone(), Building, Next, Next],
        "nothing changing: the one after the done one, not the early-ticked Task 3"
    );
    assert_eq!(
        states(Some(&["src/agent_tab.rs"])),
        [done.clone(), Building, Next, Next],
        "a file both name: the earlier"
    );
    assert_eq!(
        states(Some(&["src/auto_open.rs", "src/agent_box.rs"])),
        [done.clone(), Building, Building, Next],
        "each one's own files"
    );
    assert_eq!(
        states(Some(&["src/auto_open.rs"])),
        [done.clone(), Next, Building, Next]
    );
    assert_eq!(
        states(None),
        [done, Next, Building, Next],
        "no git: by its boxes, as before"
    );
}

/// The plan file itself changes while its boxes are ticked: no task is built by that.
#[test]
fn the_plan_file_itself_is_never_a_change() {
    let out = " M docs/plan.md\0?? src/new.rs\0R  src/b.rs\0src/a.rs\0";
    assert_eq!(
        plan_dirty(
            std::path::Path::new("/w"),
            std::path::Path::new("/w/docs/plan.md"),
            out
        ),
        ["src/new.rs", "src/b.rs"]
    );
}

#[test]
fn header_names_the_plan_file() {
    assert_eq!(header_title(true), "Plan · from plan file");
    assert_eq!(header_title(false), "Plan");
}
