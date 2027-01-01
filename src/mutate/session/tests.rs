use super::*;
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

fn unique_temp_dir(label: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after unix epoch")
        .as_nanos();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("wto-mutate-session-{label}-{stamp}-{id}"));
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

#[test]
fn select_worktree_path_resolves_main_pr_and_branch_selectors() {
    let base_dir = PathBuf::from("/tmp/managed");
    let worktrees = vec![
        ManagedWorktree {
            path: "/tmp/managed/managed-main".to_string(),
            branch: "main".to_string(),
        },
        ManagedWorktree {
            path: "/tmp/managed/pr/seven".to_string(),
            branch: "managed-PR7".to_string(),
        },
        ManagedWorktree {
            path: "/tmp/managed/feature/login".to_string(),
            branch: "feature/login".to_string(),
        },
    ];

    assert_eq!(
        select_worktree_path(&base_dir, &worktrees, "main"),
        Some("/tmp/managed/managed-main".to_string())
    );
    assert_eq!(
        select_worktree_path(&base_dir, &worktrees, "#7"),
        Some("/tmp/managed/pr/seven".to_string())
    );
    assert_eq!(
        select_worktree_path(&base_dir, &worktrees, "feature/login"),
        Some("/tmp/managed/feature/login".to_string())
    );
    assert_eq!(select_worktree_path(&base_dir, &worktrees, "nope"), None);
}

#[test]
fn tmux_label_uses_main_pr_branch_and_detached_forms() {
    let base_dir = PathBuf::from("/tmp/managed");
    let worktrees = vec![
        ManagedWorktree {
            path: "/tmp/managed/managed-main".to_string(),
            branch: "main".to_string(),
        },
        ManagedWorktree {
            path: "/tmp/managed/pr/seven".to_string(),
            branch: "managed-PR7".to_string(),
        },
        ManagedWorktree {
            path: "/tmp/managed/feature/login".to_string(),
            branch: "feature/login".to_string(),
        },
        ManagedWorktree {
            path: "/tmp/managed/detached".to_string(),
            branch: String::new(),
        },
    ];

    assert_eq!(
        tmux_label(
            &base_dir,
            Path::new("/tmp/managed/managed-main"),
            &worktrees
        ),
        (1, "Main".to_string())
    );
    assert_eq!(
        tmux_label(&base_dir, Path::new("/tmp/managed/pr/seven"), &worktrees),
        (2, "PR#7".to_string())
    );
    assert_eq!(
        tmux_label(
            &base_dir,
            Path::new("/tmp/managed/feature/login"),
            &worktrees
        ),
        (2, "feature/login".to_string())
    );
    assert_eq!(
        tmux_label(&base_dir, Path::new("/tmp/managed/detached"), &worktrees),
        (2, "detached".to_string())
    );
}

#[test]
fn class_number_uses_the_class_ranges_of_shell_numbering() {
    assert_eq!(class_number("100| managed | Main", 1), Some(100));
    assert_eq!(class_number("199| managed | Main", 1), Some(199));
    assert_eq!(class_number("200| managed | branch", 1), None);

    assert_eq!(class_number("200| managed | branch", 2), Some(200));
    assert_eq!(class_number("299| managed | branch", 2), Some(299));
    assert_eq!(class_number("199| managed | branch", 2), None);
}

#[test]
fn resolve_or_create_for_path_reuses_an_existing_session_by_path() {
    let fixture = RecordFixture::new("reuse-by-path");
    let base_dir = unique_temp_dir("reuse-by-path-base");
    let path = base_dir.join("managed-main");
    fs::create_dir_all(&path).expect("must create worktree path");

    fixture.set_response(1, &format!("existing\t{}\n", path.display()), 0);

    let resolved = resolve_or_create_for_path(
        &base_dir,
        &path,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
    )
    .expect("must resolve existing session");

    assert_eq!(
        resolved,
        ResolvedSession {
            name: "existing".to_string(),
            associated_by_path: true,
        }
    );
    assert_eq!(fixture.calls().len(), 1);

    fs::remove_dir_all(&base_dir).ok();
}

