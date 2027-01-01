//! Safe `close [main|#<n>|<branch>]` implementation (#14). This module
//! owns destructive authorization and step order while focused children
//! gather summary/risk data ([`summary`]) and construct/remove operations
//! ([`steps`]). D1 keeps `-y` from abandoning risky work, D1a retains the
//! interactive risky prompt, D6 keeps partial state on failure, and D7
//! revalidates tmux path identity before killing ahead of worktree removal.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::cli::Outcome;
use crate::cli::style::{self, BOLD, CYAN, DIM, GREEN, MAGENTA, YELLOW};
use crate::layout::discovery;
use crate::mutate::prompt::{PromptError, Prompter};
use crate::mutate::session;
use crate::mutate::support::{self, StepFailure};
use crate::process::{
    InputStream, OutputStream, ProcessInvocation, WorkingDirectory, run as run_process,
};

mod steps;
mod summary;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

const MISSING_GIT: &str = "Missing dependency: git. Run 'wto version' to check dependencies.";
const MISSING_FZF: &str = "Missing dependency: fzf. Run 'wto version' to check dependencies.";

/// Runs `close` and `worktree close` end to end.
///
/// `leading_yes`/`leading_force` are parsed before the command word. The
/// command-local flags are parsed from `args`; `-f` implies yes locally as
/// it does in the shell. Command output is emitted through `prompter`
/// immediately so prompts and diagnostics retain real-time order.
#[allow(clippy::too_many_arguments)]
pub fn run(
    args: Vec<OsString>,
    leading_yes: bool,
    leading_force: bool,
    color: bool,
    cwd: &Path,
    git_program: &OsStr,
    tmux_program: &OsStr,
    fzf_program: &OsStr,
    extra_env: &[(OsString, OsString)],
    prompter: &mut dyn Prompter,
) -> Outcome {
    let (local_yes, local_force, remaining) = parse_leading_flags(args);
    let assume_yes = leading_yes || leading_force || local_yes || local_force;
    let force_requested = leading_force || local_force;

    if !support::command_available(git_program) {
        return err_now(color, prompter, MISSING_GIT);
    }

    let base_dir = match discovery::discover_base_dir(cwd, &git_program.to_os_string()) {
        Ok(base_dir) => base_dir,
        Err(_) => return err_now(color, prompter, discovery::NOT_MANAGED_MESSAGE),
    };

    let worktrees = session::list_worktrees(git_program, &base_dir, extra_env);
    let selector = remaining
        .first()
        .map(|value| value.to_string_lossy().into_owned())
        .filter(|value| !value.is_empty());
    let selected_path = match selector {
        Some(selector) => match session::select_worktree_path(&base_dir, &worktrees, &selector) {
            Some(path) => path,
            None => {
                return err_now(
                    color,
                    prompter,
                    &format!("No matching worktree for: {selector}"),
                );
            }
        },
        None => {
            if !support::command_available(fzf_program) {
                return err_now(color, prompter, MISSING_FZF);
            }
            match select_close_worktree(
                color,
                &base_dir,
                &worktrees,
                git_program,
                fzf_program,
                extra_env,
            ) {
                Ok(path) => path,
                Err(_) => return err_now(color, prompter, "No worktree selected."),
            }
        }
    };

    let path = PathBuf::from(&selected_path);
    if !path.is_dir() {
        return err_now(
            color,
            prompter,
            &format!("Worktree path does not exist: {}", path.display()),
        );
    }

    let branch = worktrees
        .iter()
        .find(|entry| entry.path == selected_path)
        .map(|entry| entry.branch.clone())
        .unwrap_or_default();
    let branch_label = if branch.is_empty() {
        "detached".to_string()
    } else {
        branch.clone()
    };

    let initial_summary = summary::build_summary(git_program, tmux_program, &path, extra_env);
    let repo = base_dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Err(outcome) = write_or_abort(
        color,
        prompter,
        &render_summary(
            color,
            &base_dir,
            &path,
            &branch_label,
            &summary::pr_number(&repo, &branch),
            &initial_summary,
        ),
    ) {
        return outcome;
    }

    if !assume_yes {
        match prompter.confirm(color, "Close this worktree?", false) {
            Ok(true) => {}
            Ok(false) => return err_now(color, prompter, "Close aborted."),
            Err(error) => return prompt_err_outcome(color, prompter, error),
        }
    }

    let mut risk = summary::evaluate_risk(git_program, &path, extra_env);
    if risk.is_risky() {
        for reason in risk.reasons() {
            if let Err(outcome) = write_or_abort(color, prompter, &warn_line(color, &reason)) {
                return outcome;
            }
        }
    }

    let yes_requested = leading_yes || local_yes;
    let mut risky_authorized = false;

    if !force_requested {
        if risk.is_risky() && yes_requested {
            return d1_refusal(color, prompter, &risk);
        }

        if risk.is_risky() {
            match prompter.confirm(color, "Abandon this worktree anyway?", false) {
                Ok(true) => risky_authorized = true,
                Ok(false) => return err_now(color, prompter, "Close aborted."),
                Err(error) => return prompt_err_outcome(color, prompter, error),
            }
        }
    }

    // Final pre-mutation gate: first revalidate tmux-path identity (non-mutating),
    // then evaluate fresh risk, and then begin mutation with no further child
    // process calls before kill/remove.
    let (force, session_names) = loop {
        let session_names = steps::session_names_for_path(tmux_program, &path, extra_env);
        let final_risk = summary::evaluate_risk(git_program, &path, extra_env);

        if !force_requested && final_risk.is_risky() {
            if yes_requested {
                return d1_refusal(color, prompter, &final_risk);
            }
            if !risky_authorized {
                for reason in final_risk.reasons() {
                    if let Err(outcome) =
                        write_or_abort(color, prompter, &warn_line(color, &reason))
                    {
                        return outcome;
                    }
                }
                match prompter.confirm(color, "Abandon this worktree anyway?", false) {
                    Ok(true) => {
                        risky_authorized = true;
                        risk = final_risk;
                        continue;
                    }
                    Ok(false) => return err_now(color, prompter, "Close aborted."),
                    Err(error) => return prompt_err_outcome(color, prompter, error),
                }
            }
        }

        let force = force_requested || risk.is_risky() || final_risk.is_risky();
        break (force, session_names);
    };

    let bare = support::bare_path(&base_dir);

    steps::kill_session_names(tmux_program, &session_names, extra_env);

    if let Err(failure) = steps::remove_worktree(git_program, &bare, &path, force, extra_env) {
        return step_err_now(color, prompter, failure);
    }

    if let Err(outcome) = write_or_abort(
        color,
        prompter,
        &format!(
            "{}\n",
            support::success_text(
                color,
                &format!(
                    "worktree removed from {}",
                    style::style(color, BOLD, &path.display().to_string())
                )
            )
        ),
    ) {
        return outcome;
    }

    if !branch.is_empty() && steps::local_branch_exists(git_program, &bare, &branch, extra_env) {
        if let Err(failure) = steps::delete_local_branch(git_program, &bare, &branch, extra_env) {
            return step_err_now(color, prompter, failure);
        }
        if let Err(outcome) = write_or_abort(
            color,
            prompter,
            &format!(
                "{}\n",
                support::success_text(
                    color,
                    &format!(
                        "local branch deleted: {}",
                        style::style(color, BOLD, &branch)
                    )
                )
            ),
        ) {
            return outcome;
        }
    }

    Outcome {
        stdout: String::new(),
        stderr: String::new(),
        exit_code: 0,
    }
}

