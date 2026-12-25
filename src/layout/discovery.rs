//! Locates the managed base directory (R-LAY-01): the first directory
//! containing `.bare` found by walking up from the current directory, or,
//! failing that, the directory implied by `git rev-parse --git-common-dir`.
//! Kept separate from `status` rendering so later #13/#14 commands can reuse
//! discovery without depending on JSON assembly (see design.md).

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use crate::process::{
    Environment, InputStream, OutputStream, ProcessInvocation, WorkingDirectory, run,
};

/// Message printed when no managed base directory can be located (R-LAY-01).
pub const NOT_MANAGED_MESSAGE: &str =
    "Run this inside a managed worktree or a directory containing .bare.";

/// Failure locating the managed base directory: discovery found no `.bare`
/// in the parent chain and the `git rev-parse --git-common-dir` fallback
/// either failed or did not resolve to a `.bare` path. The fallback query
/// itself may have run; callers must not start any worktree, `gh`, or
/// `tmux` query after this error (R-LAY-01).
pub struct DiscoveryError;

/// Locates the managed base directory per R-LAY-01.
///
/// Walks up from `start` (canonicalized first, so a symlinked path resolves
/// identically to its target) to the first directory containing `.bare`.
/// When none is found, falls back to running `git_program rev-parse
/// --path-format=absolute --git-common-dir` in `start` through
/// [`crate::process::run`], accepting a result ending in `/.bare` or
/// containing `/.bare/`. Fails with [`DiscoveryError`] otherwise.
///
/// `git_program` is the external `git` executable to invoke for the
/// fallback query: ordinarily the literal `git`, but callers may inject a
/// different path (tests use the tracked fake-child fixture) so discovery
/// stays testable without a real `git` on `PATH`.
pub fn discover_base_dir(start: &Path, git_program: &OsString) -> Result<PathBuf, DiscoveryError> {
    discover_base_dir_with_env(start, git_program, Vec::new())
}

/// Same as [`discover_base_dir`], with extra environment variables applied
/// to the `git rev-parse --git-common-dir` fallback invocation (on top of
/// the inherited process environment). Production code always uses an
/// empty override list; tests use this to inject the fake-child fixture's
/// own control variables without mutating the real process environment.
fn discover_base_dir_with_env(
    start: &Path,
    git_program: &OsString,
    env_overrides: Vec<(OsString, OsString)>,
) -> Result<PathBuf, DiscoveryError> {
    let canonical = fs::canonicalize(start).map_err(|_| DiscoveryError)?;

    if let Some(found) = walk_up_for_bare(&canonical) {
        return Ok(found);
    }

    discover_via_git_common_dir(start, git_program, env_overrides)
}

/// Walks `start` and its ancestors looking for a directory containing a
/// `.bare` directory, returning the first match.
fn walk_up_for_bare(start: &Path) -> Option<PathBuf> {
    let mut current = Some(start);
    while let Some(dir) = current {
        let has_bare = fs::metadata(dir.join(".bare"))
            .map(|metadata| metadata.is_dir())
            .unwrap_or(false);
        if has_bare {
            return Some(dir.to_path_buf());
        }
        current = dir.parent();
    }
    None
}

/// Runs the `git rev-parse --git-common-dir` fallback query in `start` and
/// derives the base directory from its output, per R-LAY-01's `/.bare` or
/// `/.bare/` rule.
fn discover_via_git_common_dir(
    start: &Path,
    git_program: &OsString,
    env_overrides: Vec<(OsString, OsString)>,
) -> Result<PathBuf, DiscoveryError> {
    let invocation = ProcessInvocation::new(
        "git",
        "rev-parse-git-common-dir",
        git_program.clone(),
        vec![
            OsString::from("rev-parse"),
            OsString::from("--path-format=absolute"),
            OsString::from("--git-common-dir"),
        ],
        WorkingDirectory::Dir(start.to_path_buf()),
        Environment::Inherit {
            set: env_overrides,
            unset: Vec::new(),
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let output = run(&invocation).map_err(|_| DiscoveryError)?;
    let text = String::from_utf8(output.stdout).map_err(|_| DiscoveryError)?;
    let trimmed = text.trim_end_matches('\n');

    base_dir_from_git_common_dir(trimmed).ok_or(DiscoveryError)
}

/// Pure parse of a `git rev-parse --git-common-dir` result into the base
/// directory, per R-LAY-01: the path up to a trailing `/.bare` or an
/// embedded `/.bare/`.
fn base_dir_from_git_common_dir(git_common_dir: &str) -> Option<PathBuf> {
    if let Some(dir) = git_common_dir.strip_suffix("/.bare") {
        return Some(PathBuf::from(dir));
    }
    if let Some(index) = git_common_dir.find("/.bare/") {
        return Some(PathBuf::from(&git_common_dir[..index]));
    }
    None
}

#[cfg(test)]
#[path = "discovery/tests.rs"]
mod tests;
