use super::*;
use std::fs;
use std::path::{Path, PathBuf};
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
    let dir = std::env::temp_dir().join(format!("wto-status-gh-{label}-{stamp}-{id}"));
    fs::create_dir_all(&dir).expect("must create temp directory");
    dir
}

// Reads the recorded argv of every call in a FAKE_CHILD_CALLS_FILE as a
// Vec<Vec<String>> (one inner Vec per `call` block).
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

// --- T-DEL-03a: --repo derivation across SSH/HTTPS/path-like/single-segment ---

#[test]
fn derive_repo_handles_ssh_https_path_like_and_single_segment_remotes() {
    assert_eq!(
        derive_repo("git@example.test:owner/repo.git"),
        Some("owner/repo".to_string())
    );
    assert_eq!(
        derive_repo("https://example.test/owner/repo.git"),
        Some("owner/repo".to_string())
    );
    assert_eq!(
        derive_repo("/srv/git/owner/repo.git"),
        Some("/srv/git/owner/repo".to_string())
    );
    assert_eq!(derive_repo("repo"), None);
}

// --- T-JSN-05c / T-DEL-03a: gh pr list argv carries --state all --limit 100
// and --repo scoping (or its absence) for each remote form ---

#[test]
fn gh_pr_list_argv_includes_state_all_limit_100_and_repo_when_derivable() {
    for (remote_url, expected_repo) in [
        ("git@example.test:owner/repo.git", Some("owner/repo")),
        ("https://example.test/owner/repo.git", Some("owner/repo")),
        ("/srv/git/owner/repo.git", Some("/srv/git/owner/repo")),
        ("repo", None),
    ] {
        let fixture = RecordFixture::new("pr-list-argv");
        fixture.set_response(1, "", 0);
        let repo = derive_repo(remote_url);
        assert_eq!(repo.as_deref(), expected_repo, "remote_url {remote_url}");

        let gh_program = fixture_fake_child().into_os_string();
        let _ = list_prs(&gh_program, repo.as_deref(), &fixture.env());

        let calls = fixture.calls();
        assert_eq!(calls.len(), 1, "remote_url {remote_url}");
        let argv = &calls[0];
        assert!(
            argv.windows(2).any(|w| w[0] == "--state" && w[1] == "all"),
            "remote_url {remote_url}: argv {argv:?}"
        );
        assert!(
            argv.windows(2).any(|w| w[0] == "--limit" && w[1] == "100"),
            "remote_url {remote_url}: argv {argv:?}"
        );
        match expected_repo {
            Some(repo) => assert!(
                argv.windows(2).any(|w| w[0] == "--repo" && w[1] == repo),
                "remote_url {remote_url}: argv {argv:?}"
            ),
            None => assert!(
                !argv.contains(&"--repo".to_string()),
                "remote_url {remote_url}: argv {argv:?}"
            ),
        }
    }
}

// --- T-JSN-05a: a matching PR populates fields for only that worktree ---

#[test]
fn list_prs_parses_a_matching_record_and_match_pr_finds_it_by_branch_or_head() {
    let fixture = RecordFixture::new("pr-list-match");
    fixture.set_response(1, "feature/x\t#7\tOPEN\thttps://example.test/pr/7\n", 0);
    let gh_program = fixture_fake_child().into_os_string();

    let prs = list_prs(&gh_program, None, &fixture.env());
    assert_eq!(prs.len(), 1);
    assert_eq!(prs[0].head_ref_name, "feature/x");
    assert_eq!(prs[0].number, "#7");
    assert_eq!(prs[0].state, "OPEN");
    assert_eq!(prs[0].url, "https://example.test/pr/7");

    let matched = match_pr(&prs, "feature/x", None).expect("must match by branch");
    assert_eq!(matched.number, "#7");

    assert!(match_pr(&prs, "other-branch", Some("other-head")).is_none());
}

// --- T-JSN-05b: gh absent or failing leaves status exiting 0 with fallbacks ---

#[test]
fn list_prs_returns_empty_when_gh_is_missing() {
    let missing = OsString::from("wto-test-missing-gh-does-not-exist");
    let prs = list_prs(&missing, None, &[]);
    assert!(prs.is_empty());
}

#[test]
fn list_prs_returns_empty_when_gh_exits_non_zero() {
    let fixture = RecordFixture::new("pr-list-fail");
    fixture.set_response(1, "", 1);
    let gh_program = fixture_fake_child().into_os_string();

    let prs = list_prs(&gh_program, None, &fixture.env());

    assert!(prs.is_empty());
}
