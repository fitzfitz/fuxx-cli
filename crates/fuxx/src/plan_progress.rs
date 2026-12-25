//! Plan progress (the 2026-11-24 chores: "I want to be able to track each progress, so I won't
//! always prompt status"): a turn's task list, whatever workflow the agent follows, for the
//! burger tab's `4/6` and its popover. From the agent's own todo list when it keeps one, else
//! from the checklist file it works from (`- [ ]` / `- [x]`, a plan's `### Task N:` headings),
//! with the branch's commits marking what's done. Pure: the tab reads the file and git off the
//! UI thread and hands the text here.

use fuxx_agent::providers::{TodoItem, TodoState};
use fuxx_text::fuzzy::Needle;

/// Where a task stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskState {
    /// Done, with the commit that made it, when one is known.
    Done {
        commit: Option<String>,
    },
    /// Being built now.
    Building,
    Next,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanTask {
    pub title: String,
    pub state: TaskState,
}

/// The Plan popover's title: it says so when the list is the plan-file guess, not the agent's own (M11bj).
pub fn header_title(from_file: bool) -> &'static str {
    if from_file {
        "Plan · from plan file"
    } else {
        "Plan"
    }
}

/// The fewest tasks that make a list worth a tab.
pub const MIN_TASKS: usize = 2;

/// The agent's own todo list as tasks.
pub fn from_todos(todos: &[TodoItem]) -> Vec<PlanTask> {
    todos
        .iter()
        .map(|t| PlanTask {
            title: t.text.clone(),
            state: match t.state {
                TodoState::Done => TaskState::Done { commit: None },
                TodoState::Active => TaskState::Building,
                TodoState::Pending => TaskState::Next,
            },
        })
        .collect()
}

/// A line's checkbox: ticked or not, and the words after it.
fn checkbox(line: &str) -> Option<(bool, &str)> {
    let rest = line.trim_start().strip_prefix(['-', '*'])?.trim_start();
    let (ticked, words) = if let Some(w) = rest.strip_prefix("[x]").or(rest.strip_prefix("[X]")) {
        (true, w)
    } else {
        (false, rest.strip_prefix("[ ]")?)
    };
    Some((ticked, words.trim()))
}

/// A `### Task N: …` heading's words.
fn task_heading(line: &str) -> Option<&str> {
    let words = line.trim_start().trim_start_matches('#');
    (line.trim_start().starts_with('#') && words.trim_start().starts_with("Task "))
        .then(|| words.trim())
}

/// A checklist file's tasks: its `### Task N: …` headings (a task done when every box under it
/// is ticked, being built when some are), else each `- [ ]` / `- [x]` line.
pub fn from_checklist(md: &str) -> Vec<PlanTask> {
    let headed = has_task_headings(md);
    if !headed {
        return md
            .lines()
            .filter_map(checkbox)
            .map(|(ticked, words)| PlanTask {
                title: words.to_string(),
                state: if ticked {
                    TaskState::Done { commit: None }
                } else {
                    TaskState::Next
                },
            })
            .collect();
    }
    // Each heading with how many of its boxes are ticked, of how many.
    let mut tasks: Vec<(String, usize, usize)> = Vec::new();
    for line in md.lines() {
        if let Some(title) = task_heading(line) {
            tasks.push((title.to_string(), 0, 0));
        } else if let (Some((ticked, _)), Some(task)) = (checkbox(line), tasks.last_mut()) {
            task.1 += usize::from(ticked);
            task.2 += 1;
        }
    }
    tasks
        .into_iter()
        .map(|(title, ticked, all)| PlanTask {
            title,
            state: match (ticked, all) {
                (t, a) if a > 0 && t == a => TaskState::Done { commit: None },
                (0, _) => TaskState::Next,
                _ => TaskState::Building,
            },
        })
        .collect()
}

