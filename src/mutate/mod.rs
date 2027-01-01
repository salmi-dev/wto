//! Mutating command implementations (issue #14): filesystem/git side
//! effects for commands that create or change managed-repository state, as
//! opposed to [`crate::status`]'s read-only reporting. This tree holds
//! [`init`] and [`clone`]; later #14 slices (`new`, `create`, `tmux`,
//! `close`) are expected to add sibling modules here, each owning its own
//! command's side effects, without redesigning this tree's shape.
//! [`support`] holds argv-building and failure-classification logic shared
//! by every mutating command so later slices do not grow independently
//! maintained copies of it; `main_worktree` holds the default-branch-
//! detection and main-worktree-creation step `clone` uses, which the later
//! `new`/`create` slices are expected to reuse rather than duplicate;
//! [`prompt`] holds the interactive prompt/output port `clone` introduces
//! for its own directory prompt and main-worktree confirmation, which the
//! later `new`/`create`/`close` slices are expected to reuse for their own
//! session and risk confirmations.
//!
//! Every external process this tree starts runs through
//! [`crate::process::run`] (the single spawn point); no module under
//! `mutate` ever constructs a `std::process::Command` directly.

pub mod clone;
pub mod init;
mod main_worktree;
pub mod prompt;
mod support;
