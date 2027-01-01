//! Shared helpers for mutating commands (#14): the `mkdir -p <target>` and
//! `git --git-dir=<bare> config remote.origin.fetch ...` invocations both
//! [`crate::mutate::init`] and [`crate::mutate::clone`] issue byte-for-byte
//! identically, `.bare`/`<repo>-main` path derivation from a resolved base
//! directory, the `command -v`-style dependency probe, and step-failure
//! classification (a real exit code, the POSIX `128 + signal` convention
//! for a signal-terminated child, or the process runner's own redacted
//! classification when neither exists — never a fabricated placeholder).
//!
//! Extracted from `init` (#14's first mutating slice) so later slices do
//! not grow independently maintained copies of this argv-building and
//! failure-classification logic (a drift risk AGENTS.md's "prefer focused
//! modules... avoid accumulating unrelated logic" guidance argues
//! against). Every invocation this module builds is run through
//! [`crate::process::run`] by its caller (the single spawn point); this
//! module never calls it directly itself except in [`run_step`].

use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::cli::style::{self, GREEN, RED};
use crate::process::{
    Environment, InputStream, OutputStream, ProcessError, ProcessInvocation, WorkingDirectory,
    run as run_process,
};

/// The `Environment::Inherit` policy shared by every mutating-command
/// invocation: the inherited process environment plus `extra_env` (empty
/// in production; tests use it for the fake-child fixture's own control
/// variables).
pub fn inherited_env(extra_env: &[(OsString, OsString)]) -> Environment {
    Environment::Inherit {
        set: extra_env.to_vec(),
        unset: Vec::new(),
    }
}

/// Reports whether `program` can be executed, mirroring the shell's
/// `command -v` check (R-STR-04): a name containing `/` is checked
/// directly as a path; a bare name is looked up in each `PATH` directory.
/// Never spawns a process — this is a filesystem probe only, independent
/// of `src/process/runner.rs`'s single spawn point.
pub fn command_available(program: &OsStr) -> bool {
    if program.as_bytes().contains(&b'/') {
        return is_executable_file(Path::new(program));
    }

    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };

    std::env::split_paths(&path_var).any(|dir| is_executable_file(&dir.join(program)))
}

/// Returns whether `path` is a regular file with at least one executable
/// permission bit set, the same acceptance `command -v`/`PATH` search
/// uses.
fn is_executable_file(path: &Path) -> bool {
    fs::metadata(path)
        .map(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

/// Builds `--git-dir=<bare>`, matching `src/status/worktree.rs`'s own
/// `git_dir_arg` convention (one argument, not two).
pub fn git_dir_arg(bare: &Path) -> OsString {
    let mut arg = OsString::from("--git-dir=");
    arg.push(bare.as_os_str());
    arg
}

/// Derives the `.bare` path from a resolved base directory (R-LAY-02,
/// R-LAY-06).
pub fn bare_path(base_dir: &Path) -> PathBuf {
    base_dir.join(".bare")
}

/// Derives the `<repo>-main` main-worktree path from a resolved base
/// directory, where `<repo>` is the base directory's basename (R-LAY-02,
/// R-LAY-06).
pub fn main_worktree_path(base_dir: &Path) -> PathBuf {
    let repo_name = base_dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    base_dir.join(format!("{repo_name}-main"))
}

/// `mkdir -p <target>` (R-DEL-01, R-DEL-02): creates a missing target
/// directory as a discrete argv invocation, so a failure carries a real
/// child exit code instead of a fabricated one.
pub fn mkdir_invocation(
    mkdir_program: &OsStr,
    target: &Path,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "mkdir",
        "create-target-directory",
        mkdir_program.to_os_string(),
        vec![OsString::from("-p"), target.as_os_str().to_os_string()],
        WorkingDirectory::Inherit,
        inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    )
}

/// `git --git-dir=<bare> config remote.origin.fetch
/// '+refs/heads/*:refs/remotes/origin/*'` (R-LAY-06): both `init` and
/// `clone` issue this exact invocation to configure the managed
/// repository's fetch refspec.
pub fn config_fetch_invocation(
    git_program: &OsStr,
    bare: &Path,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "config-fetch-refspec",
        git_program.to_os_string(),
        vec![
            git_dir_arg(bare),
            OsString::from("config"),
            OsString::from("remote.origin.fetch"),
            OsString::from("+refs/heads/*:refs/remotes/origin/*"),
        ],
        WorkingDirectory::Inherit,
        inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    )
}