/// Which of `files` (each: written by the turn, its text), in order, is the plan: the first
/// with at least `MIN_TASKS` tasks, a file only read needing `### Task N` headings (not a README).
/// Chore 14 of the 2026-11-25 batch: a note the turn wrote no longer hides the plan.
pub fn first_plan(files: &[(bool, &str)]) -> Option<usize> {
    files.iter().position(|(written, text)| {
        (*written || has_task_headings(text)) && from_checklist(text).len() >= MIN_TASKS
    })
}

/// The files to look for the plan in: the turn's own (`turn`, newest first), then the plan
/// shown already (`kept`), so a turn that never touches it keeps it; each path once.
pub fn plan_candidates(
    turn: &[(std::path::PathBuf, bool)],
    kept: Option<&(std::path::PathBuf, bool)>,
) -> Vec<(std::path::PathBuf, bool)> {
    let mut out = turn.to_vec();
    if let Some(kept) = kept
        && !out.iter().any(|(p, _)| *p == kept.0)
    {
        out.push(kept.clone());
    }
    out
}

/// Each `### Task N` heading's planned commit message (chore 15): the first backticked text on a
/// line of its section that says "commit"; none when the task names none.
pub fn planned_subjects(md: &str) -> Vec<Option<String>> {
    let mut out: Vec<Option<String>> = Vec::new();
    for line in md.lines() {
        if task_heading(line).is_some() {
            out.push(None);
            continue;
        }
        let Some(slot) = out.last_mut() else { continue };
        if slot.is_some() || !line.to_lowercase().contains("commit") {
            continue;
        }
        let at = line.to_lowercase().find("commit").unwrap_or(0);
        let rest = &line[at..];
        if let Some(open) = rest.find('`')
            && let Some(len) = rest[open + 1..].find('`')
        {
            let text = rest[open + 1..open + 1 + len].trim();
            if !text.is_empty() {
                *slot = Some(text.to_string());
            }
        }
    }
    out
}

/// Marks done the tasks whose planned commit message (`planned`, by task) a commit's subject
/// starts with, with that commit (chore 15: plans whose commits say what, not "Task N").
pub fn match_planned(
    tasks: &mut [PlanTask],
    commits: &[(String, String)],
    planned: &[Option<String>],
) {
    for (task, want) in tasks.iter_mut().zip(planned) {
        let Some(want) = want.as_deref().map(Needle::new) else {
            continue;
        };
        if let Some((hash, _)) = commits
            .iter()
            .find(|(_, subject)| want.starts(subject.trim()))
        {
            task.state = TaskState::Done {
                commit: Some(hash.clone()),
            };
        }
    }
}

/// Whether backticked `token` names a file: no spaces, a name, then a dot and a 1–5 letter
/// extension (`src/retry.rs`, `registry.rs`; not `Icon::Bot`, `c.todo_active` or `.output`).
fn file_token(token: &str) -> Option<&str> {
    let path = token.split(':').next()?.trim();
    let (stem, ext) = path.rsplit_once('.')?;
    let name = stem.rsplit('/').next()?;
    let ok = !path.contains(char::is_whitespace)
        && !name.is_empty()
        && (1..=5).contains(&ext.len())
        && ext.chars().all(|c| c.is_ascii_alphabetic())
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c));
    ok.then_some(path)
}

