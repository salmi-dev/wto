//! `tmux [main|#<n>|<branch>]` / `worktree tmux [...]` (#14): selector and
//! picker flows for attaching/switching tmux sessions on managed worktrees,
//! plus session creation/reuse via [`crate::mutate::session`] primitives.
//!
//! This module mirrors the shell oracle's `cmd_tmux` behavior: explicit
//! selector resolution (`main`, `#<n>`, `<branch>`), optional picker flow
//! (`fzf --ansi --prompt 'tmux> '`), path-identity reuse of existing
//! sessions, classed naming/numbering (`100+` main, `200+` non-main),
//! detached `new-session` creation, and attach/switch branching from an
//! injected `tmux_is_active` input.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::cli::Outcome;
use crate::cli::style::{self, BLUE, BOLD, CYAN, DIM, GREEN};
use crate::mutate::prompt::{PromptError, Prompter};
use crate::mutate::session::{self, SessionError};
use crate::mutate::support::{self, StepFailure};
use crate::process::{
    InputStream, OutputStream, ProcessInvocation, WorkingDirectory, run as run_process,
};

const MISSING_TMUX: &str = "Missing dependency: tmux. Run 'wto version' to check dependencies.";
const MISSING_FZF: &str = "Missing dependency: fzf. Run 'wto version' to check dependencies.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum PickerKind {
    Session,
    Worktree,
    Unknown,
}

struct PickerTarget {
    kind: PickerKind,
    value: String,
}

enum PickerError {
    Cancelled,
}

/// Runs standalone tmux command behavior.
#[allow(clippy::too_many_arguments)]
pub fn run(
    args: Vec<OsString>,
    color: bool,
    tmux_is_active: bool,
    cwd: &Path,
    git_program: &OsStr,
    tmux_program: &OsStr,
    fzf_program: &OsStr,
    extra_env: &[(OsString, OsString)],
    prompter: &mut dyn Prompter,
) -> Outcome {
    let git_program_name = git_program.to_os_string();
    let base_dir = match crate::layout::discovery::discover_base_dir(cwd, &git_program_name) {
        Ok(base_dir) => base_dir,
        Err(_) => {
            return err(
                color,
                crate::layout::discovery::NOT_MANAGED_MESSAGE,
                String::new(),
            );
        }
    };

    if let Some(selector) = selector_arg(&args) {
        let worktrees = session::list_worktrees(git_program, &base_dir, extra_env);
        let Some(path) = session::select_worktree_path(&base_dir, &worktrees, &selector) else {
            return err(
                color,
                &format!("No matching worktree for: {selector}"),
                String::new(),
            );
        };
        return start_for_path(
            color,
            tmux_is_active,
            &base_dir,
            Path::new(&path),
            git_program,
            tmux_program,
            extra_env,
            prompter,
        );
    }

    if !support::command_available(fzf_program) {
        return err(color, MISSING_FZF, String::new());
    }

    let target = match select_tmux_target(
        color,
        &base_dir,
        git_program,
        tmux_program,
        fzf_program,
        extra_env,
    ) {
        Ok(target) => target,
        Err(PickerError::Cancelled) => {
            return err(color, "No tmux target selected.", String::new());
        }
    };

    match target.kind {
        PickerKind::Session => switch_to_session(
            color,
            tmux_is_active,
            tmux_program,
            &target.value,
            extra_env,
            prompter,
        ),
        PickerKind::Worktree => start_for_path(
            color,
            tmux_is_active,
            &base_dir,
            Path::new(&target.value),
            git_program,
            tmux_program,
            extra_env,
            prompter,
        ),
        PickerKind::Unknown => err(color, "Invalid tmux target.", String::new()),
    }
}

fn selector_arg(args: &[OsString]) -> Option<String> {
    args.first()
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string_lossy().into_owned())
}

#[allow(clippy::too_many_arguments)]
fn start_for_path(
    color: bool,
    tmux_is_active: bool,
    base_dir: &Path,
    path: &Path,
    git_program: &OsStr,
    tmux_program: &OsStr,
    extra_env: &[(OsString, OsString)],
    prompter: &mut dyn Prompter,
) -> Outcome {
    if !support::command_available(tmux_program) {
        return err(color, MISSING_TMUX, String::new());
    }

    let resolved = match session::resolve_or_create_for_path(
        base_dir,
        path,
        git_program,
        tmux_program,
        extra_env,
    ) {
        Ok(resolved) => resolved,
        Err(SessionError::NotDirectory(path)) => {
            return err(
                color,
                &format!("Not a directory: {}", path.display()),
                String::new(),
            );
        }
        Err(SessionError::Step(failure)) => return step_err(color, failure, String::new()),
    };

    if let Err(outcome) = write_info_or_abort(color, prompter, &resolved.name) {
        return outcome;
    }

    match session::attach_or_switch(tmux_program, &resolved.name, tmux_is_active, extra_env) {
        Ok(()) => ok(),
        Err(failure) => step_err(color, failure, String::new()),
    }
}

fn switch_to_session(
    color: bool,
    tmux_is_active: bool,
    tmux_program: &OsStr,
    session_name: &str,
    extra_env: &[(OsString, OsString)],
    prompter: &mut dyn Prompter,
) -> Outcome {
    if !support::command_available(tmux_program) {
        return err(color, MISSING_TMUX, String::new());
    }

    if let Err(outcome) = write_info_or_abort(color, prompter, session_name) {
        return outcome;
    }

    match session::attach_or_switch(tmux_program, session_name, tmux_is_active, extra_env) {
        Ok(()) => ok(),
        Err(failure) => step_err(color, failure, String::new()),
    }
}