#[test]
fn resolve_or_create_for_path_creates_with_label_and_next_number() {
    let fixture = RecordFixture::new("create-session");
    let base_dir = unique_temp_dir("create-session-base");
    let path = base_dir.join("feature/login");
    fs::create_dir_all(&path).expect("must create worktree path");

    fixture.set_response(1, "", 0); // list-sessions with paths (no existing path match)
    fixture.set_response(
        2,
        &format!(
            "worktree {}\nbranch refs/heads/feature/login\n",
            path.display()
        ),
        0,
    );
    fixture.set_response(3, "200| managed | one\n201| managed | two\n", 0); // list #S
    fixture.set_response(4, "", 1); // has-session => does not exist
    fixture.set_response(5, "", 0); // new-session

    let resolved = resolve_or_create_for_path(
        &base_dir,
        &path,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
    )
    .expect("must create a session");

    assert_eq!(
        resolved,
        ResolvedSession {
            name: format!(
                "202| {} | feature/login",
                base_dir.file_name().unwrap().to_string_lossy()
            ),
            associated_by_path: false,
        }
    );

    let calls = fixture.calls();
    assert_eq!(calls.len(), 5);
    assert_eq!(calls[4][0], "new-session");
    assert!(
        calls[4]
            .windows(2)
            .any(|w| w[0] == "-s" && w[1] == resolved.name)
    );
    assert!(
        calls[4]
            .windows(2)
            .any(|w| w[0] == "-c" && w[1] == path.display().to_string())
    );

    fs::remove_dir_all(&base_dir).ok();
}

#[test]
fn resolve_or_create_for_path_name_collision_is_not_marked_as_associated_by_path() {
    let fixture = RecordFixture::new("name-collision");
    let base_dir = unique_temp_dir("name-collision-base");
    let path = base_dir.join("feature/login");
    fs::create_dir_all(&path).expect("must create worktree path");

    fixture.set_response(1, "other\t/tmp/somewhere-else\n", 0); // list-sessions with paths
    fixture.set_response(
        2,
        &format!(
            "worktree {}\nbranch refs/heads/feature/login\n",
            path.display()
        ),
        0,
    );
    fixture.set_response(3, "", 0); // list #S
    fixture.set_response(4, "", 0); // has-session => name already exists

    let resolved = resolve_or_create_for_path(
        &base_dir,
        &path,
        &fixture_fake_child(),
        &fixture_fake_child(),
        &fixture.env(),
    )
    .expect("must resolve session despite name collision");

    assert_eq!(
        resolved,
        ResolvedSession {
            name: format!(
                "200| {} | feature/login",
                base_dir.file_name().unwrap().to_string_lossy()
            ),
            associated_by_path: false,
        }
    );

    let calls = fixture.calls();
    assert_eq!(calls.len(), 4);
    assert_eq!(calls[3][0], "has-session");
    assert!(calls.iter().all(|call| call[0] != "new-session"));

    fs::remove_dir_all(&base_dir).ok();
}

#[test]
fn attach_or_switch_uses_attach_when_tmux_is_not_active() {
    let fixture = RecordFixture::new("attach");
    fixture.set_response(1, "", 0);

    attach_or_switch(
        &fixture_fake_child(),
        "200| managed | feature/login",
        false,
        &fixture.env(),
    )
    .expect("attach should succeed");

    let calls = fixture.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0][0], "attach-session");
}

#[test]
fn attach_or_switch_uses_switch_when_tmux_is_active() {
    let fixture = RecordFixture::new("switch");
    fixture.set_response(1, "", 0);

    attach_or_switch(
        &fixture_fake_child(),
        "200| managed | feature/login",
        true,
        &fixture.env(),
    )
    .expect("switch should succeed");

    let calls = fixture.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0][0], "switch-client");
}

#[test]
fn attach_or_switch_failure_reports_the_attach_step_and_exit_code() {
    let fixture = RecordFixture::new("attach-failure");
    fixture.set_response(1, "", 42);

    let failure = attach_or_switch(
        &fixture_fake_child(),
        "200| managed | feature/login",
        false,
        &fixture.env(),
    )
    .expect_err("attach must fail");

    assert!(failure.captured_stderr.is_empty());
    assert_eq!(
        failure.message,
        "Failed to attach to tmux session '200| managed | feature/login' (exit 42)."
    );

    let calls = fixture.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0],
        vec![
            "attach-session".to_string(),
            "-t".to_string(),
            "200| managed | feature/login".to_string(),
        ]
    );
}
