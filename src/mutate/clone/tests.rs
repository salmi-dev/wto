use super::*;
use crate::mutate::prompt::{FakePrompter, PrompterEvent};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn fixture_fake_child() -> OsString {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test/fixtures/fake-child")
        .into_os_string()
}

/// The real system `mkdir`, used only by the handful of tests below that
/// need their target directory to genuinely exist afterward so
/// `fs::canonicalize` succeeds and the flow can proceed past it: the
/// tracked fake-child fixture "succeeds" without the real filesystem side
/// effect (the same limitation `mutate::init`'s own tests document), and
/// `clone`, unlike `init`, always runs the `mkdir` step for any target
/// that passed the existing-path check (no "already a directory, skip
/// it" branch to exploit instead). `mkdir` is a generic, deterministic
/// POSIX utility with no network/credential/protocol surface, unlike
/// `git`/`gh`/`tmux`/`fzf`, which stay on the fake child in every test
/// here; `mkdir`'s own argv and failure-reporting correctness are
/// independently covered by the fake-child-based tests below.
fn real_mkdir() -> OsString {
    OsString::from("mkdir")
}

fn missing_program() -> OsString {
    OsString::from("wto-test-missing-git-program-does-not-exist")
}

fn unique_temp_dir(label: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after unix epoch")
        .as_nanos();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("wto-mutate-clone-{label}-{stamp}-{id}"));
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

struct SingleCallFixture {
    dir: PathBuf,
    calls_file: PathBuf,
    stderr_file: PathBuf,
}

impl SingleCallFixture {
    fn new(label: &str, stderr: &str) -> Self {
        let dir = unique_temp_dir(label);
        let calls_file = dir.join("calls");
        let stderr_file = dir.join("stderr.txt");
        fs::write(&stderr_file, stderr).expect("write stderr fixture content");
        Self {
            dir,
            calls_file,
            stderr_file,
        }
    }

    fn env(&self, exit_code: i32) -> Vec<(OsString, OsString)> {
        vec![
            (OsString::from("FAKE_CHILD_MODE"), OsString::from("record")),
            (
                OsString::from("FAKE_CHILD_CALLS_FILE"),
                self.calls_file.clone().into_os_string(),
            ),
            (
                OsString::from("FAKE_CHILD_STDERR_FILE"),
                self.stderr_file.clone().into_os_string(),
            ),
            (
                OsString::from("FAKE_CHILD_EXIT_CODE"),
                OsString::from(exit_code.to_string()),
            ),
        ]
    }

    fn call_count(&self) -> usize {
        read_calls(&self.calls_file).len()
    }
}

impl Drop for SingleCallFixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.dir).ok();
    }
}

fn target_arg(path: &Path) -> OsString {
    path.as_os_str().to_os_string()
}

// --- parse_leading_flags: clone's own leading -y/-f/-- parsing -----------

#[test]
fn parse_leading_flags_with_no_flags_leaves_everything_positional() {
    let (yes, remaining) = parse_leading_flags(vec![OsString::from("url"), OsString::from("dir")]);
    assert!(!yes);
    assert_eq!(
        remaining,
        vec![OsString::from("url"), OsString::from("dir")]
    );
}

#[test]
fn parse_leading_flags_recognizes_y_and_yes() {
    for flag in ["-y", "--yes"] {
        let (yes, remaining) =
            parse_leading_flags(vec![OsString::from(flag), OsString::from("url")]);
        assert!(yes, "flag: {flag}");
        assert_eq!(remaining, vec![OsString::from("url")]);
    }
}

#[test]
fn parse_leading_flags_accepts_f_and_force_without_setting_yes() {
    for flag in ["-f", "--force"] {
        let (yes, remaining) =
            parse_leading_flags(vec![OsString::from(flag), OsString::from("url")]);
        assert!(!yes, "flag: {flag} must not imply -y at this position");
        assert_eq!(remaining, vec![OsString::from("url")]);
    }
}

