use super::*;
use crate::mutate::prompt::{FakePrompter, PrompterEvent};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn fixture_fake_child() -> OsString {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test/fixtures/fake-child")
        .into_os_string()
}

fn missing_program(name: &str) -> OsString {
    OsString::from(format!("wto-test-missing-{name}-program-does-not-exist"))
}

fn unique_temp_dir(label: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after unix epoch")
        .as_nanos();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("wto-mutate-create-{label}-{stamp}-{id}"));
    fs::create_dir_all(&dir).expect("must create temp directory");
    dir
}

fn read_calls(calls_file: &Path) -> Vec<Vec<String>> {
    let Ok(text) = fs::read_to_string(calls_file) else {
        return Vec::new();
    };
    let mut calls = Vec::new();
    let mut current: Option<Vec<String>> = None;
    for line in text.lines() {
        if line == "call" {
            if let Some(call) = current.take() {
                calls.push(call);
            }
            current = Some(Vec::new());
        } else if let Some(value) = line.strip_prefix("arg=")
            && let Some(call) = current.as_mut()
        {
            call.push(value.to_string());
        }
    }
    if let Some(call) = current {
        calls.push(call);
    }
    calls
}

struct RecordFixture {
    responses: PathBuf,
    calls_file: PathBuf,
}

impl RecordFixture {
    fn new(label: &str) -> Self {
        let responses = unique_temp_dir(label);
        let calls_file = responses.join("calls");
        Self {
            responses,
            calls_file,
        }
    }

    fn set_response(&self, n: usize, stdout: &str, exit_code: i32) {
        fs::write(self.responses.join(format!("{n}.stdout")), stdout).expect("write stdout");
        if exit_code != 0 {
            fs::write(
                self.responses.join(format!("{n}.exit")),
                exit_code.to_string(),
            )
            .expect("write exit code");
        }
    }

    fn env(&self) -> Vec<(OsString, OsString)> {
        vec![
            (OsString::from("FAKE_CHILD_MODE"), OsString::from("record")),
            (
                OsString::from("FAKE_CHILD_CALLS_FILE"),
                self.calls_file.clone().into_os_string(),
            ),
            (
                OsString::from("FAKE_CHILD_RESPONSES_DIR"),
                self.responses.clone().into_os_string(),
            ),
        ]
    }

    fn calls(&self) -> Vec<Vec<String>> {
        read_calls(&self.calls_file)
    }

    fn call_count(&self) -> usize {
        self.calls().len()
    }
}

impl Drop for RecordFixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.responses).ok();
    }
}

fn managed_base(label: &str) -> PathBuf {
    let base = unique_temp_dir(label);
    fs::create_dir_all(base.join(".bare")).expect("must create .bare");
    base
}

#[allow(clippy::too_many_arguments)]
fn run_create(
    args: &[&str],
    leading_assume_yes: bool,
    tmux_is_active: bool,
    cwd: &Path,
    git_program: &OsString,
    gh_program: &OsString,
    tmux_program: &OsString,
    fzf_program: &OsString,
    extra_env: &[(OsString, OsString)],
    prompter: &mut FakePrompter,
) -> Outcome {
    run(
        args.iter().map(OsString::from).collect(),
        leading_assume_yes,
        false,
        tmux_is_active,
        cwd,
        git_program,
        gh_program,
        tmux_program,
        fzf_program,
        extra_env,
        prompter,
    )
}

fn assert_has_error(events: &[PrompterEvent], message: &str) {
    assert!(
        events.iter().any(
            |event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains(message))
        ),
        "events: {events:?}"
    );
}

#[test]
fn sanitize_path_part_matches_shell_normalization() {
    assert_eq!(sanitize_path_part("feature/x"), "feature/x");
    assert_eq!(sanitize_path_part("./feature/x/"), "feature/x");
    assert_eq!(sanitize_path_part("///feature//x///"), "feature/x");
}

#[test]
fn branch_path_matches_single_double_and_nested_slash_forms() {
    let base = PathBuf::from("/tmp/managed");
    assert_eq!(
        branch_path(&base, "feature"),
        PathBuf::from("/tmp/managed/br/feature")
    );
    assert_eq!(
        branch_path(&base, "feature/x"),
        PathBuf::from("/tmp/managed/feature/x")
    );
    assert_eq!(
        branch_path(&base, "a/b/c"),
        PathBuf::from("/tmp/managed/br/a/b/c")
    );
}

