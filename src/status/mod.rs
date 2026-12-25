//! `status` JSON assembly (the `rust-cli-status-json` capability): wires
//! worktree enumeration, read-only `gh` PR enrichment, and read-only `tmux`
//! session lookup into the single JSON document of R-JSN-01, matching the
//! shell `status_json`/`status_rows` baseline value-for-value (R-JSN-03).

use std::ffi::OsString;
use std::path::Path;

pub mod gh;
pub mod json;
pub mod tmux;
pub mod worktree;

/// The external program paths `status` invokes through
/// [`crate::process::run`], plus any extra environment variables applied to
/// every invocation. Production code uses [`Programs::system`] (the literal
/// `git`/`gh`/`tmux` names, no extra environment); tests inject the tracked
/// fake-child fixture and its control variables here instead.
pub struct Programs {
    /// The `git` executable.
    pub git: OsString,
    /// The `gh` executable.
    pub gh: OsString,
    /// The `tmux` executable.
    pub tmux: OsString,
    /// Extra environment variables applied to every invocation (on top of
    /// the inherited process environment).
    pub extra_env: Vec<(OsString, OsString)>,
}

impl Programs {
    /// The real `git`/`gh`/`tmux` executables, looked up on `PATH`, with no
    /// extra environment overrides: what `main` uses in production.
    pub fn system() -> Self {
        Programs {
            git: OsString::from("git"),
            gh: OsString::from("gh"),
            tmux: OsString::from("tmux"),
            extra_env: Vec::new(),
        }
    }

    /// Test-only `git`/`gh`/`tmux` program names guaranteed absent from
    /// `PATH`, so any attempt to spawn one fails fast and deterministically
    /// (`MissingExecutable`) without depending on a real `git`/`gh`/`tmux`.
    #[cfg(test)]
    pub fn missing_for_tests() -> Self {
        Programs {
            git: OsString::from("wto-test-missing-git-program-does-not-exist"),
            gh: OsString::from("wto-test-missing-gh-program-does-not-exist"),
            tmux: OsString::from("wto-test-missing-tmux-program-does-not-exist"),
            extra_env: Vec::new(),
        }
    }
}

/// Extracts a PR number from a `<repo>-PR<n>` branch name (the shell
/// `close_pr_number`/`status_rows` pattern), requiring every character
/// after the prefix to be a digit.
fn pr_number_from_branch(repo_name: &str, branch: &str) -> Option<String> {
    let prefix = format!("{repo_name}-PR");
    let digits = branch.strip_prefix(&prefix)?;
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then(|| format!("#{digits}"))
}

/// Resolves `pr`/`prState`/`prUrl` for one worktree (R-JSN-03): a `gh`
/// match wins; otherwise a `<repo>-PR<n>` branch name reports `#<n>` with
/// `prState` `unknown`; otherwise every field falls back (`-`, `-`, empty).
fn resolve_pr_fields(
    prs: &[gh::PrRecord],
    repo_name: &str,
    branch: &str,
    head: Option<&str>,
) -> (String, String, String) {
    if let Some(record) = gh::match_pr(prs, branch, head) {
        return (
            record.number.clone(),
            record.state.clone(),
            record.url.clone(),
        );
    }
    match pr_number_from_branch(repo_name, branch) {
        Some(number) => (number, "unknown".to_string(), String::new()),
        None => ("-".to_string(), "-".to_string(), String::new()),
    }
}

/// Assembles the complete `status` JSON document (R-JSN-01) for the managed
/// repository at `base_dir`, from the perspective of a process whose
/// working directory is `cwd` (used only to mark the `current` worktree).
///
/// `gh` PR enrichment and `tmux` session lookup only run when at least one
/// worktree was found (nothing to enrich otherwise); both are tolerant of
/// the tool being absent or failing (R-JSN-05, R-DEL-08).
pub fn assemble_status_json(base_dir: &Path, cwd: &Path, programs: &Programs) -> String {
    let base_dir_str = base_dir.to_string_lossy().into_owned();
    let bare_dir = base_dir.join(".bare");
    let entries = worktree::list_worktrees(&programs.git, &bare_dir, &programs.extra_env);

    let (prs, sessions) = if entries.is_empty() {
        (Vec::new(), Vec::new())
    } else {
        let repo = gh::resolve_repo(&programs.git, &bare_dir, &programs.extra_env);
        let prs = gh::list_prs(&programs.gh, repo.as_deref(), &programs.extra_env);
        let sessions = tmux::list_sessions(&programs.tmux, &programs.extra_env);
        (prs, sessions)
    };

    let repo_name = base_dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();

    let worktrees_json: Vec<json::WorktreeJson> = entries
        .iter()
        .map(|entry| {
            let head = worktree::pr_head_from_path(&base_dir_str, &entry.path);
            let computed = worktree::compute_state(
                &programs.git,
                &bare_dir,
                &entry.path,
                &entry.branch,
                head.as_deref(),
                &programs.extra_env,
            );
            let (pr, pr_state, pr_url) =
                resolve_pr_fields(&prs, &repo_name, &entry.branch, head.as_deref());
            let tmux_session =
                tmux::session_for_path(&sessions, &entry.path).unwrap_or_else(|| "-".to_string());
            let branch = if entry.branch.is_empty() {
                "(detached)".to_string()
            } else {
                entry.branch.clone()
            };

            json::WorktreeJson {
                current: worktree::is_current(&entry.path, cwd),
                name: worktree::relative_name(&base_dir_str, &entry.path),
                branch,
                remote_branch: computed.remote_branch,
                pr,
                pr_state,
                pr_url,
                tmux_session,
                state: computed.state,
                ahead: computed.ahead,
                behind: computed.behind,
                path: entry.path.clone(),
            }
        })
        .collect();

    json::render_document(&base_dir_str, &worktrees_json)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
