//! `clone [-y] <git-url> [directory]` (the `rust-cli-clone` capability):
//! bare-clones a repository into `.bare`, cleans up local refs, and
//! optionally creates the main worktree. This is the second #14 mutating
//! command; it reuses `init`'s shared step-running and path-derivation
//! helpers ([`crate::mutate::support`]) and the standalone default-branch/
//! main-worktree module ([`crate::mutate::main_worktree`]), and introduces
//! the interactive prompt/output port ([`crate::mutate::prompt`]) that
//! later #14 slices (`new`, `create`, `close`) will also need for their
//! own session and risk confirmations.
//!
//! Behavior mirrors the shell oracle's `cmd_clone` exactly (`wto:1418-
//! 1471`): leading `-y`/`-f`/`--` parsing (`clone`'s own `-f` has no
//! effect and does not imply `-y`, unlike a leading `-f` before the
//! subcommand, R-GRM-02), a missing `git` dependency check, a required
//! URL, a directory argument or an interactive prompt (never skipped by
//! `-y` alone — only an explicit directory argument skips it, since the
//! shell's own `prompt_text` helper never consults `ASSUME_YES`), the
//! existing-path and target-directory-creation safety checks `init`
//! already established, the six-step bare-clone-and-cleanup sequence, and
//! the optional main-worktree confirmation with its own default-branch
//! detection and creation (R-LAY-05, R-LAY-02).

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

use crate::cli::Outcome;
use crate::cli::style::{self, BLUE, BOLD};
use crate::mutate::main_worktree::{self, MainWorktreeError};
use crate::mutate::prompt::{PromptError, Prompter};
use crate::mutate::support::{self, StepFailure};
use crate::process::{
    InputStream, OutputStream, ProcessInvocation, WorkingDirectory, run as run_process,
};

/// `Missing dependency: git. Run 'wto version' to check dependencies.`
/// (R-STR-04), checked before any mutation. `gh` is NOT a hard dependency
/// for `clone`; its absence or failure during the optional main-worktree
/// step's default-branch detection is tolerated (R-STR-04 lists `gh`
/// only for `create`).
const MISSING_GIT: &str = "Missing dependency: git. Run 'wto version' to check dependencies.";

