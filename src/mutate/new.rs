//! `new [-y] <branch> [--from <branch>|--from=<branch>]` (#14): creates a
//! new worktree/branch from an origin source branch, pushes it, and applies
//! optional tmux session behavior.
//!
//! This module mirrors the shell oracle's `cmd_new` +
//! `create_new_branch_worktree` flow while honoring owner-approved D2/D2a and
//! D11 for Rust parity:
//! - leading and command-local flag parsing for `-y`/`-f`/`--tmux`/`--no-tmux`
//!   and `--from`,
//! - pre-mutation branch/path/local/remote/source validation,
//! - git mutation order: fetch source -> worktree add -> push,
//! - D6 partial-failure reporting (no rollback of completed git steps),
//! - D2 (`-y` alone does not create a session),
//! - D2a (`--tmux` detached, `--no-tmux` none, prompt default-no when neither
//!   flag is provided and `-y` is absent),
//! - D11 optional `tmux` dependency checks at session point-of-use.
//!
//! As in every mutating command, every subprocess goes through
//! [`crate::process::run`] (the sole spawn point), and this module never reads
//! process environment variables directly.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::cli::Outcome;
use crate::cli::style::{self, BLUE, BOLD};
use crate::layout::discovery;
use crate::mutate::main_worktree;
use crate::mutate::prompt::{PromptError, Prompter};
use crate::mutate::session::{self, SessionError};
use crate::mutate::support::{self, StepFailure};
use crate::process::{
    InputStream, OutputStream, ProcessError, ProcessInvocation, WorkingDirectory,
    run as run_process,
};

const MISSING_GIT: &str = "Missing dependency: git. Run 'wto version' to check dependencies.";
const MISSING_TMUX: &str = "Missing dependency: tmux. Run 'wto version' to check dependencies.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum SessionMode {
    Prompt,
    Detached,
    None,
}

/// Runs `new` end to end.
///
/// `args` are `new`'s own trailing tokens from dispatch; `leading_assume_yes`
/// is the already-parsed top-level `-y`/`-f` state (R-GRM-02). `tmux_is_active`
/// is injected from `main` (`TMUX` non-empty). `cwd` is used only for managed
/// base-directory discovery. `git_program`/`gh_program`/`tmux_program` are the
/// executable paths to invoke, and `extra_env` is threaded unchanged to every
/// child invocation. Command-owned stderr I/O flows through `prompter` so prompt
/// and status text stay in-order.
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
    extra_env: &[(OsString, OsString)],
    prompter: &mut dyn Prompter,
) -> Outcome {
    let (local_yes, mut tmux_mode, mut source_branch, mut remaining) =
        match parse_leading_flags(args) {
            Ok(parsed) => parsed,
            Err(message) => return err_now(color, prompter, &message),
        };

    if !support::command_available(git_program) {
        return err_now(color, prompter, MISSING_GIT);
    }

    let git_program_name = git_program.to_os_string();
    let base_dir = match discovery::discover_base_dir(cwd, &git_program_name) {
        Ok(base_dir) => base_dir,
        Err(_) => return err_now(color, prompter, discovery::NOT_MANAGED_MESSAGE),
    };

    let branch_arg = if remaining.is_empty() {
        None
    } else {
        Some(remaining.remove(0))
    };

    if let Err(message) = parse_trailing_options(&remaining, &mut tmux_mode, &mut source_branch) {
        return err_now(color, prompter, &message);
    }

    let mut branch = branch_arg
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default();

    if branch.is_empty() {
        branch = match prompter.ask_text(color, "New branch", "") {
            Ok(value) => value,
            Err(error) => return prompt_err_outcome(color, prompter, error),
        };
    }

    if branch.is_empty() {
        return err_now(color, prompter, "Branch name is required.");
    }

    if !check_ref_format(git_program, &branch, extra_env) {
        return err_now(color, prompter, &format!("Invalid branch name: {branch}"));
    }

    let created_path = branch_path(&base_dir, &branch);
    if created_path.exists() {
        return err_now(
            color,
            prompter,
            &format!("Path already exists: {}", created_path.display()),
        );
    }

    let bare = support::bare_path(&base_dir);

    if local_branch_exists(git_program, &bare, &branch, extra_env) {
        return err_now(
            color,
            prompter,
            &format!("Local branch already exists: {branch}"),
        );
    }

    if remote_branch_exists(git_program, &bare, &branch, extra_env) {
        return err_now(
            color,
            prompter,
            &format!("Remote branch already exists: {branch}"),
        );
    }

    let source_branch = match resolve_source_branch(
        source_branch,
        git_program,
        gh_program,
        &bare,
        extra_env,
        color,
        prompter,
    ) {
        Ok(source) => source,
        Err(outcome) => return outcome,
    };

    let fetch_action = format!("fetch source branch '{source_branch}' from origin");
    if let Err(failure) = support::run_step(
        &fetch_action,
        fetch_source_invocation(git_program, &bare, &source_branch, extra_env),
    ) {
        return step_err_now(color, prompter, failure);
    }

    let add_action = format!(
        "create new branch '{branch}' worktree at '{}'",
        created_path.display()
    );
    if let Err(failure) = support::run_step(
        &add_action,
        add_new_worktree_invocation(
            git_program,
            &bare,
            &created_path,
            &branch,
            &source_branch,
            extra_env,
        ),
    ) {
        return step_err_now(color, prompter, failure);
    }

    let push_action = format!("push new branch '{branch}' to origin");
    if let Err(failure) = support::run_step(
        &push_action,
        push_new_branch_invocation(git_program, &created_path, &branch, extra_env),
    ) {
        return step_err_now(color, prompter, failure);
    }

    let pushed = support::success_text(
        color,
        &format!(
            "branch pushed to origin: {}",
            style::style(color, BOLD, &branch)
        ),
    );
    if let Err(outcome) = write_or_abort(color, prompter, &format!("{pushed}\n")) {
        return outcome;
    }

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

fn parse_leading_flags(
    args: Vec<OsString>,
) -> Result<(bool, SessionMode, Option<String>, Vec<OsString>), String> {
    let mut yes = false;
    let mut tmux_mode = SessionMode::Prompt;
    let mut source_branch: Option<String> = None;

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
            Some("--from") => {
                if index + 1 >= args.len() || args[index + 1].is_empty() {
                    return Err("--from requires a branch name.".to_string());
                }
                source_branch = Some(args[index + 1].to_string_lossy().into_owned());
                index += 2;
            }
            Some(token) if token.starts_with("--from=") => {
                let branch = token.trim_start_matches("--from=").to_string();
                if branch.is_empty() {
                    return Err("--from requires a branch name.".to_string());
                }
                source_branch = Some(branch);
                index += 1;
            }
            Some("--") => {
                index += 1;
                break;
            }
            _ => break,
        }
    }

    Ok((yes, tmux_mode, source_branch, args[index..].to_vec()))
}

