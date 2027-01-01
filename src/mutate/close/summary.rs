//! Close summary and fresh-risk queries (#14): gathers the observable
//! fields printed before confirmation and re-queries dirty/upstream state
//! at each destructive decision point (R-SAF-02, R-SAF-03).

use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::mutate::support;
use crate::process::{
    InputStream, OutputStream, ProcessInvocation, WorkingDirectory, run as run_process,
};

/// Risk categories that authorize `-f` or the D1a abandon prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CloseRisk {
    /// Dirty-state assessment from `git status --porcelain`.
    pub(super) dirty: DirtyState,
    /// Human-readable unpushed/no-upstream/unknown reason, or `None` when safe.
    pub(super) unpushed: Option<String>,
}

/// Dirty-state result used for close safety decisions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DirtyState {
    /// Worktree is clean.
    Clean,
    /// Worktree has uncommitted changes.
    Dirty,
    /// Dirty state could not be determined; treated as risky.
    Unknown(String),
}

impl CloseRisk {
    /// Returns whether any close risk is present.
    pub(super) fn is_risky(&self) -> bool {
        !matches!(self.dirty, DirtyState::Clean) || self.unpushed.is_some()
    }

    /// Returns individual warning/error sentences in shell order.
    pub(super) fn reasons(&self) -> Vec<String> {
        let mut reasons = Vec::new();
        match &self.dirty {
            DirtyState::Clean => {}
            DirtyState::Dirty => reasons.push("worktree has uncommitted changes".to_string()),
            DirtyState::Unknown(reason) => reasons.push(reason.clone()),
        }
        if let Some(reason) = &self.unpushed {
            reasons.push(reason.clone());
        }
        reasons
    }
}

/// The summary fields displayed before close confirmation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Summary {
    pub(super) commit_date: String,
    pub(super) state: String,
    pub(super) unpushed: String,
    pub(super) tmux_session: String,
}

/// Builds the summary from current state. This is observational; risk is
/// queried again later and is never reused for authorization.
pub(super) fn build_summary(
    git_program: &OsStr,
    tmux_program: &OsStr,
    path: &Path,
    extra_env: &[(OsString, OsString)],
) -> Summary {
    let commit_date = commit_date(git_program, path, extra_env);
    let risk = evaluate_risk(git_program, path, extra_env);
    let state = match &risk.dirty {
        DirtyState::Clean => "clean".to_string(),
        DirtyState::Dirty => "dirty".to_string(),
        DirtyState::Unknown(reason) => format!("unknown ({reason})"),
    };
    let unpushed = risk.unpushed.unwrap_or_else(|| "none detected".to_string());
    let tmux_session = crate::mutate::session::session_for_path(tmux_program, path, extra_env)
        .unwrap_or_else(|| "none".to_string());

    Summary {
        commit_date,
        state,
        unpushed,
        tmux_session,
    }
}

/// Computes close risk from current Git state (R-SAF-01, R-SAF-03).
pub(super) fn evaluate_risk(
    git_program: &OsStr,
    path: &Path,
    extra_env: &[(OsString, OsString)],
) -> CloseRisk {
    let dirty = match porcelain(git_program, path, extra_env) {
        Ok(bytes) if bytes.is_empty() => DirtyState::Clean,
        Ok(_) => DirtyState::Dirty,
        Err(_) => DirtyState::Unknown(
            "Unable to determine whether worktree has uncommitted changes.".to_string(),
        ),
    };
    let unpushed = unpushed_status(git_program, path, extra_env);
    CloseRisk { dirty, unpushed }
}

/// Last commit date in `YYYY-MM-DD` form, or `-` on failure.
pub(super) fn commit_date(
    git_program: &OsStr,
    path: &Path,
    extra_env: &[(OsString, OsString)],
) -> String {
    let invocation = ProcessInvocation::new(
        "git",
        "close-commit-date",
        git_program.to_os_string(),
        vec![
            OsString::from("log"),
            OsString::from("-1"),
            OsString::from("--format=%cs"),
        ],
        WorkingDirectory::Dir(path.to_path_buf()),
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Null,
    );
    run_process(&invocation)
        .ok()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "-".to_string())
}

fn porcelain(
    git_program: &OsStr,
    path: &Path,
    extra_env: &[(OsString, OsString)],
) -> Result<Vec<u8>, ()> {
    let invocation = ProcessInvocation::new(
        "git",
        "close-status-porcelain",
        git_program.to_os_string(),
        vec![OsString::from("status"), OsString::from("--porcelain")],
        WorkingDirectory::Dir(path.to_path_buf()),
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Inherit,
    );
    run_process(&invocation)
        .map(|output| output.stdout)
        .map_err(|_| ())
}

/// Returns `None` when the branch is fully pushed, otherwise the shell's
/// human-readable unpushed/no-upstream reason (R-SAF-01).
fn unpushed_status(
    git_program: &OsStr,
    path: &Path,
    extra_env: &[(OsString, OsString)],
) -> Option<String> {
    let upstream_invocation = ProcessInvocation::new(
        "git",
        "close-upstream",
        git_program.to_os_string(),
        vec![
            OsString::from("rev-parse"),
            OsString::from("--abbrev-ref"),
            OsString::from("--symbolic-full-name"),
            OsString::from("@{u}"),
        ],
        WorkingDirectory::Dir(path.to_path_buf()),
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Null,
    );

    let upstream = run_process(&upstream_invocation)
        .ok()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .filter(|text| !text.is_empty());

    let Some(upstream) = upstream else {
        return Some(
            "Branch has no upstream configured; unpushed commits cannot be ruled out.".to_string(),
        );
    };

    let count_invocation = ProcessInvocation::new(
        "git",
        "close-rev-list-count",
        git_program.to_os_string(),
        vec![
            OsString::from("rev-list"),
            OsString::from("--count"),
            OsString::from(format!("{upstream}..HEAD")),
        ],
        WorkingDirectory::Dir(path.to_path_buf()),
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Null,
    );

    let output = match run_process(&count_invocation) {
        Ok(output) => output,
        Err(_) => {
            return Some(format!(
                "Unable to determine whether branch is fully pushed to {upstream}."
            ));
        }
    };

    let count = match String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<i64>()
    {
        Ok(count) => count,
        Err(_) => {
            return Some(format!(
                "Unable to determine whether branch is fully pushed to {upstream}."
            ));
        }
    };

    (count != 0).then(|| format!("Branch has {count} commit(s) not pushed to {upstream}."))
}

/// Extracts a PR number from a `<repo>-PR<n>` branch.
pub(super) fn pr_number(repo_name: &str, branch: &str) -> String {
    let prefix = format!("{repo_name}-PR");
    branch
        .strip_prefix(&prefix)
        .filter(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
        .map(|number| format!("#{number}"))
        .unwrap_or_else(|| "-".to_string())
}
