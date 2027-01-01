//! Mutating command implementations (issue #14): filesystem/git side
//! effects for commands that create or change managed-repository state, as
//! opposed to [`crate::status`]'s read-only reporting. This tree holds
//! [`init`], [`clone`], [`new`], [`create`], and [`tmux`]; the final #14
//! mutating slice (`close`) is expected to add a sibling module here, owning
//! its own side effects without redesigning this tree's shape.
//! [`support`] holds argv-building and failure-classification logic shared
//! by every mutating command so later slices do not grow independently
//! maintained copies of it; `main_worktree` holds the default-branch-
//! detection and main-worktree-creation step `clone` uses, which the later
//! `new`/`create` slices are expected to reuse rather than duplicate;
//! [`prompt`] holds the interactive prompt/output port introduced for mutating
//! commands that read stdin/write stderr; `session` holds reusable tmux
//! session primitives (`list-sessions`, path identity, naming/numbering,
//! detached creation, attach/switch) used first by `tmux` and intended for
//! later `new`/`create`/`close` reuse.
//!
//! Every external process this tree starts runs through
//! [`crate::process::run`] (the single spawn point); no module under
//! `mutate` ever constructs a `std::process::Command` directly.

pub mod clone;
pub mod close;
pub mod create;
pub mod init;
mod main_worktree;
pub mod new;
pub mod prompt;
mod session;
mod support;
pub mod tmux;
