use super::*;
use std::ffi::OsString;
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
    let dir = std::env::temp_dir().join(format!("wto-status-{label}-{stamp}-{id}"));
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
}

impl Drop for RecordFixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.responses).ok();
    }
}

#[test]
fn pr_number_from_branch_requires_the_repo_pr_prefix_and_all_digits() {
    assert_eq!(
        pr_number_from_branch("app", "app-PR7"),
        Some("#7".to_string())
    );
    assert_eq!(pr_number_from_branch("app", "app-PR"), None);
    assert_eq!(pr_number_from_branch("app", "app-PR7x"), None);
    assert_eq!(pr_number_from_branch("app", "other-branch"), None);
}

#[test]
fn resolve_pr_fields_falls_back_to_the_branch_pattern_with_unknown_state() {
    let (pr, state, url) = resolve_pr_fields(&[], "app", "app-PR7", None);
    assert_eq!(pr, "#7");
    assert_eq!(state, "unknown");
    assert_eq!(url, "");
}

#[test]
fn resolve_pr_fields_falls_back_to_dashes_with_no_match_and_no_pattern() {
    let (pr, state, url) = resolve_pr_fields(&[], "app", "feature/x", None);
    assert_eq!(pr, "-");
    assert_eq!(state, "-");
    assert_eq!(url, "");
}

// --- T-JSN-01c / document assembly: no worktrees produces an empty array
// and issues no gh/tmux query ---

#[test]
fn assemble_status_json_with_no_worktrees_is_an_empty_array_and_skips_gh_and_tmux() {
    let fixture = RecordFixture::new("empty");
    fixture.set_response(1, "", 0); // git worktree list --porcelain: nothing

    let base_dir = unique_temp_dir("empty-base");
    let programs = Programs {
        git: fixture_fake_child().into_os_string(),
        gh: OsString::from("wto-test-missing-gh-does-not-exist"),
        tmux: OsString::from("wto-test-missing-tmux-does-not-exist"),
        mkdir: OsString::from("wto-test-missing-mkdir-does-not-exist"),
        extra_env: fixture.env(),
    };

    let doc = assemble_status_json(&base_dir, &base_dir, &programs);

    assert_eq!(
        doc,
        format!(
            "{{\"baseDir\":\"{}\",\"worktrees\":[]}}\n",
            base_dir.display()
        )
    );

    fs::remove_dir_all(&base_dir).ok();
}

// --- T-JSN-02c / T-JSN-05a: one worktree enriched by both a gh PR match and
// a tmux session match ---

#[test]
fn assemble_status_json_enriches_one_worktree_with_gh_and_tmux() {
    let fixture = RecordFixture::new("enriched");
    let base_dir = unique_temp_dir("enriched-base");
    let worktree_path = base_dir.join("app-main");
    fs::create_dir_all(&worktree_path).expect("must create worktree dir");

    // Call order: 1) worktree list  2) remote.origin.url (gh repo scoping)
    // 3) gh pr list  4) tmux list-sessions  5) upstream  6) status --porcelain
    // 7) rev-list (remote_branch resolved from the gh-independent upstream).
    fixture.set_response(
        1,
        &format!(
            "worktree {path}\nHEAD aaaa\nbranch refs/heads/feature/x\n",
            path = worktree_path.display()
        ),
        0,
    );
    fixture.set_response(2, "", 1); // no remote.origin.url configured
    fixture.set_response(3, "feature/x\t#9\tOPEN\thttps://example.test/pr/9\n", 0);
    fixture.set_response(
        4,
        &format!("mysession\t{path}\n", path = worktree_path.display()),
        0,
    );
    fixture.set_response(5, "origin/feature/x\n", 0); // upstream
    fixture.set_response(6, "", 0); // status --porcelain: clean
    fixture.set_response(7, "0\t0\n", 0); // rev-list

    let programs = Programs {
        git: fixture_fake_child().into_os_string(),
        gh: fixture_fake_child().into_os_string(),
        tmux: fixture_fake_child().into_os_string(),
        mkdir: OsString::from("wto-test-missing-mkdir-does-not-exist"),
        extra_env: fixture.env(),
    };

    let doc = assemble_status_json(&base_dir, &worktree_path, &programs);

    assert!(doc.contains("\"pr\":\"#9\""), "document: {doc}");
    assert!(doc.contains("\"prState\":\"OPEN\""), "document: {doc}");
    assert!(
        doc.contains("\"prUrl\":\"https://example.test/pr/9\""),
        "document: {doc}"
    );
    assert!(
        doc.contains("\"tmuxSession\":\"mysession\""),
        "document: {doc}"
    );
    assert!(doc.contains("\"current\":true"), "document: {doc}");
    assert!(doc.contains("\"name\":\"app-main\""), "document: {doc}");

    fs::remove_dir_all(&base_dir).ok();
}