/// Runs `clone [-y] <git-url> [directory]` end to end and returns the
/// outcome.
///
/// `args` is `clone`'s own catch-all trailing arguments (R-GRM-07's
/// argument-count check does not apply to `clone`, unlike `init`, so no
/// validation happens before this function is called). `leading_assume_yes`
/// carries the already-parsed top-level `-y`/`-f` flags (R-GRM-02: a
/// leading `-f` before the subcommand also implies `-y`); `clone`'s own
/// leading flags are parsed from `args` itself inside this function (its
/// own `-f` has no such effect). `color` controls styling (R-TTY-03).
/// `git_program`/`gh_program`/`mkdir_program` are the executables to
/// invoke (production passes the literal names, tests inject the tracked
/// fake-child fixture). `extra_env` carries any additional environment
/// variables applied to every invocation (empty in production, used by
/// tests to pass the fake-child fixture's own control variables).
/// `prompter` is the injected interactive prompt/output port (production
/// passes a real [`crate::mutate::prompt::StdPrompter`], tests inject a
/// recording test double); every one of `clone`'s own stderr bytes is
/// written through it immediately, so the returned `Outcome`'s
/// `stdout`/`stderr` are always empty (R-STR-01) — only the exit code is
/// load-bearing.
#[allow(clippy::too_many_arguments)]
pub fn run(
    args: Vec<OsString>,
    leading_assume_yes: bool,
    color: bool,
    git_program: &OsStr,
    gh_program: &OsStr,
    mkdir_program: &OsStr,
    extra_env: &[(OsString, OsString)],
    prompter: &mut dyn Prompter,
) -> Outcome {
    let (clone_yes, remaining) = parse_leading_flags(args);
    let assume_yes = leading_assume_yes || clone_yes;

    if !support::command_available(git_program) {
        return err_now(color, prompter, MISSING_GIT);
    }

    let repo = match remaining.first() {
        Some(value) if !value.is_empty() => value.clone(),
        _ => return err_now(color, prompter, "Missing git URL."),
    };
    let repo_display = repo.to_string_lossy().into_owned();

    let target = match remaining.get(1) {
        Some(value) => value.clone(),
        None => {
            let default_name = derive_default_name(&repo_display);
            match prompter.ask_text(color, "Directory/basedir", &default_name) {
                Ok(answer) => OsString::from(answer),
                Err(error) => return prompt_err_outcome(color, prompter, error),
            }
        }
    };

    if target.is_empty() {
        return err_now(color, prompter, "Directory is required.");
    }

    let target_path = PathBuf::from(&target);
    if target_path.exists() {
        return err_now(
            color,
            prompter,
            &format!("Path already exists: {}", target_path.display()),
        );
    }

    let mkdir_action = format!("create target directory '{}'", target_path.display());
    if let Err(failure) = support::run_step(
        &mkdir_action,
        support::mkdir_invocation(mkdir_program, &target_path, extra_env),
    ) {
        return step_err_now(color, prompter, failure);
    }

    let base_dir = match fs::canonicalize(&target_path) {
        Ok(path) => path,
        Err(_) => {
            return err_now(
                color,
                prompter,
                &format!(
                    "Failed to resolve target directory '{}'.",
                    target_path.display()
                ),
            );
        }
    };

    let bare = support::bare_path(&base_dir);

    if let Err(outcome) = write_or_abort(
        color,
        prompter,
        &info_text(color, &format!("cloning {repo_display}")),
    ) {
        return outcome;
    }

    let steps = [
        (
            format!("clone bare repository into '{}'", bare.display()),
            clone_bare_invocation(git_program, &repo, &bare, extra_env),
        ),
        (
            "configure origin fetch refspec".to_string(),
            support::config_fetch_invocation(git_program, &bare, extra_env),
        ),
        (
            "fetch origin branches".to_string(),
            fetch_prune_invocation(git_program, &bare, extra_env),
        ),
    ];
    for (action, invocation) in steps {
        if let Err(failure) = support::run_step(&action, invocation) {
            return step_err_now(color, prompter, failure);
        }
    }

    match run_process(&for_each_ref_invocation(git_program, &bare, extra_env)) {
        Ok(output) => {
            let refs_text = String::from_utf8_lossy(&output.stdout).into_owned();
            for reference in refs_text.lines().filter(|line| !line.is_empty()) {
                let action = format!("delete local bare ref '{reference}'");
                if let Err(failure) = support::run_step(
                    &action,
                    update_ref_delete_invocation(git_program, &bare, reference, extra_env),
                ) {
                    return step_err_now(color, prompter, failure);
                }
            }
        }
        Err(error) => {
            // R-DEL-02: the failed step's own captured stderr is surfaced
            // even on this flat-message path, which has no `(exit N)`
            // suffix of its own (unlike every other step).
            let _ = prompter.write_stderr(&support::captured_stderr_text(&error));
            return err_now(color, prompter, "Failed to list local bare refs.");
        }
    }

    // `remote set-head origin -a`: both streams and its exit code are
    // discarded entirely, matching the shell's `>/dev/null 2>&1 || true`.
    let _ = run_process(&remote_set_head_invocation(git_program, &bare, extra_env));

    let success_message = support::success_text(
        color,
        &format!(
            "bare repository created at {}",
            style::style(color, BOLD, &bare.display().to_string())
        ),
    );
    if let Err(outcome) = write_or_abort(color, prompter, &format!("{success_message}\n")) {
        return outcome;
    }

    let create_main = if assume_yes {
        true
    } else {
        match prompter.confirm(color, "Create main worktree now?", true) {
            Ok(value) => value,
            Err(error) => return prompt_err_outcome(color, prompter, error),
        }
    };

    if create_main
        && let Err(error) =
            main_worktree::create_main_worktree(&base_dir, git_program, gh_program, extra_env)
    {
        return main_worktree_error_outcome(color, prompter, error);
    }

    Outcome {
        stdout: String::new(),
        stderr: String::new(),
        exit_code: 0,
    }
}

/// Renders a failed [`main_worktree::create_main_worktree`] result as the
/// documented error text: `Could not determine default branch.`
/// (R-LAY-05) for [`MainWorktreeError::NoDefaultBranch`], `Path already
/// exists: <path>` (R-SAF-05) for [`MainWorktreeError::PathExists`], or
/// the step's own `Failed to <action> ...` sentence (R-SAF-06) for
/// [`MainWorktreeError::Step`]. Factored out from [`run`] so each
/// variant's exact rendering is independently testable against a
/// synthesized error value, without needing the real filesystem
/// condition `create_main_worktree` itself detects (already covered
/// directly by `main_worktree`'s own tests).
fn main_worktree_error_outcome(
    color: bool,
    prompter: &mut dyn Prompter,
    error: MainWorktreeError,
) -> Outcome {
    match error {
        MainWorktreeError::NoDefaultBranch => {
            err_now(color, prompter, "Could not determine default branch.")
        }
        MainWorktreeError::PathExists(path) => err_now(
            color,
            prompter,
            &format!("Path already exists: {}", path.display()),
        ),
        MainWorktreeError::Step(failure) => step_err_now(color, prompter, failure),
    }
}