#[test]
fn pr_path_sanitizes_head_name_the_same_way_as_shell() {
    let base = PathBuf::from("/tmp/managed");
    assert_eq!(
        pr_path(&base, "feat//x"),
        PathBuf::from("/tmp/managed/pr/feat/x")
    );
    assert_eq!(pr_path(&base, "./x"), PathBuf::from("/tmp/managed/pr/x"));
    assert_eq!(
        pr_path(&base, "a/b/c/"),
        PathBuf::from("/tmp/managed/pr/a/b/c")
    );
}

#[test]
fn parse_leading_flags_supports_yes_tmux_and_terminator() {
    let (yes, mode, remaining) = parse_leading_flags(vec![
        OsString::from("-y"),
        OsString::from("--tmux"),
        OsString::from("--"),
        OsString::from("feature/x"),
    ]);

    assert!(yes);
    assert_eq!(mode, SessionMode::Detached);
    assert_eq!(remaining, vec![OsString::from("feature/x")]);
}

#[test]
fn apply_post_target_option_accepts_session_flags_and_rejects_unknown() {
    let mut mode = SessionMode::Prompt;
    apply_post_target_option(Some(&OsString::from("--tmux")), &mut mode)
        .expect("--tmux must be accepted");
    assert_eq!(mode, SessionMode::Detached);

    apply_post_target_option(Some(&OsString::from("--no-tmux")), &mut mode)
        .expect("--no-tmux must be accepted");
    assert_eq!(mode, SessionMode::None);

    let error = apply_post_target_option(Some(&OsString::from("--bogus")), &mut mode)
        .expect_err("unknown option must fail");
    assert_eq!(error, "Unknown create option: --bogus");
}

#[test]
fn sort_create_rows_desc_uses_full_row_order_for_equal_sort_keys() {
    let mut rows = vec![
        CreateChoiceRow {
            sort_key: "2026-01-02T00:00:00Z".to_string(),
            value: "feature/y".to_string(),
            display_name: "feature/x".to_string(),
            pr_display: "#2".to_string(),
            date_display: "2026-01-01".to_string(),
        },
        CreateChoiceRow {
            sort_key: "2026-01-03T00:00:00Z".to_string(),
            value: "feature/a".to_string(),
            display_name: "feature/a".to_string(),
            pr_display: "-".to_string(),
            date_display: "2026-01-03".to_string(),
        },
        CreateChoiceRow {
            sort_key: "2026-01-02T00:00:00Z".to_string(),
            value: "feature/z".to_string(),
            display_name: "feature/z".to_string(),
            pr_display: "-".to_string(),
            date_display: "2026-01-01".to_string(),
        },
        CreateChoiceRow {
            sort_key: "2026-01-02T00:00:00Z".to_string(),
            value: "feature/y".to_string(),
            display_name: "feature/y".to_string(),
            pr_display: "-".to_string(),
            date_display: "2026-01-01".to_string(),
        },
        CreateChoiceRow {
            sort_key: "2026-01-02T00:00:00Z".to_string(),
            value: "feature/y".to_string(),
            display_name: "feature/x".to_string(),
            pr_display: "-".to_string(),
            date_display: "2026-01-01".to_string(),
        },
        CreateChoiceRow {
            sort_key: "2026-01-02T00:00:00Z".to_string(),
            value: "feature/y".to_string(),
            display_name: "feature/x".to_string(),
            pr_display: "#2".to_string(),
            date_display: "2026-01-02".to_string(),
        },
    ];

    sort_create_rows_desc(&mut rows);

    let actual: Vec<(String, String, String, String, String)> = rows
        .iter()
        .map(|row| {
            (
                row.sort_key.clone(),
                row.value.clone(),
                row.display_name.clone(),
                row.pr_display.clone(),
                row.date_display.clone(),
            )
        })
        .collect();

    assert_eq!(
        actual,
        vec![
            (
                "2026-01-03T00:00:00Z".to_string(),
                "feature/a".to_string(),
                "feature/a".to_string(),
                "-".to_string(),
                "2026-01-03".to_string(),
            ),
            (
                "2026-01-02T00:00:00Z".to_string(),
                "feature/z".to_string(),
                "feature/z".to_string(),
                "-".to_string(),
                "2026-01-01".to_string(),
            ),
            (
                "2026-01-02T00:00:00Z".to_string(),
                "feature/y".to_string(),
                "feature/y".to_string(),
                "-".to_string(),
                "2026-01-01".to_string(),
            ),
            (
                "2026-01-02T00:00:00Z".to_string(),
                "feature/y".to_string(),
                "feature/x".to_string(),
                "-".to_string(),
                "2026-01-01".to_string(),
            ),
            (
                "2026-01-02T00:00:00Z".to_string(),
                "feature/y".to_string(),
                "feature/x".to_string(),
                "#2".to_string(),
                "2026-01-02".to_string(),
            ),
            (
                "2026-01-02T00:00:00Z".to_string(),
                "feature/y".to_string(),
                "feature/x".to_string(),
                "#2".to_string(),
                "2026-01-01".to_string(),
            ),
        ]
    );
}

