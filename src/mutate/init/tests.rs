use super::*;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn fixture_fake_child() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("test/fixtures/fake-child")
}

fn unique_temp_dir(label: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after unix epoch")
        .as_nanos();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("wto-mutate-init-{label}-{stamp}-{id}"));
    fs::create_dir_all(&dir).expect("must create temp directory");
    dir
}

// A program name guaranteed absent from PATH, so `command_available`
// returns false without depending on a real `git`.
fn missing_program() -> OsString {
    OsString::from("wto-test-missing-git-program-does-not-exist")
}

// Reads the recorded argv of every call in a FAKE_CHILD_CALLS_FILE as a
// Vec<Vec<String>> (one inner Vec per `call` block), mirroring
// `src/status/gh/tests.rs`'s own `read_calls` helper.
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

/// Record-mode fixture backed by `FAKE_CHILD_RESPONSES_DIR`: each
/// successive call gets its own configured stdout and exit code (no
/// per-call stderr; the fixture script does not support one). Used for
/// multi-step sequences where only argv, order, and exit codes matter.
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

    fn set_response(&self, n: usize, exit_code: i32) {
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

/// Record-mode fixture backed by the fixture's single global
/// `FAKE_CHILD_STDOUT_FILE`/`FAKE_CHILD_STDERR_FILE`/`FAKE_CHILD_EXIT_CODE`
/// values (every call gets the same canned stderr and exit code). Used
/// only where exactly one call is expected, so the "every call identical"
/// limitation does not matter, and a specific captured-stderr value needs
/// to be asserted (which `RecordFixture`'s per-call responses cannot
/// provide).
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

// --- resolve_target: pure argument resolution ------------------------------

#[test]
fn resolve_target_defaults_to_the_literal_current_directory() {
    assert_eq!(resolve_target(None), PathBuf::from("."));
}

#[test]
fn resolve_target_uses_the_given_argument() {
    assert_eq!(
        resolve_target(Some(OsStr::new("some/dir"))),
        PathBuf::from("some/dir")
    );
}

// --- base-directory derivation: nested and symlinked targets resolve to
// the same canonical `.bare`/`<repo>-main` paths (R-LAY-02, R-LAY-06), the
// same `std::fs::canonicalize` approach `src/layout/discovery.rs` uses ---

#[test]
fn a_nested_target_derives_bare_and_main_worktree_paths_from_its_own_canonical_form() {
    let target = unique_temp_dir("nested-parent").join("nested-child");
    fs::create_dir_all(&target).expect("must create nested target");
    let canonical = target.canonicalize().expect("must canonicalize");
    let repo_name = canonical
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();

    let fixture = RecordFixture::new("nested-derivation");
    fixture.set_response(1, 0);
    fixture.set_response(2, 0);
    fixture.set_response(3, 0);

    let outcome = run(
        Some(target.as_os_str()),
        false,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    );

    assert_eq!(outcome.exit_code, 0, "stderr: {}", outcome.stderr);
    let calls = fixture.calls();
    assert_eq!(
        calls[0].last().unwrap(),
        &canonical.join(".bare").display().to_string(),
        "the bare path must use the target's own canonical form"
    );
    assert_eq!(
        calls[2].last().unwrap(),
        &canonical
            .join(format!("{repo_name}-main"))
            .display()
            .to_string(),
        "the main worktree path must use the target's own canonical form"
    );

    fs::remove_dir_all(&canonical).ok();
}

#[test]
fn a_symlinked_target_derives_bare_and_main_worktree_paths_from_the_real_directory() {
    // Mirrors `src/layout/discovery/tests.rs`'s own symlink coverage: a
    // target given as a symlink must resolve through it, the same way the
    // shell's `cd "$target" && pwd -P` does, so the bare repository and
    // main worktree land under the real directory's name, not the
    // symlink's.
    let real_dir = unique_temp_dir("symlink-real");
    let symlink_path = real_dir.with_file_name(format!(
        "{}-symlink",
        real_dir.file_name().unwrap().to_string_lossy()
    ));
    std::os::unix::fs::symlink(&real_dir, &symlink_path).expect("must create symlink");
    let repo_name = real_dir.file_name().unwrap().to_string_lossy().into_owned();

    let fixture = RecordFixture::new("symlink-derivation");
    fixture.set_response(1, 0);
    fixture.set_response(2, 0);
    fixture.set_response(3, 0);

    let outcome = run(
        Some(symlink_path.as_os_str()),
        false,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    );

    assert_eq!(outcome.exit_code, 0, "stderr: {}", outcome.stderr);
    let calls = fixture.calls();
    assert_eq!(
        calls[0].last().unwrap(),
        &real_dir.join(".bare").display().to_string(),
        "the bare path must use the real directory's name, not the symlink's"
    );
    assert_eq!(
        calls[2].last().unwrap(),
        &real_dir
            .join(format!("{repo_name}-main"))
            .display()
            .to_string(),
        "the main worktree path must use the real directory's name, not the symlink's"
    );
    assert!(
        outcome.stderr.contains(&real_dir.display().to_string()),
        "the success message must show the real path: {}",
        outcome.stderr
    );

    fs::remove_file(&symlink_path).ok();
    fs::remove_dir_all(&real_dir).ok();
}

// --- command_available: PATH-probe-only dependency check -------------------

#[test]
fn command_available_is_true_for_an_absolute_path_to_the_fixture() {
    let fixture = fixture_fake_child().into_os_string();
    assert!(command_available(&fixture));
}

#[test]
fn command_available_is_false_for_a_guaranteed_absent_bare_name() {
    assert!(!command_available(&missing_program()));
}

// --- T-STR-04: missing git dependency fails before any mutation ------------

#[test]
fn missing_git_fails_before_any_mutation_or_process() {
    let target = unique_temp_dir("missing-git-target").join("does-not-exist");
    let fixture = RecordFixture::new("missing-git");

    let outcome = run(
        Some(target.as_os_str()),
        false,
        &missing_program(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        "error Missing dependency: git. Run 'wto version' to check dependencies.\n"
    );
    assert!(
        !target.exists(),
        "no directory should be created before the dependency check"
    );
    assert_eq!(
        fixture.call_count(),
        0,
        "no process should run once git is reported missing"
    );

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

// --- Target-directory creation: mkdir invocation and failure reporting ----

#[test]
fn missing_target_directory_runs_mkdir_with_the_right_argv_before_anything_else() {
    let target = unique_temp_dir("mkdir-argv-parent").join("missing-child");
    let fixture = RecordFixture::new("mkdir-argv");
    // The fake mkdir "succeeds" (exit 0) but, being a stand-in, does not
    // really create the directory, so the subsequent canonicalize step
    // fails because the directory genuinely still does not exist on disk.
    // That still proves the mkdir invocation itself is correct and runs
    // before any git step; end-to-end directory creation with a real
    // `mkdir` is covered by the Bats characterization test.
    fixture.set_response(1, 0);

    let outcome = run(
        Some(target.as_os_str()),
        false,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    );

    assert_eq!(outcome.exit_code, 1, "stderr: {}", outcome.stderr);
    let calls = fixture.calls();
    assert_eq!(calls.len(), 1, "only the mkdir step should have run");
    assert_eq!(calls[0], vec!["-p", &target.display().to_string()]);

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

#[test]
fn an_already_existing_target_directory_skips_the_mkdir_invocation() {
    let target = unique_temp_dir("mkdir-skip");
    let fixture = RecordFixture::new("mkdir-skip-responses");
    fixture.set_response(1, 0); // git init --bare
    fixture.set_response(2, 0); // git config
    fixture.set_response(3, 0); // git worktree add --orphan

    let outcome = run(
        Some(target.as_os_str()),
        false,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    );

    assert_eq!(outcome.exit_code, 0, "stderr: {}", outcome.stderr);
    let calls = fixture.calls();
    assert_eq!(
        calls.len(),
        3,
        "no mkdir call should run for an already-existing target directory"
    );
    assert_eq!(calls[0][0], "init");

    fs::remove_dir_all(&target).ok();
}

#[test]
fn a_failing_mkdir_step_surfaces_captured_stderr_before_the_error_line() {
    let target = unique_temp_dir("mkdir-fail-parent").join("missing-child");
    let fixture = SingleCallFixture::new(
        "mkdir-fail",
        "mkdir: cannot create directory: Permission denied\n",
    );

    let outcome = run(
        Some(target.as_os_str()),
        false,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(2),
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        format!(
            "mkdir: cannot create directory: Permission denied\nerror Failed to create target directory '{}' (exit 2).\n",
            target.display()
        )
    );
    assert!(!target.exists());
    assert_eq!(fixture.call_count(), 1);

    fs::remove_dir_all(target.parent().unwrap()).ok();
}

// --- Pre-mutation existing-path refusal ------------------------------------

#[test]
fn existing_bare_repository_refuses_before_any_git_process() {
    let target = unique_temp_dir("existing-bare")
        .canonicalize()
        .expect("must canonicalize target");
    fs::create_dir(target.join(".bare")).expect("must create .bare");
    let fixture = RecordFixture::new("existing-bare-responses");

    let outcome = run(
        Some(target.as_os_str()),
        false,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        format!(
            "error Bare repository already exists: {}\n",
            target.join(".bare").display()
        )
    );
    assert_eq!(fixture.call_count(), 0, "no process should have started");

    fs::remove_dir_all(&target).ok();
}

#[test]
fn existing_main_worktree_path_refuses_before_any_git_process() {
    let target = unique_temp_dir("existing-main")
        .canonicalize()
        .expect("must canonicalize target");
    let repo_name = target.file_name().unwrap().to_string_lossy().into_owned();
    let main_path = target.join(format!("{repo_name}-main"));
    fs::create_dir(&main_path).expect("must create main path");
    let fixture = RecordFixture::new("existing-main-responses");

    let outcome = run(
        Some(target.as_os_str()),
        false,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        format!(
            "error Main worktree path already exists: {}\n",
            main_path.display()
        )
    );
    assert_eq!(fixture.call_count(), 0, "no process should have started");

    fs::remove_dir_all(&target).ok();
}

// --- The three git steps: exact argv, order, and success output -----------

#[test]
fn successful_init_runs_the_three_git_steps_in_order_and_reports_ok_messages() {
    let target = unique_temp_dir("success")
        .canonicalize()
        .expect("must canonicalize target");
    let repo_name = target.file_name().unwrap().to_string_lossy().into_owned();
    let bare = target.join(".bare");
    let main_path = target.join(format!("{repo_name}-main"));

    let fixture = RecordFixture::new("success-responses");
    fixture.set_response(1, 0);
    fixture.set_response(2, 0);
    fixture.set_response(3, 0);

    let outcome = run(
        Some(target.as_os_str()),
        false,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    );

    assert_eq!(outcome.exit_code, 0, "stderr: {}", outcome.stderr);
    assert_eq!(outcome.stdout, "", "stdout must stay empty on success");
    assert_eq!(
        outcome.stderr,
        format!(
            "ok wto repository initialized at {}\nok main worktree created at {}\n",
            target.display(),
            main_path.display(),
        )
    );

    let calls = fixture.calls();
    assert_eq!(calls.len(), 3);
    assert_eq!(
        calls[0],
        vec![
            "init",
            "--bare",
            "--initial-branch=main",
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
            "worktree".to_string(),
            "add".to_string(),
            "--orphan".to_string(),
            "-b".to_string(),
            "main".to_string(),
            main_path.display().to_string(),
        ]
    );

    fs::remove_dir_all(&target).ok();
}

// --- Partial failure: stops the sequence, surfaces the failing step's own
// message, and (by source inspection) never rolls back a completed step ---

#[test]
fn a_failing_git_config_step_stops_before_worktree_add() {
    let target = unique_temp_dir("partial-config-fail")
        .canonicalize()
        .expect("must canonicalize target");
    let fixture = RecordFixture::new("partial-config-fail-responses");
    fixture.set_response(1, 0); // git init --bare succeeds
    fixture.set_response(2, 5); // git config fails

    let outcome = run(
        Some(target.as_os_str()),
        false,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(
        outcome.stderr,
        "error Failed to configure origin fetch refspec (exit 5).\n"
    );
    assert_eq!(
        fixture.call_count(),
        2,
        "the worktree-add step must never run once config fails"
    );

    fs::remove_dir_all(&target).ok();
}

#[test]
fn a_failing_worktree_add_step_is_reported_after_both_earlier_steps_run() {
    let target = unique_temp_dir("partial-worktree-fail")
        .canonicalize()
        .expect("must canonicalize target");
    let fixture = RecordFixture::new("partial-worktree-fail-responses");
    fixture.set_response(1, 0); // git init --bare succeeds
    fixture.set_response(2, 0); // git config succeeds
    fixture.set_response(3, 7); // git worktree add --orphan fails

    let outcome = run(
        Some(target.as_os_str()),
        false,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(
        outcome.stderr,
        format!(
            "error Failed to create main worktree at '{}' (exit 7).\n",
            target
                .join(format!(
                    "{}-main",
                    target.file_name().unwrap().to_string_lossy()
                ))
                .display()
        )
    );
    assert_eq!(
        fixture.call_count(),
        3,
        "all three git steps run, in order, before the failure is reported"
    );
    // The fake child never performs the real side effect of `git init
    // --bare`, so there is no real `.bare` directory on disk here to assert
    // still exists; `init_module_never_contains_rollback_or_delete_code`
    // below guards the "no rollback" property, and the Bats
    // characterization test proves physical persistence against real git.

    fs::remove_dir_all(&target).ok();
}

#[test]
fn init_module_never_contains_rollback_or_delete_code() {
    let source =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/mutate/init.rs"))
            .expect("must read own source file");
    for forbidden in ["remove_dir", "remove_file", "fs::remove"] {
        assert!(
            !source.contains(forbidden),
            "init must never roll back a completed step by deleting it (found {forbidden})"
        );
    }
}

// --- step_failure_message: signal termination and the no-exit-status
// fallback (P1 reviewer finding on the prior `(exit unknown)` placeholder) --

#[test]
fn step_failure_message_uses_the_posix_128_plus_signal_convention_for_a_signalled_child() {
    // The fake-child fixture's own argv[0]-dispatched `kill-self-kill` mode
    // (not `FAKE_CHILD_MODE=record`) sends itself SIGKILL, giving a real
    // `ProcessError::SignalTerminated` from the real process runner rather
    // than a hand-constructed one.
    let invocation = ProcessInvocation::new(
        "fake",
        "kill-self",
        fixture_fake_child().into_os_string(),
        vec![OsString::from("kill-self-kill")],
        WorkingDirectory::Inherit,
        Environment::Inherit {
            set: Vec::new(),
            unset: Vec::new(),
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let error = run_process(&invocation).expect_err("the fake child kills itself with SIGKILL");
    assert_eq!(error.signal(), Some(9), "SIGKILL is signal 9");
    assert_eq!(error.exit_code(), None);
    assert_eq!(
        step_failure_message("test action", &error),
        "Failed to test action (exit 137).",
        "128 + signal 9 = 137, the number a shell's own $? would show"
    );
}

#[test]
fn step_failure_message_falls_back_to_the_runners_own_classification_with_no_exit_or_signal() {
    // A guaranteed-absent program never starts, so the runner reports
    // `MissingExecutable`, which carries neither an exit code nor a signal.
    let invocation = ProcessInvocation::new(
        "fake-tool",
        "fake-operation",
        missing_program(),
        Vec::new(),
        WorkingDirectory::Inherit,
        Environment::Inherit {
            set: Vec::new(),
            unset: Vec::new(),
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let error = run_process(&invocation).expect_err("a guaranteed-absent program must not spawn");
    assert_eq!(error.exit_code(), None);
    assert_eq!(error.signal(), None);
    assert_eq!(
        step_failure_message("test action", &error),
        "Failed to test action: fake-tool fake-operation: missing executable.",
        "never the placeholder '(exit unknown)'"
    );
}

#[test]
fn a_missing_mkdir_executable_is_reported_through_run_without_a_fabricated_exit_code() {
    // End-to-end through `run()`: the target does not exist, so the mkdir
    // step runs, and `mkdir_program` is guaranteed absent (R-STR-04 does
    // not track `mkdir` as a dependency, so there is no upfront check for
    // it the way there is for `git`; this is the TOCTOU-adjacent failure
    // path the step-failure fallback above exists for).
    let target = unique_temp_dir("mkdir-missing-exec-parent").join("missing-child");

    let outcome = run(
        Some(target.as_os_str()),
        false,
        fixture_fake_child().into_os_string().as_os_str(),
        &missing_program(),
        &[],
    );

    assert_eq!(outcome.exit_code, 1);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        format!(
            "error Failed to create target directory '{}': mkdir create-target-directory: missing executable.\n",
            target.display()
        )
    );
    assert!(!outcome.stderr.contains("unknown"));
    assert!(!target.exists());

    fs::remove_dir_all(target.parent().unwrap()).ok();
}