/// Parses `clone`'s own leading `-y`/`--yes`/`-f`/`--force`/`--` tokens
/// from its catch-all args (`wto:1419-1435`), hand-parsed exactly like
/// the shell's own `cmd_clone` loop: `-f`/`--force` here is accepted and
/// has no further effect — it does NOT imply `-y` at this position
/// (R-GRM-02; contrast the leading position before the subcommand, where
/// a leading `-f` does imply `-y`). A token that does not match any of
/// these (including one that is not valid UTF-8) stops flag parsing;
/// every token from that point on, including it, is positional. Returns
/// whether `-y`/`--yes` was seen, and the remaining positional arguments
/// (`<git-url>` and an optional `[directory]`).
fn parse_leading_flags(args: Vec<OsString>) -> (bool, Vec<OsString>) {
    let mut yes = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].to_str() {
            Some("-y") | Some("--yes") => {
                yes = true;
                index += 1;
            }
            Some("-f") | Some("--force") => {
                index += 1;
            }
            Some("--") => {
                index += 1;
                break;
            }
            _ => break,
        }
    }
    (yes, args[index..].to_vec())
}

/// Derives `clone`'s default directory name from the repo URL: the text
/// after the last `/`, with one trailing `.git` suffix stripped (the
/// shell's `default_name=${repo##*/}; default_name=${default_name%.git}`,
/// `wto:1440-1441`).
fn derive_default_name(repo: &str) -> String {
    let basename = repo.rsplit('/').next().unwrap_or(repo);
    basename
        .strip_suffix(".git")
        .unwrap_or(basename)
        .to_string()
}

/// `git clone --bare <repo> <bare>`: the first of the three uniform
/// bare-clone-and-cleanup steps, in the shell's exact order (`wto:1456`).
/// The shell's own `run_step` applies no redirection at all to this
/// invocation, so both streams are inherited from the real terminal
/// (R-STR-01's "child-process diagnostics SHALL pass through to stderr
/// unchanged"): a successful clone's own progress text (for example
/// `Cloning into bare repository '<bare>'...`) stays visible instead of
/// being captured and silently discarded on success. A failure's
/// `StepFailure::captured_stderr` is then empty by design (nothing was
/// captured to replay), since the user already saw it live.
fn clone_bare_invocation(
    git_program: &OsStr,
    repo: &OsStr,
    bare: &Path,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "clone-bare",
        git_program.to_os_string(),
        vec![
            OsString::from("clone"),
            OsString::from("--bare"),
            repo.to_os_string(),
            bare.as_os_str().to_os_string(),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    )
}

/// `git --git-dir=<bare> fetch origin --prune`: the third of the three
/// uniform bare-clone-and-cleanup steps (`wto:1458`). Unredirected in the
/// shell (`run_step`), so both streams are inherited, matching
/// [`clone_bare_invocation`]'s own rationale: `fetch`'s own progress text
/// (new/deleted remote-tracking refs, `--prune` removals) stays visible
/// on success instead of being captured and dropped.
fn fetch_prune_invocation(
    git_program: &OsStr,
    bare: &Path,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "fetch-prune",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("fetch"),
            OsString::from("origin"),
            OsString::from("--prune"),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    )
}

/// `git --git-dir=<bare> for-each-ref --format=%(refname) refs/heads`
/// (`wto:1459`): not run through [`support::run_step`] because its own
/// failure uses a flat, distinct message with no `(exit N)` suffix. The
/// shell captures only this step's stdout (`refs=$(...)`, needed to
/// enumerate local heads) while leaving stderr unredirected; stdout stays
/// [`OutputStream::Capture`] here for the same parsing reason, while
/// stderr is [`OutputStream::Inherit`] so a real failure's diagnostic
/// text (for example a corrupted repository) is still shown live, exactly
/// as the shell's own unredirected stderr would show it, before this
/// module's own flat `Failed to list local bare refs.` message.
fn for_each_ref_invocation(
    git_program: &OsStr,
    bare: &Path,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "for-each-ref-heads",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("for-each-ref"),
            OsString::from("--format=%(refname)"),
            OsString::from("refs/heads"),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Inherit,
    )
}

