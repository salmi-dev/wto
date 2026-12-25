//! Read-only `gh` PR enrichment (R-JSN-05, R-DEL-03): repository derivation
//! from `remote.origin.url`, the `gh pr list` lookup, and matching a PR to a
//! worktree by branch or PR head name. Absence or failure of `gh` never
//! fails `status`; every fallback matches the shell `status_pr_lines`/
//! `gh_repo` baseline exactly, including the `--json`/`--template` shape,
//! so the Bats `gh` stub recognizes the call unmodified.
use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::process::{
    Environment, InputStream, OutputStream, ProcessInvocation, WorkingDirectory, run,
};

/// The exact `--json` fields of the shell `status_pr_lines` query.
const JSON_FIELDS: &str = "number,headRefName,state,url";
/// The exact `--template` text of the shell `status_pr_lines` query: one
/// tab-separated `headRefName #number state url` line per PR.
const TEMPLATE: &str =
    "{{range .}}{{printf \"%s\\t#%v\\t%s\\t%s\\n\" .headRefName .number .state .url}}{{end}}";

/// One PR reported by `gh pr list` (R-JSN-05): the branch it matches by
/// (`headRefName`), its number already formatted as `#<n>`, its GitHub
/// state, and its URL.
pub struct PrRecord {
    /// `headRefName`: the PR's source branch or `pr/` head name.
    pub head_ref_name: String,
    /// `#<n>`, already formatted for the `pr` JSON field.
    pub number: String,
    /// GitHub PR state (for example `OPEN`, `MERGED`).
    pub state: String,
    /// PR URL.
    pub url: String,
}

fn inherited_env(extra_env: &[(OsString, OsString)]) -> Environment {
    Environment::Inherit {
        set: extra_env.to_vec(),
        unset: Vec::new(),
    }
}

/// Derives the `--repo` value from a `remote.origin.url` value, per
/// R-DEL-03: strip a trailing `.git`, then take the text after the first
/// `:` for `git@host:<path>`, the text after the host for
/// `<scheme>://host/<path>`, or the value itself for any other value
/// containing `/`; `None` when the result has no `/` (no derivable
/// repository, `gh` runs without `--repo`).
pub fn derive_repo(remote_url: &str) -> Option<String> {
    let trimmed = remote_url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_git_suffix = trimmed.strip_suffix(".git").unwrap_or(trimmed);

    let path = if let Some(rest) = without_git_suffix.strip_prefix("git@") {
        rest.split_once(':').map(|(_, after_colon)| after_colon)
    } else if let Some(after_scheme) = without_git_suffix.split_once("://").map(|(_, r)| r) {
        after_scheme
            .split_once('/')
            .map(|(_, after_host)| after_host)
    } else if without_git_suffix.contains('/') {
        Some(without_git_suffix)
    } else {
        None
    }?;

    path.contains('/').then(|| path.to_string())
}

/// `git --git-dir=<bare_dir> config --get remote.origin.url`, or `None` on
/// any failure (no such remote configured).
fn remote_origin_url(
    git_program: &OsStr,
    bare_dir: &Path,
    extra_env: &[(OsString, OsString)],
) -> Option<String> {
    let mut git_dir_arg = OsString::from("--git-dir=");
    git_dir_arg.push(bare_dir.as_os_str());

    let invocation = ProcessInvocation::new(
        "git",
        "remote-origin-url",
        git_program.to_os_string(),
        vec![
            git_dir_arg,
            OsString::from("config"),
            OsString::from("--get"),
            OsString::from("remote.origin.url"),
        ],
        WorkingDirectory::Inherit,
        inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let output = run(&invocation).ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// Resolves the `--repo` scoping for `status`'s `gh` queries (R-DEL-03),
/// from the bare repository's `remote.origin.url`.
pub fn resolve_repo(
    git_program: &OsStr,
    bare_dir: &Path,
    extra_env: &[(OsString, OsString)],
) -> Option<String> {
    remote_origin_url(git_program, bare_dir, extra_env).and_then(|url| derive_repo(&url))
}

/// Looks up PRs via `gh pr list --state all --limit 100` (R-JSN-05, with
/// R-DEL-03 `--repo` scoping when `repo` is `Some`). Absence or failure of
/// `gh` yields an empty list rather than failing `status`.
pub fn list_prs(
    gh_program: &OsStr,
    repo: Option<&str>,
    extra_env: &[(OsString, OsString)],
) -> Vec<PrRecord> {
    let mut args = Vec::new();
    if let Some(repo) = repo {
        args.push(OsString::from("--repo"));
        args.push(OsString::from(repo));
    }
    args.push(OsString::from("--state"));
    args.push(OsString::from("all"));
    args.push(OsString::from("--limit"));
    args.push(OsString::from("100"));
    args.push(OsString::from("--json"));
    args.push(OsString::from(JSON_FIELDS));
    args.push(OsString::from("--template"));
    args.push(OsString::from(TEMPLATE));

    let mut full_args = vec![OsString::from("pr"), OsString::from("list")];
    full_args.extend(args);

    let invocation = ProcessInvocation::new(
        "gh",
        "pr-list",
        gh_program.to_os_string(),
        full_args,
        WorkingDirectory::Inherit,
        inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    match run(&invocation) {
        Ok(output) => parse_pr_list(&String::from_utf8_lossy(&output.stdout)),
        Err(_) => Vec::new(),
    }
}

/// Pure parse of the `status_pr_lines` template output: tab-separated
/// `headRefName #number state url` lines.
fn parse_pr_list(output: &str) -> Vec<PrRecord> {
    let mut records = Vec::new();
    for line in output.lines() {
        let mut fields = line.split('\t');
        let (Some(head_ref_name), Some(number), Some(state), Some(url)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        records.push(PrRecord {
            head_ref_name: head_ref_name.to_string(),
            number: number.to_string(),
            state: state.to_string(),
            url: url.to_string(),
        });
    }
    records
}

/// Matches a worktree to a PR by local branch or `pr/` head name
/// (R-JSN-05), returning the first match.
pub fn match_pr<'a>(prs: &'a [PrRecord], branch: &str, head: Option<&str>) -> Option<&'a PrRecord> {
    prs.iter()
        .find(|pr| pr.head_ref_name == branch || head.is_some_and(|head| pr.head_ref_name == head))
}

#[cfg(test)]
#[path = "gh/tests.rs"]
mod tests;
