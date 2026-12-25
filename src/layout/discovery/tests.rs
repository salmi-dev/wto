use super::*;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::symlink;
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
    let dir = std::env::temp_dir().join(format!("wto-layout-{label}-{stamp}-{id}"));
    fs::create_dir_all(&dir).expect("must create temp directory");
    dir
}

// A git program guaranteed absent from PATH and unresolvable as a bare
// name, so the fallback query fails fast without touching a real `git`.
fn missing_git_program() -> OsString {
    OsString::from("wto-test-missing-git-program-does-not-exist")
}

#[test]
fn discovery_succeeds_from_the_base_dir_a_nested_subdirectory_and_a_symlink() {
    let base = unique_temp_dir("base");
    fs::create_dir(base.join(".bare")).expect("must create .bare");
    let worktree = base.join("feature").join("x");
    fs::create_dir_all(&worktree).expect("must create nested worktree dir");
    let symlink_path = base.with_file_name(format!(
        "{}-symlink",
        base.file_name().unwrap().to_string_lossy()
    ));
    symlink(&base, &symlink_path).expect("must create symlink");

    let git = missing_git_program();
    let from_base =
        discover_base_dir(&base, &git).unwrap_or_else(|_| panic!("discovery must succeed"));
    let from_nested = discover_base_dir(&worktree, &git)
        .unwrap_or_else(|_| panic!("discovery must succeed from nested dir"));
    let from_symlink = discover_base_dir(&symlink_path, &git)
        .unwrap_or_else(|_| panic!("discovery must succeed through a symlink"));

    assert_eq!(from_base, from_nested);
    assert_eq!(from_base, from_symlink);

    fs::remove_dir_all(&base).ok();
    fs::remove_file(&symlink_path).ok();
}

#[test]
fn discovery_fails_outside_any_managed_repository() {
    let dir = unique_temp_dir("unmanaged");

    let result = discover_base_dir(&dir, &missing_git_program());

    assert!(result.is_err());

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn discovery_falls_back_to_git_common_dir_when_no_bare_is_in_the_parent_chain() {
    let dir = unique_temp_dir("fallback");
    let responses = unique_temp_dir("fallback-responses");
    let calls_file = responses.join("calls");
    // The repository's own base directory, used only as a realistic
    // absolute path ending in `.bare` for the fallback output; discovery
    // never looks at its contents, only the string shape.
    let base_dir = responses.join("repo");
    fs::create_dir_all(base_dir.join(".bare")).expect("must create fixture base dir");
    fs::write(
        responses.join("1.stdout"),
        format!("{}/.bare\n", base_dir.display()),
    )
    .expect("must write canned stdout");

    let git_program = fixture_fake_child().into_os_string();
    let env_overrides = vec![
        (OsString::from("FAKE_CHILD_MODE"), OsString::from("record")),
        (
            OsString::from("FAKE_CHILD_CALLS_FILE"),
            calls_file.clone().into_os_string(),
        ),
        (
            OsString::from("FAKE_CHILD_RESPONSES_DIR"),
            responses.clone().into_os_string(),
        ),
    ];

    let result = discover_base_dir_with_env(&dir, &git_program, env_overrides);

    assert_eq!(result.ok(), Some(base_dir));
    assert!(calls_file.exists());

    fs::remove_dir_all(&dir).ok();
    fs::remove_dir_all(&responses).ok();
}

#[test]
fn base_dir_from_git_common_dir_accepts_trailing_and_embedded_bare() {
    assert_eq!(
        base_dir_from_git_common_dir("/repo/.bare"),
        Some(PathBuf::from("/repo"))
    );
    assert_eq!(
        base_dir_from_git_common_dir("/repo/.bare/worktrees/x"),
        Some(PathBuf::from("/repo"))
    );
    assert_eq!(base_dir_from_git_common_dir("/repo/.git"), None);
}