#[test]
fn parse_leading_flags_combines_f_and_y_in_either_order() {
    let (yes, remaining) = parse_leading_flags(vec![
        OsString::from("-f"),
        OsString::from("-y"),
        OsString::from("url"),
        OsString::from("dir"),
    ]);
    assert!(yes);
    assert_eq!(
        remaining,
        vec![OsString::from("url"), OsString::from("dir")]
    );
}

#[test]
fn parse_leading_flags_terminator_ends_flag_parsing() {
    let (yes, remaining) = parse_leading_flags(vec![
        OsString::from("--"),
        OsString::from("-y"),
        OsString::from("dir"),
    ]);
    assert!(!yes, "-y after -- is positional, not a flag");
    assert_eq!(remaining, vec![OsString::from("-y"), OsString::from("dir")]);
}

#[test]
fn parse_leading_flags_stops_at_the_first_non_flag_token() {
    let (yes, remaining) = parse_leading_flags(vec![
        OsString::from("-y"),
        OsString::from("https://example.test/o/app.git"),
        OsString::from("-f"),
    ]);
    assert!(yes);
    assert_eq!(
        remaining,
        vec![
            OsString::from("https://example.test/o/app.git"),
            OsString::from("-f")
        ]
    );
}

// --- derive_default_name: URL basename, one trailing .git stripped -------

#[test]
fn derive_default_name_strips_one_trailing_git_suffix() {
    assert_eq!(derive_default_name("https://example.test/o/app.git"), "app");
}

#[test]
fn derive_default_name_without_a_git_suffix_is_unchanged() {
    assert_eq!(derive_default_name("https://example.test/o/app"), "app");
}

#[test]
fn derive_default_name_is_empty_for_a_url_ending_in_a_slash() {
    assert_eq!(derive_default_name("https://example.test/"), "");
}

#[test]
fn derive_default_name_handles_a_bare_name_with_no_slash() {
    assert_eq!(derive_default_name("repo.git"), "repo");
}

// --- Missing dependency and missing URL: no mutation, no prompts --------

