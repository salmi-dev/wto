//! Read-only `tmux` session lookup (R-DEL-08): mirrors the shell
//! `tmux_session_for_path` helper's `tmux list-sessions -F '#S\t
//! #{session_path}'` query exactly, so the Bats `tmux` stub recognizes the
//! call unmodified. Absence or failure of `tmux` never fails `status`; the
//! session field falls back to `-`.

use std::ffi::{OsStr, OsString};
use std::fs;

use crate::process::{
    Environment, InputStream, OutputStream, ProcessInvocation, WorkingDirectory, run,
};

/// One `tmux list-sessions` row: session name and its working path exactly
/// as `tmux` reports it (not yet canonicalized).
pub struct TmuxSession {
    /// `#S`: the session name.
    pub name: String,
    /// `#{session_path}`: the session's working directory.
    pub path: String,
}

fn inherited_env(extra_env: &[(OsString, OsString)]) -> Environment {
    Environment::Inherit {
        set: extra_env.to_vec(),
        unset: Vec::new(),
    }
}

/// Lists `tmux` sessions via `tmux list-sessions -F '#S\t#{session_path}'`
/// (R-DEL-08). Absence or failure of `tmux` yields an empty list.
pub fn list_sessions(tmux_program: &OsStr, extra_env: &[(OsString, OsString)]) -> Vec<TmuxSession> {
    let invocation = ProcessInvocation::new(
        "tmux",
        "list-sessions",
        tmux_program.to_os_string(),
        vec![
            OsString::from("list-sessions"),
            OsString::from("-F"),
            OsString::from("#S\t#{session_path}"),
        ],
        WorkingDirectory::Inherit,
        inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    match run(&invocation) {
        Ok(output) => parse_sessions(&String::from_utf8_lossy(&output.stdout)),
        Err(_) => Vec::new(),
    }
}

/// Pure parse of `tmux list-sessions -F '#S\t#{session_path}'` output.
fn parse_sessions(output: &str) -> Vec<TmuxSession> {
    let mut sessions = Vec::new();
    for line in output.lines() {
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

/// Resolves `path` to its canonical absolute form for comparison against a
/// reported session path, falling back to `path` unchanged when it cannot
/// be resolved (matching the shell `abs_dir ... || printf '%s\n' "$path"`
/// fallback).
fn canonical_or_self(path: &str) -> String {
    fs::canonicalize(path)
        .map(|resolved| resolved.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string())
}

/// Finds the session associated with `worktree_path` (R-DEL-08), comparing
/// canonicalized paths (falling back to a raw comparison when either side
/// cannot be resolved, as the shell does), and returns its session name.
pub fn session_for_path(sessions: &[TmuxSession], worktree_path: &str) -> Option<String> {
    let want = canonical_or_self(worktree_path);
    sessions
        .iter()
        .find(|session| canonical_or_self(&session.path) == want)
        .map(|session| session.name.clone())
}

#[cfg(test)]
#[path = "tmux/tests.rs"]
mod tests;