/// Each `### Task N` section's files (chore 20): the backticked paths its `**Files:**` block
/// names (that line and the lines under it, up to a blank line, a step's box or another bold
/// label), each once, in order; a bare name (`claude.rs`) a path of the same section ends in is
/// that file, so it goes. A path only in a step (`scripts/prune-target.sh`, run, never edited)
/// isn't one the task changes (chore 32).
pub fn task_files(md: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut in_files = false;
    for line in md.lines() {
        if task_heading(line).is_some() {
            out.push(Vec::new());
            in_files = false;
            continue;
        }
        let Some(files) = out.last_mut() else {
            continue;
        };
        let text = line.trim_start();
        if text.starts_with("**Files") {
            in_files = true;
        } else if text.is_empty()
            || text.starts_with('#')
            || text.starts_with("**")
            || checkbox(line).is_some()
        {
            in_files = false;
        }
        if !in_files {
            continue;
        }
        // The odd pieces between backticks are the backticked ones.
        for token in line.split('`').skip(1).step_by(2) {
            if let Some(path) = file_token(token)
                && !files.iter().any(|f| f == path)
            {
                files.push(path.to_string());
            }
        }
    }
    for files in &mut out {
        let full = files.clone();
        files.retain(|f| f.contains('/') || !full.iter().any(|p| p != f && names_file(p, f)));
    }
    out
}

/// Whether a commit's changed `path` (from the repo's root) is the plan's `named` file: the
/// same, or `named` its tail (a bare `registry.rs`).
fn names_file(path: &str, named: &str) -> bool {
    path == named || path.ends_with(&format!("/{named}"))
}

/// Marks done the tasks not done yet whose named files (`files`, by task) the commits since the
/// plan (`commits`: hash and changed paths, newest first) touched, more than half of them, with
/// the oldest commit that touched the most of them (chore 20: commits saying "Chore 16: …"); a
/// task done by its ticked boxes gets its commit the same way, so later tasks count from it.
/// A commit counts for a task only when it is newer than the newest commit an earlier task was
/// done by, or touches a file this task names and no earlier one does (the review: an earlier
/// task's commit touching a later task's files ticked it before it was built).
/// A task naming no files (a closing "docs, screenshots, review") is done, once the task before
/// it is, by the first commit after the newest an earlier task was done by that touches none of
/// the plan's files (chore 32; the review: not a fix to an earlier task).
pub fn match_files(
    tasks: &mut [PlanTask],
    commits: &[(String, Vec<String>)],
    files: &[Vec<String>],
) {
    let touches = |paths: &[String], f: &str| paths.iter().any(|p| names_file(p, f));
    let same = |a: &str, b: &str| names_file(a, b) || names_file(b, a);
    let at = |hash: &str| commits.iter().position(|(h, _)| h == hash);
    // The newest commit an earlier task was done by, as its place (newest first: smaller).
    let mut floor: Option<usize> = None;
    let planned: Vec<&String> = files.iter().flatten().collect();
    for (k, named) in files.iter().enumerate().take(tasks.len()) {
        // Not done, or done by its boxes with no commit known.
        let open = !matches!(tasks[k].state, TaskState::Done { commit: Some(_) });
        if open && named.is_empty() {
            let not_done = !matches!(tasks[k].state, TaskState::Done { .. });
            let after_previous = k > 0 && matches!(tasks[k - 1].state, TaskState::Done { .. });
            let closing = floor.and_then(|f| {
                commits[..f]
                    .iter()
                    .rev()
                    .find(|(_, paths)| !planned.iter().any(|p| touches(paths, p)))
            });
            if not_done
                && after_previous
                && let Some((hash, _)) = closing
            {
                tasks[k].state = TaskState::Done {
                    commit: Some(hash.clone()),
                };
            }
        } else if open {
            let earlier: Vec<&String> = files[..k].iter().flatten().collect();
            let own: Vec<&String> = named
                .iter()
                .filter(|f| !earlier.iter().any(|e| same(e, f)))
                .collect();
            let counting: Vec<&(String, Vec<String>)> = commits
                .iter()
                .enumerate()
                .filter(|(i, (_, paths))| {
                    floor.is_none_or(|f| *i < f) || own.iter().any(|f| touches(paths, f))
                })
                .map(|(_, c)| c)
                .collect();
            let touched = named
                .iter()
                .filter(|f| counting.iter().any(|(_, paths)| touches(paths, f)))
                .count();
            if touched * 2 > named.len() {
                // Of those touching the most, the oldest: the one that built it (later ones fix
                // it).
                let best = counting
                    .iter()
                    .rev()
                    .map(|(hash, paths)| (named.iter().filter(|f| touches(paths, f)).count(), hash))
                    .fold(None::<(usize, &String)>, |best, (n, hash)| match best {
                        Some((m, _)) if m >= n => best,
                        _ => Some((n, hash)),
                    });
                tasks[k].state = TaskState::Done {
                    commit: best.map(|(_, hash)| hash.clone()),
                };
            }
        }
        if let TaskState::Done { commit: Some(hash) } = &tasks[k].state
            && let Some(i) = at(hash)
        {
            floor = Some(floor.map_or(i, |f| f.min(i)));
        }
    }
}