fn parse_leading_flags(args: Vec<OsString>) -> (bool, bool, Vec<OsString>) {
    let mut yes = false;
    let mut force = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].to_str() {
            Some("-y") | Some("--yes") => {
                yes = true;
                index += 1;
            }
            Some("-f") | Some("--force") => {
                force = true;
                yes = true;
                index += 1;
            }
            Some("--") => {
                index += 1;
                break;
            }
            _ => break,
        }
    }
    (yes, force, args[index..].to_vec())
}

fn select_close_worktree(
    color: bool,
    base_dir: &Path,
    worktrees: &[session::ManagedWorktree],
    git_program: &OsStr,
    fzf_program: &OsStr,
    extra_env: &[(OsString, OsString)],
) -> Result<String, ()> {
    let mut rows = String::new();
    let repo = base_dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();

    for worktree in worktrees {
        let path = Path::new(&worktree.path);
        let branch = if worktree.branch.is_empty() {
            "(detached)".to_string()
        } else {
            worktree.branch.clone()
        };
        let pr = summary::pr_number(&repo, &branch);
        let date = summary::commit_date(git_program, path, extra_env);
        let risk = summary::evaluate_risk(git_program, path, extra_env);
        let state = match risk.dirty {
            summary::DirtyState::Dirty => "dirty",
            summary::DirtyState::Clean => "clean",
            summary::DirtyState::Unknown(_) => "unknown",
        };
        let target =
            crate::status::worktree::relative_name(&base_dir.to_string_lossy(), &worktree.path);
        rows.push_str(&format!(
            "{}  {}  {}  {}\t{}\n",
            style::style(color, CYAN, &format!("{target:<40}")),
            style::style(color, MAGENTA, &format!("{pr:<8}")),
            style::style(color, DIM, &format!("{date:<10}")),
            style::style(color, YELLOW, &format!("{state:<7}")),
            worktree.path,
        ));
    }

    let header = format!(
        "{}  {}  {}  {}",
        style::style(color, BOLD, &format!("{:<40}", "worktree")),
        style::style(color, BOLD, &format!("{:<8}", "PR")),
        style::style(color, BOLD, &format!("{:<10}", "date")),
        style::style(color, BOLD, &format!("{:<7}", "state")),
    );

    let invocation = ProcessInvocation::new(
        "fzf",
        "close-picker",
        fzf_program.to_os_string(),
        vec![
            OsString::from("--ansi"),
            OsString::from("--prompt=close> "),
            OsString::from(format!("--header={header}")),
            OsString::from("--delimiter=\t"),
            OsString::from("--with-nth=1"),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Bytes(rows.into_bytes()),
        OutputStream::Capture,
        OutputStream::Inherit,
    );
    let output = run_process(&invocation).map_err(|_| ())?;
    let line = String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or_default()
        .to_string();
    let path = line
        .split_once('\t')
        .map(|(_, path)| path.to_string())
        .unwrap_or_default();
    if path.is_empty() { Err(()) } else { Ok(path) }
}

fn render_summary(
    color: bool,
    base_dir: &Path,
    path: &Path,
    branch: &str,
    pr: &str,
    summary: &summary::Summary,
) -> String {
    let relative = crate::status::worktree::relative_name(
        &base_dir.to_string_lossy(),
        &path.to_string_lossy(),
    );
    let state = if summary.state == "dirty" {
        style::style(color, style::RED, &summary.state)
    } else if summary.state == "clean" {
        style::style(color, GREEN, &summary.state)
    } else {
        style::style(color, YELLOW, &summary.state)
    };
    let unpushed = if summary.unpushed == "none detected" {
        style::style(color, GREEN, &summary.unpushed)
    } else {
        style::style(color, YELLOW, &summary.unpushed)
    };

    format!(
        "\n{}\n  {:<12} {}\n  {:<12} {}\n  {:<12} {}\n  {:<12} {}\n  {:<12} {}\n  {:<12} {}\n  {:<12} {}\n  {:<12} {}\n\n",
        style::style(color, BOLD, "About to close"),
        "worktree",
        relative,
        "branch",
        branch,
        "PR",
        pr,
        "last commit",
        summary.commit_date,
        "state",
        state,
        "unpushed",
        unpushed,
        "tmux",
        summary.tmux_session,
        "path",
        path.display(),
    )
}

fn d1_refusal(color: bool, prompter: &mut dyn Prompter, risk: &summary::CloseRisk) -> Outcome {
    let reasons = risk.reasons().join(" ");
    err_now(
        color,
        prompter,
        &format!("Cannot close with -y: {reasons} Use -f to abandon this worktree."),
    )
}

fn warn_line(color: bool, message: &str) -> String {
    format!("{} {message}\n", style::style(color, YELLOW, "warn"))
}

fn write_or_abort(color: bool, prompter: &mut dyn Prompter, text: &str) -> Result<(), Outcome> {
    prompter
        .write_stderr(text)
        .map_err(|error| prompt_err_outcome(color, prompter, error))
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
    err_now(color, prompter, &error.to_string())
}
