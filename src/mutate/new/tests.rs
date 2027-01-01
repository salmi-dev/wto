use super::*;
use crate::mutate::prompt::{FakePrompter, PromptError, PrompterEvent};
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
    let dir = std::env::temp_dir().join(format!("wto-mutate-new-{label}-{stamp}-{id}"));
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
fn run_new(
    args: &[&str],
    leading_assume_yes: bool,
    tmux_is_active: bool,
    cwd: &Path,
    git_program: &OsString,
    gh_program: &OsString,
    tmux_program: &OsString,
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
fn missing_git_fails_before_discovery_or_mutation() {
    let base = managed_base("missing-git");
    let fixture = RecordFixture::new("missing-git");
    let mut fake = FakePrompter::new();

    let out = run_new(
        &["feat/x", "--no-tmux"],
        false,
        false,
        &base,
        &missing_program("git"),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 1);
    assert_eq!(fixture.call_count(), 0);
    assert_eq!(
        fake.events(),
        &[PrompterEvent::WriteStderr(
            "error Missing dependency: git. Run 'wto version' to check dependencies.\n".to_string()
        )]
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn omitted_branch_prompts_and_uses_the_answer() {
    let base = managed_base("prompted-branch");
    let fixture = RecordFixture::new("prompted-branch");
    fixture.set_response(1, "", 0); // check-ref-format branch
    fixture.set_response(2, "", 1); // local exists?
    fixture.set_response(3, "", 1); // remote exists?
    fixture.set_response(4, "", 0); // check-ref-format source
    fixture.set_response(5, "", 0); // verify source on origin
    fixture.set_response(6, "", 0); // fetch
    fixture.set_response(7, "", 0); // worktree add
    fixture.set_response(8, "", 0); // push

    let mut fake = FakePrompter::new();
    fake.push_text_answer(Ok("feature/prompted".to_string()));

    let out = run_new(
        &["--from", "main", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 0);
    assert!(matches!(
        &fake.events()[0],
        PrompterEvent::AskText(prompt, default) if prompt == "New branch" && default.is_empty()
    ));
    assert!(fake.events().iter().any(|event| {
        matches!(event, PrompterEvent::WriteStderr(text) if text.contains("branch pushed to origin: feature/prompted"))
    }));

    let calls = fixture.calls();
    assert!(calls[5][0].starts_with("--git-dir="));
    assert!(
        calls[6]
            .windows(2)
            .any(|w| w[0] == "-b" && w[1] == "feature/prompted")
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn empty_prompted_branch_fails_before_any_git_validation() {
    let base = managed_base("empty-prompted-branch");
    let fixture = RecordFixture::new("empty-prompted-branch");
    let mut fake = FakePrompter::new();
    fake.push_text_answer(Ok(String::new()));

    let out = run_new(
        &["--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 1);
    assert_eq!(fixture.call_count(), 0);
    assert_has_error(fake.events(), "Branch name is required.");

    fs::remove_dir_all(&base).ok();
}

#[test]
fn unknown_trailing_option_fails_before_mutation() {
    let base = managed_base("unknown-option");
    let fixture = RecordFixture::new("unknown-option");
    let mut fake = FakePrompter::new();

    let out = run_new(
        &["feat/x", "--bogus"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 1);
    assert_eq!(fixture.call_count(), 0);
    assert_has_error(fake.events(), "Unknown new option: --bogus");

    fs::remove_dir_all(&base).ok();
}

#[test]
fn from_requires_a_non_empty_value_in_both_forms() {
    let base = managed_base("from-requires-value");
    let fixture = RecordFixture::new("from-requires-value");
    let mut fake = FakePrompter::new();

    let missing = run_new(
        &["feat/x", "--from"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );
    assert_eq!(missing.exit_code, 1);
    assert_has_error(fake.events(), "--from requires a branch name.");

    let mut fake2 = FakePrompter::new();
    let empty = run_new(
        &["feat/x", "--from="],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake2,
    );
    assert_eq!(empty.exit_code, 1);
    assert_has_error(fake2.events(), "--from requires a branch name.");
    assert_eq!(fixture.call_count(), 0);

    fs::remove_dir_all(&base).ok();
}

#[test]
fn terminator_makes_a_hyphen_branch_positional_not_an_unknown_option() {
    let base = managed_base("terminator");
    let fixture = RecordFixture::new("terminator");
    fixture.set_response(1, "", 1); // check-ref-format fails
    let mut fake = FakePrompter::new();

    let out = run_new(
        &["--", "-weird-branch"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 1);
    assert_has_error(fake.events(), "Invalid branch name: -weird-branch");
    assert_eq!(fixture.call_count(), 1);

    fs::remove_dir_all(&base).ok();
}

#[test]
fn preflight_refuses_existing_path_local_branch_and_remote_branch() {
    let base = managed_base("preflight-refusals");
    let existing = base.join("feature/taken");
    fs::create_dir_all(&existing).expect("create existing path");

    // Existing path: only branch-format check runs.
    let fixture_path = RecordFixture::new("preflight-existing-path");
    fixture_path.set_response(1, "", 0);
    let mut fake_path = FakePrompter::new();
    let out_path = run_new(
        &["feature/taken", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_path.env(),
        &mut fake_path,
    );
    assert_eq!(out_path.exit_code, 1);
    assert_has_error(fake_path.events(), "Path already exists:");
    assert_eq!(fixture_path.call_count(), 1);

    // Existing local branch.
    let fixture_local = RecordFixture::new("preflight-local-branch");
    fixture_local.set_response(1, "", 0); // branch format
    fixture_local.set_response(2, "", 0); // refs/heads exists
    let mut fake_local = FakePrompter::new();
    let out_local = run_new(
        &["local-only", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_local.env(),
        &mut fake_local,
    );
    assert_eq!(out_local.exit_code, 1);
    assert_has_error(
        fake_local.events(),
        "Local branch already exists: local-only",
    );

    // Existing remote branch.
    let fixture_remote = RecordFixture::new("preflight-remote-branch");
    fixture_remote.set_response(1, "", 0); // branch format
    fixture_remote.set_response(2, "", 1); // no local branch
    fixture_remote.set_response(3, "", 0); // remote branch exists
    let mut fake_remote = FakePrompter::new();
    let out_remote = run_new(
        &["feature/remote", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_remote.env(),
        &mut fake_remote,
    );
    assert_eq!(out_remote.exit_code, 1);
    assert_has_error(
        fake_remote.events(),
        "Remote branch already exists: feature/remote",
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn source_branch_not_found_and_verify_failure_have_distinct_errors() {
    let base = managed_base("source-verify-failures");

    // Exit 2 => not found.
    let fixture_not_found = RecordFixture::new("source-not-found");
    fixture_not_found.set_response(1, "", 0);
    fixture_not_found.set_response(2, "", 1);
    fixture_not_found.set_response(3, "", 1);
    fixture_not_found.set_response(4, "", 0);
    fixture_not_found.set_response(5, "", 2);
    let mut fake_not_found = FakePrompter::new();
    let out_not_found = run_new(
        &["feat/x", "--from", "no-such", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_not_found.env(),
        &mut fake_not_found,
    );
    assert_eq!(out_not_found.exit_code, 1);
    assert_has_error(
        fake_not_found.events(),
        "Source branch not found on origin: no-such",
    );

    // Exit 1 => verify failure.
    let fixture_verify = RecordFixture::new("source-verify-failed");
    fixture_verify.set_response(1, "", 0);
    fixture_verify.set_response(2, "", 1);
    fixture_verify.set_response(3, "", 1);
    fixture_verify.set_response(4, "", 0);
    fixture_verify.set_response(5, "", 1);
    let mut fake_verify = FakePrompter::new();
    let out_verify = run_new(
        &["feat/x", "--from", "next", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_verify.env(),
        &mut fake_verify,
    );
    assert_eq!(out_verify.exit_code, 1);
    assert_has_error(
        fake_verify.events(),
        "Could not verify source branch 'next' on origin (exit 1).",
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn omitted_from_uses_default_branch_from_origin_head() {
    let base = managed_base("default-branch-origin-head");
    let fixture = RecordFixture::new("default-branch-origin-head");
    fixture.set_response(1, "", 0); // branch format
    fixture.set_response(2, "", 1); // local branch absent
    fixture.set_response(3, "", 1); // remote branch absent
    fixture.set_response(4, "refs/remotes/origin/trunk\n", 0); // symbolic-ref
    fixture.set_response(5, "", 0); // fetch trunk
    fixture.set_response(6, "", 0); // worktree add
    fixture.set_response(7, "", 0); // push

    let mut fake = FakePrompter::new();
    let out = run_new(
        &["feat/x", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 0);

    let calls = fixture.calls();
    assert_eq!(
        calls[3],
        vec![
            format!("--git-dir={}", base.join(".bare").display()),
            "symbolic-ref".to_string(),
            "--quiet".to_string(),
            "refs/remotes/origin/HEAD".to_string(),
        ]
    );
    assert!(
        calls[4]
            .iter()
            .any(|arg| { arg == "+refs/heads/trunk:refs/remotes/origin/trunk" })
    );
    assert!(calls[5].iter().any(|arg| arg == "origin/trunk"));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn mutation_order_is_fetch_then_worktree_then_push() {
    let base = managed_base("mutation-order");
    let fixture = RecordFixture::new("mutation-order");
    fixture.set_response(1, "", 0); // branch format
    fixture.set_response(2, "", 1); // local absent
    fixture.set_response(3, "", 1); // remote absent
    fixture.set_response(4, "", 0); // source format
    fixture.set_response(5, "", 0); // source exists
    fixture.set_response(6, "", 0); // fetch
    fixture.set_response(7, "", 0); // add
    fixture.set_response(8, "", 0); // push

    let mut fake = FakePrompter::new();
    let out = run_new(
        &["feat/x", "--from", "main", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 0);
    let calls = fixture.calls();
    assert_eq!(calls[5][1], "fetch");
    assert_eq!(calls[6][1], "worktree");
    assert_eq!(calls[7][2], "push");

    fs::remove_dir_all(&base).ok();
}

#[test]
fn failed_push_reports_step_failure_and_stops() {
    let base = managed_base("push-failure");
    let fixture = RecordFixture::new("push-failure");
    fixture.set_response(1, "", 0);
    fixture.set_response(2, "", 1);
    fixture.set_response(3, "", 1);
    fixture.set_response(4, "", 0);
    fixture.set_response(5, "", 0);
    fixture.set_response(6, "", 0);
    fixture.set_response(7, "", 0);
    fixture.set_response(8, "", 1);

    let mut fake = FakePrompter::new();
    let out = run_new(
        &["feat/x", "--from", "main", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 1);
    assert_has_error(
        fake.events(),
        "Failed to push new branch 'feat/x' to origin (exit 1).",
    );
    assert_eq!(fixture.call_count(), 8);

    fs::remove_dir_all(&base).ok();
}

#[test]
fn d2_y_without_explicit_session_flag_skips_session_actions() {
    let base = managed_base("d2-y-no-session");
    let fixture = RecordFixture::new("d2-y-no-session");
    fixture.set_response(1, "", 0);
    fixture.set_response(2, "", 1);
    fixture.set_response(3, "", 1);
    fixture.set_response(4, "", 0);
    fixture.set_response(5, "", 0);
    fixture.set_response(6, "", 0);
    fixture.set_response(7, "", 0);
    fixture.set_response(8, "", 0);

    let mut fake = FakePrompter::new();
    let out = run_new(
        &["-y", "feat/x", "--from", "main"],
        false,
        false,
        &base,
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
            .any(|event| matches!(event, PrompterEvent::Confirm(..))),
        "-y without explicit session flag must skip session prompt"
    );
    assert_eq!(fixture.call_count(), 8);

    fs::remove_dir_all(&base).ok();
}

#[test]
fn d11_missing_tmux_fails_after_successful_git_mutation_steps() {
    let base = managed_base("d11-missing-tmux");
    let fixture = RecordFixture::new("d11-missing-tmux");
    fixture.set_response(1, "", 0);
    fixture.set_response(2, "", 1);
    fixture.set_response(3, "", 1);
    fixture.set_response(4, "", 0);
    fixture.set_response(5, "", 0);
    fixture.set_response(6, "", 0);
    fixture.set_response(7, "", 0);
    fixture.set_response(8, "", 0);

    let mut fake = FakePrompter::new();
    let out = run_new(
        &["-y", "feat/x", "--from", "main", "--tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &missing_program("tmux"),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 1);
    assert_has_error(fake.events(), "Missing dependency: tmux.");
    assert_eq!(
        fixture.call_count(),
        8,
        "git mutation steps must complete first"
    );

    let pushed = fake.events().iter().any(
        |event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("branch pushed to origin")),
    );
    assert!(
        pushed,
        "git-success text must be written before tmux dependency error"
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn detached_session_reuses_existing_by_path_with_a_single_lookup() {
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
    assert!(fake.events().iter().any(|event| {
        matches!(event, PrompterEvent::WriteStderr(text) if text.contains("tmux session already exists: existing"))
    }));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn detached_session_name_collision_reports_created_not_existing_by_path() {
    let base = managed_base("detached-name-collision");
    let created_path = base.join("feature/login");
    fs::create_dir_all(&created_path).expect("must create worktree path");

    let fixture = RecordFixture::new("detached-name-collision");
    fixture.set_response(1, "other\t/tmp/somewhere-else\n", 0); // list sessions with paths
    fixture.set_response(
        2,
        &format!(
            "worktree {}\nbranch refs/heads/feature/login\n",
            created_path.display()
        ),
        0,
    );
    fixture.set_response(3, "", 0); // list session names
    fixture.set_response(4, "", 0); // has-session collision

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
    assert!(
        fixture
            .calls()
            .iter()
            .all(|call| call.first().is_none_or(|arg| arg != "new-session"))
    );
    assert!(fake.events().iter().any(|event| {
        matches!(event, PrompterEvent::WriteStderr(text) if text.contains("tmux session created: 200|"))
    }));
    assert!(!fake.events().iter().any(|event| {
        matches!(event, PrompterEvent::WriteStderr(text) if text.contains("tmux session already exists"))
    }));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn command_local_f_is_accepted_and_has_no_further_effect() {
    let base = managed_base("local-f-accepted");
    let fixture = RecordFixture::new("local-f-accepted");
    fixture.set_response(1, "", 0);
    fixture.set_response(2, "", 1);
    fixture.set_response(3, "", 1);
    fixture.set_response(4, "", 0);
    fixture.set_response(5, "", 0);
    fixture.set_response(6, "", 0);
    fixture.set_response(7, "", 0);
    fixture.set_response(8, "", 0);

    let mut fake = FakePrompter::new();
    let out = run_new(
        &["-f", "feat/x", "--from", "main", "--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 0);
    assert_eq!(fixture.call_count(), 8);

    fs::remove_dir_all(&base).ok();
}

#[test]
fn prompt_io_failure_is_reported_as_a_command_error() {
    let base = managed_base("prompt-io-failure");
    let fixture = RecordFixture::new("prompt-io-failure");
    let mut fake = FakePrompter::new();
    fake.push_text_answer(Err(PromptError::Read(std::io::ErrorKind::Other)));

    let out = run_new(
        &["--no-tmux"],
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(out.exit_code, 1);
    assert_eq!(fixture.call_count(), 0);
    assert_has_error(fake.events(), "Failed to read prompt answer");

    fs::remove_dir_all(&base).ok();
}
