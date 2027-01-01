//! Close destructive steps (#14): D7 tmux identity revalidation/kill,
//! worktree removal, and branch deletion, in the shell-observable order.

use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::mutate::session;
use crate::mutate::support::{self, StepFailure};
use crate::process::{
    InputStream, OutputStream, ProcessInvocation, WorkingDirectory, run as run_process,
};

/// Re-lists tmux sessions and returns every session name whose canonical path
/// currently matches `path`. Summary-time session names are never reused.
pub(super) fn session_names_for_path(
    tmux_program: &OsStr,
    path: &Path,
    extra_env: &[(OsString, OsString)],
) -> Vec<String> {
    let want = session::canonical_or_self(path);
    session::list_sessions_with_paths(tmux_program, extra_env)
        .into_iter()
        .filter(|listed| session::canonical_or_self(Path::new(&listed.path)) == want)
        .map(|listed| listed.name)
        .collect()
}

/// Kills each revalidated tmux session name.
///
/// This is best-effort shell parity: an empty name list is a no-op, and each
/// nonzero `kill-session` is ignored so close still attempts worktree removal
/// (D7 ordering with shell-compatible `|| true` semantics).
pub(super) fn kill_session_names(
    tmux_program: &OsStr,
    session_names: &[String],
    extra_env: &[(OsString, OsString)],
) {
    for name in session_names {
        let _ = run_process(&ProcessInvocation::new(
            "tmux",
            "kill-session",
            tmux_program.to_os_string(),
            vec![
                OsString::from("kill-session"),
                OsString::from("-t"),
                OsString::from(name),
            ],
            WorkingDirectory::Inherit,
            support::inherited_env(extra_env),
            InputStream::Null,
            OutputStream::Null,
            OutputStream::Null,
        ));
    }
}

/// Removes `path`, forcing only when the caller explicitly authorizes it.
pub(super) fn remove_worktree(
    git_program: &OsStr,
    bare: &Path,
    path: &Path,
    force: bool,
    extra_env: &[(OsString, OsString)],
) -> Result<(), StepFailure> {
    let action = format!("remove worktree at '{}'", path.display());
    let mut args = vec![
        support::git_dir_arg(bare),
        OsString::from("worktree"),
        OsString::from("remove"),
    ];
    if force {
        args.push(OsString::from("--force"));
    }
    args.push(path.as_os_str().to_os_string());

    support::run_step(
        &action,
        ProcessInvocation::new(
            "git",
            "close-worktree-remove",
            git_program.to_os_string(),
            args,
            WorkingDirectory::Inherit,
            support::inherited_env(extra_env),
            InputStream::Null,
            OutputStream::Inherit,
            OutputStream::Inherit,
        ),
    )
}

/// Returns whether local branch `branch` exists in the bare repository.
pub(super) fn local_branch_exists(
    git_program: &OsStr,
    bare: &Path,
    branch: &str,
    extra_env: &[(OsString, OsString)],
) -> bool {
    let invocation = ProcessInvocation::new(
        "git",
        "close-local-branch-exists",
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
        OutputStream::Null,
        OutputStream::Null,
    );
    run_process(&invocation).is_ok()
}

/// Deletes the local `branch` after worktree removal.
pub(super) fn delete_local_branch(
    git_program: &OsStr,
    bare: &Path,
    branch: &str,
    extra_env: &[(OsString, OsString)],
) -> Result<(), StepFailure> {
    let action = format!("delete local branch '{branch}'");
    support::run_step(
        &action,
        ProcessInvocation::new(
            "git",
            "close-branch-delete",
            git_program.to_os_string(),
            vec![
                support::git_dir_arg(bare),
                OsString::from("branch"),
                OsString::from("-D"),
                OsString::from(branch),
            ],
            WorkingDirectory::Inherit,
            support::inherited_env(extra_env),
            InputStream::Null,
            OutputStream::Inherit,
            OutputStream::Inherit,
        ),
    )
}
