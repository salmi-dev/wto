use super::*;
use crate::mutate::prompt::{FakePrompter, PrompterEvent};
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn fixture_fake_child() -> OsString {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test/fixtures/fake-child")
        .into_os_string()
}

fn unique_temp_dir(label: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after unix epoch")
        .as_nanos();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("wto-mutate-close-{label}-{stamp}-{id}"));
    fs::create_dir_all(&dir).expect("must create temp directory");
    dir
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

    fn calls(&self) -> String {
        fs::read_to_string(&self.calls_file).unwrap_or_default()
    }
}

impl Drop for RecordFixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.responses).ok();
    }
}

fn managed_fixture(label: &str) -> (PathBuf, PathBuf) {
    let base = unique_temp_dir(label);
    fs::create_dir_all(base.join(".bare")).expect("must create bare");
    let worktree = base.join("feature/close");
    fs::create_dir_all(&worktree).expect("must create worktree");
    (base, worktree)
}

fn set_initial_summary_responses(
    fixture: &RecordFixture,
    base: &Path,
    worktree: &Path,
    branch: &str,
) {
    fixture.set_response(
        1,
        &format!(
            "worktree {0}\nHEAD aaaa\nbare\nworktree {1}\nHEAD bbbb\nbranch refs/heads/{branch}\n",
            base.join(".bare").display(),
            worktree.display()
        ),
        0,
    );
    fixture.set_response(2, "2027-01-01\n", 0);
    fixture.set_response(3, "", 0);
    fixture.set_response(4, "origin/feature/close\n", 0);
    fixture.set_response(5, "0\n", 0);
    fixture.set_response(6, "", 0);
}

#[test]
fn parse_close_flags_tracks_force_and_assume_yes() {
    let (yes, force, remaining) =
        parse_leading_flags(vec![OsString::from("-f"), OsString::from("feature/x")]);
    assert!(yes);
    assert!(force);
    assert_eq!(remaining, vec![OsString::from("feature/x")]);
}

