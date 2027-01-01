//! `init [directory]` (the `rust-cli-init` capability): creates a new
//! managed repository — a bare Git repository plus an orphan `main`
//! worktree — at a target directory. This is the first #14 mutating
//! command; it establishes the call pattern later slices (`clone`, `new`,
//! `create`, `tmux`, `close`) reuse: every external step is one discrete
//! argv invocation through [`crate::process::run`] (never a direct
//! `std::process::Command`, never a shell string), pre-mutation safety
//! checks run before any step, and a failed step is reported with its
//! real exit code and no rollback of a step that already completed
//! (R-SAF-06's "no silent atomicity" principle, applied to `init`'s own
//! step sequence). Shared argv-building and failure-classification logic
//! lives in [`crate::mutate::support`], which [`crate::mutate::clone`]
//! (#14's second mutating slice) also calls.
//!
//! Behavior mirrors the shell oracle's `cmd_init` exactly: a missing
//! `git` dependency check first (R-STR-04), then target-directory
//! creation via a `mkdir -p` invocation when the target does not already
//! exist as a directory (R-DEL-01, R-DEL-02 — not `std::fs::create_dir_all`,
//! so a creation failure carries a real child exit code), then refusal to
//! replace an existing `.bare` or main-worktree path (R-LAY-06, R-SAF-05),
//! then the three `git` steps that create the bare repository, configure
//! its fetch refspec, and add the orphan `main` worktree (R-LAY-02,
//! R-LAY-06, R-DEL-02), and finally two `ok` lines on stderr (R-STR-01).

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

use crate::cli::Outcome;
use crate::cli::style::{self, BOLD};
#[cfg(test)]
use crate::mutate::support::step_failure_message;
use crate::mutate::support::{self, StepFailure, command_available, git_dir_arg, success_text};
#[cfg(test)]
use crate::process::run as run_process;
use crate::process::{Environment, InputStream, OutputStream, ProcessInvocation, WorkingDirectory};

/// `Missing dependency: git. Run 'wto version' to check dependencies.`
/// (R-STR-04), checked before any mutation, including target-directory
/// creation.
const MISSING_GIT: &str = "Missing dependency: git. Run 'wto version' to check dependencies.";

/// Runs `init [directory]` end to end and returns the outcome: `color`
/// controls styling of the bold path segments in the two success messages
/// (R-TTY-03); `git_program` and `mkdir_program` are the executables to
/// invoke (production passes the literal `git`/`mkdir` names, tests inject
/// the tracked fake-child fixture); `extra_env` carries any additional
/// environment variables applied to every invocation (empty in production,
/// used by tests to pass the fake-child fixture's own control variables).
///
/// Argument-count validation (`init a b` is a usage error) happens in
/// `src/cli/mod.rs` before this function is called; `target_arg` is
/// `None` (use the current directory) or the single directory argument.
pub fn run(
    target_arg: Option<&OsStr>,
    color: bool,
    git_program: &OsStr,
    mkdir_program: &OsStr,
    extra_env: &[(OsString, OsString)],
) -> Outcome {
    if !command_available(git_program) {
        return err(color, MISSING_GIT);
    }

    let target = resolve_target(target_arg);

    if !target.is_dir() {
        let action = format!("create target directory '{}'", target.display());
        if let Err(failure) = support::run_step(
            &action,
            support::mkdir_invocation(mkdir_program, &target, extra_env),
        ) {
            return step_err(color, failure);
        }
    }

    let base_dir = match fs::canonicalize(&target) {
        Ok(path) => path,
        Err(_) => {
            return err(
                color,
                &format!("Failed to resolve target directory '{}'.", target.display()),
            );
        }
    };

    let bare = support::bare_path(&base_dir);
    let main_worktree_path = support::main_worktree_path(&base_dir);

    if bare.exists() {
        return err(
            color,
            &format!("Bare repository already exists: {}", bare.display()),
        );
    }
    if main_worktree_path.exists() {
        return err(
            color,
            &format!(
                "Main worktree path already exists: {}",
                main_worktree_path.display()
            ),
        );
    }

    let steps = [
        (
            format!("initialize bare repository at '{}'", bare.display()),
            init_bare_invocation(git_program, &bare, extra_env),
        ),
        (
            "configure origin fetch refspec".to_string(),
            support::config_fetch_invocation(git_program, &bare, extra_env),
        ),
        (
            format!("create main worktree at '{}'", main_worktree_path.display()),
            worktree_add_invocation(git_program, &bare, &main_worktree_path, extra_env),
        ),
    ];

    for (action, invocation) in steps {
        if let Err(failure) = support::run_step(&action, invocation) {
            return step_err(color, failure);
        }
    }

    Outcome {
        stdout: String::new(),
        stderr: format!(
            "{}\n{}\n",
            success_text(
                color,
                &format!(
                    "wto repository initialized at {}",
                    style::style(color, BOLD, &base_dir.display().to_string())
                ),
            ),
            success_text(
                color,
                &format!(
                    "main worktree created at {}",
                    style::style(color, BOLD, &main_worktree_path.display().to_string())
                ),
            ),
        ),
        exit_code: 0,
    }
}

