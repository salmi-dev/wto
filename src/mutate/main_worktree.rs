//! Default-branch detection and main-worktree creation (#14): the Rust
//! equivalent of the shell's `default_branch`/`create_main_worktree`
//! helpers (`wto:348-376`, `wto:1107-1122`), reused by [`crate::mutate::
//! clone`]'s optional main-worktree step. The later `new`/`create` slices
//! need the exact same R-LAY-05 default-branch chain for their own
//! sources (`new --from`'s default, `create main`); this module exists so
//! they call it rather than reimplement it a second or third time.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::mutate::support::{self, StepFailure};
use crate::process::{
    InputStream, OutputStream, ProcessInvocation, WorkingDirectory, run as run_process,
};
use crate::status::gh;

/// A failure creating the main worktree (#14): either no default branch
/// could be determined, the main-worktree path already exists, or a
/// `git` step failed (R-LAY-05, R-SAF-05, R-SAF-06).
#[cfg_attr(test, derive(Debug))]
pub enum MainWorktreeError {
    /// None of `origin/HEAD`, `gh`, `origin/main`, or `origin/master`
    /// yielded a branch (R-LAY-05): reported as `Could not determine
    /// default branch.`.
    NoDefaultBranch,
    /// The resolved main-worktree path already exists (R-SAF-05, checked
    /// before any fetch): reported as `Path already exists: <path>`.
    PathExists(PathBuf),
    /// The one-off-refspec fetch or the `worktree add` step failed
    /// (R-SAF-06: no rollback of anything already completed).
    Step(StepFailure),
}

/// A successfully created main worktree: its path and the local branch it
/// was created on (or attached to). `clone` currently discards both
/// fields on success (the shell's own `create_main_worktree` prints no
/// extra success message of its own); they exist for this module's own
/// tests and for the later `new`/`create` callers that will need them to
/// render their own success output.
pub struct CreatedMainWorktree {
    /// The main-worktree path (`<base_dir>/<repo>-main`).
    #[cfg_attr(not(test), allow(dead_code))]
    pub path: PathBuf,
    /// The local branch name.
    #[cfg_attr(not(test), allow(dead_code))]
    pub branch: String,
}

/// Determines the default branch for the bare repository at `bare`
/// (R-LAY-05, the shell's `default_branch`, `wto:348-376`), in order:
/// `refs/remotes/origin/HEAD`; `gh repo view --json defaultBranchRef`,
/// scoped by the same `--repo` derivation [`crate::status::gh`] uses for
/// `status`, tolerating `gh`'s absence or failure by falling through;
/// `refs/remotes/origin/main`; `refs/remotes/origin/master`; otherwise
/// `None`.
pub fn default_branch(
    git_program: &OsStr,
    gh_program: &OsStr,
    bare: &Path,
    extra_env: &[(OsString, OsString)],
) -> Option<String> {
    if let Some(branch) = origin_head_branch(git_program, bare, extra_env) {
        return Some(branch);
    }

    if let Some(branch) = gh_default_branch(git_program, gh_program, bare, extra_env) {
        return Some(branch);
    }

    if show_ref_exists(git_program, bare, "refs/remotes/origin/main", extra_env) {
        return Some("main".to_string());
    }

    if show_ref_exists(git_program, bare, "refs/remotes/origin/master", extra_env) {
        return Some("master".to_string());
    }

    None
}

/// `git --git-dir=<bare> symbolic-ref --quiet refs/remotes/origin/HEAD`:
/// the top of the R-LAY-05 fallback chain, calling no other tool when it
/// succeeds. The shell captures only this step's stdout (command
/// substitution, needed to extract the branch name) while explicitly
/// redirecting stderr to `/dev/null`; stdout stays
/// [`OutputStream::Capture`] for parsing, while stderr uses
/// [`OutputStream::Null`] to match that explicit shell suppression
/// (never [`OutputStream::Inherit`], since the shell never shows it).
fn origin_head_branch(
    git_program: &OsStr,
    bare: &Path,
    extra_env: &[(OsString, OsString)],
) -> Option<String> {
    let invocation = ProcessInvocation::new(
        "git",
        "origin-head-symbolic-ref",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("symbolic-ref"),
            OsString::from("--quiet"),
            OsString::from("refs/remotes/origin/HEAD"),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Null,
    );
    let output = run_process(&invocation).ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    text.strip_prefix("refs/remotes/origin/")
        .map(str::to_string)
}

