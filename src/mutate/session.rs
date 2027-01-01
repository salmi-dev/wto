//! Reusable tmux session primitives for mutating commands (#14): managed
//! worktree listing for selector/picker flows, path-identity session lookup,
//! session naming/numbering, detached session creation, and attach/switch
//! execution.
//!
//! This module mirrors the shell helpers behind `cmd_tmux` (`wto`'s
//! `worktree_lines`, `tmux_session_for_path`, `tmux_label`,
//! `next_tmux_number`, `start_tmux_for_path`, and `switch_tmux_session`)
//! and is intentionally shared so later `new`/`create`/`close` slices call
//! one implementation instead of duplicating tmux mechanics.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

use crate::mutate::support::{self, StepFailure};
use crate::process::{
    InputStream, OutputStream, ProcessInvocation, WorkingDirectory, run as run_process,
};

#[cfg_attr(test, derive(Debug, Clone, PartialEq, Eq))]
pub(super) struct ManagedWorktree {
    pub(super) path: String,
    pub(super) branch: String,
}

#[cfg_attr(test, derive(Debug, Clone, PartialEq, Eq))]
pub(super) struct TmuxSession {
    pub(super) name: String,
    pub(super) path: String,
}

#[cfg_attr(test, derive(Debug, Clone, PartialEq, Eq))]
pub(super) struct ResolvedSession {
    pub(super) name: String,
    /// Whether this resolved name came from a pre-existing tmux session whose
    /// `session_path` already matched the requested worktree path.
    pub(super) associated_by_path: bool,
}

#[cfg_attr(test, derive(Debug))]
pub(super) enum SessionError {
    NotDirectory(PathBuf),
    Step(StepFailure),
}

/// Lists managed worktrees from `<base_dir>/.bare`, mirroring `worktree_lines`.
pub(super) fn list_worktrees(
    git_program: &OsStr,
    base_dir: &Path,
    extra_env: &[(OsString, OsString)],
) -> Vec<ManagedWorktree> {
    let bare = support::bare_path(base_dir);
    let invocation = ProcessInvocation::new(
        "git",
        "worktree-list-for-tmux",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(&bare),
            OsString::from("worktree"),
            OsString::from("list"),
            OsString::from("--porcelain"),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Inherit,
    );

    let Ok(output) = run_process(&invocation) else {
        return Vec::new();
    };

    crate::status::worktree::parse_worktree_list(&String::from_utf8_lossy(&output.stdout))
        .into_iter()
        .map(|entry| ManagedWorktree {
            path: entry.path,
            branch: entry.branch,
        })
        .collect()
}

/// Resolves `main`, `#<n>`, or `<branch>` to one managed worktree path.
pub(super) fn select_worktree_path(
    base_dir: &Path,
    worktrees: &[ManagedWorktree],
    selector: &str,
) -> Option<String> {
    if selector == "main" {
        let want = support::main_worktree_path(base_dir)
            .to_string_lossy()
            .into_owned();
        return worktrees
            .iter()
            .find(|entry| entry.path == want)
            .map(|entry| entry.path.clone());
    }

    if let Some(number) = selector.strip_prefix('#') {
        let want = format!("{}-PR{number}", repo_name(base_dir));
        return worktrees
            .iter()
            .find(|entry| entry.branch == want)
            .map(|entry| entry.path.clone());
    }

    worktrees
        .iter()
        .find(|entry| entry.branch == selector)
        .map(|entry| entry.path.clone())
}

