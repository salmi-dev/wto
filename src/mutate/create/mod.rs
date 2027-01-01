//! `create [-y] [--tmux|--no-tmux] [#<pr-number>|<branch>|main]` (#14):
//! creates a managed worktree from an existing origin branch, from `main`
//! (default-branch helper), or from a pull request ref.
//!
//! This module mirrors the shell oracle's `cmd_create` behavior (`wto`'s
//! `cmd_create` + `select_create_target` + `create_*_worktree` helpers),
//! while honoring owner-approved D2/D2a and D11 for Rust parity:
//! - shell-compatible leading options and post-target session option handling,
//! - hard `git` and `gh` dependency checks for all create paths,
//! - omitted-target picker flow with fetch-before-picker (D10),
//! - path preflight before fetch for branch/PR/main targets,
//! - D2 (`-y` alone does not create a session),
//! - D2a (`--tmux` detached, `--no-tmux` none, prompt default-no otherwise),
//! - D11 optional `tmux` dependency checks at session point-of-use.
//!
//! As in every mutating command, every subprocess goes through
//! [`crate::process::run`] (the sole spawn point), and this module never reads
//! process environment variables directly.

use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::cli::Outcome;
use crate::cli::style::{self, BLUE, BOLD};
use crate::layout::discovery;
use crate::mutate::main_worktree::{self, MainWorktreeError};
use crate::mutate::prompt::{PromptError, Prompter};
use crate::mutate::session::{self, SessionError};
use crate::mutate::support::{self, StepFailure};

mod picker;
mod targets;

use self::picker::PickerError;
use self::targets::CreateWorktreeError;

#[cfg(test)]
use self::picker::{CreateChoiceRow, sort_create_rows_desc};
#[cfg(test)]
use self::targets::{branch_path, pr_path, sanitize_path_part};

const MISSING_GIT: &str = "Missing dependency: git. Run 'wto version' to check dependencies.";
const MISSING_GH: &str = "Missing dependency: gh. Run 'wto version' to check dependencies.";
const MISSING_FZF: &str = "Missing dependency: fzf. Run 'wto version' to check dependencies.";
const MISSING_TMUX: &str = "Missing dependency: tmux. Run 'wto version' to check dependencies.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SessionMode {
    Prompt,
    Detached,
    None,
}

