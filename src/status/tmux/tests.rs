use super::*;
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
    let dir = std::env::temp_dir().join(format!("wto-status-tmux-{label}-{stamp}-{id}"));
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

// --- T-DEL-08a: tmux absent leaves every session field `-` (empty list here) ---

#[test]
fn list_sessions_returns_empty_when_tmux_is_missing() {
    let missing = OsString::from("wto-test-missing-tmux-does-not-exist");
    let sessions = list_sessions(&missing, &[]);
    assert!(sessions.is_empty());
    assert!(session_for_path(&sessions, "/anything").is_none());
}

// --- T-DEL-08b: a stub reporting a session for a worktree path populates it ---

#[test]
fn list_sessions_parses_rows_and_session_for_path_matches_by_canonical_path() {
    let worktree = unique_temp_dir("worktree");
    let fixture = RecordFixture::new("sessions");
    fixture.set_response(1, &format!("mysession\t{}\n", worktree.display()), 0);
    let tmux_program = fixture_fake_child().into_os_string();

    let sessions = list_sessions(&tmux_program, &fixture.env());

    assert_eq!(sessions.len(), 1);
    assert_eq!(
        session_for_path(&sessions, worktree.to_str().unwrap()),
        Some("mysession".to_string())
    );
    assert!(session_for_path(&sessions, "/no/such/worktree").is_none());

    fs::remove_dir_all(&worktree).ok();
}

#[test]
fn list_sessions_returns_empty_when_tmux_exits_non_zero() {
    let fixture = RecordFixture::new("sessions-fail");
    fixture.set_response(1, "", 1);
    let tmux_program = fixture_fake_child().into_os_string();

    let sessions = list_sessions(&tmux_program, &fixture.env());

    assert!(sessions.is_empty());
}