#[test]
fn missing_git_fails_before_any_mutation_or_prompt() {
    let fixture = RecordFixture::new("missing-git");
    let mut fake = FakePrompter::new();

    let outcome = run(
        vec![OsString::from("https://example.test/o/app.git")],
        false,
        false,
        &missing_program(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(fixture.call_count(), 0, "no process should run");
    assert_eq!(
        fake.events(),
        &[PrompterEvent::WriteStderr(
            "error Missing dependency: git. Run 'wto version' to check dependencies.\n".to_string()
        )]
    );
}

#[test]
fn missing_url_fails_with_no_positional_argument() {
    let fixture = RecordFixture::new("missing-url");
    let mut fake = FakePrompter::new();

    let outcome = run(
        Vec::new(),
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(fixture.call_count(), 0);
    assert_eq!(
        fake.events(),
        &[PrompterEvent::WriteStderr(
            "error Missing git URL.\n".to_string()
        )]
    );
}

#[test]
fn missing_url_fails_with_an_empty_string_argument() {
    let fixture = RecordFixture::new("empty-url");
    let mut fake = FakePrompter::new();

    let outcome = run(
        vec![OsString::new()],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert!(
        fake.events()
            .iter()
            .any(|event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("Missing git URL.")))
    );
    assert_eq!(fixture.call_count(), 0);
}

// --- Directory resolution: explicit argument skips the prompt; an
// omitted directory always prompts, even under -y (R-TTY-04, R-TTY-05) --

#[test]
fn an_explicit_directory_argument_skips_the_prompt_entirely() {
    let existing = unique_temp_dir("explicit-dir-existing");
    let fixture = RecordFixture::new("explicit-dir-responses");
    let mut fake = FakePrompter::new();

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&existing),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1, "the existing path itself must fail");
    assert!(
        !fake
            .events()
            .iter()
            .any(|event| matches!(event, PrompterEvent::AskText(..))),
        "an explicit directory argument must never open the prompt: {:?}",
        fake.events()
    );

    fs::remove_dir_all(&existing).ok();
}

#[test]
fn an_omitted_directory_prompts_even_under_leading_assume_yes() {
    // Settled directly from the shell oracle's `cmd_clone`: `prompt_text`
    // has no `ASSUME_YES` check at all, unlike `confirm`. `-y` (from
    // either position) suppresses the later main-worktree confirmation
    // but never this prompt.
    let fixture = RecordFixture::new("omitted-dir-with-yes");
    let mut fake = FakePrompter::new();
    fake.push_text_answer(Ok(String::new())); // empty answer; default is also empty

    let outcome = run(
        vec![OsString::from("https://example.test/.git")],
        true, // leading_assume_yes
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(
        outcome.exit_code, 1,
        "an empty default plus an empty answer is still Directory is required."
    );
    assert_eq!(
        fake.events()[0],
        PrompterEvent::AskText("Directory/basedir".to_string(), String::new()),
        "the prompt must still have been asked despite leading_assume_yes"
    );
    assert_eq!(fixture.call_count(), 0);
}

#[test]
fn clones_own_leading_f_does_not_suppress_the_directory_prompt() {
    // The capability spec's own pinned scenario: `clone -f <url>` with no
    // directory and no `-y` still prompts, because this position's `-f`
    // has no effect on `-y` at all (R-GRM-02's second sentence).
    let fixture = RecordFixture::new("clone-f-prompts");
    let mut fake = FakePrompter::new();
    fake.push_text_answer(Ok(String::new()));

    let outcome = run(
        vec![
            OsString::from("-f"),
            OsString::from("https://example.test/.git"),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert!(
        fake.events()
            .iter()
            .any(|event| matches!(event, PrompterEvent::AskText(..)))
    );
}

#[test]
fn an_omitted_directory_asks_with_the_url_derived_default() {
    let target = unique_temp_dir("prompted-dir-parent").join("app");
    let fixture = RecordFixture::new("prompted-dir-responses");
    fixture.set_response(1, "", 1); // mkdir (fake, no real effect) fails harmlessly later anyway
    let mut fake = FakePrompter::new();
    fake.push_text_answer(Ok(target.display().to_string()));

    let outcome = run(
        vec![OsString::from("https://example.test/o/app.git")],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(
        fake.events()[0],
        PrompterEvent::AskText("Directory/basedir".to_string(), "app".to_string())
    );
    // The mkdir step was configured to fail, so the command must exit 1;
    // what matters here is only the prompt text/default above.
    assert_eq!(outcome.exit_code, 1);

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn a_prompt_io_failure_on_the_directory_prompt_aborts_immediately() {
    let fixture = RecordFixture::new("ask-text-io-failure");
    let mut fake = FakePrompter::new();
    fake.push_text_answer(Err(PromptError::Read(std::io::ErrorKind::Other)));

    let outcome = run(
        vec![OsString::from("https://example.test/o/app.git")],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(fixture.call_count(), 0, "no process must have started");
    assert!(
        fake.events().iter().any(
            |event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("Failed to read prompt answer"))
        ),
        "events: {:?}",
        fake.events()
    );
}

// --- Directory is required. / Path already exists: -----------------------

#[test]
fn an_empty_resolved_directory_fails_with_directory_is_required() {
    let fixture = RecordFixture::new("empty-resolved-dir");
    let mut fake = FakePrompter::new();
    fake.push_text_answer(Ok(String::new()));

    let outcome = run(
        vec![OsString::from("https://example.test/.git")],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(fixture.call_count(), 0);
    assert!(
        fake.events()
            .iter()
            .any(|event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("Directory is required.")))
    );
}

#[test]
fn an_existing_target_path_fails_before_any_process() {
    let existing = unique_temp_dir("existing-target");
    let fixture = RecordFixture::new("existing-target-responses");
    let mut fake = FakePrompter::new();

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&existing),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(fixture.call_count(), 0);
    assert_eq!(
        fake.events(),
        &[PrompterEvent::WriteStderr(format!(
            "error Path already exists: {}\n",
            existing.display()
        ))]
    );

    fs::remove_dir_all(&existing).ok();
}

// --- Target-directory creation: argv and failure reporting ---------------

#[test]
fn the_mkdir_step_runs_with_the_right_argv_before_any_git_step() {
    let target = unique_temp_dir("mkdir-argv-parent").join("missing-child");
    let fixture = RecordFixture::new("mkdir-argv-responses");
    fixture.set_response(1, "", 0); // mkdir succeeds (but is a no-op fake)
    let mut fake = FakePrompter::new();

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
        &mut fake,
    );

    // canonicalize fails afterward because the fake mkdir never really
    // creates the directory; that is fine, the argv is what this test
    // asserts (end-to-end real-directory creation is the Bats
    // characterization test's job, matching `mutate::init`'s own tests).
    assert_eq!(outcome.exit_code, 1);
    let calls = fixture.calls();
    assert_eq!(calls.len(), 1, "only the mkdir step should have run");
    assert_eq!(calls[0], vec!["-p", &target.display().to_string()]);

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn a_failing_mkdir_step_surfaces_captured_stderr_before_the_error_line() {
    let target = unique_temp_dir("mkdir-fail-parent").join("missing-child");
    let fixture = SingleCallFixture::new(
        "clone-mkdir-fail",
        "mkdir: cannot create directory: Permission denied\n",
    );
    let mut fake = FakePrompter::new();

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(2),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(
        fake.events(),
        &[
            PrompterEvent::WriteStderr(
                "mkdir: cannot create directory: Permission denied\n".to_string()
            ),
            PrompterEvent::WriteStderr(format!(
                "error Failed to create target directory '{}' (exit 2).\n",
                target.display()
            )),
        ]
    );
    assert!(!target.exists());
    assert_eq!(fixture.call_count(), 1);

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

// --- Full bare-clone-and-cleanup sequence: argv, order, ref cleanup,
// the flat for-each-ref message, and partial-failure reporting ------------

#[test]
fn successful_clone_runs_the_six_step_sequence_and_declines_the_main_worktree() {
    let target = unique_temp_dir("success-decline-parent").join("app");
    let fixture = RecordFixture::new("success-decline-responses");
    fixture.set_response(1, "", 0); // clone --bare
    fixture.set_response(2, "", 0); // config
    fixture.set_response(3, "", 0); // fetch --prune
    fixture.set_response(4, "", 0); // for-each-ref: no local heads
    fixture.set_response(5, "", 1); // remote set-head fails, must be ignored
    let mut fake = FakePrompter::new();
    fake.push_confirm_answer(Ok(false));

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 0, "events: {:?}", fake.events());
    assert_eq!(outcome.stdout, "");
    assert_eq!(outcome.stderr, "");

    let bare = target.join(".bare");
    let calls = fixture.calls();
    assert_eq!(calls.len(), 5, "no main-worktree calls after a decline");
    assert_eq!(
        calls[0],
        vec![
            "clone",
            "--bare",
            "https://example.test/o/app.git",
            &bare.display().to_string()
        ]
    );
    assert_eq!(
        calls[1],
        vec![
            format!("--git-dir={}", bare.display()),
            "config".to_string(),
            "remote.origin.fetch".to_string(),
            "+refs/heads/*:refs/remotes/origin/*".to_string(),
        ]
    );
    assert_eq!(
        calls[2],
        vec![
            format!("--git-dir={}", bare.display()),
            "fetch".to_string(),
            "origin".to_string(),
            "--prune".to_string(),
        ]
    );
    assert_eq!(
        calls[3],
        vec![
            format!("--git-dir={}", bare.display()),
            "for-each-ref".to_string(),
            "--format=%(refname)".to_string(),
            "refs/heads".to_string(),
        ]
    );
    assert_eq!(
        calls[4],
        vec![
            format!("--git-dir={}", bare.display()),
            "remote".to_string(),
            "set-head".to_string(),
            "origin".to_string(),
            "-a".to_string(),
        ]
    );

    assert_eq!(
        fake.events(),
        &[
            PrompterEvent::WriteStderr("info cloning https://example.test/o/app.git\n".to_string()),
            PrompterEvent::WriteStderr(format!(
                "ok bare repository created at {}\n",
                bare.display()
            )),
            PrompterEvent::Confirm("Create main worktree now?".to_string(), true),
        ]
    );

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn successful_clone_deletes_each_enumerated_local_ref_in_order() {
    let target = unique_temp_dir("ref-cleanup-parent").join("app");
    let fixture = RecordFixture::new("ref-cleanup-responses");
    fixture.set_response(1, "", 0); // clone --bare
    fixture.set_response(2, "", 0); // config
    fixture.set_response(3, "", 0); // fetch --prune
    fixture.set_response(4, "refs/heads/main\nrefs/heads/feature/x\n", 0); // for-each-ref: two local heads
    fixture.set_response(5, "", 0); // update-ref -d refs/heads/main
    fixture.set_response(6, "", 0); // update-ref -d refs/heads/feature/x
    fixture.set_response(7, "", 0); // remote set-head
    let mut fake = FakePrompter::new();
    fake.push_confirm_answer(Ok(false));

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 0);
    let bare = target.join(".bare");
    let calls = fixture.calls();
    assert_eq!(calls.len(), 7);
    assert_eq!(
        calls[4],
        vec![
            format!("--git-dir={}", bare.display()),
            "update-ref".to_string(),
            "-d".to_string(),
            "refs/heads/main".to_string(),
        ]
    );
    assert_eq!(
        calls[5],
        vec![
            format!("--git-dir={}", bare.display()),
            "update-ref".to_string(),
            "-d".to_string(),
            "refs/heads/feature/x".to_string(),
        ]
    );

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn for_each_ref_failure_uses_a_flat_message_with_no_exit_code_suffix() {
    let target = unique_temp_dir("for-each-ref-fail-parent").join("app");
    let fixture = RecordFixture::new("for-each-ref-fail-responses");
    fixture.set_response(1, "", 0); // clone --bare
    fixture.set_response(2, "", 0); // config
    fixture.set_response(3, "", 0); // fetch --prune
    fixture.set_response(4, "", 1); // for-each-ref fails
    let mut fake = FakePrompter::new();

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(
        fixture.calls().len(),
        4,
        "no ref deletion must be attempted"
    );
    let last = fake
        .events()
        .last()
        .expect("at least the error line must be written");
    match last {
        PrompterEvent::WriteStderr(text) => {
            assert!(
                text.contains("Failed to list local bare refs."),
                "text: {text:?}"
            );
            assert!(
                !text.contains("(exit"),
                "must have no (exit N) suffix: {text:?}"
            );
        }
        other => panic!("expected WriteStderr, got {other:?}"),
    }

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn a_failing_clone_bare_step_reports_its_own_action_and_exit_code() {
    let target = unique_temp_dir("clone-bare-fail-parent").join("app");
    let fixture = RecordFixture::new("clone-bare-fail-responses");
    fixture.set_response(1, "", 128); // clone --bare fails
    let mut fake = FakePrompter::new();

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(fixture.calls().len(), 1, "config/fetch must never run");
    let bare = target.join(".bare");
    assert!(
        fake.events().iter().any(|event| matches!(
            event,
            PrompterEvent::WriteStderr(text)
                if text == &format!(
                    "error Failed to clone bare repository into '{}' (exit 128).\n",
                    bare.display()
                )
        )),
        "events: {:?}",
        fake.events()
    );

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn a_failing_config_step_stops_before_fetch() {
    let target = unique_temp_dir("config-fail-parent").join("app");
    let fixture = RecordFixture::new("config-fail-responses");
    fixture.set_response(1, "", 0); // clone --bare succeeds
    fixture.set_response(2, "", 5); // config fails
    let mut fake = FakePrompter::new();

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(fixture.calls().len(), 2, "fetch must never run");
    assert!(
        fake.events().iter().any(
            |event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("Failed to configure origin fetch refspec (exit 5)."))
        )
    );

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn a_failing_fetch_step_stops_before_ref_cleanup() {
    let target = unique_temp_dir("fetch-fail-parent").join("app");
    let fixture = RecordFixture::new("fetch-fail-responses");
    fixture.set_response(1, "", 0); // clone --bare succeeds
    fixture.set_response(2, "", 0); // config succeeds
    fixture.set_response(3, "", 1); // fetch --prune fails
    let mut fake = FakePrompter::new();

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(fixture.calls().len(), 3, "for-each-ref must never run");
    assert!(
        fake.events().iter().any(
            |event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("Failed to fetch origin branches (exit 1)."))
        )
    );

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn a_failing_update_ref_delete_step_stops_before_the_next_ref() {
    let target = unique_temp_dir("update-ref-fail-parent").join("app");
    let fixture = RecordFixture::new("update-ref-fail-responses");
    fixture.set_response(1, "", 0); // clone --bare
    fixture.set_response(2, "", 0); // config
    fixture.set_response(3, "", 0); // fetch --prune
    fixture.set_response(4, "refs/heads/main\nrefs/heads/feature/x\n", 0); // for-each-ref
    fixture.set_response(5, "", 7); // delete refs/heads/main fails
    let mut fake = FakePrompter::new();

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(
        fixture.calls().len(),
        5,
        "the second ref's deletion must never run"
    );
    assert!(
        fake.events().iter().any(
            |event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("Failed to delete local bare ref 'refs/heads/main' (exit 7)."))
        )
    );

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn a_write_stderr_failure_mid_sequence_aborts_immediately_with_no_further_process_calls() {
    let target = unique_temp_dir("write-failure-parent").join("app");
    let fixture = RecordFixture::new("write-failure-responses");
    fixture.set_response(1, "", 0); // mkdir succeeds (real mkdir, actually creates it)
    let mut fake = FakePrompter::new();
    fake.fail_next_write(PromptError::Write(std::io::ErrorKind::BrokenPipe));

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(
        fixture.calls().len(),
        0,
        "the mkdir step uses the real mkdir binary, never the tracked fake child, so no clone-bare call must have run either"
    );
    assert_eq!(fake.events().len(), 2);
    match &fake.events()[1] {
        PrompterEvent::WriteStderr(text) => {
            assert!(
                text.contains("Failed to write prompt output"),
                "text: {text:?}"
            );
        }
        other => panic!("expected WriteStderr, got {other:?}"),
    }

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

// --- assume_yes combining (R-GRM-02) and the main-worktree confirmation --

#[test]
fn leading_assume_yes_skips_the_confirmation_and_attempts_the_main_worktree() {
    let target = unique_temp_dir("leading-yes-parent").join("app");
    let fixture = RecordFixture::new("leading-yes-responses");
    fixture.set_response(1, "", 0); // clone --bare
    fixture.set_response(2, "", 0); // config
    fixture.set_response(3, "", 0); // fetch --prune
    fixture.set_response(4, "", 0); // for-each-ref: no local heads
    fixture.set_response(5, "", 0); // remote set-head
    for n in 6..=10 {
        fixture.set_response(n, "", 1); // every default-branch fallback fails
    }
    let mut fake = FakePrompter::new();

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        true, // leading_assume_yes
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert!(
        !fake
            .events()
            .iter()
            .any(|event| matches!(event, PrompterEvent::Confirm(..))),
        "leading_assume_yes must skip the confirmation entirely: {:?}",
        fake.events()
    );
    assert!(
        fake.events().iter().any(
            |event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("Could not determine default branch."))
        ),
        "the main-worktree step must have been attempted"
    );

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn clones_own_leading_yes_also_skips_the_confirmation() {
    let target = unique_temp_dir("clone-own-yes-parent").join("app");
    let fixture = RecordFixture::new("clone-own-yes-responses");
    fixture.set_response(1, "", 0);
    fixture.set_response(2, "", 0);
    fixture.set_response(3, "", 0);
    fixture.set_response(4, "", 0);
    fixture.set_response(5, "", 0);
    for n in 6..=10 {
        fixture.set_response(n, "", 1);
    }
    let mut fake = FakePrompter::new();

    let outcome = run(
        vec![
            OsString::from("-y"),
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false, // leading_assume_yes is false; clone's own -y must still work
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert!(
        !fake
            .events()
            .iter()
            .any(|event| matches!(event, PrompterEvent::Confirm(..)))
    );

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn declining_the_confirmation_creates_no_main_worktree_and_still_exits_zero() {
    let target = unique_temp_dir("decline-parent").join("app");
    let fixture = RecordFixture::new("decline-responses");
    fixture.set_response(1, "", 0);
    fixture.set_response(2, "", 0);
    fixture.set_response(3, "", 0);
    fixture.set_response(4, "", 0);
    fixture.set_response(5, "", 0);
    let mut fake = FakePrompter::new();
    fake.push_confirm_answer(Ok(false));

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 0);
    assert_eq!(
        fixture.calls().len(),
        5,
        "no main-worktree-related process call after a decline"
    );

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn a_confirm_io_failure_aborts_without_creating_the_main_worktree() {
    let target = unique_temp_dir("confirm-io-failure-parent").join("app");
    let fixture = RecordFixture::new("confirm-io-failure-responses");
    fixture.set_response(1, "", 0);
    fixture.set_response(2, "", 0);
    fixture.set_response(3, "", 0);
    fixture.set_response(4, "", 0);
    fixture.set_response(5, "", 0);
    let mut fake = FakePrompter::new();
    fake.push_confirm_answer(Err(PromptError::Read(std::io::ErrorKind::Other)));

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(
        fixture.calls().len(),
        5,
        "no main-worktree process call after a prompt I/O failure"
    );
    assert!(
        fake.events().iter().any(
            |event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("Failed to read prompt answer"))
        )
    );

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

// --- Main-worktree step outcomes, once accepted --------------------------

#[test]
fn an_accepted_confirmation_reports_no_default_branch_when_none_is_determinable() {
    let target = unique_temp_dir("no-default-branch-parent").join("app");
    let fixture = RecordFixture::new("no-default-branch-responses");
    fixture.set_response(1, "", 0);
    fixture.set_response(2, "", 0);
    fixture.set_response(3, "", 0);
    fixture.set_response(4, "", 0);
    fixture.set_response(5, "", 0);
    for n in 6..=10 {
        fixture.set_response(n, "", 1);
    }
    let mut fake = FakePrompter::new();
    fake.push_confirm_answer(Ok(true));

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(fixture.calls().len(), 10);
    assert!(
        fake.events().iter().any(
            |event| matches!(event, PrompterEvent::WriteStderr(text) if text == "error Could not determine default branch.\n")
        )
    );

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn an_accepted_confirmation_reports_an_existing_main_worktree_path() {
    // The real filesystem condition `create_main_worktree` detects (the
    // main-worktree path already existing) is already proven directly by
    // `main_worktree::tests::create_main_worktree_refuses_an_existing_path_
    // before_any_fetch`, against a target that is free to pre-exist there.
    // `clone`'s own target, by contrast, must NOT pre-exist for its own
    // existing-path check to pass, and `<target>/<repo>-main` can only
    // come to exist as a child of the directory `clone`'s `mkdir` step
    // creates during the same synchronous call — so this test instead
    // exercises `main_worktree_error_outcome` directly with a synthesized
    // `MainWorktreeError::PathExists`, proving `clone`'s own rendering of
    // that variant without needing to engineer that real-filesystem race.
    let mut fake = FakePrompter::new();

    let outcome = main_worktree_error_outcome(
        false,
        &mut fake,
        MainWorktreeError::PathExists(PathBuf::from("/tmp/already-exists-main")),
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(
        fake.events(),
        &[PrompterEvent::WriteStderr(
            "error Path already exists: /tmp/already-exists-main\n".to_string()
        )]
    );
}

#[test]
fn an_accepted_confirmation_reports_a_failing_main_worktree_step() {
    let target = unique_temp_dir("main-step-fail-parent").join("app");
    let fixture = RecordFixture::new("main-step-fail-responses");
    fixture.set_response(1, "", 0); // clone --bare
    fixture.set_response(2, "", 0); // config
    fixture.set_response(3, "", 0); // fetch --prune
    fixture.set_response(4, "", 0); // for-each-ref
    fixture.set_response(5, "", 0); // remote set-head
    fixture.set_response(6, "refs/remotes/origin/main\n", 0); // origin-head
    fixture.set_response(7, "", 9); // fetch default branch fails
    let mut fake = FakePrompter::new();
    fake.push_confirm_answer(Ok(true));

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(fixture.calls().len(), 7, "worktree add must never run");
    assert!(
        fake.events().iter().any(
            |event| matches!(event, PrompterEvent::WriteStderr(text) if text.contains("Failed to fetch default branch 'main' from origin (exit 9)."))
        )
    );

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn an_accepted_confirmation_creates_the_main_worktree_end_to_end() {
    let target = unique_temp_dir("main-success-parent").join("app");
    let fixture = RecordFixture::new("main-success-responses");
    fixture.set_response(1, "", 0); // clone --bare
    fixture.set_response(2, "", 0); // config
    fixture.set_response(3, "", 0); // fetch --prune
    fixture.set_response(4, "", 0); // for-each-ref
    fixture.set_response(5, "", 0); // remote set-head
    fixture.set_response(6, "refs/remotes/origin/main\n", 0); // origin-head
    fixture.set_response(7, "", 0); // fetch default branch
    fixture.set_response(8, "", 1); // show-ref refs/heads/main: no local branch
    fixture.set_response(9, "", 0); // worktree add -b main <path> origin/main
    let mut fake = FakePrompter::new();
    fake.push_confirm_answer(Ok(true));

    let outcome = run(
        vec![
            OsString::from("https://example.test/o/app.git"),
            target_arg(&target),
        ],
        false,
        false,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &real_mkdir(),
        &fixture.env(),
        &mut fake,
    );

    assert_eq!(outcome.exit_code, 0, "events: {:?}", fake.events());
    assert_eq!(outcome.stdout, "");
    assert_eq!(outcome.stderr, "");
    assert_eq!(fixture.calls().len(), 9);
    let bare = target.join(".bare");
    let main_path = target.join("app-main");
    assert_eq!(
        fixture.calls()[8],
        vec![
            format!("--git-dir={}", bare.display()),
            "worktree".to_string(),
            "add".to_string(),
            "-b".to_string(),
            "main".to_string(),
            main_path.display().to_string(),
            "origin/main".to_string(),
        ]
    );

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

// --- Source-level no-rollback guard, mirroring `mutate::init`'s own
// `init_module_never_contains_rollback_or_delete_code`: the fake child
// never performs a real step's filesystem side effect, so there is no
// real on-disk artifact here to assert still exists after a later step
// fails (T-SAF-06b's shared Bats test proves physical persistence against
// real git for the fetch-failure case; this guards the source text
// itself against ever regaining a deletion call for any step). ---------

#[test]
fn clone_and_main_worktree_modules_never_contain_rollback_or_delete_code() {
    for path in ["src/mutate/clone.rs", "src/mutate/main_worktree.rs"] {
        let source = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path))
            .expect("must read own source file");
        for forbidden in ["remove_dir", "remove_file", "fs::remove"] {
            assert!(
                !source.contains(forbidden),
                "{path} must never roll back a completed step by deleting it (found {forbidden})"
            );
        }
    }
}