fn parse_trailing_options(
    args: &[OsString],
    tmux_mode: &mut SessionMode,
    source_branch: &mut Option<String>,
) -> Result<(), String> {
    let mut index = 0;
    while index < args.len() {
        match args[index].to_str() {
            Some("--tmux") => {
                *tmux_mode = SessionMode::Detached;
                index += 1;
            }
            Some("--no-tmux") => {
                *tmux_mode = SessionMode::None;
                index += 1;
            }
            Some("--from") => {
                if index + 1 >= args.len() || args[index + 1].is_empty() {
                    return Err("--from requires a branch name.".to_string());
                }
                *source_branch = Some(args[index + 1].to_string_lossy().into_owned());
                index += 2;
            }
            Some(token) if token.starts_with("--from=") => {
                let branch = token.trim_start_matches("--from=").to_string();
                if branch.is_empty() {
                    return Err("--from requires a branch name.".to_string());
                }
                *source_branch = Some(branch);
                index += 1;
            }
            _ => {
                return Err(format!(
                    "Unknown new option: {}",
                    args[index].to_string_lossy()
                ));
            }
        }
    }

    Ok(())
}

fn resolve_source_branch(
    source_branch: Option<String>,
    git_program: &OsStr,
    gh_program: &OsStr,
    bare: &Path,
    extra_env: &[(OsString, OsString)],
    color: bool,
    prompter: &mut dyn Prompter,
) -> Result<String, Outcome> {
    if let Some(source_branch) = source_branch {
        if !check_ref_format(git_program, &source_branch, extra_env) {
            return Err(err_now(
                color,
                prompter,
                &format!("Invalid source branch name: {source_branch}"),
            ));
        }

        match ls_remote_heads_exit_status(
            git_program,
            bare,
            &format!("refs/heads/{source_branch}"),
            extra_env,
        ) {
            Ok(()) => Ok(source_branch),
            Err(2) => Err(err_now(
                color,
                prompter,
                &format!("Source branch not found on origin: {source_branch}"),
            )),
            Err(status) => Err(err_now(
                color,
                prompter,
                &format!(
                    "Could not verify source branch '{source_branch}' on origin (exit {status})."
                ),
            )),
        }
    } else {
        main_worktree::default_branch(git_program, gh_program, bare, extra_env)
            .ok_or_else(|| err_now(color, prompter, "Could not determine default branch."))
    }
}