/// Lists `tmux` sessions with path identity rows (`#S\t#{session_path}`),
/// suppressing child stderr like the shell's `2>/dev/null` probes.
pub(super) fn list_sessions_with_paths(
    tmux_program: &OsStr,
    extra_env: &[(OsString, OsString)],
) -> Vec<TmuxSession> {
    let invocation = ProcessInvocation::new(
        "tmux",
        "list-sessions-with-paths",
        tmux_program.to_os_string(),
        vec![
            OsString::from("list-sessions"),
            OsString::from("-F"),
            OsString::from("#S\t#{session_path}"),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Null,
    );

    let Ok(output) = run_process(&invocation) else {
        return Vec::new();
    };

    parse_sessions_with_paths(&String::from_utf8_lossy(&output.stdout))
}

/// Finds an existing session associated with `path` by canonical-path
/// identity, falling back to the raw path text when canonicalization fails.
pub(super) fn session_for_path(
    tmux_program: &OsStr,
    path: &Path,
    extra_env: &[(OsString, OsString)],
) -> Option<String> {
    let sessions = list_sessions_with_paths(tmux_program, extra_env);
    let want = canonical_or_self(path);

    sessions
        .iter()
        .find(|session| canonical_or_self(Path::new(&session.path)) == want)
        .map(|session| session.name.clone())
}

/// Canonicalizes a path for identity comparison, or returns it unchanged
/// when canonicalization fails.
pub(super) fn canonical_or_self(path: &Path) -> String {
    fs::canonicalize(path)
        .map(|resolved| resolved.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string_lossy().into_owned())
}

/// Resolves a tmux session for `path`, creating one detached when needed.
pub(super) fn resolve_or_create_for_path(
    base_dir: &Path,
    path: &Path,
    git_program: &OsStr,
    tmux_program: &OsStr,
    extra_env: &[(OsString, OsString)],
) -> Result<ResolvedSession, SessionError> {
    if !path.is_dir() {
        return Err(SessionError::NotDirectory(path.to_path_buf()));
    }

    if let Some(name) = session_for_path(tmux_program, path, extra_env) {
        return Ok(ResolvedSession {
            name,
            associated_by_path: true,
        });
    }

    let worktrees = list_worktrees(git_program, base_dir, extra_env);
    let (class, label) = tmux_label(base_dir, path, &worktrees);
    let start = if class == 1 { 100 } else { 200 };
    let number = next_tmux_number(tmux_program, class, start, extra_env);
    let session = format!("{number}| {} | {label}", repo_name(base_dir));

    if !has_session_named(tmux_program, &session, extra_env) {
        let action = format!("create tmux session '{session}'");
        support::run_step(
            &action,
            new_session_invocation(tmux_program, &session, path, extra_env),
        )
        .map_err(SessionError::Step)?;
    }

    Ok(ResolvedSession {
        name: session,
        associated_by_path: false,
    })
}

/// Attaches to or switches to `session`, depending on whether tmux is active.
pub(super) fn attach_or_switch(
    tmux_program: &OsStr,
    session: &str,
    tmux_is_active: bool,
    extra_env: &[(OsString, OsString)],
) -> Result<(), StepFailure> {
    let (action, invocation) = if tmux_is_active {
        (
            format!("switch to tmux session '{session}'"),
            switch_client_invocation(tmux_program, session, extra_env),
        )
    } else {
        (
            format!("attach to tmux session '{session}'"),
            attach_session_invocation(tmux_program, session, extra_env),
        )
    };

    support::run_step(&action, invocation)
}

fn parse_sessions_with_paths(text: &str) -> Vec<TmuxSession> {
    let mut sessions = Vec::new();
    for line in text.lines() {
        if let Some((name, path)) = line.split_once('\t')
            && !path.is_empty()
        {
            sessions.push(TmuxSession {
                name: name.to_string(),
                path: path.to_string(),
            });
        }
    }
    sessions
}

fn repo_name(base_dir: &Path) -> String {
    base_dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn tmux_label(base_dir: &Path, path: &Path, worktrees: &[ManagedWorktree]) -> (i32, String) {
    if path == support::main_worktree_path(base_dir) {
        return (1, "Main".to_string());
    }

    let branch = worktrees
        .iter()
        .find(|entry| Path::new(&entry.path) == path)
        .map(|entry| entry.branch.clone())
        .unwrap_or_default();

    let repo = repo_name(base_dir);
    if let Some(number) = branch.strip_prefix(&format!("{repo}-PR")) {
        return (2, format!("PR#{number}"));
    }
    if !branch.is_empty() {
        return (2, branch);
    }

    let detached = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    (2, detached)
}

fn next_tmux_number(
    tmux_program: &OsStr,
    class: i32,
    start: i32,
    extra_env: &[(OsString, OsString)],
) -> i32 {
    if !support::command_available(tmux_program) {
        return start;
    }

    let names = list_session_names(tmux_program, extra_env);
    let mut max = 0;
    for name in names {
        if let Some(number) = class_number(&name, class) {
            max = max.max(number);
        }
    }

    if max == 0 { start } else { max + 1 }
}

fn list_session_names(tmux_program: &OsStr, extra_env: &[(OsString, OsString)]) -> Vec<String> {
    let invocation = ProcessInvocation::new(
        "tmux",
        "list-session-names",
        tmux_program.to_os_string(),
        vec![
            OsString::from("list-sessions"),
            OsString::from("-F"),
            OsString::from("#S"),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Null,
    );

    let Ok(output) = run_process(&invocation) else {
        return Vec::new();
    };

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

fn class_number(name: &str, class: i32) -> Option<i32> {
    let head = name.split('|').next().unwrap_or(name).trim();
    let number = head.parse::<i32>().ok()?;

    match class {
        1 if (100..=199).contains(&number) => Some(number),
        2 if (200..=299).contains(&number) => Some(number),
        _ => None,
    }
}

fn has_session_named(
    tmux_program: &OsStr,
    session: &str,
    extra_env: &[(OsString, OsString)],
) -> bool {
    let invocation = ProcessInvocation::new(
        "tmux",
        "has-session",
        tmux_program.to_os_string(),
        vec![
            OsString::from("has-session"),
            OsString::from("-t"),
            OsString::from(session),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Null,
        OutputStream::Null,
    );

    run_process(&invocation).is_ok()
}

fn new_session_invocation(
    tmux_program: &OsStr,
    session: &str,
    path: &Path,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "tmux",
        "new-session",
        tmux_program.to_os_string(),
        vec![
            OsString::from("new-session"),
            OsString::from("-d"),
            OsString::from("-s"),
            OsString::from(session),
            OsString::from("-c"),
            path.as_os_str().to_os_string(),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    )
}

fn attach_session_invocation(
    tmux_program: &OsStr,
    session: &str,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "tmux",
        "attach-session",
        tmux_program.to_os_string(),
        vec![
            OsString::from("attach-session"),
            OsString::from("-t"),
            OsString::from(session),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    )
}

fn switch_client_invocation(
    tmux_program: &OsStr,
    session: &str,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "tmux",
        "switch-client",
        tmux_program.to_os_string(),
        vec![
            OsString::from("switch-client"),
            OsString::from("-t"),
            OsString::from(session),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    )
}

#[cfg(test)]
#[path = "session/tests.rs"]
mod tests;
