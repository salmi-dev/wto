//! Builds the omitted-target `create` picker flow (D10): refreshes origin,
//! combines remote branches with open PR rows scoped through `gh`, sorts and
//! formats the choices, then runs `fzf`. Fetch and PR listing stay separate from
//! target mutation so picker cancellation cannot alter repository state.

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::cli::style::{self, BOLD, CYAN, DIM, MAGENTA};
use crate::mutate::support;
use crate::process::{
    InputStream, OutputStream, ProcessInvocation, WorkingDirectory, run as run_process,
};
use crate::status::gh;

#[derive(Clone)]
struct OpenPrRow {
    head_ref_name: String,
    number: String,
    updated_at: String,
}

#[derive(Clone)]
pub(super) struct CreateChoiceRow {
    pub(super) sort_key: String,
    pub(super) value: String,
    pub(super) display_name: String,
    pub(super) pr_display: String,
    pub(super) date_display: String,
}

pub(super) enum PickerError {
    Cancelled,
    EmptySelection,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn select_create_target(
    color: bool,
    base_dir: &Path,
    git_program: &OsStr,
    gh_program: &OsStr,
    fzf_program: &OsStr,
    extra_env: &[(OsString, OsString)],
) -> Result<String, PickerError> {
    let bare = support::bare_path(base_dir);
    let _ = run_process(&fetch_origin_prune_invocation(
        git_program,
        &bare,
        extra_env,
    ));

    let rows = remote_branch_choices(color, base_dir, git_program, gh_program, extra_env);
    let invocation = fzf_invocation(fzf_program, &picker_header(color), rows, extra_env);
    let output = run_process(&invocation).map_err(|_| PickerError::Cancelled)?;

    let selected = parse_selected_target(&output.stdout);
    if selected.is_empty() {
        return Err(PickerError::EmptySelection);
    }

    Ok(selected)
}

fn remote_branch_choices(
    color: bool,
    base_dir: &Path,
    git_program: &OsStr,
    gh_program: &OsStr,
    extra_env: &[(OsString, OsString)],
) -> String {
    let bare = support::bare_path(base_dir);
    let prs = list_open_prs(git_program, gh_program, &bare, extra_env);

    let mut pr_by_head: HashMap<String, OpenPrRow> = HashMap::new();
    for pr in prs {
        pr_by_head.insert(pr.head_ref_name.clone(), pr);
    }

    let mut seen_pr_heads: HashSet<String> = HashSet::new();
    let mut rows: Vec<CreateChoiceRow> = Vec::new();

    if let Ok(output) = run_process(&for_each_remote_invocation(git_program, &bare, extra_env)) {
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let mut fields = line.split('\t');
            let key = fields.next().unwrap_or_default().to_string();
            let date = fields.next().unwrap_or_default().to_string();
            let reference = fields.next().unwrap_or_default();

            let Some(branch) = reference.strip_prefix("refs/remotes/origin/") else {
                continue;
            };
            if branch == "HEAD" || branch == "origin" {
                continue;
            }

            let mut pr_display = "-".to_string();
            if let Some(pr) = pr_by_head.get(branch) {
                pr_display = format!("#{}", pr.number);
                seen_pr_heads.insert(branch.to_string());
            }

            rows.push(CreateChoiceRow {
                sort_key: key,
                value: branch.to_string(),
                display_name: branch.to_string(),
                pr_display,
                date_display: date,
            });
        }
    }

    for (head, pr) in pr_by_head {
        if seen_pr_heads.contains(&head) {
            continue;
        }

        let pr_number = format!("#{}", pr.number);
        let date_display = if pr.updated_at.len() >= 10 {
            pr.updated_at[..10].to_string()
        } else {
            pr.updated_at.clone()
        };

        rows.push(CreateChoiceRow {
            sort_key: pr.updated_at,
            value: pr_number.clone(),
            display_name: head,
            pr_display: pr_number,
            date_display,
        });
    }

    sort_create_rows_desc(&mut rows);

    let mut out = String::new();
    for row in rows {
        out.push_str(&format_create_choice_row(color, &row));
    }
    out
}

pub(super) fn sort_create_rows_desc(rows: &mut [CreateChoiceRow]) {
    rows.sort_by(|left, right| {
        right
            .sort_key
            .cmp(&left.sort_key)
            .then_with(|| right.value.cmp(&left.value))
            .then_with(|| right.display_name.cmp(&left.display_name))
            .then_with(|| right.pr_display.cmp(&left.pr_display))
            .then_with(|| right.date_display.cmp(&left.date_display))
    });
}

