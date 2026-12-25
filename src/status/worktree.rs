//! Worktree enumeration and per-worktree git state (`git worktree list`,
//! `git status --porcelain`, upstream/remote-branch resolution, and
//! ahead/behind counts), mirroring the shell `worktree_lines`/`status_rows`
//! baseline (R-JSN-02, R-JSN-03).

use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::process::{
    Environment, InputStream, OutputStream, ProcessInvocation, WorkingDirectory, run,
};

/// One line of `git worktree list --porcelain`, excluding the bare entry:
/// its absolute path and checked-out branch (empty when detached).
pub struct WorktreeEntry {
    /// Absolute worktree path, as reported by `git worktree list`.
    pub path: String,
    /// Checked-out branch name (short form, `refs/heads/` stripped), empty
    /// when the worktree is in detached-HEAD state.
    pub branch: String,
}

/// Per-worktree computed fields that require a `git` query beyond the raw
/// `worktree list` line (R-JSN-03).
pub struct ComputedState {
    /// `remoteBranch`: upstream, `origin/<head-or-branch>` when that remote
    /// ref exists, the PR head, or `-`.
    pub remote_branch: String,
    /// `state`: `missing`, `dirty`, or `clean`.
    pub state: String,
    /// Commits ahead of `remote_branch` (`0` when `state` is `missing` or
    /// no remote branch is known).
    pub ahead: i64,
    /// Commits behind `remote_branch` (same fallback as `ahead`).
    pub behind: i64,
}

/// Runs `invocation` and returns its captured stdout on success, or `None`
/// on any failure (nonzero exit, missing executable, I/O error, signal),
/// the tolerant pattern every status git/gh/tmux query in this module uses.
fn run_optional(invocation: &ProcessInvocation) -> Option<Vec<u8>> {
    run(invocation).ok().map(|output| output.stdout)
}

/// Builds the `Environment::Inherit` policy shared by every invocation this
/// module issues: the inherited process environment plus `extra_env`
/// (empty in production; tests use it for the fake-child fixture's own
/// control variables).
fn inherited_env(extra_env: &[(OsString, OsString)]) -> Environment {
    Environment::Inherit {
        set: extra_env.to_vec(),
        unset: Vec::new(),
    }
}