/// `git --git-dir=<bare> update-ref -d <reference>` (`wto:1463`): one
/// deletion per local head enumerated by `for-each-ref`. Unredirected in
/// the shell (`run_step`), so both streams are inherited, matching
/// [`clone_bare_invocation`]'s own rationale.
fn update_ref_delete_invocation(
    git_program: &OsStr,
    bare: &Path,
    reference: &str,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "update-ref-delete",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("update-ref"),
            OsString::from("-d"),
            OsString::from(reference),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    )
}

/// `git --git-dir=<bare> remote set-head origin -a` (`wto:1465`): its
/// result (success or failure) is entirely ignored by the caller, both
/// streams discarded, matching the shell's `>/dev/null 2>&1 || true`.
fn remote_set_head_invocation(
    git_program: &OsStr,
    bare: &Path,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "remote-set-head",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("remote"),
            OsString::from("set-head"),
            OsString::from("origin"),
            OsString::from("-a"),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Null,
        OutputStream::Null,
    )
}

/// Renders an `info <message>` line (the shell `info()` helper's exact
/// shape, `wto:68-70`) with only the `info` label colored, and a trailing
/// newline (unlike [`support::success_text`]/`error_line`, which compose
/// multiple lines themselves, this module's only `info` line is always
/// self-contained).
fn info_text(color: bool, message: &str) -> String {
    format!("{} {message}\n", style::style(color, BLUE, "info"))
}

/// Writes a plain progress/result message through `prompter` (R-STR-01),
/// aborting immediately with the standard prompt-I/O-failure outcome if
/// the write itself fails: any `write_stderr` failure is an immediate
/// command failure, not only a failed prompt (R-STR-02, D6).
fn write_or_abort(color: bool, prompter: &mut dyn Prompter, text: &str) -> Result<(), Outcome> {
    match prompter.write_stderr(text) {
        Ok(()) => Ok(()),
        Err(error) => Err(prompt_err_outcome(color, prompter, error)),
    }
}

/// Builds the failure `Outcome` for a pre-mutation check or a plain
/// failure that has no child-process output to surface (missing
/// dependency, missing URL, existing-path refusal, unusable directory,
/// target-resolution failure, the flat `for-each-ref` message, a
/// main-worktree default-branch/path-exists failure): writes the rendered
/// `error` line through `prompter` (best-effort: a write failure here is
/// swallowed rather than looping, matching the design's "no second
/// channel left to report it on"), exit 1 (R-STR-01, R-STR-02).
fn err_now(color: bool, prompter: &mut dyn Prompter, message: &str) -> Outcome {
    let _ = prompter.write_stderr(&support::error_line(color, message));
    Outcome {
        stdout: String::new(),
        stderr: String::new(),
        exit_code: 1,
    }
}

/// Builds the failure `Outcome` for a failed step (R-STR-01, R-STR-02):
/// writes the step's captured child output first (unprefixed), then the
/// colored `error Failed to <action> (exit N).` line, through `prompter`
/// (best-effort) — the shell's exact visual order (inherited child
/// stderr, then the `die()` message), never the reverse.
fn step_err_now(color: bool, prompter: &mut dyn Prompter, failure: StepFailure) -> Outcome {
    let _ = prompter.write_stderr(&failure.captured_stderr);
    let _ = prompter.write_stderr(&support::error_line(color, &failure.message));
    Outcome {
        stdout: String::new(),
        stderr: String::new(),
        exit_code: 1,
    }
}

/// Builds the failure `Outcome` for a genuine prompt I/O failure (a write
/// or non-EOF read failure, never end of input): writes the rendered
/// `error` line through `prompter` (best-effort — a further write failure
/// at this point is itself swallowed, since there is no second channel
/// left to report it on), exit 1, no panic, no rollback of any step
/// already completed (D6, R-STR-02).
fn prompt_err_outcome(color: bool, prompter: &mut dyn Prompter, error: PromptError) -> Outcome {
    let _ = prompter.write_stderr(&support::error_line(color, &error.to_string()));
    Outcome {
        stdout: String::new(),
        stderr: String::new(),
        exit_code: 1,
    }
}

#[cfg(test)]
#[path = "clone/tests.rs"]
mod tests;