#[test]
fn missing_git_fails_before_discovery_or_mutation() {
    let base = managed_base("missing-git");
    let fixture = RecordFixture::new("missing-git");
    let mut fake = FakePrompter::new();

    let out = run_create(
        &["feature/x", "--no-tmux"],
        false,
        false,
        &base,
        &missing_program("git"),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 1);
    assert_eq!(fixture.call_count(), 0);
    assert_has_error(
        fake.events(),
        "Missing dependency: git. Run 'wto version' to check dependencies.",
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn missing_gh_fails_before_discovery_or_mutation() {
    let base = managed_base("missing-gh");
    let fixture = RecordFixture::new("missing-gh");
    let mut fake = FakePrompter::new();

    let out = run_create(
        &["feature/x", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &missing_program("gh"),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 1);
    assert_eq!(fixture.call_count(), 0);
    assert_has_error(
        fake.events(),
        "Missing dependency: gh. Run 'wto version' to check dependencies.",
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn unknown_second_option_fails_before_mutation() {
    let base = managed_base("unknown-option");
    let fixture = RecordFixture::new("unknown-option");
    let mut fake = FakePrompter::new();

    let out = run_create(
        &["feature/x", "--bogus"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 1);
    assert_eq!(fixture.call_count(), 0);
    assert_has_error(fake.events(), "Unknown create option: --bogus");

    fs::remove_dir_all(&base).ok();
}

#[test]
fn invalid_pr_selector_fails_before_mutation() {
    let base = managed_base("invalid-pr-selector");
    let fixture = RecordFixture::new("invalid-pr-selector");
    let mut fake = FakePrompter::new();

    let out = run_create(
        &["#abc", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 1);
    assert_eq!(fixture.call_count(), 0);
    assert_has_error(fake.events(), "Invalid PR selector: #abc");

    fs::remove_dir_all(&base).ok();
}

#[test]
fn branch_target_existing_path_fails_before_fetch() {
    let base = managed_base("branch-existing-path");
    let fixture = RecordFixture::new("branch-existing-path");
    let existing = base.join("feature/login");
    fs::create_dir_all(&existing).expect("create existing path");
    let mut fake = FakePrompter::new();

    let out = run_create(
        &["feature/login", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 1);
    assert_eq!(fixture.call_count(), 0);
    assert_has_error(
        fake.events(),
        &format!("Path already exists: {}", existing.display()),
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn branch_target_fetches_and_creates_new_local_branch_when_missing() {
    let base = managed_base("branch-new-local");
    let fixture = RecordFixture::new("branch-new-local");
    fixture.set_response(1, "", 0); // fetch
    fixture.set_response(2, "", 1); // show-ref local branch exists?
    fixture.set_response(3, "", 0); // worktree add -b
    let mut fake = FakePrompter::new();

    let out = run_create(
        &["feature/login", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 0);
    assert!(fake.events().iter().any(|event| {
        matches!(event, PrompterEvent::WriteStderr(text) if text.contains("worktree created at"))
    }));

    let calls = fixture.calls();
    assert_eq!(calls.len(), 3);
    assert!(
        calls[0]
            .contains(&"+refs/heads/feature/login:refs/remotes/origin/feature/login".to_string())
    );
    assert!(
        calls[2]
            .windows(2)
            .any(|w| w[0] == "-b" && w[1] == "feature/login")
    );
    assert!(calls[2].contains(&format!("origin/{}", "feature/login")));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn branch_target_uses_existing_local_branch_when_present() {
    let base = managed_base("branch-existing-local");
    let fixture = RecordFixture::new("branch-existing-local");
    fixture.set_response(1, "", 0); // fetch
    fixture.set_response(2, "", 0); // show-ref local exists
    fixture.set_response(3, "", 0); // worktree add existing
    let mut fake = FakePrompter::new();

    let out = run_create(
        &["feature/login", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 0);

    let calls = fixture.calls();
    assert_eq!(calls.len(), 3);
    assert!(calls[2].contains(&"worktree".to_string()));
    assert!(calls[2].contains(&"add".to_string()));
    assert!(calls[2].contains(&"feature/login".to_string()));
    assert!(!calls[2].contains(&"-b".to_string()));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn create_main_target_uses_shared_main_worktree_helper_flow() {
    let base = managed_base("create-main");
    let fixture = RecordFixture::new("create-main");
    fixture.set_response(1, "refs/remotes/origin/main\n", 0); // origin-head
    fixture.set_response(2, "", 0); // fetch default branch
    fixture.set_response(3, "", 1); // show-ref refs/heads/main (missing local)
    fixture.set_response(4, "", 0); // worktree add -b main
    let mut fake = FakePrompter::new();

    let out = run_create(
        &["main", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 0);

    let calls = fixture.calls();
    assert_eq!(calls.len(), 4);
    assert_eq!(calls[0][1], "symbolic-ref");
    assert!(calls[3].windows(2).any(|w| w[0] == "-b" && w[1] == "main"));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn pr_target_uses_head_from_gh_and_scopes_repo() {
    let base = managed_base("pr-target-head");
    let fixture = RecordFixture::new("pr-target-head");
    fixture.set_response(1, "https://example.test/owner/repo.git\n", 0); // remote.origin.url
    fixture.set_response(2, "feature/seven\n", 0); // gh pr view head
    fixture.set_response(3, "", 0); // fetch pr
    fixture.set_response(4, "", 0); // worktree add
    let mut fake = FakePrompter::new();

    let out = run_create(
        &["#7", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 0);

    let calls = fixture.calls();
    assert_eq!(calls.len(), 4);
    assert_eq!(calls[1][0], "pr");
    assert_eq!(calls[1][1], "view");
    assert!(
        calls[1]
            .windows(2)
            .any(|w| w[0] == "--repo" && w[1] == "owner/repo")
    );

    let expected_path = base.join("pr/feature/seven").display().to_string();
    assert!(calls[3].contains(&expected_path));

    let local_branch = format!("{}-PR7", base.file_name().unwrap().to_string_lossy());
    assert!(calls[3].contains(&local_branch));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn pr_target_falls_back_to_pr_number_when_gh_view_fails() {
    let base = managed_base("pr-target-fallback");
    let fixture = RecordFixture::new("pr-target-fallback");
    fixture.set_response(1, "", 1); // remote.origin.url fails -> no --repo
    fixture.set_response(2, "", 1); // gh pr view fails
    fixture.set_response(3, "", 0); // fetch pr
    fixture.set_response(4, "", 0); // worktree add
    let mut fake = FakePrompter::new();

    let out = run_create(
        &["#7", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 0);

    let calls = fixture.calls();
    assert_eq!(calls.len(), 4);
    let expected_path = base.join("pr/PR7").display().to_string();
    assert!(calls[3].contains(&expected_path));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn omitted_target_picker_runs_fetch_before_picker_and_cancel_errors() {
    let base = managed_base("picker-cancel");
    let fixture = RecordFixture::new("picker-cancel");
    fixture.set_response(1, "", 1); // fetch origin --prune (ignored failure)
    fixture.set_response(2, "", 1); // remote.origin.url fails
    fixture.set_response(3, "", 0); // gh pr list open
    fixture.set_response(4, "", 0); // for-each-ref remotes/origin
    fixture.set_response(5, "", 130); // fzf cancelled
    let mut fake = FakePrompter::new();

    let out = run_create(
        &[],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 1);
    assert_has_error(fake.events(), "No target selected.");

    let calls = fixture.calls();
    assert_eq!(calls.len(), 5);
    assert_eq!(calls[0][1], "fetch");
    assert!(calls[0].contains(&"--prune".to_string()));
    assert_eq!(calls[4][0], "--ansi");
    assert!(calls[4].iter().any(|arg| arg == "--prompt=create> "));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn omitted_target_picker_selection_routes_to_branch_creation() {
    let base = managed_base("picker-select");
    let fixture = RecordFixture::new("picker-select");
    fixture.set_response(1, "", 0); // fetch origin --prune
    fixture.set_response(2, "", 1); // remote.origin.url fails
    fixture.set_response(3, "", 0); // gh pr list open
    fixture.set_response(
        4,
        "2026-01-02T03:04:05Z\t2026-01-02\trefs/remotes/origin/feature/new\n",
        0,
    ); // for-each-ref
    fixture.set_response(5, "label\tfeature/new\n", 0); // fzf pick
    fixture.set_response(6, "", 0); // fetch branch
    fixture.set_response(7, "", 1); // show-ref local missing
    fixture.set_response(8, "", 0); // worktree add -b
    let mut fake = FakePrompter::new();

    let out = run_create(
        &["--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 0);

    let calls = fixture.calls();
    assert_eq!(calls.len(), 8);
    assert!(
        calls[5].contains(&"+refs/heads/feature/new:refs/remotes/origin/feature/new".to_string())
    );
    assert!(
        calls[7]
            .windows(2)
            .any(|w| w[0] == "-b" && w[1] == "feature/new")
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn yes_without_session_flag_creates_no_tmux_session_actions() {
    let base = managed_base("yes-without-session");
    let fixture = RecordFixture::new("yes-without-session");
    fixture.set_response(1, "", 0);
    fixture.set_response(2, "", 1);
    fixture.set_response(3, "", 0);
    let mut fake = FakePrompter::new();

    let out = run_create(
        &["-y", "feature/no-session"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 0);
    assert!(
        !fake
            .events()
            .iter()
            .any(|event| matches!(event, PrompterEvent::Confirm(_, _)))
    );
    assert_eq!(fixture.call_count(), 3);

    fs::remove_dir_all(&base).ok();
}

#[test]
fn prompt_mode_asks_for_session_with_default_no_and_decline_skips_tmux() {
    let base = managed_base("prompt-decline");
    let fixture = RecordFixture::new("prompt-decline");
    fixture.set_response(1, "", 0);
    fixture.set_response(2, "", 1);
    fixture.set_response(3, "", 0);
    let mut fake = FakePrompter::new();
    fake.push_confirm_answer(Ok(false));

    let out = run_create(
        &["feature/prompt"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 0);
    assert!(fake.events().iter().any(
        |event| matches!(event, PrompterEvent::Confirm(prompt, default_yes) if prompt == "Create tmux session for this worktree?" && !default_yes)
    ));
    assert_eq!(fixture.call_count(), 3);

    fs::remove_dir_all(&base).ok();
}

#[test]
fn missing_tmux_for_requested_detached_session_fails_after_git_mutation_steps() {
    let base = managed_base("missing-tmux-detached");
    let fixture = RecordFixture::new("missing-tmux-detached");
    fixture.set_response(1, "", 0); // fetch branch
    fixture.set_response(2, "", 1); // show-ref local missing
    fixture.set_response(3, "", 0); // worktree add
    let mut fake = FakePrompter::new();

    let out = run_create(
        &["-y", "feature/missing", "--tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &missing_program("tmux"),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 1);
    assert_eq!(fixture.call_count(), 3);
    assert_has_error(
        fake.events(),
        "Missing dependency: tmux. Run 'wto version' to check dependencies.",
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn detached_session_reuses_existing_by_path() {
    let base = managed_base("detached-existing-by-path");
    let created_path = base.join("feature/existing");
    fs::create_dir_all(&created_path).expect("must create worktree path");

    let fixture = RecordFixture::new("detached-existing-by-path");
    fixture.set_response(1, &format!("existing\t{}\n", created_path.display()), 0);

    let mut fake = FakePrompter::new();
    let out = detached_session_outcome(
        false,
        &mut fake,
        &base,
        &created_path,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
    );

    assert_eq!(out.exit_code, 0);
    assert_eq!(fixture.call_count(), 1);
    assert!(fake.events().iter().any(
        |event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("tmux session already exists: existing"))
    ));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn detached_session_name_collision_reports_created_not_existing_by_path() {
    let base = managed_base("detached-name-collision");
    let created_path = base.join("feature/login");
    fs::create_dir_all(&created_path).expect("must create worktree path");

    let fixture = RecordFixture::new("detached-name-collision");
    fixture.set_response(1, "other\t/tmp/somewhere-else\n", 0); // list-sessions with paths
    fixture.set_response(
        2,
        &format!(
            "worktree {}\nbranch refs/heads/feature/login\n",
            created_path.display()
        ),
        0,
    ); // worktree list
    fixture.set_response(3, "", 0); // list #S
    fixture.set_response(4, "", 0); // has-session yes (collision)

    let mut fake = FakePrompter::new();
    let out = detached_session_outcome(
        false,
        &mut fake,
        &base,
        &created_path,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
    );

    assert_eq!(out.exit_code, 0);
    assert_eq!(fixture.call_count(), 4);
    assert!(fake.events().iter().any(
        |event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("tmux session created: 200|"))
    ));
    assert!(!fake.events().iter().any(
        |event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("tmux session already exists"))
    ));

    fs::remove_dir_all(&base).ok();
}