/// Lists worktrees via `git --git-dir=<bare_dir> worktree list --porcelain`
/// (R-JSN-01's `git worktree list` order), excluding the bare entry. A
/// failure of this call (which should not happen once discovery has
/// succeeded) yields an empty list rather than aborting `status`.
pub fn list_worktrees(
    git_program: &OsStr,
    bare_dir: &Path,
    extra_env: &[(OsString, OsString)],
) -> Vec<WorktreeEntry> {
    let invocation = ProcessInvocation::new(
        "git",
        "worktree-list",
        git_program.to_os_string(),
        vec![
            git_dir_arg(bare_dir),
            OsString::from("worktree"),
            OsString::from("list"),
            OsString::from("--porcelain"),
        ],
        WorkingDirectory::Inherit,
        inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    match run_optional(&invocation) {
        Some(bytes) => parse_worktree_list(&String::from_utf8_lossy(&bytes)),
        None => Vec::new(),
    }
}

/// Builds `--git-dir=<bare_dir>`.
fn git_dir_arg(bare_dir: &Path) -> OsString {
    let mut arg = OsString::from("--git-dir=");
    arg.push(bare_dir.as_os_str());
    arg
}

/// Pure parse of `git worktree list --porcelain` output into
/// [`WorktreeEntry`] values, excluding the bare repository entry, mirroring
/// the shell `worktree_lines` awk pipeline.
pub fn parse_worktree_list(porcelain: &str) -> Vec<WorktreeEntry> {
    let mut entries = Vec::new();
    let mut path: Option<String> = None;
    let mut branch = String::new();
    let mut is_bare = false;

    let flush = |entries: &mut Vec<WorktreeEntry>,
                 path: &mut Option<String>,
                 branch: &mut String,
                 is_bare: bool| {
        if let Some(p) = path.take()
            && !is_bare
        {
            entries.push(WorktreeEntry {
                path: p,
                branch: std::mem::take(branch),
            });
        }
        branch.clear();
    };

    for line in porcelain.lines() {
        if let Some(rest) = line.strip_prefix("worktree ") {
            flush(&mut entries, &mut path, &mut branch, is_bare);
            path = Some(rest.to_string());
            is_bare = false;
        } else if line == "bare" {
            is_bare = true;
        } else if let Some(rest) = line.strip_prefix("branch ") {
            branch = rest.strip_prefix("refs/heads/").unwrap_or(rest).to_string();
        }
    }
    flush(&mut entries, &mut path, &mut branch, is_bare);

    entries
}

/// `name` (R-JSN-03): `path` relative to `base_dir`, or `.` for `base_dir`
/// itself, or `path` unchanged when it is not under `base_dir`.
pub fn relative_name(base_dir: &str, path: &str) -> String {
    if path == base_dir {
        ".".to_string()
    } else if let Some(rest) = path
        .strip_prefix(base_dir)
        .and_then(|r| r.strip_prefix('/'))
    {
        rest.to_string()
    } else {
        path.to_string()
    }
}

/// The PR head name for a worktree under `<base_dir>/pr/...`, per the shell
/// `pr_head_from_path` helper, or `None` when `path` is not a PR worktree.
pub fn pr_head_from_path(base_dir: &str, path: &str) -> Option<String> {
    let prefix = format!("{base_dir}/pr/");
    path.strip_prefix(&prefix).map(str::to_string)
}

/// `current` (R-JSN-03): true when `cwd` is `worktree_path` itself or
/// nested below it, including from a subdirectory several levels deep
/// (T-JSN-03d).
pub fn is_current(worktree_path: &str, cwd: &Path) -> bool {
    let cwd_str = cwd.to_string_lossy();
    cwd_str == worktree_path || cwd_str.starts_with(&format!("{worktree_path}/"))
}

/// `git -C <path> rev-parse --abbrev-ref --symbolic-full-name @{u}`: the
/// upstream branch, or `None` on any failure (no upstream configured, or
/// `path` missing), matching the shell's `|| true` tolerance.
fn status_upstream(
    git_program: &OsStr,
    path: &str,
    extra_env: &[(OsString, OsString)],
) -> Option<String> {
    let invocation = ProcessInvocation::new(
        "git",
        "upstream",
        git_program.to_os_string(),
        vec![
            OsString::from("rev-parse"),
            OsString::from("--abbrev-ref"),
            OsString::from("--symbolic-full-name"),
            OsString::from("@{u}"),
        ],
        WorkingDirectory::Dir(path.into()),
        inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    run_optional(&invocation).and_then(|bytes| {
        let text = String::from_utf8_lossy(&bytes).trim().to_string();
        (!text.is_empty()).then_some(text)
    })
}

/// `git --git-dir=<bare_dir> show-ref --verify --quiet refs/remotes/origin/<name>`.
fn remote_ref_exists(
    git_program: &OsStr,
    bare_dir: &Path,
    name: &str,
    extra_env: &[(OsString, OsString)],
) -> bool {
    if name.is_empty() {
        return false;
    }
    let invocation = ProcessInvocation::new(
        "git",
        "remote-ref-exists",
        git_program.to_os_string(),
        vec![
            git_dir_arg(bare_dir),
            OsString::from("show-ref"),
            OsString::from("--verify"),
            OsString::from("--quiet"),
            OsString::from(format!("refs/remotes/origin/{name}")),
        ],
        WorkingDirectory::Inherit,
        inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    run(&invocation).is_ok()
}

/// Resolves `remoteBranch` (R-JSN-03): the configured upstream when set,
/// else `origin/<head>` or `origin/<branch>` when that remote ref exists,
/// else the PR head, else `-`.
fn resolve_remote_branch(
    git_program: &OsStr,
    bare_dir: &Path,
    path: &str,
    branch: &str,
    head: Option<&str>,
    extra_env: &[(OsString, OsString)],
) -> String {
    if let Some(upstream) = status_upstream(git_program, path, extra_env) {
        return upstream;
    }
    if let Some(head) = head
        && remote_ref_exists(git_program, bare_dir, head, extra_env)
    {
        return format!("origin/{head}");
    }
    if remote_ref_exists(git_program, bare_dir, branch, extra_env) {
        return format!("origin/{branch}");
    }
    if let Some(head) = head {
        return head.to_string();
    }
    "-".to_string()
}

/// `state` (R-JSN-03): `missing` when `path` is not a directory, else
/// `dirty` when `git status --porcelain` is non-empty, else `clean`.
fn resolve_state(git_program: &OsStr, path: &str, extra_env: &[(OsString, OsString)]) -> String {
    if !Path::new(path).is_dir() {
        return "missing".to_string();
    }

    let invocation = ProcessInvocation::new(
        "git",
        "status-porcelain",
        git_program.to_os_string(),
        vec![OsString::from("status"), OsString::from("--porcelain")],
        WorkingDirectory::Dir(path.into()),
        inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    match run_optional(&invocation) {
        Some(bytes) if !String::from_utf8_lossy(&bytes).trim().is_empty() => "dirty".to_string(),
        _ => "clean".to_string(),
    }
}

/// `ahead`/`behind` (R-JSN-03): `0`/`0` when `remote_branch` is `-` or
/// empty, else the left-right commit counts of `<remote_branch>...HEAD`.
fn resolve_ahead_behind(
    git_program: &OsStr,
    path: &str,
    remote_branch: &str,
    extra_env: &[(OsString, OsString)],
) -> (i64, i64) {
    if remote_branch.is_empty() || remote_branch == "-" {
        return (0, 0);
    }

    let invocation = ProcessInvocation::new(
        "git",
        "rev-list-left-right",
        git_program.to_os_string(),
        vec![
            OsString::from("rev-list"),
            OsString::from("--left-right"),
            OsString::from("--count"),
            OsString::from(format!("{remote_branch}...HEAD")),
        ],
        WorkingDirectory::Dir(path.into()),
        inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    match run_optional(&invocation) {
        Some(bytes) => parse_left_right_counts(&String::from_utf8_lossy(&bytes)),
        None => (0, 0),
    }
}

/// Pure parse of `git rev-list --left-right --count` output (`<left>\t
/// <right>`, left = behind, right = ahead) into `(ahead, behind)`.
fn parse_left_right_counts(output: &str) -> (i64, i64) {
    let mut parts = output.split_whitespace();
    let behind = parts
        .next()
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    let ahead = parts
        .next()
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    (ahead, behind)
}

/// Computes the full [`ComputedState`] for one worktree (R-JSN-03), issuing
/// only the `git` queries needed: `remoteBranch` resolution always runs;
/// `state` always runs (a pure path check, then `status --porcelain` only
/// when the path exists); ahead/behind only runs when `state` is not
/// `missing` and a remote branch is known.
pub fn compute_state(
    git_program: &OsStr,
    bare_dir: &Path,
    path: &str,
    branch: &str,
    head: Option<&str>,
    extra_env: &[(OsString, OsString)],
) -> ComputedState {
    let remote_branch = resolve_remote_branch(git_program, bare_dir, path, branch, head, extra_env);
    let state = resolve_state(git_program, path, extra_env);
    let (ahead, behind) = if state == "missing" {
        (0, 0)
    } else {
        resolve_ahead_behind(git_program, path, &remote_branch, extra_env)
    };

    ComputedState {
        remote_branch,
        state,
        ahead,
        behind,
    }
}

#[cfg(test)]
#[path = "worktree/tests.rs"]
mod tests;
