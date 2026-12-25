use super::*;
use std::ffi::OsString;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn fixture_fake_child() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("test/fixtures/fake-child")
}

fn unique_temp_dir(label: &str) -> std::path::PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after unix epoch")
        .as_nanos();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("wto-status-worktree-{label}-{stamp}-{id}"));
    fs::create_dir_all(&dir).expect("must create temp directory");
    dir
}

struct RecordFixture {
    responses: std::path::PathBuf,
    calls_file: std::path::PathBuf,
    bare_dir: std::path::PathBuf,
}

impl RecordFixture {
    fn new(label: &str) -> Self {
        let responses = unique_temp_dir(label);
        let calls_file = responses.join("calls");
        let bare_dir = responses.join("bare");
        Self {
            responses,
            calls_file,
            bare_dir,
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

    fn call_count(&self) -> usize {
        fs::read_to_string(&self.calls_file)
            .map(|text| text.lines().filter(|line| *line == "call").count())
            .unwrap_or(0)
    }
}

impl Drop for RecordFixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.responses).ok();
    }
}

// --- parse_worktree_list: pure parsing, including the detached branch case ---

#[test]
fn parse_worktree_list_excludes_bare_and_strips_refs_heads_prefix() {
    let porcelain = "\
worktree /base/.bare
bare

worktree /base/app-main
HEAD aaaa
branch refs/heads/main

worktree /base/feature/x
HEAD bbbb
detached
";
    let entries = parse_worktree_list(porcelain);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].path, "/base/app-main");
    assert_eq!(entries[0].branch, "main");
    assert_eq!(entries[1].path, "/base/feature/x");
    assert_eq!(
        entries[1].branch, "",
        "detached worktree has an empty branch"
    );
}

#[test]
fn relative_name_is_dot_for_base_dir_itself_and_relative_elsewhere() {
    assert_eq!(relative_name("/base", "/base"), ".");
    assert_eq!(relative_name("/base", "/base/feature/x"), "feature/x");
}

#[test]
fn pr_head_from_path_extracts_the_head_name_under_pr() {
    assert_eq!(
        pr_head_from_path("/base", "/base/pr/feat-x"),
        Some("feat-x".to_string())
    );
    assert_eq!(pr_head_from_path("/base", "/base/app-main"), None);
}

// --- T-JSN-03d: current true inside a nested subdirectory ---

#[test]
fn is_current_matches_the_worktree_itself_and_a_nested_subdirectory() {
    assert!(is_current("/base/app-main", Path::new("/base/app-main")));
    assert!(is_current(
        "/base/app-main",
        Path::new("/base/app-main/src/nested")
    ));
    assert!(!is_current("/base/app-main", Path::new("/base/other")));
    assert!(!is_current(
        "/base/app-main",
        Path::new("/base/app-main-other")
    ));
}

// --- T-JSN-02a / T-JSN-03b-equivalent: clean, dirty, missing, detached,
// ahead/behind, no-upstream via compute_state with the fake-child stub ---

#[test]
fn compute_state_clean_with_upstream() {
    let fixture = RecordFixture::new("clean");
    let path = unique_temp_dir("clean-path");
    fixture.set_response(1, "origin/main\n", 0); // upstream
    fixture.set_response(2, "", 0); // status --porcelain: clean
    fixture.set_response(3, "0\t0\n", 0); // rev-list

    let git = fixture_fake_child().into_os_string();
    let state = compute_state(
        &git,
        &fixture.bare_dir,
        path.to_str().unwrap(),
        "main",
        None,
        &fixture.env(),
    );

    assert_eq!(state.remote_branch, "origin/main");
    assert_eq!(state.state, "clean");
    assert_eq!(state.ahead, 0);
    assert_eq!(state.behind, 0);
    assert_eq!(fixture.call_count(), 3);

    fs::remove_dir_all(&path).ok();
}

#[test]
fn compute_state_dirty_with_upstream() {
    let fixture = RecordFixture::new("dirty");
    let path = unique_temp_dir("dirty-path");
    fixture.set_response(1, "origin/main\n", 0);
    fixture.set_response(2, " M file.txt\n", 0); // non-empty porcelain: dirty
    fixture.set_response(3, "0\t0\n", 0);

    let git = fixture_fake_child().into_os_string();
    let state = compute_state(
        &git,
        &fixture.bare_dir,
        path.to_str().unwrap(),
        "main",
        None,
        &fixture.env(),
    );

    assert_eq!(state.state, "dirty");

    fs::remove_dir_all(&path).ok();
}