fn check_ref_format(git_program: &OsStr, branch: &str, extra_env: &[(OsString, OsString)]) -> bool {
    let invocation = ProcessInvocation::new(
        "git",
        "check-ref-format-branch",
        git_program.to_os_string(),
        vec![
            OsString::from("check-ref-format"),
            OsString::from("--branch"),
            OsString::from(branch),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Null,
        OutputStream::Null,
    );

    run_process(&invocation).is_ok()
}

fn local_branch_exists(
    git_program: &OsStr,
    bare: &Path,
    branch: &str,
    extra_env: &[(OsString, OsString)],
) -> bool {
    let invocation = ProcessInvocation::new(
        "git",
        "show-ref-local-branch",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("show-ref"),
            OsString::from("--verify"),
            OsString::from("--quiet"),
            OsString::from(format!("refs/heads/{branch}")),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    );

    run_process(&invocation).is_ok()
}

fn remote_branch_exists(
    git_program: &OsStr,
    bare: &Path,
    branch: &str,
    extra_env: &[(OsString, OsString)],
) -> bool {
    ls_remote_heads_exit_status(git_program, bare, branch, extra_env).is_ok()
}

fn ls_remote_heads_exit_status(
    git_program: &OsStr,
    bare: &Path,
    query: &str,
    extra_env: &[(OsString, OsString)],
) -> Result<(), i32> {
    let invocation = ProcessInvocation::new(
        "git",
        "ls-remote-heads",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("ls-remote"),
            OsString::from("--exit-code"),
            OsString::from("--heads"),
            OsString::from("origin"),
            OsString::from(query),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Null,
        OutputStream::Null,
    );

    run_process(&invocation).map(|_| ()).map_err(process_status)
}

fn process_status(error: ProcessError) -> i32 {
    if let Some(code) = error.exit_code() {
        return code;
    }
    if let Some(signal) = error.signal() {
        return 128 + signal;
    }
    1
}

fn fetch_source_invocation(
    git_program: &OsStr,
    bare: &Path,
    source_branch: &str,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    let refspec = format!("+refs/heads/{source_branch}:refs/remotes/origin/{source_branch}");
    ProcessInvocation::new(
        "git",
        "fetch-source-branch",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("fetch"),
            OsString::from("origin"),
            OsString::from(refspec),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    )
}

fn add_new_worktree_invocation(
    git_program: &OsStr,
    bare: &Path,
    created_path: &Path,
    branch: &str,
    source_branch: &str,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "worktree-add-new-branch",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("worktree"),
            OsString::from("add"),
            OsString::from("-b"),
            OsString::from(branch),
            created_path.as_os_str().to_os_string(),
            OsString::from(format!("origin/{source_branch}")),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    )
}

fn push_new_branch_invocation(
    git_program: &OsStr,
    created_path: &Path,
    branch: &str,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "push-new-branch",
        git_program.to_os_string(),
        vec![
            OsString::from("-C"),
            created_path.as_os_str().to_os_string(),
            OsString::from("push"),
            OsString::from("-u"),
            OsString::from("origin"),
            OsString::from(branch),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    )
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

fn sanitize_path_part(raw: &str) -> String {
    let mut value = raw.to_string();

    while let Some(rest) = value.strip_prefix("./") {
        value = rest.to_string();
    }

    while value.contains("//") {
        value = value.replace("//", "/");
    }

    while let Some(rest) = value.strip_prefix('/') {
        value = rest.to_string();
    }

    while value.ends_with('/') {
        value.pop();
    }

    value
}

fn branch_path(base_dir: &Path, branch: &str) -> PathBuf {
    let slash_count = branch.matches('/').count();
    if slash_count >= 2 {
        return base_dir.join("br").join(sanitize_path_part(branch));
    }

    if slash_count == 1 {
        let mut parts = branch.splitn(2, '/');
        let first = parts.next().unwrap_or_default();
        let second = parts.next().unwrap_or_default();
        return base_dir.join(first).join(second);
    }

    base_dir.join("br").join(branch)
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
#[path = "new/tests.rs"]
mod tests;
