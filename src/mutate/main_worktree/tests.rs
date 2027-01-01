use super::*;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn fixture_fake_child() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("test/fixtures/fake-child")
}

fn missing_program() -> OsString {
    OsString::from("wto-test-missing-gh-program-does-not-exist")
}

fn unique_temp_dir(label: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after unix epoch")
        .as_nanos();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("wto-main-worktree-{label}-{stamp}-{id}"));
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
}

impl Drop for RecordFixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.responses).ok();
    }
}

// --- default_branch: the R-LAY-05 fallback chain -----------------------

#[test]
fn default_branch_prefers_origin_head_and_calls_nothing_else() {
    let fixture = RecordFixture::new("origin-head-wins");
    fixture.set_response(1, "refs/remotes/origin/develop\n", 0);

    let bare = unique_temp_dir("origin-head-bare");
    let result = default_branch(
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &bare,
        &fixture.env(),
    );

    assert_eq!(result, Some("develop".to_string()));
    assert_eq!(fixture.calls().len(), 1, "gh must never be asked");

    fs::remove_dir_all(&bare).ok();
}

#[test]
fn default_branch_falls_back_to_gh_when_origin_head_is_absent() {
    let fixture = RecordFixture::new("gh-fallback");
    fixture.set_response(1, "", 1); // origin-head fails
    fixture.set_response(2, "https://example.test/owner/repo.git\n", 0); // remote.origin.url
    fixture.set_response(3, "develop\n", 0); // gh repo view

    let bare = unique_temp_dir("gh-fallback-bare");
    let result = default_branch(
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &bare,
        &fixture.env(),
    );

    assert_eq!(result, Some("develop".to_string()));
    let calls = fixture.calls();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[2][0], "repo");
    assert_eq!(calls[2][1], "view");
    assert!(
        calls[2]
            .windows(2)
            .any(|w| w[0] == "--repo" && w[1] == "owner/repo"),
        "argv: {:?}",
        calls[2]
    );
    assert!(calls[2].contains(&"defaultBranchRef".to_string()));

    fs::remove_dir_all(&bare).ok();
}

#[test]
fn default_branch_falls_back_to_origin_main_when_gh_fails() {
    let fixture = RecordFixture::new("origin-main-fallback");
    fixture.set_response(1, "", 1); // origin-head fails
    fixture.set_response(2, "", 1); // remote.origin.url fails -> repo None
    fixture.set_response(3, "", 1); // gh repo view fails
    fixture.set_response(4, "", 0); // show-ref origin/main succeeds

    let bare = unique_temp_dir("origin-main-bare");
    let result = default_branch(
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &bare,
        &fixture.env(),
    );

    assert_eq!(result, Some("main".to_string()));
    assert_eq!(fixture.calls().len(), 4);

    fs::remove_dir_all(&bare).ok();
}

#[test]
fn default_branch_falls_back_to_origin_master_when_main_is_absent() {
    let fixture = RecordFixture::new("origin-master-fallback");
    fixture.set_response(1, "", 1); // origin-head fails
    fixture.set_response(2, "", 1); // remote.origin.url fails
    fixture.set_response(3, "", 1); // gh repo view fails
    fixture.set_response(4, "", 1); // show-ref origin/main fails
    fixture.set_response(5, "", 0); // show-ref origin/master succeeds

    let bare = unique_temp_dir("origin-master-bare");
    let result = default_branch(
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &bare,
        &fixture.env(),
    );

    assert_eq!(result, Some("master".to_string()));
    assert_eq!(fixture.calls().len(), 5);

    fs::remove_dir_all(&bare).ok();
}

#[test]
fn default_branch_is_none_when_every_fallback_fails() {
    let fixture = RecordFixture::new("none-determinable");
    fixture.set_response(1, "", 1);
    fixture.set_response(2, "", 1);
    fixture.set_response(3, "", 1);
    fixture.set_response(4, "", 1);
    fixture.set_response(5, "", 1);

    let bare = unique_temp_dir("none-bare");
    let result = default_branch(
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &bare,
        &fixture.env(),
    );

    assert_eq!(result, None);
    assert_eq!(fixture.calls().len(), 5);

    fs::remove_dir_all(&bare).ok();
}

#[test]
fn default_branch_falls_through_past_a_missing_gh_executable_like_a_failing_one() {
    let fixture = RecordFixture::new("missing-gh-fallthrough");
    fixture.set_response(1, "", 1); // origin-head fails
    fixture.set_response(2, "", 1); // remote.origin.url fails -> repo None
    fixture.set_response(3, "", 0); // show-ref origin/main succeeds

    let bare = unique_temp_dir("missing-gh-bare");
    let result = default_branch(
        fixture_fake_child().into_os_string().as_os_str(),
        &missing_program(),
        &bare,
        &fixture.env(),
    );

    assert_eq!(result, Some("main".to_string()));
    assert_eq!(
        fixture.calls().len(),
        3,
        "gh is never actually spawned (MissingExecutable), same fallthrough as a failing gh"
    );

    fs::remove_dir_all(&bare).ok();
}

// --- create_main_worktree: path refusal, step sequence, and the
// existing-vs-new local branch split -------------------------------------