fn list_open_prs(
    git_program: &OsStr,
    gh_program: &OsStr,
    bare: &Path,
    extra_env: &[(OsString, OsString)],
) -> Vec<OpenPrRow> {
    let repo = gh::resolve_repo(git_program, bare, extra_env);

    let mut args = vec![OsString::from("pr"), OsString::from("list")];
    if let Some(repo) = repo {
        args.push(OsString::from("--repo"));
        args.push(OsString::from(repo));
    }
    args.push(OsString::from("--state"));
    args.push(OsString::from("open"));
    args.push(OsString::from("--limit"));
    args.push(OsString::from("100"));
    args.push(OsString::from("--json"));
    args.push(OsString::from("number,headRefName,updatedAt"));
    args.push(OsString::from("--template"));
    args.push(OsString::from(
        "{{range .}}{{printf \"%s\\t%v\\t%s\\n\" .headRefName .number .updatedAt}}{{end}}",
    ));

    let invocation = ProcessInvocation::new(
        "gh",
        "pr-list-open",
        gh_program.to_os_string(),
        args,
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Null,
    );

    let Ok(output) = run_process(&invocation) else {
        return Vec::new();
    };

    let mut rows = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let mut fields = line.split('\t');
        let head_ref_name = fields.next().unwrap_or_default().to_string();
        let number = fields.next().unwrap_or_default().to_string();
        let updated_at = fields.next().unwrap_or_default().to_string();

        if head_ref_name.is_empty() || number.is_empty() {
            continue;
        }

        rows.push(OpenPrRow {
            head_ref_name,
            number,
            updated_at,
        });
    }

    rows
}

fn picker_header(color: bool) -> String {
    format!(
        "{}  {}  {}",
        style::style(color, BOLD, &format!("{:<56}", "target")),
        style::style(color, BOLD, &format!("{:<8}", "PR")),
        style::style(color, BOLD, &format!("{:<10}", "date")),
    )
}

fn format_create_choice_row(color: bool, row: &CreateChoiceRow) -> String {
    let pr_color = if row.pr_display == "-" { DIM } else { MAGENTA };

    format!(
        "{}  {}  {}\t{}\n",
        style::style(color, CYAN, &format!("{:<56}", row.display_name)),
        style::style(color, pr_color, &format!("{:<8}", row.pr_display)),
        style::style(color, DIM, &format!("{:<10}", row.date_display)),
        row.value,
    )
}

fn parse_selected_target(stdout: &[u8]) -> String {
    let line = String::from_utf8_lossy(stdout)
        .lines()
        .next()
        .unwrap_or_default()
        .to_string();

    line.split_once('\t')
        .map(|(_, value)| value.to_string())
        .unwrap_or_default()
}

fn fetch_origin_prune_invocation(
    git_program: &OsStr,
    bare: &Path,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "fetch-origin-prune-for-create-picker",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("fetch"),
            OsString::from("origin"),
            OsString::from("--prune"),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Null,
        OutputStream::Null,
    )
}

fn for_each_remote_invocation(
    git_program: &OsStr,
    bare: &Path,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "git",
        "for-each-ref-create-picker",
        git_program.to_os_string(),
        vec![
            support::git_dir_arg(bare),
            OsString::from("for-each-ref"),
            OsString::from("--sort=-committerdate"),
            OsString::from(
                "--format=%(committerdate:iso8601-strict)%09%(committerdate:short)%09%(refname)",
            ),
            OsString::from("refs/remotes/origin"),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Inherit,
    )
}

fn fzf_invocation(
    fzf_program: &OsStr,
    header: &str,
    rows: String,
    extra_env: &[(OsString, OsString)],
) -> ProcessInvocation {
    ProcessInvocation::new(
        "fzf",
        "select-create-target",
        fzf_program.to_os_string(),
        vec![
            OsString::from("--ansi"),
            OsString::from("--prompt=create> "),
            OsString::from(format!("--header={header}")),
            OsString::from("--delimiter=\t"),
            OsString::from("--with-nth=1"),
        ],
        WorkingDirectory::Inherit,
        support::inherited_env(extra_env),
        InputStream::Bytes(rows.into_bytes()),
        OutputStream::Capture,
        OutputStream::Inherit,
    )
}