#[test]
fn yes_refuses_when_dirty_status_is_unknown_and_does_not_mutate() {
    let (base, worktree) = managed_fixture("unknown-dirty-status");
    let fixture = RecordFixture::new("unknown-dirty-status-responses");

    fixture.set_response(
        1,
        &format!(
            "worktree {0}\nHEAD aaaa\nbare\nworktree {1}\nHEAD bbbb\nbranch refs/heads/feature/close\n",
            base.join(".bare").display(),
            worktree.display()
        ),
        0,
    );
    fixture.set_response(2, "2027-01-01\n", 0);
    fixture.set_response(3, "", 17);
    fixture.set_response(4, "origin/feature/close\n", 0);
    fixture.set_response(5, "0\n", 0);
    fixture.set_response(6, "", 0);

    fixture.set_response(7, "", 17);
    fixture.set_response(8, "origin/feature/close\n", 0);
    fixture.set_response(9, "0\n", 0);

    let mut prompter = FakePrompter::new();
    let outcome = run(
        vec![OsString::from("-y"), OsString::from("feature/close")],
        false,
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut prompter,
    );

    assert_eq!(outcome.exit_code, 1);
    assert!(
        prompter.events().iter().any(|event| matches!(
            event,
            PrompterEvent::WriteStderr(text)
                if text.contains("state")
                    && text.contains("unknown (Unable to determine whether worktree has uncommitted changes.)")
        )),
        "summary must not label unknown dirty-state as clean"
    );
    assert!(
        prompter.events().iter().any(|event| matches!(
            event,
            PrompterEvent::WriteStderr(text)
                if text.contains("Cannot close with -y:")
                    && text.contains("Unable to determine whether worktree has uncommitted changes.")
        )),
        "-y must fail closed on unknown dirty-state"
    );
    assert_eq!(
        prompter
            .events()
            .iter()
            .filter(|event| matches!(event, PrompterEvent::Confirm(..)))
            .count(),
        0,
        "-y flow should not prompt before refusing"
    );

    let calls = fixture.calls();
    assert!(!calls.contains("arg=kill-session"));
    assert!(!calls.contains("arg=remove"));
    assert!(!calls.contains("arg=-D"));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn yes_refuses_when_rev_list_is_unknown_and_does_not_mutate() {
    let (base, worktree) = managed_fixture("unknown-rev-list");
    let fixture = RecordFixture::new("unknown-rev-list-responses");
    set_initial_summary_responses(&fixture, &base, &worktree, "feature/close");

    fixture.set_response(5, "", 21);
    fixture.set_response(7, "", 0);
    fixture.set_response(8, "origin/feature/close\n", 0);
    fixture.set_response(9, "", 21);

    let mut prompter = FakePrompter::new();
    let outcome = run(
        vec![OsString::from("-y"), OsString::from("feature/close")],
        false,
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut prompter,
    );

    assert_eq!(outcome.exit_code, 1);
    assert!(
        prompter.events().iter().any(|event| matches!(
            event,
            PrompterEvent::WriteStderr(text)
                if text.contains("unpushed")
                    && text.contains("Unable to determine whether branch is fully pushed to origin/feature/close.")
        )),
        "summary must report unknown unpushed state as a reason"
    );
    assert!(
        prompter.events().iter().any(|event| matches!(
            event,
            PrompterEvent::WriteStderr(text)
                if text.contains("Cannot close with -y:")
                    && text.contains("Unable to determine whether branch is fully pushed to origin/feature/close.")
        )),
        "-y must fail closed on unknown rev-list state"
    );

    let calls = fixture.calls();
    assert!(!calls.contains("arg=kill-session"));
    assert!(!calls.contains("arg=remove"));
    assert!(!calls.contains("arg=-D"));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn empty_selector_is_treated_as_omitted_and_uses_picker_flow() {
    let (base, worktree) = managed_fixture("empty-selector-picker");
    let fixture = RecordFixture::new("empty-selector-picker-responses");

    fixture.set_response(
        1,
        &format!(
            "worktree {0}\nHEAD aaaa\nbare\nworktree {1}\nHEAD bbbb\nbranch refs/heads/feature/close\n",
            base.join(".bare").display(),
            worktree.display()
        ),
        0,
    );

    let mut prompter = FakePrompter::new();
    let outcome = run(
        vec![OsString::from("")],
        false,
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        OsStr::new("/definitely-missing-fzf"),
        &fixture.env(),
        &mut prompter,
    );

    assert_eq!(outcome.exit_code, 1);
    assert!(
        prompter.events().iter().any(|event| matches!(
            event,
            PrompterEvent::WriteStderr(text) if text.contains("Missing dependency: fzf")
        )),
        "an empty selector should enter omitted-selector picker flow"
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn fresh_risk_after_the_first_prompt_is_respected() {
    let (base, worktree) = managed_fixture("fresh-risk");
    let fixture = RecordFixture::new("fresh-risk-responses");
    set_initial_summary_responses(&fixture, &base, &worktree, "feature/close");

    // The first risk evaluation after `Close this worktree?` sees a dirty
    // worktree, even though the summary was clean.
    fixture.set_response(7, " M changed.txt\n", 0);
    fixture.set_response(8, "origin/feature/close\n", 0);
    fixture.set_response(9, "0\n", 0);

    let mut prompter = FakePrompter::new();
    prompter.push_confirm_answer(Ok(true));
    prompter.push_confirm_answer(Ok(false));

    let outcome = run(
        vec![OsString::from("feature/close")],
        false,
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut prompter,
    );

    assert_eq!(outcome.exit_code, 1);
    assert!(
        prompter
            .events()
            .iter()
            .any(|event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("worktree has uncommitted changes")))
    );
    assert_eq!(
        prompter
            .events()
            .iter()
            .filter(|event| matches!(event, PrompterEvent::Confirm(..)))
            .count(),
        2,
        "fresh risk must trigger the abandon prompt"
    );
    let calls = fixture.calls();
    assert!(!calls.contains("arg=kill-session"));
    assert!(!calls.contains("arg=remove"));
    assert!(!calls.contains("arg=-D"));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn removal_failure_reports_the_exact_step_and_exit_code() {
    let fixture = RecordFixture::new("remove-failure");
    fixture.set_response(1, "", 17);
    let base = unique_temp_dir("remove-failure-base");
    let path = base.join("feature/close");

    let failure = steps::remove_worktree(
        &fixture_fake_child(),
        &base.join(".bare"),
        &path,
        true,
        &fixture.env(),
    )
    .expect_err("remove should fail");

    assert_eq!(
        failure.message,
        format!(
            "Failed to remove worktree at '{}' (exit 17).",
            path.display()
        )
    );
    assert!(fixture.calls().contains("arg=--force"));
    fs::remove_dir_all(&base).ok();
}

#[test]
fn kill_session_failure_is_ignored_and_removal_still_runs() {
    let (base, worktree) = managed_fixture("kill-failure-ignored");
    let fixture = RecordFixture::new("kill-failure-ignored-responses");
    set_initial_summary_responses(&fixture, &base, &worktree, "feature/close");

    // Risk checks after the summary and before mutation stay clean.
    fixture.set_response(7, "", 0);
    fixture.set_response(8, "origin/feature/close\n", 0);
    fixture.set_response(9, "0\n", 0);

    // Final pre-mutation ordering: revalidate session path first, then refresh risk.
    fixture.set_response(
        10,
        &format!("200| app | feature/close\t{}\n", worktree.display()),
        0,
    );
    fixture.set_response(11, "", 0);
    fixture.set_response(12, "origin/feature/close\n", 0);
    fixture.set_response(13, "0\n", 0);

    // Revalidated kill fails and must be ignored.
    fixture.set_response(14, "", 29);

    // Worktree remove succeeds; local-branch probe says branch ref is absent.
    fixture.set_response(16, "", 1);

    let mut prompter = FakePrompter::new();
    let outcome = run(
        vec![OsString::from("feature/close")],
        true,
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut prompter,
    );

    assert_eq!(outcome.exit_code, 0);

    let calls = fixture.calls();
    let final_revalidation_index = calls
        .rfind("arg=list-sessions")
        .expect("final revalidation list-sessions should run");
    let final_status_index = calls
        .rfind("arg=status")
        .expect("final risk status should run");
    let final_rev_list_index = calls
        .rfind("arg=rev-list")
        .expect("final risk rev-list should run");
    let kill_index = calls
        .find("arg=kill-session")
        .expect("kill-session should be invoked");
    let remove_index = calls
        .find("arg=remove")
        .expect("worktree remove should still be invoked");

    assert!(final_revalidation_index < final_status_index);
    assert!(final_status_index < final_rev_list_index);
    assert!(kill_index > final_rev_list_index);
    assert!(remove_index > kill_index);

    assert!(
        !prompter.events().iter().any(
            |event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("Failed to kill tmux session"))
        ),
        "kill failure must not be surfaced as a fatal close error"
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn kills_every_revalidated_session_for_the_target_path() {
    let (base, worktree) = managed_fixture("kill-all-matching");
    let fixture = RecordFixture::new("kill-all-matching-responses");
    set_initial_summary_responses(&fixture, &base, &worktree, "feature/close");

    // Initial post-prompt risk check is clean.
    fixture.set_response(7, "", 0);
    fixture.set_response(8, "origin/feature/close\n", 0);
    fixture.set_response(9, "0\n", 0);

    // Revalidation finds two sessions for this path and one for another path.
    fixture.set_response(
        10,
        &format!(
            "s1\t{}\ns2\t{}\nother\t{}\n",
            worktree.display(),
            worktree.display(),
            base.join("elsewhere").display(),
        ),
        0,
    );

    // Final risk check remains clean.
    fixture.set_response(11, "", 0);
    fixture.set_response(12, "origin/feature/close\n", 0);
    fixture.set_response(13, "0\n", 0);

    // Worktree remove succeeds; local-branch probe says branch ref is absent.
    fixture.set_response(17, "", 1);

    let mut prompter = FakePrompter::new();
    let outcome = run(
        vec![OsString::from("feature/close")],
        true,
        false,
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut prompter,
    );

    assert_eq!(outcome.exit_code, 0);

    let calls = fixture.calls();
    assert_eq!(calls.matches("arg=kill-session").count(), 2);
    assert!(calls.contains("arg=s1"));
    assert!(calls.contains("arg=s2"));
    let last_kill_index = calls
        .rfind("arg=kill-session")
        .expect("kill-session should be invoked");
    let remove_index = calls
        .find("arg=remove")
        .expect("worktree remove should be invoked");
    assert!(remove_index > last_kill_index);

    fs::remove_dir_all(&base).ok();
}

#[test]
fn branch_delete_failure_reports_the_exact_step_and_exit_code() {
    let fixture = RecordFixture::new("branch-delete-failure");
    fixture.set_response(1, "", 23);
    let base = unique_temp_dir("branch-delete-failure-base");

    let failure = steps::delete_local_branch(
        &fixture_fake_child(),
        &base.join(".bare"),
        "feature/close",
        &fixture.env(),
    )
    .expect_err("branch delete should fail");

    assert_eq!(
        failure.message,
        "Failed to delete local branch 'feature/close' (exit 23)."
    );
    assert!(fixture.calls().contains("arg=-D"));
    fs::remove_dir_all(&base).ok();
}
