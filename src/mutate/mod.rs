//! Mutating command implementations (issue #14): filesystem/git side
//! effects for commands that create or change managed-repository state,
//! as opposed to [`crate::status`]'s read-only reporting. This tree starts
//! with [`init`] only; later #14 slices (`clone`, `new`, `create`, `tmux`,
//! `close`) are expected to add sibling modules here, each owning its own
//! command's side effects, without redesigning this tree's shape.
//!
//! Every external process this tree starts runs through
//! [`crate::process::run`] (the single spawn point); no module under
//! `mutate` ever constructs a `std::process::Command` directly.

pub mod init;