/// `gh repo view [--repo <repo>] --json defaultBranchRef --template
/// '{{.defaultBranchRef.name}}'`, scoped by [`gh::resolve_repo`];
/// tolerates `gh` being absent or failing by returning `None`, exactly as
/// the shell's `2>/dev/null || true` does. Stdout stays
/// [`OutputStream::Capture`] for parsing (the shell's own command
/// substitution); stderr uses [`OutputStream::Null`] to match the
/// shell's explicit redirection, same rationale as
/// [`origin_head_branch`].
fn gh_default_branch(
    git_program: &OsStr,
    gh_program: &OsStr,
    bare: &Path,
    extra_env: &[(OsString, OsString)],
) -> Option<String> {
    let repo = gh::resolve_repo(git_program, bare, extra_env);

    let mut args = vec![OsString::from("repo"), OsString::from("view")];
    if let Some(repo) = &repo {
        args.push(OsString::from("--repo"));
        args.push(OsString::from(repo));
    }
    args.push(OsString::from("--json"));
    args.push(OsString::from("defaultBranchRef"));
    args.push(OsString::from("--template"));
    args.push(OsString::from("{{.defaultBranchRef.name}}"));

    let invocation = ProcessInvocation::new(
        "gh",
        "repo-view-default-branch",
        gh_program.to_os_string(),
        args,
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Null,
    );
    let output = run_process(&invocation).ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// `git --git-dir=<bare> show-ref --verify --quiet <ref_name>`: reports
/// whether the ref exists, nothing else. Unredirected in the shell (a
/// bare `if` condition, not command substitution), so both streams are
/// inherited: `--quiet` normally suppresses all output regardless of
/// outcome, but an underlying `git` error (for example a corrupted
/// `--git-dir`) would otherwise be shown live, exactly as the shell
/// leaves it. Only the exit code is read here, so this stream change has
/// no effect on this function's own return value.
fn show_ref_exists(
    git_program: &OsStr,
    bare: &Path,
    ref_name: &str,
    extra_env: &[(OsString, OsString)],
) -> bool {
    let invocation = ProcessInvocation::new(
        "git",
        "show-ref-verify",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("show-ref"),
            OsString::from("--verify"),
            OsString::from("--quiet"),
            OsString::from(ref_name),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    );
    run_process(&invocation).is_ok()
}

/// Creates the main worktree at `<base_dir>/<repo>-main` (R-LAY-02), the
/// shell's `create_main_worktree` sequence (`wto:1107-1122`):
/// default-branch detection, existing-path refusal, a one-off-refspec
/// fetch, and `worktree add` — attaching an existing local branch of the
/// same name when one exists, or creating one from the fetched
/// `origin/<branch>` ref otherwise.
pub fn create_main_worktree(
    base_dir: &Path,
    git_program: &OsStr,
    gh_program: &OsStr,
    extra_env: &[(OsString, OsString)],
) -> Result<CreatedMainWorktree, MainWorktreeError> {
    let bare = support::bare_path(base_dir);
    let remote = default_branch(git_program, gh_program, &bare, extra_env)
        .ok_or(MainWorktreeError::NoDefaultBranch)?;
    let path = support::main_worktree_path(base_dir);

    if path.exists() {
        return Err(MainWorktreeError::PathExists(path));
    }

    let fetch_action = format!("fetch default branch '{remote}' from origin");
    support::run_step(
        &fetch_action,
        fetch_default_branch_invocation(git_program, &bare, &remote, extra_env),
    )
    .map_err(MainWorktreeError::Step)?;

    let has_local_branch = show_ref_exists(
        git_program,
        &bare,
        &format!("refs/heads/{remote}"),
        extra_env,
    );

    let (action, invocation) = if has_local_branch {
        (
            format!("create main worktree at '{}'", path.display()),
            worktree_add_existing_invocation(git_program, &bare, &path, &remote, extra_env),
        )
    } else {
        (
            format!(
                "create main worktree at '{}' from origin/{remote}",
                path.display()
            ),
            worktree_add_new_invocation(git_program, &bare, &path, &remote, extra_env),
        )
    };
    support::run_step(&action, invocation).map_err(MainWorktreeError::Step)?;

    Ok(CreatedMainWorktree {
        path,
        branch: remote,
    })
}

/// `git --git-dir=<bare> fetch origin
/// '+refs/heads/<remote>:refs/remotes/origin/<remote>'`: the one-off
/// refspec that fetches only the detected default branch. Unredirected
/// in the shell (`run_step`), so both streams are inherited: a
/// successful fetch's own progress text stays visible instead of being
/// captured and silently dropped (R-STR-01), the same rationale as
/// `mutate::clone`'s own `clone_bare_invocation` (a private item there,
/// not linkable here).
fn fetch_default_branch_invocation(
    git_program: &OsStr,
    bare: &Path,
    remote: &str,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    let refspec = format!("+refs/heads/{remote}:refs/remotes/origin/{remote}");
    ProcessInvocation::new(
        "git",
        "fetch-default-branch",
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

/// `git --git-dir=<bare> worktree add <path> <local_branch>`: attaches an
/// existing local branch of the same name as the worktree. Unredirected
/// in the shell (`run_step`), so both streams are inherited, same
/// rationale as [`fetch_default_branch_invocation`].
fn worktree_add_existing_invocation(
    git_program: &OsStr,
    bare: &Path,
    path: &Path,
    local_branch: &str,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "worktree-add-existing-branch",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("worktree"),
            OsString::from("add"),
            path.as_os_str().to_os_string(),
            OsString::from(local_branch),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    )
}

/// `git --git-dir=<bare> worktree add -b <remote> <path> origin/<remote>`:
/// creates a new local branch tracking the fetched `origin/<remote>` ref.
/// Unredirected in the shell (`run_step`), so both streams are inherited,
/// same rationale as [`fetch_default_branch_invocation`].
fn worktree_add_new_invocation(
    git_program: &OsStr,
    bare: &Path,
    path: &Path,
    remote: &str,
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
            OsString::from(remote),
            path.as_os_str().to_os_string(),
            OsString::from(format!("origin/{remote}")),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    )
}

#[cfg(test)]
#[path = "main_worktree/tests.rs"]
mod tests;
