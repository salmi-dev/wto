//! Creates explicit `create` targets (branch and pull request) with discrete
//! argv invocations. Every path is checked before fetch (R-SAF-05), and failures
//! stop without rollback, preserving completed filesystem/ref state (D6).

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::mutate::support::{self, StepFailure};
use crate::process::{
    InputStream, OutputStream, ProcessInvocation, WorkingDirectory, run as run_process,
};
use crate::status::gh;

pub(super) enum CreateWorktreeError {
    PathExists(PathBuf),
    Step(StepFailure),
}

pub(super) fn create_branch_worktree(
    base_dir: &Path,
    branch: &str,
    git_program: &OsStr,
    extra_env: &[(OsString, OsString)],
) -> Result<PathBuf, CreateWorktreeError> {
    let bare = support::bare_path(base_dir);
    let path = branch_path(base_dir, branch);

    if path.exists() {
        return Err(CreateWorktreeError::PathExists(path));
    }

    let fetch_action = format!("fetch branch '{branch}' from origin");
    support::run_step(
        &fetch_action,
        fetch_branch_invocation(git_program, &bare, branch, extra_env),
    )
    .map_err(CreateWorktreeError::Step)?;

    let local_ref = format!("refs/heads/{branch}");
    let has_local = show_ref_exists(git_program, &bare, &local_ref, extra_env);

    let (action, invocation) = if has_local {
        (
            format!(
                "create worktree at '{}' for branch '{branch}'",
                path.display()
            ),
            worktree_add_existing_invocation(git_program, &bare, &path, branch, extra_env),
        )
    } else {
        (
            format!(
                "create worktree at '{}' from origin/{branch}",
                path.display()
            ),
            worktree_add_new_invocation(git_program, &bare, &path, branch, extra_env),
        )
    };
    support::run_step(&action, invocation).map_err(CreateWorktreeError::Step)?;

    Ok(path)
}

pub(super) fn create_pr_worktree(
    base_dir: &Path,
    number: &str,
    git_program: &OsStr,
    gh_program: &OsStr,
    extra_env: &[(OsString, OsString)],
) -> Result<PathBuf, CreateWorktreeError> {
    let bare = support::bare_path(base_dir);
    let local_branch = format!("{}-PR{number}", repo_name(base_dir));
    let head = pr_head_name(base_dir, number, git_program, gh_program, extra_env)
        .unwrap_or_else(|| format!("PR{number}"));
    let path = pr_path(base_dir, &head);

    if path.exists() {
        return Err(CreateWorktreeError::PathExists(path));
    }

    let fetch_action = format!("fetch PR #{number} into local branch '{local_branch}'");
    support::run_step(
        &fetch_action,
        fetch_pr_invocation(git_program, &bare, number, &local_branch, extra_env),
    )
    .map_err(CreateWorktreeError::Step)?;

    let add_action = format!("create PR #{number} worktree at '{}'", path.display());
    support::run_step(
        &add_action,
        worktree_add_existing_invocation(git_program, &bare, &path, &local_branch, extra_env),
    )
    .map_err(CreateWorktreeError::Step)?;

    Ok(path)
}

fn pr_head_name(
    base_dir: &Path,
    number: &str,
    git_program: &OsStr,
    gh_program: &OsStr,
    extra_env: &[(OsString, OsString)],
) -> Option<String> {
    let bare = support::bare_path(base_dir);
    let repo = gh::resolve_repo(git_program, &bare, extra_env);

    let mut args = vec![
        OsString::from("pr"),
        OsString::from("view"),
        OsString::from(number),
    ];
    if let Some(repo) = repo {
        args.push(OsString::from("--repo"));
        args.push(OsString::from(repo));
    }
    args.push(OsString::from("--json"));
    args.push(OsString::from("headRefName"));
    args.push(OsString::from("--template"));
    args.push(OsString::from("{{.headRefName}}"));

    let invocation = ProcessInvocation::new(
        "gh",
        "pr-view-head-ref",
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

fn fetch_branch_invocation(
    git_program: &OsStr,
    bare: &Path,
    branch: &str,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    let refspec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
    ProcessInvocation::new(
        "git",
        "fetch-create-branch-target",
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

fn fetch_pr_invocation(
    git_program: &OsStr,
    bare: &Path,
    number: &str,
    local_branch: &str,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    let refspec = format!("+refs/pull/{number}/head:refs/heads/{local_branch}");
    ProcessInvocation::new(
        "git",
        "fetch-create-pr-target",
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

fn show_ref_exists(
    git_program: &OsStr,
    bare: &Path,
    reference: &str,
    extra_env: &[(OsString, OsString)],
) -> bool {
    let invocation = ProcessInvocation::new(
        "git",
        "show-ref-create-target",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("show-ref"),
            OsString::from("--verify"),
            OsString::from("--quiet"),
            OsString::from(reference),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    );

    run_process(&invocation).is_ok()
}

fn worktree_add_existing_invocation(
    git_program: &OsStr,
    bare: &Path,
    path: &Path,
    branch: &str,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "worktree-add-existing-create-target",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("worktree"),
            OsString::from("add"),
            path.as_os_str().to_os_string(),
            OsString::from(branch),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    )
}

fn worktree_add_new_invocation(
    git_program: &OsStr,
    bare: &Path,
    path: &Path,
    branch: &str,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "worktree-add-new-create-target",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("worktree"),
            OsString::from("add"),
            OsString::from("-b"),
            OsString::from(branch),
            path.as_os_str().to_os_string(),
            OsString::from(format!("origin/{branch}")),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Inherit,
        OutputStream::Inherit,
    )
}

pub(super) fn sanitize_path_part(raw: &str) -> String {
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

pub(super) fn branch_path(base_dir: &Path, branch: &str) -> PathBuf {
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

pub(super) fn pr_path(base_dir: &Path, head: &str) -> PathBuf {
    base_dir.join("pr").join(sanitize_path_part(head))
}

fn repo_name(base_dir: &Path) -> String {
    base_dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}
