//! The right sidebar's Worktrees panel (M11bm): every working folder of the open git project, who works in each and what
//! it holds that the default branch doesn't.
//!
//! Must not: judge what may be deleted, or run git's deletes itself (`fuxx_git::worktrees`).

// Until the tab itself uses it (M11bm, Task 3).
#[allow(dead_code)]
mod seats;