/// Resolves the `init [directory]` target: `None` (no argument) targets
/// the current directory with the literal `.`, matching the shell's
/// `target=${1:-.}` default exactly, so the directory-creation and
/// existing-path checks below resolve against the real process working
/// directory the same way the shell's `mkdir -p "$target"`/`cd
/// "$target"` do, without this module reading `std::env::current_dir`
/// itself.
fn resolve_target(target_arg: Option<&OsStr>) -> PathBuf {
    target_arg
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The `Environment::Inherit` policy shared by every invocation this
/// module issues: delegates to [`crate::mutate::support::inherited_env`],
/// shared with `clone`.
fn inherited_env(extra_env: &[(OsString, OsString)]) -> Environment {
    support::inherited_env(extra_env)
}

/// `git init --bare --initial-branch=main <bare>` (R-LAY-06), the first of
/// the three `git` steps, in the shell's exact order (`wto:1410`).
fn init_bare_invocation(
    git_program: &OsStr,
    bare: &Path,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "init-bare",
        git_program.to_os_string(),
        vec![
            OsString::from("init"),
            OsString::from("--bare"),
            OsString::from("--initial-branch=main"),
            bare.as_os_str().to_os_string(),
        ],
        WorkingDirectory::Inherit,
        inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    )
}

/// `git --git-dir=<bare> worktree add --orphan -b main <path>`
/// (R-LAY-02, R-LAY-06), the third of the three `git` steps, in the
/// shell's exact order (`wto:1412`).
fn worktree_add_invocation(
    git_program: &OsStr,
    bare: &Path,
    main_worktree_path: &Path,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "worktree-add-orphan",
        git_program.to_os_string(),
        vec![
            git_dir_arg(bare),
            OsString::from("worktree"),
            OsString::from("add"),
            OsString::from("--orphan"),
            OsString::from("-b"),
            OsString::from("main"),
            main_worktree_path.as_os_str().to_os_string(),
        ],
        WorkingDirectory::Inherit,
        inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    )
}

/// Renders an `error <message>` line (R-STR-03) with only the `error`
/// label colored, matching `src/cli/mod.rs`'s own `error_line` (duplicated
/// here, not shared, because that helper reads a whole `Context` this
/// leaf module does not otherwise need).
fn error_line(color: bool, message: &str) -> String {
    format!("{} {message}\n", style::style(color, style::RED, "error"))
}

/// Builds the failure `Outcome` for a failed step (R-STR-01, R-STR-02):
/// stdout empty, exit 1, and on stderr the step's captured child output
/// first (unprefixed), then the colored `error Failed to <action> (exit
/// N).` line — the shell's exact visual order (inherited child stderr,
/// then the `die()` message), never the reverse.
fn step_err(color: bool, failure: StepFailure) -> Outcome {
    Outcome {
        stdout: String::new(),
        stderr: format!(
            "{}{}",
            failure.captured_stderr,
            error_line(color, &failure.message)
        ),
        exit_code: 1,
    }
}

/// Builds the failure `Outcome` for a pre-mutation check that has no
/// child-process output to surface (missing dependency, existing-path
/// refusal, target-resolution failure): stdout empty, the rendered
/// `error` line on stderr, exit 1 (R-STR-01, R-STR-02).
fn err(color: bool, message: &str) -> Outcome {
    Outcome {
        stdout: String::new(),
        stderr: error_line(color, message),
        exit_code: 1,
    }
}

#[cfg(test)]
#[path = "init/tests.rs"]
mod tests;