/// Runs `create` end to end.
///
/// `args` are `create`'s own trailing tokens from dispatch;
/// `leading_assume_yes` is the already-parsed top-level `-y`/`-f` state
/// (R-GRM-02). `tmux_is_active` is injected from `main` (`TMUX` non-empty).
/// `cwd` is used only for managed base-directory discovery. `git_program`,
/// `gh_program`, `tmux_program`, and `fzf_program` are executable paths.
/// `extra_env` is threaded unchanged to every child invocation.
/// Command-owned stderr I/O flows through `prompter` so prompt and status text
/// stay in-order.
#[allow(clippy::too_many_arguments)]
pub fn run(
    args: Vec<OsString>,
    leading_assume_yes: bool,
    color: bool,
    tmux_is_active: bool,
    cwd: &Path,
    git_program: &OsStr,
    gh_program: &OsStr,
    tmux_program: &OsStr,
    fzf_program: &OsStr,
    extra_env: &[(OsString, OsString)],
    prompter: &mut dyn Prompter,
) -> Outcome {
    let (local_yes, mut tmux_mode, remaining) = parse_leading_flags(args);

    if !support::command_available(git_program) {
        return err_now(color, prompter, MISSING_GIT);
    }
    if !support::command_available(gh_program) {
        return err_now(color, prompter, MISSING_GH);
    }

    let git_program_name = git_program.to_os_string();
    let base_dir = match discovery::discover_base_dir(cwd, &git_program_name) {
        Ok(base_dir) => base_dir,
        Err(_) => return err_now(color, prompter, discovery::NOT_MANAGED_MESSAGE),
    };

    let mut target = remaining
        .first()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default();

    if let Err(message) = apply_post_target_option(remaining.get(1), &mut tmux_mode) {
        return err_now(color, prompter, &message);
    }

    if target.is_empty() {
        if !support::command_available(fzf_program) {
            return err_now(color, prompter, MISSING_FZF);
        }
        target = match picker::select_create_target(
            color,
            &base_dir,
            git_program,
            gh_program,
            fzf_program,
            extra_env,
        ) {
            Ok(value) => value,
            Err(PickerError::Cancelled | PickerError::EmptySelection) => {
                return err_now(color, prompter, "No target selected.");
            }
        };
    }

    if target.is_empty() {
        return err_now(color, prompter, "No target selected.");
    }

    let created_path = if target == "main" {
        match main_worktree::create_main_worktree(&base_dir, git_program, gh_program, extra_env) {
            Ok(created) => created.path,
            Err(MainWorktreeError::NoDefaultBranch) => {
                return err_now(color, prompter, "Could not determine default branch.");
            }
            Err(MainWorktreeError::PathExists(path)) => {
                return err_now(
                    color,
                    prompter,
                    &format!("Path already exists: {}", path.display()),
                );
            }
            Err(MainWorktreeError::Step(failure)) => return step_err_now(color, prompter, failure),
        }
    } else if let Some(number) = target.strip_prefix('#') {
        if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
            return err_now(color, prompter, &format!("Invalid PR selector: {target}"));
        }

        match targets::create_pr_worktree(&base_dir, number, git_program, gh_program, extra_env) {
            Ok(path) => path,
            Err(CreateWorktreeError::PathExists(path)) => {
                return err_now(
                    color,
                    prompter,
                    &format!("Path already exists: {}", path.display()),
                );
            }
            Err(CreateWorktreeError::Step(failure)) => {
                return step_err_now(color, prompter, failure);
            }
        }
    } else {
        match targets::create_branch_worktree(&base_dir, &target, git_program, extra_env) {
            Ok(path) => path,
            Err(CreateWorktreeError::PathExists(path)) => {
                return err_now(
                    color,
                    prompter,
                    &format!("Path already exists: {}", path.display()),
                );
            }
            Err(CreateWorktreeError::Step(failure)) => {
                return step_err_now(color, prompter, failure);
            }
        }
    };

    let created = support::success_text(
        color,
        &format!(
            "worktree created at {}",
            style::style(color, BOLD, &created_path.display().to_string())
        ),
    );
    if let Err(outcome) = write_or_abort(color, prompter, &format!("{created}\n")) {
        return outcome;
    }

    let assume_yes = leading_assume_yes || local_yes;

    match tmux_mode {
        SessionMode::Detached => detached_session_outcome(
            color,
            prompter,
            &base_dir,
            &created_path,
            git_program,
            tmux_program,
            extra_env,
        ),
        SessionMode::None => ok(),
        SessionMode::Prompt if assume_yes => ok(),
        SessionMode::Prompt => {
            let create_session =
                match prompter.confirm(color, "Create tmux session for this worktree?", false) {
                    Ok(value) => value,
                    Err(error) => return prompt_err_outcome(color, prompter, error),
                };

            if create_session {
                attach_or_switch_session_outcome(
                    color,
                    prompter,
                    tmux_is_active,
                    &base_dir,
                    &created_path,
                    git_program,
                    tmux_program,
                    extra_env,
                )
            } else {
                ok()
            }
        }
    }
}

fn parse_leading_flags(args: Vec<OsString>) -> (bool, SessionMode, Vec<OsString>) {
    let mut yes = false;
    let mut tmux_mode = SessionMode::Prompt;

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
            Some("--tmux") => {
                tmux_mode = SessionMode::Detached;
                index += 1;
            }
            Some("--no-tmux") => {
                tmux_mode = SessionMode::None;
                index += 1;
            }
            Some("--") => {
                index += 1;
                break;
            }
            _ => break,
        }
    }

    (yes, tmux_mode, args[index..].to_vec())
}

fn apply_post_target_option(
    option: Option<&OsString>,
    tmux_mode: &mut SessionMode,
) -> Result<(), String> {
    let Some(option) = option else {
        return Ok(());
    };

    if option.is_empty() {
        return Ok(());
    }

    match option.to_str() {
        Some("--tmux") => {
            *tmux_mode = SessionMode::Detached;
            Ok(())
        }
        Some("--no-tmux") => {
            *tmux_mode = SessionMode::None;
            Ok(())
        }
        _ => Err(format!(
            "Unknown create option: {}",
            option.to_string_lossy()
        )),
    }
}