/// Runs one step's invocation, mapping any failure to a [`StepFailure`]
/// (R-STR-02): the failing step's captured stderr, exactly as the shell's
/// inherited stream would have shown it live, plus the `Failed to <action>
/// (exit N).` sentence from [`step_failure_message`] (R-DEL-02).
pub fn run_step(action: &str, invocation: ProcessInvocation) -> Result<(), StepFailure> {
    run_process(&invocation)
        .map(|_| ())
        .map_err(|error| step_failure(action, &error))
}

/// A failed step's two reportable parts, kept separate so the caller can
/// reproduce the shell's exact stream order: the child's own captured
/// stderr first, unprefixed (the shell's `run_step` inherits the child's
/// stderr directly, so it appears as-is while the command runs), then
/// this module's own `Failed to <action> (exit N).` sentence (the shell's
/// `die()` message), never the other way around.
#[cfg_attr(test, derive(Debug))]
pub struct StepFailure {
    /// The failing step's captured stderr, already newline-terminated
    /// when non-empty, empty when the step produced none.
    pub captured_stderr: String,
    /// The `Failed to <action> (exit N).` sentence, not yet wrapped in
    /// the colored `error` line.
    pub message: String,
}

/// Extracts a failed invocation's captured stderr as a string, already
/// newline-terminated when non-empty, empty when the step produced none
/// (or when no child-process output exists at all, for example a
/// missing-executable failure). Used by [`step_failure`] and by `clone`'s
/// own `for-each-ref` step, which reports a flat, step-specific message
/// instead of going through [`run_step`] (R-DEL-02: child stderr SHALL be
/// visible to the user even on that divergent-wording path).
pub fn captured_stderr_text(error: &ProcessError) -> String {
    match error.output() {
        Some(output) => {
            let text = String::from_utf8_lossy(&output.stderr).into_owned();
            if text.is_empty() || text.ends_with('\n') {
                text
            } else {
                format!("{text}\n")
            }
        }
        None => String::new(),
    }
}

/// Builds a [`StepFailure`] from a failed step's [`ProcessError`]: its
/// captured stderr bytes, if any, and the `Failed to <action> ...`
/// sentence rendered by [`step_failure_message`].
fn step_failure(action: &str, error: &ProcessError) -> StepFailure {
    StepFailure {
        captured_stderr: captured_stderr_text(error),
        message: step_failure_message(action, error),
    }
}

/// Renders a failed step's `Failed to <action> ...` sentence from its
/// [`ProcessError`] (R-STR-02), never the placeholder text `(exit
/// unknown)`: a real exit code when one was observed
/// ([`ProcessError::exit_code`]) covers every ordinary step failure (a
/// nonzero `git`/`mkdir` exit). A child terminated by a Unix signal
/// instead ([`ProcessError::signal`]) has no exit code at all, so the
/// sentence uses the POSIX convention `128 + signal` — the same number a
/// shell's own `$?` would show after the same termination — keeping the
/// `(exit N).` shape with a deterministic, non-fabricated number rather
/// than inventing one. Every other case (an invalid invocation, an
/// unusable working directory, a missing executable despite an upfront
/// dependency check, or another failure before any child ran at all) has
/// neither an exit code nor a signal, because no child process produced
/// either; these are reported with the runner's own redacted failure
/// classification (`ProcessError`'s `Display`, which the
/// `process-error-model` contract guarantees never carries argv,
/// environment, working-directory, or captured-output text) instead of a
/// fabricated `(exit N).`.
pub fn step_failure_message(action: &str, error: &ProcessError) -> String {
    if let Some(code) = error.exit_code() {
        return format!("Failed to {action} (exit {code}).");
    }
    if let Some(signal) = error.signal() {
        return format!("Failed to {action} (exit {}).", 128 + signal);
    }
    format!("Failed to {action}: {error}.")
}

/// Renders an `error <message>` line (R-STR-03) with only the `error`
/// label colored, matching the shell `die()` helper. One shared
/// implementation for every mutating command instead of each duplicating
/// it (`src/cli/mod.rs` has its own copy for the dispatcher's own
/// grammar/usage errors, which do not depend on this module).
pub fn error_line(color: bool, message: &str) -> String {
    format!("{} {message}\n", style::style(color, RED, "error"))
}

/// Renders an `ok <message>` line (the shell `success()` helper's exact
/// shape, with no trailing newline — callers add their own, matching
/// `init`'s existing convention of composing multiple lines) with only
/// the `ok` label colored.
pub fn success_text(color: bool, message: &str) -> String {
    format!("{} {message}", style::style(color, GREEN, "ok"))
}