#[test]
fn create_main_worktree_refuses_an_existing_path_before_any_fetch() {
    let base_dir = unique_temp_dir("existing-main-base");
    let repo_name = base_dir.file_name().unwrap().to_string_lossy().into_owned();
    let main_path = base_dir.join(format!("{repo_name}-main"));
    fs::create_dir(&main_path).expect("must create existing main path");

    let fixture = RecordFixture::new("existing-main-responses");
    fixture.set_response(1, "refs/remotes/origin/main\n", 0); // origin-head

    let result = create_main_worktree(
        &base_dir,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    );

    match result {
        Err(MainWorktreeError::PathExists(path)) => assert_eq!(path, main_path),
        _ => panic!("expected PathExists"),
    }
    assert_eq!(
        fixture.calls().len(),
        1,
        "only default-branch detection should have run, no fetch/worktree-add"
    );

    fs::remove_dir_all(&base_dir).ok();
}

#[test]
fn create_main_worktree_is_no_default_branch_when_none_is_determinable() {
    let base_dir = unique_temp_dir("no-default-branch-base");
    let fixture = RecordFixture::new("no-default-branch-responses");
    for n in 1..=5 {
        fixture.set_response(n, "", 1);
    }

    let result = create_main_worktree(
        &base_dir,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    );

    assert!(matches!(result, Err(MainWorktreeError::NoDefaultBranch)));
    assert_eq!(fixture.calls().len(), 5, "no fetch/worktree-add attempted");

    fs::remove_dir_all(&base_dir).ok();
}

#[test]
fn create_main_worktree_reports_a_failing_fetch_step() {
    let base_dir = unique_temp_dir("fetch-fail-base");
    let fixture = RecordFixture::new("fetch-fail-responses");
    fixture.set_response(1, "refs/remotes/origin/main\n", 0); // origin-head
    fixture.set_response(2, "", 9); // fetch default branch fails

    let result = create_main_worktree(
        &base_dir,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    );

    match result {
        Err(MainWorktreeError::Step(failure)) => {
            assert_eq!(
                failure.message,
                "Failed to fetch default branch 'main' from origin (exit 9)."
            );
        }
        _ => panic!("expected Step failure"),
    }
    assert_eq!(
        fixture.calls().len(),
        2,
        "worktree add must never run once the fetch fails"
    );

    fs::remove_dir_all(&base_dir).ok();
}

#[test]
fn create_main_worktree_creates_a_new_local_branch_when_none_exists() {
    let base_dir = unique_temp_dir("new-branch-base");
    let repo_name = base_dir.file_name().unwrap().to_string_lossy().into_owned();
    let main_path = base_dir.join(format!("{repo_name}-main"));

    let fixture = RecordFixture::new("new-branch-responses");
    fixture.set_response(1, "refs/remotes/origin/main\n", 0); // origin-head
    fixture.set_response(2, "", 0); // fetch succeeds
    fixture.set_response(3, "", 1); // show-ref refs/heads/main: no local branch
    fixture.set_response(4, "", 0); // worktree add -b main <path> origin/main

    let result = create_main_worktree(
        &base_dir,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    )
    .expect("must succeed");

    assert_eq!(result.path, main_path);
    assert_eq!(result.branch, "main");

    let calls = fixture.calls();
    assert_eq!(calls.len(), 4);
    assert_eq!(
        calls[3],
        vec![
            format!("--git-dir={}", base_dir.join(".bare").display()),
            "worktree".to_string(),
            "add".to_string(),
            "-b".to_string(),
            "main".to_string(),
            main_path.display().to_string(),
            "origin/main".to_string(),
        ]
    );

    fs::remove_dir_all(&base_dir).ok();
}

#[test]
fn create_main_worktree_attaches_an_existing_local_branch() {
    let base_dir = unique_temp_dir("existing-branch-base");
    let repo_name = base_dir.file_name().unwrap().to_string_lossy().into_owned();
    let main_path = base_dir.join(format!("{repo_name}-main"));

    let fixture = RecordFixture::new("existing-branch-responses");
    fixture.set_response(1, "refs/remotes/origin/main\n", 0); // origin-head
    fixture.set_response(2, "", 0); // fetch succeeds
    fixture.set_response(3, "", 0); // show-ref refs/heads/main: local branch exists
    fixture.set_response(4, "", 0); // worktree add <path> main

    let result = create_main_worktree(
        &base_dir,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    )
    .expect("must succeed");

    assert_eq!(result.path, main_path);
    assert_eq!(result.branch, "main");

    let calls = fixture.calls();
    assert_eq!(
        calls[3],
        vec![
            format!("--git-dir={}", base_dir.join(".bare").display()),
            "worktree".to_string(),
            "add".to_string(),
            main_path.display().to_string(),
            "main".to_string(),
        ]
    );

    fs::remove_dir_all(&base_dir).ok();
}

#[test]
fn create_main_worktree_reports_a_failing_worktree_add_step() {
    let base_dir = unique_temp_dir("worktree-add-fail-base");
    let fixture = RecordFixture::new("worktree-add-fail-responses");
    fixture.set_response(1, "refs/remotes/origin/main\n", 0); // origin-head
    fixture.set_response(2, "", 0); // fetch succeeds
    fixture.set_response(3, "", 1); // show-ref: no local branch
    fixture.set_response(4, "", 3); // worktree add fails

    let base_dir_name = base_dir.file_name().unwrap().to_string_lossy().into_owned();
    let main_path = base_dir.join(format!("{base_dir_name}-main"));

    let result = create_main_worktree(
        &base_dir,
        fixture_fake_child().into_os_string().as_os_str(),
        fixture_fake_child().into_os_string().as_os_str(),
        &fixture.env(),
    );

    match result {
        Err(MainWorktreeError::Step(failure)) => {
            assert_eq!(
                failure.message,
                format!(
                    "Failed to create main worktree at '{}' from origin/main (exit 3).",
                    main_path.display()
                )
            );
        }
        _ => panic!("expected Step failure"),
    }

    fs::remove_dir_all(&base_dir).ok();
}