/// Whether commit subject `subject` names task number `n` ("Task 3:", "Task 3 ", "task 3").
fn names_task(subject: &str, n: usize) -> bool {
    let lower = subject.to_lowercase();
    let want = format!("task {n}");
    lower.match_indices(&want).any(|(at, _)| {
        !lower[at + want.len()..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit())
    })
}

/// Marks done the tasks a commit names (`Task 3:` in its subject), with that commit.
fn match_named(tasks: &mut [PlanTask], commits: &[(String, String)]) {
    for (i, task) in tasks.iter_mut().enumerate() {
        let named = commits
            .iter()
            .find(|(_, subject)| names_task(subject, i + 1))
            .map(|(hash, _)| hash.clone());
        if let Some(hash) = named {
            task.state = TaskState::Done { commit: Some(hash) };
        }
    }
}

/// If nothing is being built and some task is done already, the first task not done is (the
/// 2026-11-25 chores: a plan nobody has started shows no ◐).
fn mark_building(tasks: &mut [PlanTask]) {
    let started = tasks
        .iter()
        .any(|t| matches!(t.state, TaskState::Done { .. }));
    if started
        && !tasks.iter().any(|t| t.state == TaskState::Building)
        && let Some(first) = tasks.iter_mut().find(|t| t.state == TaskState::Next)
    {
        first.state = TaskState::Building;
    }
}

/// Done and all.
pub fn counts(tasks: &[PlanTask]) -> (usize, usize) {
    let done = tasks
        .iter()
        .filter(|t| matches!(t.state, TaskState::Done { .. }))
        .count();
    (done, tasks.len())
}

/// Whether a checklist file is a plan: it has `### Task N` headings. Only then is a file the
/// agent merely read taken for one, and only then do commits name its tasks (the review: a README
/// with boxes, or "Task 3" in an old milestone's commit, isn't this plan).
pub fn has_task_headings(md: &str) -> bool {
    md.lines().any(|l| task_heading(l).is_some())
}

/// A commit as the plan tab reads it: its short hash, subject, time (seconds since the epoch)
/// and the paths it changed (from the repo's root).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitCommit {
    pub hash: String,
    pub subject: String,
    pub at: i64,
    pub files: Vec<String>,
}

/// The commits that can mark a plan's tasks: those made since the plan file was first there
/// (`since`, seconds since the epoch).
pub fn commits_since(commits: &[GitCommit], since: i64) -> Vec<GitCommit> {
    commits.iter().filter(|c| c.at >= since).cloned().collect()
}

/// A plan's tasks marked by `commits` (newest first): by their planned messages (chore 15),
/// "Task N", then the files they name (chore 20; after the others, so a task naming no files
/// can follow a task "Task N" marked); then, when git's uncommitted paths are known (`dirty`,
/// from the repo's top), those being built (`mark_working`), and the next one in progress.
pub fn mark_done(
    tasks: &mut [PlanTask],
    md: &str,
    commits: &[GitCommit],
    dirty: Option<&[String]>,
) {
    let subjects: Vec<(String, String)> = commits
        .iter()
        .map(|c| (c.hash.clone(), c.subject.clone()))
        .collect();
    let touched: Vec<(String, Vec<String>)> = commits
        .iter()
        .map(|c| (c.hash.clone(), c.files.clone()))
        .collect();
    match_planned(tasks, &subjects, &planned_subjects(md));
    match_named(tasks, &subjects);
    let files = task_files(md);
    match_files(tasks, &touched, &files);
    if let Some(dirty) = dirty {
        mark_working(tasks, &files, dirty);
    }
    mark_building(tasks);
}

