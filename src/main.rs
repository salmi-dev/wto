//! `wto` is a command-line tool for managing Git worktrees and related operations.
//! The binary entry point wires feature modules; reusable process APIs live in `process`.

#[allow(dead_code)] // Used by #13 when command implementations adopt the process runner.
mod process;

fn main() {}

#[cfg(test)]
#[path = "main/tests.rs"]
mod tests;
