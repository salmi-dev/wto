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
//! step sequence).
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
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::cli::Outcome;
use crate::cli::style::{self, BOLD, GREEN, RED};
use crate::process::{
    Environment, InputStream, OutputStream, ProcessError, ProcessInvocation, WorkingDirectory,
    run as run_process,
};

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
        if let Err(failure) = run_step(&action, mkdir_invocation(mkdir_program, &target, extra_env))
        {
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

    let repo_name = base_dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let bare = base_dir.join(".bare");
    let main_worktree_path = base_dir.join(format!("{repo_name}-main"));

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
            config_fetch_invocation(git_program, &bare, extra_env),
        ),
        (
            format!("create main worktree at '{}'", main_worktree_path.display()),
            worktree_add_invocation(git_program, &bare, &main_worktree_path, extra_env),
        ),
    ];

    for (action, invocation) in steps {
        if let Err(failure) = run_step(&action, invocation) {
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

/// Reports whether `program` can be executed, mirroring the shell's
/// `command -v` check (R-STR-04): a name containing `/` is checked
/// directly as a path; a bare name is looked up in each `PATH` directory.
/// Never spawns a process — this is a filesystem probe only, independent
/// of `src/process/runner.rs`'s single spawn point.
fn command_available(program: &OsStr) -> bool {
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

/// Runs one step's invocation, mapping any failure to a [`StepFailure`]
/// (R-STR-02): the failing step's captured stderr, exactly as the shell's
/// inherited stream would have shown it live, plus the `Failed to <action>
/// (exit N).` sentence that the caller wraps in a colored `error` line
/// (R-DEL-02; see [`step_err`] for the resulting stream order).
fn run_step(action: &str, invocation: ProcessInvocation) -> Result<(), StepFailure> {
    run_process(&invocation)
        .map(|_| ())
        .map_err(|error| step_failure(action, &error))
}

/// A failed step's two reportable parts, kept separate so the caller can
/// reproduce the shell's exact stream order: the child's own captured
/// stderr first, unprefixed (the shell's `run_step` inherits the child's
/// stderr directly, so it appears as-is while the command runs), then
/// this module's own `error Failed to <action> (exit N).` line (the
/// shell's `die()` message), never the other way around.
struct StepFailure {
    /// The failing step's captured stderr, already newline-terminated when
    /// non-empty, empty when the step produced none.
    captured_stderr: String,
    /// The `Failed to <action> (exit N).` sentence, not yet wrapped in the
    /// colored `error` line.
    message: String,
}

/// Builds a [`StepFailure`] from a failed step's [`ProcessError`]: its captured stderr bytes,
/// if any, and the `Failed to <action> ...` sentence rendered by
/// [`step_failure_message`].
fn step_failure(action: &str, error: &ProcessError) -> StepFailure {
    let captured_stderr = match error.output() {
        Some(output) => {
            let text = String::from_utf8_lossy(&output.stderr).into_owned();
            if text.is_empty() || text.ends_with('\n') {
                text
            } else {
                format!("{text}\n")
            }
        }
        None => String::new(),
    };
    StepFailure {
        captured_stderr,
        message: step_failure_message(action, error),
    }
}

/// Renders a failed step's `Failed to <action> ...` sentence from its [`ProcessError`]
/// (R-STR-02), never the placeholder text `(exit unknown)`: a real exit code when one was
/// observed ([`ProcessError::exit_code`]) covers every ordinary step failure (a nonzero `git`
/// or `mkdir` exit). A child terminated by a Unix signal instead ([`ProcessError::signal`])
/// has no exit code at all, so the sentence uses the POSIX convention `128 + signal` — the same
/// number a shell's own `$?` would show after the same termination — keeping the `(exit N).`
/// shape with a deterministic, non-fabricated number rather than inventing one. Every other
/// case (an invalid invocation, an unusable working directory, a missing executable despite
/// this module's upfront `git` dependency check, or another failure before any child ran at
/// all) has neither an exit code nor a signal, because no child process produced either; these
/// are reported with the runner's own redacted failure classification
/// (`ProcessError`'s `Display`, which the `process-error-model` contract guarantees never
/// carries argv, environment, working-directory, or captured-output text) instead of a
/// fabricated `(exit N).`.
fn step_failure_message(action: &str, error: &ProcessError) -> String {
    if let Some(code) = error.exit_code() {
        return format!("Failed to {action} (exit {code}).");
    }
    if let Some(signal) = error.signal() {
        return format!("Failed to {action} (exit {}).", 128 + signal);
    }
    format!("Failed to {action}: {error}.")
}

/// The `Environment::Inherit` policy shared by every invocation this
/// module issues: the inherited process environment plus `extra_env`
/// (empty in production; tests use it for the fake-child fixture's own
/// control variables), mirroring the same helper `src/status` submodules
/// each define for their own invocations.
fn inherited_env(extra_env: &[(OsString, OsString)]) -> Environment {
    Environment::Inherit {
        set: extra_env.to_vec(),
        unset: Vec::new(),
    }
}

/// `mkdir -p <target>` (R-DEL-01, R-DEL-02): creates a missing target
/// directory as a discrete argv invocation, so a failure carries a real
/// child exit code instead of a fabricated one.
fn mkdir_invocation(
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

/// Builds `--git-dir=<bare>`, matching `src/status/worktree.rs`'s own
/// `git_dir_arg` convention (one argument, not two).
fn git_dir_arg(bare: &Path) -> OsString {
    let mut arg = OsString::from("--git-dir=");
    arg.push(bare.as_os_str());
    arg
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

/// `git --git-dir=<bare> config remote.origin.fetch
/// '+refs/heads/*:refs/remotes/origin/*'` (R-LAY-06), the second of the
/// three `git` steps, in the shell's exact order (`wto:1411`).
fn config_fetch_invocation(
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
    format!("{} {message}\n", style::style(color, RED, "error"))
}

/// Renders an `ok <message>` line (the shell `success()` helper's exact
/// shape) with only the `ok` label colored.
fn success_text(color: bool, message: &str) -> String {
    format!("{} {message}", style::style(color, GREEN, "ok"))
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
