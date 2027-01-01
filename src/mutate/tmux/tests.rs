use super::*;
use crate::mutate::prompt::{FakePrompter, PromptError, PrompterEvent};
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

fn fixture_tmux_stub() -> OsString {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test/stubs/tmux")
        .into_os_string()
}

fn fixture_fzf_stub() -> OsString {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test/stubs/fzf")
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
    let dir = std::env::temp_dir().join(format!("wto-mutate-tmux-{label}-{stamp}-{id}"));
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

struct GitFixture {
    responses: PathBuf,
    calls_file: PathBuf,
}

impl GitFixture {
    fn new(label: &str) -> Self {
        let responses = unique_temp_dir(label);
        let calls_file = responses.join("git-calls");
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

    fn calls(&self) -> Vec<Vec<String>> {
        read_calls(&self.calls_file)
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
}

impl Drop for GitFixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.responses).ok();
    }
}

struct StubFixture {
    dir: PathBuf,
}

impl StubFixture {
    fn new(label: &str) -> Self {
        let dir = unique_temp_dir(label);
        fs::create_dir_all(&dir).expect("must create stub dir");
        Self { dir }
    }

    fn env(&self) -> Vec<(OsString, OsString)> {
        vec![(
            OsString::from("WTO_STUB_DIR"),
            self.dir.clone().into_os_string(),
        )]
    }

    fn add_tmux_session(&self, name: &str, path: &Path) {
        let row = format!("{name}\t{}\n", path.display());
        let sessions = self.dir.join("tmux-sessions.tsv");
        if let Ok(existing) = fs::read_to_string(&sessions) {
            fs::write(&sessions, format!("{existing}{row}")).expect("append tmux session");
        } else {
            fs::write(&sessions, row).expect("write tmux session");
        }
    }

    fn set_fzf_pick(&self, pick: &str) {
        fs::write(self.dir.join("fzf-pick"), format!("{pick}\n")).expect("write fzf-pick");
    }

    fn set_fzf_exit(&self, code: i32) {
        fs::write(self.dir.join("fzf-exit"), format!("{code}\n")).expect("write fzf-exit");
    }

    fn tmux_calls(&self) -> Vec<Vec<String>> {
        read_calls(&self.dir.join("tmux.calls"))
    }

    fn tmux_subcommands(&self) -> Vec<String> {
        self.tmux_calls()
            .into_iter()
            .filter_map(|call| call.first().cloned())
            .collect()
    }

    fn fzf_calls(&self) -> Vec<Vec<String>> {
        read_calls(&self.dir.join("fzf.calls"))
    }
}

impl Drop for StubFixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.dir).ok();
    }
}

fn managed_base(label: &str) -> PathBuf {
    let base = unique_temp_dir(label);
    fs::create_dir_all(base.join(".bare")).expect("must create .bare");
    base
}