/// The tasks not done by the files they name (`files`, by task) and git's uncommitted paths
/// (chore 36): one whose own files change is ◐, any other ○ (some boxes ticked early is no
/// building). A file an earlier unfinished task names too is that task's. A plan naming no
/// files keeps its boxes' word.
fn mark_working(tasks: &mut [PlanTask], files: &[Vec<String>], dirty: &[String]) {
    if files.iter().all(Vec::is_empty) {
        return;
    }
    let same = |a: &str, b: &str| names_file(a, b) || names_file(b, a);
    let mut claimed: Vec<&String> = Vec::new();
    for (k, task) in tasks.iter_mut().enumerate() {
        if matches!(task.state, TaskState::Done { .. }) {
            continue;
        }
        let named = files.get(k).map_or(&[][..], Vec::as_slice);
        let changing = named
            .iter()
            .any(|f| dirty.iter().any(|p| names_file(p, f)) && !claimed.iter().any(|c| same(c, f)));
        task.state = if changing {
            TaskState::Building
        } else {
            TaskState::Next
        };
        claimed.extend(named);
    }
}

/// The uncommitted paths that can mark a plan's tasks (from `git status --porcelain=v1 -z`'s
/// `out`, run at the repo's `top`): every one but the plan file itself (`plan`), which changes
/// as its boxes are ticked.
pub fn plan_dirty(top: &std::path::Path, plan: &std::path::Path, out: &str) -> Vec<String> {
    crate::changed_files::porcelain(out)
        .into_iter()
        .map(|(_, path)| path)
        .filter(|path| top.join(path) != plan)
        .collect()
}

/// `git log --name-only --format=%x1e%h%x09%ct%x09%s`'s output as commits (a record each,
/// its changed paths on the lines after its header).
pub fn parse_log(out: &str) -> Vec<GitCommit> {
    out.split('\u{1e}')
        .filter_map(|record| {
            let mut lines = record.lines();
            let mut parts = lines.next()?.splitn(3, '\t');
            let hash = parts.next()?.to_string();
            let at = parts.next()?.parse::<i64>().ok()?;
            let subject = parts.next()?.to_string();
            let files = lines
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_string)
                .collect();
            Some(GitCommit {
                hash,
                subject,
                at,
                files,
            })
        })
        .collect()
}

/// The tasks to show, given a finished plan hidden after your next message (`done`): none while
/// the list is still that one; the list, and `done` forgotten, once it changes (the review: a
/// finished plan came straight back after the next message).
pub fn after_done(done: &mut Option<Vec<PlanTask>>, tasks: Vec<PlanTask>) -> Vec<PlanTask> {
    match done {
        Some(finished) if *finished == tasks => Vec::new(),
        Some(_) => {
            *done = None;
            tasks
        }
        None => tasks,
    }
}

/// The task being built, as `(number, of)` for the status line's `Task 5/6`.
pub fn building(tasks: &[PlanTask]) -> Option<(usize, usize)> {
    if !shows(tasks) {
        return None;
    }
    let at = tasks.iter().position(|t| t.state == TaskState::Building)?;
    Some((at + 1, tasks.len()))
}

/// Whether the list is worth the burger tab.
pub fn shows(tasks: &[PlanTask]) -> bool {
    tasks.len() >= MIN_TASKS
}

#[cfg(test)]
mod real_plans;

#[cfg(test)]
#[path = "plan_progress_tests.rs"]
mod tests;