#[test]
fn compute_state_missing_path_skips_porcelain_and_ahead_behind() {
    let fixture = RecordFixture::new("missing");
    let missing_path = unique_temp_dir("missing-path-parent").join("does-not-exist");
    // show-ref for the branch name (the only call reached: upstream fails
    // before spawning because the working directory does not exist).
    fixture.set_response(1, "", 1);

    let git = fixture_fake_child().into_os_string();
    let state = compute_state(
        &git,
        &fixture.bare_dir,
        missing_path.to_str().unwrap(),
        "feat",
        None,
        &fixture.env(),
    );

    assert_eq!(state.state, "missing");
    assert_eq!(state.remote_branch, "-");
    assert_eq!(state.ahead, 0);
    assert_eq!(state.behind, 0);
    assert_eq!(fixture.call_count(), 1, "only the branch show-ref spawns");
}

#[test]
fn compute_state_detached_with_no_remote_branch() {
    let fixture = RecordFixture::new("detached");
    let path = unique_temp_dir("detached-path");
    fixture.set_response(1, "", 1); // upstream fails: no upstream
    fixture.set_response(2, "", 0); // status --porcelain: clean

    let git = fixture_fake_child().into_os_string();
    // Detached: branch is empty, matching parse_worktree_list's output for
    // a detached worktree; remote_ref_exists short-circuits on an empty
    // name without spawning a process.
    let state = compute_state(
        &git,
        &fixture.bare_dir,
        path.to_str().unwrap(),
        "",
        None,
        &fixture.env(),
    );

    assert_eq!(state.remote_branch, "-");
    assert_eq!(state.state, "clean");
    assert_eq!(state.ahead, 0);
    assert_eq!(state.behind, 0);
    assert_eq!(
        fixture.call_count(),
        2,
        "only upstream and status --porcelain spawn"
    );

    fs::remove_dir_all(&path).ok();
}

#[test]
fn compute_state_ahead_and_behind_counts() {
    let fixture = RecordFixture::new("ahead-behind");
    let path = unique_temp_dir("ahead-behind-path");
    fixture.set_response(1, "origin/main\n", 0);
    fixture.set_response(2, "", 0);
    fixture.set_response(3, "2\t3\n", 0); // behind=2, ahead=3

    let git = fixture_fake_child().into_os_string();
    let state = compute_state(
        &git,
        &fixture.bare_dir,
        path.to_str().unwrap(),
        "main",
        None,
        &fixture.env(),
    );

    assert_eq!(state.ahead, 3);
    assert_eq!(state.behind, 2);

    fs::remove_dir_all(&path).ok();
}

#[test]
fn compute_state_no_upstream_falls_back_to_the_matching_remote_ref() {
    let fixture = RecordFixture::new("no-upstream");
    let path = unique_temp_dir("no-upstream-path");
    fixture.set_response(1, "", 1); // upstream fails
    fixture.set_response(2, "", 0); // show-ref refs/remotes/origin/feat succeeds
    fixture.set_response(3, "", 0); // status --porcelain: clean
    fixture.set_response(4, "0\t0\n", 0); // rev-list

    let git = fixture_fake_child().into_os_string();
    let state = compute_state(
        &git,
        &fixture.bare_dir,
        path.to_str().unwrap(),
        "feat",
        None,
        &fixture.env(),
    );

    assert_eq!(state.remote_branch, "origin/feat");
    assert_eq!(state.state, "clean");

    fs::remove_dir_all(&path).ok();
}

#[test]
fn compute_state_prefers_the_pr_head_remote_ref_over_the_branch() {
    let fixture = RecordFixture::new("pr-head");
    let path = unique_temp_dir("pr-head-path");
    fixture.set_response(1, "", 1); // upstream fails
    fixture.set_response(2, "", 0); // show-ref refs/remotes/origin/<head> succeeds
    fixture.set_response(3, "", 0); // status --porcelain: clean
    fixture.set_response(4, "0\t0\n", 0); // rev-list against the head remote branch

    let git = fixture_fake_child().into_os_string();
    let state = compute_state(
        &git,
        &fixture.bare_dir,
        path.to_str().unwrap(),
        "repo-PR7",
        Some("feature-head"),
        &fixture.env(),
    );

    assert_eq!(state.remote_branch, "origin/feature-head");
    assert_eq!(
        fixture.call_count(),
        4,
        "the branch show-ref must not run once the head ref matches"
    );

    fs::remove_dir_all(&path).ok();
}