fn worktree_list_output(entries: &[(&Path, &str)]) -> String {
    let mut out = String::new();
    for (path, branch) in entries {
        out.push_str(&format!("worktree {}\n", path.display()));
        if !branch.is_empty() {
            out.push_str(&format!("branch refs/heads/{branch}\n"));
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn run_tmux(
    args: &[&str],
    tmux_is_active: bool,
    cwd: &Path,
    git_program: &OsString,
    tmux_program: &OsString,
    fzf_program: &OsString,
    extra_env: &[(OsString, OsString)],
) -> Outcome {
    let mut prompter = FakePrompter::new();
    run_tmux_with_prompter(
        args,
        tmux_is_active,
        cwd,
        git_program,
        tmux_program,
        fzf_program,
        extra_env,
        &mut prompter,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_tmux_with_prompter(
    args: &[&str],
    tmux_is_active: bool,
    cwd: &Path,
    git_program: &OsString,
    tmux_program: &OsString,
    fzf_program: &OsString,
    extra_env: &[(OsString, OsString)],
    prompter: &mut FakePrompter,
) -> Outcome {
    run(
        args.iter().map(OsString::from).collect(),
        false,
        tmux_is_active,
        cwd,
        git_program,
        tmux_program,
        fzf_program,
        extra_env,
        prompter,
    )
}

#[test]
fn explicit_selector_reuses_the_existing_session_and_never_invokes_fzf() {
    let base = managed_base("explicit-selector");
    let main = base.join(format!(
        "{}-main",
        base.file_name().unwrap().to_string_lossy()
    ));
    fs::create_dir_all(&main).expect("must create main path");

    let git = GitFixture::new("explicit-selector-git");
    git.set_response(1, &worktree_list_output(&[(&main, "main")]), 0);

    let stubs = StubFixture::new("explicit-selector-stubs");
    stubs.add_tmux_session("existing session", &main);

    let mut env = git.env();
    env.extend(stubs.env());

    let out = run_tmux(
        &["main"],
        false,
        &base,
        &fixture_fake_child(),
        &fixture_tmux_stub(),
        &fixture_fzf_stub(),
        &env,
    );

    assert_eq!(out.exit_code, 0, "stderr: {}", out.stderr);
    assert!(
        stubs.fzf_calls().is_empty(),
        "selector path must bypass fzf"
    );
    assert_eq!(
        stubs.tmux_subcommands(),
        vec!["list-sessions".to_string(), "attach-session".to_string()]
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn explicit_selector_switches_client_when_tmux_is_active() {
    let base = managed_base("explicit-switch");
    let main = base.join(format!(
        "{}-main",
        base.file_name().unwrap().to_string_lossy()
    ));
    fs::create_dir_all(&main).expect("must create main path");

    let git = GitFixture::new("explicit-switch-git");
    git.set_response(1, &worktree_list_output(&[(&main, "main")]), 0);

    let stubs = StubFixture::new("explicit-switch-stubs");
    stubs.add_tmux_session("existing session", &main);

    let mut env = git.env();
    env.extend(stubs.env());

    let out = run_tmux(
        &["main"],
        true,
        &base,
        &fixture_fake_child(),
        &fixture_tmux_stub(),
        &fixture_fzf_stub(),
        &env,
    );

    assert_eq!(out.exit_code, 0, "stderr: {}", out.stderr);
    assert_eq!(
        stubs.tmux_subcommands(),
        vec!["list-sessions".to_string(), "switch-client".to_string()]
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn unmatched_selector_fails_before_any_tmux_mutation() {
    let base = managed_base("unmatched-selector");
    let main = base.join(format!(
        "{}-main",
        base.file_name().unwrap().to_string_lossy()
    ));
    fs::create_dir_all(&main).expect("must create main path");

    let git = GitFixture::new("unmatched-selector-git");
    git.set_response(1, &worktree_list_output(&[(&main, "main")]), 0);

    let stubs = StubFixture::new("unmatched-selector-stubs");

    let mut env = git.env();
    env.extend(stubs.env());

    let out = run_tmux(
        &["missing"],
        false,
        &base,
        &fixture_fake_child(),
        &fixture_tmux_stub(),
        &fixture_fzf_stub(),
        &env,
    );

    assert_eq!(out.exit_code, 1);
    assert!(out.stderr.contains("No matching worktree for: missing"));
    assert!(stubs.tmux_calls().is_empty());
    assert!(stubs.fzf_calls().is_empty());

    fs::remove_dir_all(&base).ok();
}

#[test]
fn picker_cancel_exits_with_no_tmux_target_selected() {
    let base = managed_base("picker-cancel");
    let main = base.join(format!(
        "{}-main",
        base.file_name().unwrap().to_string_lossy()
    ));
    fs::create_dir_all(&main).expect("must create main path");

    let git = GitFixture::new("picker-cancel-git");
    git.set_response(1, &worktree_list_output(&[(&main, "main")]), 0);

    let stubs = StubFixture::new("picker-cancel-stubs");
    stubs.set_fzf_exit(130);

    let mut env = git.env();
    env.extend(stubs.env());

    let out = run_tmux(
        &[],
        false,
        &base,
        &fixture_fake_child(),
        &fixture_tmux_stub(),
        &fixture_fzf_stub(),
        &env,
    );

    assert_eq!(out.exit_code, 1);
    assert!(out.stderr.contains("No tmux target selected."));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn picker_session_row_routes_to_attach() {
    let base = managed_base("picker-session");
    let main = base.join(format!(
        "{}-main",
        base.file_name().unwrap().to_string_lossy()
    ));
    fs::create_dir_all(&main).expect("must create main path");

    let git = GitFixture::new("picker-session-git");
    git.set_response(1, &worktree_list_output(&[(&main, "main")]), 0);

    let stubs = StubFixture::new("picker-session-stubs");
    stubs.add_tmux_session("existing session", &main);
    stubs.set_fzf_pick("existing session");

    let mut env = git.env();
    env.extend(stubs.env());

    let out = run_tmux(
        &[],
        false,
        &base,
        &fixture_fake_child(),
        &fixture_tmux_stub(),
        &fixture_fzf_stub(),
        &env,
    );

    assert_eq!(out.exit_code, 0, "stderr: {}", out.stderr);
    assert_eq!(
        stubs.tmux_subcommands(),
        vec!["list-sessions".to_string(), "attach-session".to_string()]
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn picker_worktree_row_creates_and_attaches_a_session() {
    let base = managed_base("picker-worktree");
    let main = base.join(format!(
        "{}-main",
        base.file_name().unwrap().to_string_lossy()
    ));
    let feature = base.join("feature/status");
    fs::create_dir_all(&main).expect("must create main path");
    fs::create_dir_all(&feature).expect("must create feature path");

    let git = GitFixture::new("picker-worktree-git");
    git.set_response(
        1,
        &worktree_list_output(&[(&main, "main"), (&feature, "feature/status")]),
        0,
    );
    git.set_response(
        2,
        &worktree_list_output(&[(&main, "main"), (&feature, "feature/status")]),
        0,
    );

    let stubs = StubFixture::new("picker-worktree-stubs");
    stubs.set_fzf_pick("feature/status");

    let mut env = git.env();
    env.extend(stubs.env());

    let out = run_tmux(
        &[],
        false,
        &base,
        &fixture_fake_child(),
        &fixture_tmux_stub(),
        &fixture_fzf_stub(),
        &env,
    );

    assert_eq!(out.exit_code, 0, "stderr: {}", out.stderr);

    let calls = stubs.tmux_calls();
    let subcommands: Vec<String> = calls
        .iter()
        .filter_map(|call| call.first().cloned())
        .collect();
    assert_eq!(
        subcommands,
        vec![
            "list-sessions".to_string(),
            "list-sessions".to_string(),
            "list-sessions".to_string(),
            "has-session".to_string(),
            "new-session".to_string(),
            "attach-session".to_string()
        ]
    );

    assert!(calls[4].windows(2).any(|w| {
        w[0] == "-s"
            && w[1]
                == format!(
                    "200| {} | feature/status",
                    base.file_name().unwrap().to_string_lossy()
                )
    }));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn missing_tmux_dependency_is_reported_for_selector_flow() {
    let base = managed_base("missing-tmux-selector");
    let main = base.join(format!(
        "{}-main",
        base.file_name().unwrap().to_string_lossy()
    ));
    fs::create_dir_all(&main).expect("must create main path");

    let git = GitFixture::new("missing-tmux-selector-git");
    git.set_response(1, &worktree_list_output(&[(&main, "main")]), 0);

    let env = git.env();

    let out = run_tmux(
        &["main"],
        false,
        &base,
        &fixture_fake_child(),
        &missing_program("tmux"),
        &fixture_fzf_stub(),
        &env,
    );

    assert_eq!(out.exit_code, 1);
    assert!(out.stderr.contains("Missing dependency: tmux."));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn missing_fzf_dependency_is_reported_for_picker_flow() {
    let base = managed_base("missing-fzf-picker");

    let out = run_tmux(
        &[],
        false,
        &base,
        &fixture_fake_child(),
        &fixture_tmux_stub(),
        &missing_program("fzf"),
        &[],
    );

    assert_eq!(out.exit_code, 1);
    assert!(out.stderr.contains("Missing dependency: fzf."));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn session_for_path_reuses_by_canonical_identity() {
    let base = managed_base("canonical-identity");
    let main = base.join(format!(
        "{}-main",
        base.file_name().unwrap().to_string_lossy()
    ));
    let alias = base.join("main-alias");
    fs::create_dir_all(&main).expect("must create main path");
    std::os::unix::fs::symlink(&main, &alias).expect("must create symlink");

    let git = GitFixture::new("canonical-identity-git");
    git.set_response(1, &worktree_list_output(&[(&main, "main")]), 0);

    let stubs = StubFixture::new("canonical-identity-stubs");
    stubs.add_tmux_session("existing session", &alias);

    let mut env = git.env();
    env.extend(stubs.env());

    let out = run_tmux(
        &["main"],
        false,
        &base,
        &fixture_fake_child(),
        &fixture_tmux_stub(),
        &fixture_fzf_stub(),
        &env,
    );

    assert_eq!(out.exit_code, 0, "stderr: {}", out.stderr);
    assert_eq!(
        stubs.tmux_subcommands(),
        vec!["list-sessions".to_string(), "attach-session".to_string()]
    );

    fs::remove_dir_all(&base).ok();
}

#[test]
fn info_write_failure_happens_before_attach_or_switch_invocation() {
    let base = managed_base("info-write-failure");
    let main = base.join(format!(
        "{}-main",
        base.file_name().unwrap().to_string_lossy()
    ));
    fs::create_dir_all(&main).expect("must create main path");

    let fixture = GitFixture::new("info-write-failure-fixture");
    fixture.set_response(1, &worktree_list_output(&[(&main, "main")]), 0);
    fixture.set_response(2, &format!("existing\t{}\n", main.display()), 0);

    let mut prompter = FakePrompter::new();
    prompter.fail_next_write(PromptError::Write(std::io::ErrorKind::BrokenPipe));

    let out = run_tmux_with_prompter(
        &["main"],
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fzf_stub(),
        &fixture.env(),
        &mut prompter,
    );

    assert_eq!(out.exit_code, 1);
    assert!(out.stderr.contains("Failed to write prompt output"));
    assert_eq!(
        prompter.events().first(),
        Some(&PrompterEvent::WriteStderr(
            "info tmux session: existing\n".to_string()
        ))
    );

    let tmux_calls: Vec<String> = fixture
        .calls()
        .into_iter()
        .filter_map(|call| call.first().cloned())
        .filter(|name| {
            ["list-sessions", "attach-session", "switch-client"].contains(&name.as_str())
        })
        .collect();
    assert_eq!(tmux_calls, vec!["list-sessions".to_string()]);

    fs::remove_dir_all(&base).ok();
}

#[test]
fn attach_failure_reports_wrapper_error_and_keeps_the_created_session() {
    let base = managed_base("attach-failure-no-rollback");
    let main = base.join(format!(
        "{}-main",
        base.file_name().unwrap().to_string_lossy()
    ));
    fs::create_dir_all(&main).expect("must create main path");

    let fixture = GitFixture::new("attach-failure-no-rollback-fixture");
    fixture.set_response(1, &worktree_list_output(&[(&main, "main")]), 0);
    fixture.set_response(2, "", 0);
    fixture.set_response(3, &worktree_list_output(&[(&main, "main")]), 0);
    fixture.set_response(4, "", 0);
    fixture.set_response(5, "", 1);
    fixture.set_response(6, "", 0);
    fixture.set_response(7, "", 42);

    let mut prompter = FakePrompter::new();
    let out = run_tmux_with_prompter(
        &["main"],
        false,
        &base,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture_fzf_stub(),
        &fixture.env(),
        &mut prompter,
    );

    let session_name = format!(
        "100| {} | Main",
        base.file_name().unwrap().to_string_lossy()
    );

    assert_eq!(out.exit_code, 1);
    assert!(
        out.stderr.contains(&format!(
            "error Failed to attach to tmux session '{session_name}' (exit 42)."
        )),
        "stderr: {}",
        out.stderr
    );
    assert_eq!(
        prompter.events().first(),
        Some(&PrompterEvent::WriteStderr(format!(
            "info tmux session: {session_name}\n"
        )))
    );

    let tmux_calls: Vec<String> = fixture
        .calls()
        .into_iter()
        .filter_map(|call| call.first().cloned())
        .filter(|name| {
            [
                "list-sessions",
                "has-session",
                "new-session",
                "attach-session",
                "kill-session",
            ]
            .contains(&name.as_str())
        })
        .collect();
    assert_eq!(
        tmux_calls,
        vec![
            "list-sessions".to_string(),
            "list-sessions".to_string(),
            "has-session".to_string(),
            "new-session".to_string(),
            "attach-session".to_string(),
        ]
    );
    assert!(!tmux_calls.contains(&"kill-session".to_string()));

    fs::remove_dir_all(&base).ok();
}

#[test]
fn parse_picker_target_marks_unknown_kind() {
    let target = parse_picker_target(b"display\tother\tvalue\n");
    assert!(matches!(target.kind, PickerKind::Unknown));
    assert_eq!(target.value, "value");
}