fn select_tmux_target(
    color: bool,
    base_dir: &Path,
    git_program: &OsStr,
    tmux_program: &OsStr,
    fzf_program: &OsStr,
    extra_env: &[(OsString, OsString)],
) -> Result<PickerTarget, PickerError> {
    let rows = tmux_choices(color, base_dir, git_program, tmux_program, extra_env);
    let invocation = fzf_invocation(fzf_program, &picker_header(color), rows, extra_env);
    let output = run_process(&invocation).map_err(|_| PickerError::Cancelled)?;
    Ok(parse_picker_target(&output.stdout))
}

fn tmux_choices(
    color: bool,
    base_dir: &Path,
    git_program: &OsStr,
    tmux_program: &OsStr,
    extra_env: &[(OsString, OsString)],
) -> String {
    let mut rows = String::new();
    let mut seen: HashSet<String> = HashSet::new();

    if support::command_available(tmux_program) {
        for listed in session::list_sessions_with_paths(tmux_program, extra_env) {
            let resolved = session::canonical_or_self(Path::new(&listed.path));
            if is_under_base_dir(&resolved, base_dir) {
                rows.push_str(&format_session_row(color, &listed.name, &resolved));
                seen.insert(resolved);
            }
        }
    }

    for worktree in session::list_worktrees(git_program, base_dir, extra_env) {
        let resolved = session::canonical_or_self(Path::new(&worktree.path));
        if seen.contains(&resolved) {
            continue;
        }
        let label = if worktree.branch.is_empty() {
            "(detached)".to_string()
        } else {
            worktree.branch
        };
        rows.push_str(&format_worktree_row(color, &label, &worktree.path));
    }

    rows
}

fn is_under_base_dir(path: &str, base_dir: &Path) -> bool {
    let base = base_dir.to_string_lossy();
    path == base || path.starts_with(&format!("{base}/"))
}

fn format_session_row(color: bool, session_name: &str, session_path: &str) -> String {
    format!(
        "{}  {}  {}\tsession\t{}\n",
        style::style(color, GREEN, "session"),
        style::style(color, CYAN, session_name),
        style::style(color, DIM, session_path),
        session_name,
    )
}

fn format_worktree_row(color: bool, branch_or_detached: &str, path: &str) -> String {
    format!(
        "{}  {}  {}\tworktree\t{}\n",
        style::style(color, BLUE, "worktree"),
        style::style(color, CYAN, branch_or_detached),
        style::style(color, DIM, path),
        path,
    )
}

fn picker_header(color: bool) -> String {
    format!(
        "{}  {}  {}",
        style::style(color, BOLD, "kind"),
        style::style(color, BOLD, "name"),
        style::style(color, BOLD, "path")
    )
}

fn fzf_invocation(
    fzf_program: &OsStr,
    header: &str,
    rows: String,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "fzf",
        "select-tmux-target",
        fzf_program.to_os_string(),
        vec![
            OsString::from("--ansi"),
            OsString::from("--prompt=tmux> "),
            OsString::from(format!("--header={header}")),
            OsString::from("--delimiter=\t"),
            OsString::from("--with-nth=1"),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Bytes(rows.into_bytes()),
        OutputStream::Capture,
        OutputStream::Inherit,
    )
}

fn parse_picker_target(stdout: &[u8]) -> PickerTarget {
    let line = String::from_utf8_lossy(stdout)
        .lines()
        .next()
        .unwrap_or_default()
        .to_string();

    let mut fields = line.split('\t');
    let _display = fields.next();
    let kind = match fields.next().unwrap_or_default() {
        "session" => PickerKind::Session,
        "worktree" => PickerKind::Worktree,
        _ => PickerKind::Unknown,
    };
    let value = fields.next().unwrap_or_default().to_string();

    PickerTarget { kind, value }
}

fn info_line(color: bool, message: &str) -> String {
    format!("{} {message}\n", style::style(color, BLUE, "info"))
}

fn ok() -> Outcome {
    Outcome {
        stdout: String::new(),
        stderr: String::new(),
        exit_code: 0,
    }
}

fn err(color: bool, message: &str, mut stderr: String) -> Outcome {
    stderr.push_str(&support::error_line(color, message));
    Outcome {
        stdout: String::new(),
        stderr,
        exit_code: 1,
    }
}

fn step_err(color: bool, failure: StepFailure, mut stderr: String) -> Outcome {
    stderr.push_str(&failure.captured_stderr);
    stderr.push_str(&support::error_line(color, &failure.message));
    Outcome {
        stdout: String::new(),
        stderr,
        exit_code: 1,
    }
}

fn write_info_or_abort(
    color: bool,
    prompter: &mut dyn Prompter,
    session_name: &str,
) -> Result<(), Outcome> {
    let info = info_line(
        color,
        &format!("tmux session: {}", style::style(color, BOLD, session_name)),
    );
    prompter
        .write_stderr(&info)
        .map_err(|error| prompt_err_outcome(color, error))
}

fn prompt_err_outcome(color: bool, error: PromptError) -> Outcome {
    Outcome {
        stdout: String::new(),
        stderr: support::error_line(color, &error.to_string()),
        exit_code: 1,
    }
}

#[cfg(test)]
#[path = "tmux/tests.rs"]
mod tests;