fn detached_session_outcome(
    color: bool,
    prompter: &mut dyn Prompter,
    base_dir: &Path,
    created_path: &Path,
    git_program: &OsStr,
    tmux_program: &OsStr,
    extra_env: &[(OsString, OsString)],
) -> Outcome {
    if !support::command_available(tmux_program) {
        return err_now(color, prompter, MISSING_TMUX);
    }

    if !created_path.is_dir() {
        return err_now(
            color,
            prompter,
            &format!("Not a directory: {}", created_path.display()),
        );
    }

    let resolved = match session::resolve_or_create_for_path(
        base_dir,
        created_path,
        git_program,
        tmux_program,
        extra_env,
    ) {
        Ok(resolved) => resolved,
        Err(SessionError::NotDirectory(path)) => {
            return err_now(
                color,
                prompter,
                &format!("Not a directory: {}", path.display()),
            );
        }
        Err(SessionError::Step(failure)) => return step_err_now(color, prompter, failure),
    };

    let message = if resolved.associated_by_path {
        info_text(
            color,
            &format!(
                "tmux session already exists: {}",
                style::style(color, BOLD, &resolved.name)
            ),
        )
    } else {
        format!(
            "{}\n",
            support::success_text(
                color,
                &format!(
                    "tmux session created: {}",
                    style::style(color, BOLD, &resolved.name)
                )
            )
        )
    };

    if let Err(outcome) = write_or_abort(color, prompter, &message) {
        return outcome;
    }

    ok()
}

#[allow(clippy::too_many_arguments)]
fn attach_or_switch_session_outcome(
    color: bool,
    prompter: &mut dyn Prompter,
    tmux_is_active: bool,
    base_dir: &Path,
    created_path: &Path,
    git_program: &OsStr,
    tmux_program: &OsStr,
    extra_env: &[(OsString, OsString)],
) -> Outcome {
    if !support::command_available(tmux_program) {
        return err_now(color, prompter, MISSING_TMUX);
    }

    let resolved = match session::resolve_or_create_for_path(
        base_dir,
        created_path,
        git_program,
        tmux_program,
        extra_env,
    ) {
        Ok(resolved) => resolved,
        Err(SessionError::NotDirectory(path)) => {
            return err_now(
                color,
                prompter,
                &format!("Not a directory: {}", path.display()),
            );
        }
        Err(SessionError::Step(failure)) => return step_err_now(color, prompter, failure),
    };

    if let Err(outcome) = write_or_abort(
        color,
        prompter,
        &info_text(
            color,
            &format!(
                "tmux session: {}",
                style::style(color, BOLD, &resolved.name)
            ),
        ),
    ) {
        return outcome;
    }

    match session::attach_or_switch(tmux_program, &resolved.name, tmux_is_active, extra_env) {
        Ok(()) => ok(),
        Err(failure) => step_err_now(color, prompter, failure),
    }
}

fn info_text(color: bool, message: &str) -> String {
    format!("{} {message}\n", style::style(color, BLUE, "info"))
}

fn ok() -> Outcome {
    Outcome {
        stdout: String::new(),
        stderr: String::new(),
        exit_code: 0,
    }
}

fn err_now(color: bool, prompter: &mut dyn Prompter, message: &str) -> Outcome {
    let _ = prompter.write_stderr(&support::error_line(color, message));
    Outcome {
        stdout: String::new(),
        stderr: String::new(),
        exit_code: 1,
    }
}

fn step_err_now(color: bool, prompter: &mut dyn Prompter, failure: StepFailure) -> Outcome {
    let _ = prompter.write_stderr(&failure.captured_stderr);
    let _ = prompter.write_stderr(&support::error_line(color, &failure.message));
    Outcome {
        stdout: String::new(),
        stderr: String::new(),
        exit_code: 1,
    }
}

fn prompt_err_outcome(color: bool, prompter: &mut dyn Prompter, error: PromptError) -> Outcome {
    let _ = prompter.write_stderr(&support::error_line(color, &error.to_string()));
    Outcome {
        stdout: String::new(),
        stderr: String::new(),
        exit_code: 1,
    }
}

fn write_or_abort(color: bool, prompter: &mut dyn Prompter, text: &str) -> Result<(), Outcome> {
    match prompter.write_stderr(text) {
        Ok(()) => Ok(()),
        Err(error) => Err(prompt_err_outcome(color, prompter, error)),
    }
}

#[cfg(test)]
mod tests;
