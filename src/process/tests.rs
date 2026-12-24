use super::invocation::{
    INVALID_ARGUMENT_NUL, INVALID_BARE_PROGRAM_NO_PATH, INVALID_CANCEL_CODE_RANGE,
    INVALID_CODE_OVERLAP, INVALID_EMPTY_PROGRAM, INVALID_ENV_NAME_EQUALS, INVALID_ENV_NAME_NUL,
    INVALID_ENV_SET_UNSET_OVERLAP, INVALID_ENV_VALUE_NUL, INVALID_NEGATIVE_CODE_RANGE,
    validate_invocation,
};
use super::*;
use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::fs::File;
use std::io::{self, Write};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

// Path to the tracked fake-child fixture used by runner tests.
fn fixture_fake_child() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("test/fixtures/fake-child")
}

// Parent directory used when PATH-based lookup should find only fixture executables.
fn fixture_dir() -> PathBuf {
    fixture_fake_child()
        .parent()
        .expect("fixture parent must exist")
        .to_path_buf()
}

// Builds a baseline invocation with captured stdout/stderr and no stdin payload.
fn base_invocation(mode: &str, args: &[&str]) -> ProcessInvocation {
    ProcessInvocation::new(
        "fake-child",
        "unit-test",
        fixture_fake_child().into_os_string(),
        std::iter::once(mode)
            .chain(args.iter().copied())
            .map(OsString::from)
            .collect(),
        WorkingDirectory::Inherit,
        Environment::Inherit {
            set: Vec::new(),
            unset: Vec::new(),
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    )
}

// Wraps run() with a harness timeout so regressions fail fast instead of hanging tests.
fn run_with_timeout(invocation: ProcessInvocation) -> Result<ProcessOutput, ProcessError> {
    let (sender, receiver) = mpsc::channel();

    thread::spawn(move || {
        let _ = sender.send(run(&invocation));
    });

    receiver
        .recv_timeout(Duration::from_secs(30))
        .expect("process run timed out")
}

// Creates a per-test temporary directory for writable fixtures and scratch paths.
fn unique_temp_dir(label: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after unix epoch")
        .as_nanos();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("wto-process-{label}-{stamp}-{id}"));
    fs::create_dir_all(&dir).expect("must create temp directory");
    dir
}

// Best-effort cleanup for temporary directories created by tests.
fn remove_dir(path: &Path) {
    let _ = fs::remove_dir_all(path);
}

// Writes a small executable fixture script used by spawn-behavior checks.
fn make_executable(path: &Path, contents: &str) {
    let mut file = File::create(path).expect("must create file");
    file.write_all(contents.as_bytes())
        .expect("must write file");

    let mut perms = fs::metadata(path)
        .expect("metadata must be available")
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).expect("must set permissions");
}

#[test]
fn invalid_invocation_rejects_code_0() {
    let invocation = base_invocation("exit", &["0"]).with_negative_exit_codes(vec![0]);
    let err = validate_invocation(&invocation, std::env::var_os("PATH").as_deref())
        .expect_err("code 0 must be invalid");
    assert!(matches!(
        err,
        ProcessError::InvalidInvocation {
            reason: INVALID_NEGATIVE_CODE_RANGE,
            ..
        }
    ));
}

#[test]
fn invalid_invocation_rejects_code_256() {
    let invocation = base_invocation("exit", &["0"]).with_cancel_exit_codes(vec![256]);
    let err = validate_invocation(&invocation, std::env::var_os("PATH").as_deref())
        .expect_err("code 256 must be invalid");
    assert!(matches!(
        err,
        ProcessError::InvalidInvocation {
            reason: INVALID_CANCEL_CODE_RANGE,
            ..
        }
    ));
}

#[test]
fn invalid_invocation_rejects_empty_program() {
    let invocation = ProcessInvocation::new(
        "fake-child",
        "unit-test",
        OsString::new(),
        vec![OsString::from("exit"), OsString::from("0")],
        WorkingDirectory::Inherit,
        Environment::Inherit {
            set: Vec::new(),
            unset: Vec::new(),
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let err = validate_invocation(&invocation, std::env::var_os("PATH").as_deref())
        .expect_err("empty program must fail validation");
    assert!(matches!(
        err,
        ProcessError::InvalidInvocation {
            reason: INVALID_EMPTY_PROGRAM,
            ..
        }
    ));
}

#[test]
fn invalid_invocation_rejects_overlapping_code_sets() {
    let invocation = base_invocation("exit", &["0"])
        .with_negative_exit_codes(vec![2])
        .with_cancel_exit_codes(vec![2]);

    let err = validate_invocation(&invocation, std::env::var_os("PATH").as_deref())
        .expect_err("overlapping code sets must fail validation");
    assert!(matches!(
        err,
        ProcessError::InvalidInvocation {
            reason: INVALID_CODE_OVERLAP,
            ..
        }
    ));
}

#[test]
fn invalid_invocation_rejects_equal_sign_in_environment_name() {
    let invocation = ProcessInvocation::new(
        "fake-child",
        "unit-test",
        fixture_fake_child().into_os_string(),
        vec![OsString::from("exit"), OsString::from("0")],
        WorkingDirectory::Inherit,
        Environment::Inherit {
            set: vec![(OsString::from("BAD=NAME"), OsString::from("1"))],
            unset: Vec::new(),
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let err = validate_invocation(&invocation, std::env::var_os("PATH").as_deref())
        .expect_err("invalid name must fail validation");
    assert!(matches!(
        err,
        ProcessError::InvalidInvocation {
            reason: INVALID_ENV_NAME_EQUALS,
            ..
        }
    ));
}

#[test]
fn invalid_invocation_rejects_nul_environment_name() {
    let invocation = ProcessInvocation::new(
        "fake-child",
        "unit-test",
        fixture_fake_child().into_os_string(),
        vec![OsString::from("exit"), OsString::from("0")],
        WorkingDirectory::Inherit,
        Environment::Inherit {
            set: vec![(OsString::from_vec(b"NA\0ME".to_vec()), OsString::from("1"))],
            unset: Vec::new(),
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let err = validate_invocation(&invocation, std::env::var_os("PATH").as_deref())
        .expect_err("nul environment name must fail validation");
    assert!(matches!(
        err,
        ProcessError::InvalidInvocation {
            reason: INVALID_ENV_NAME_NUL,
            ..
        }
    ));
}

#[test]
fn invalid_invocation_rejects_nul_argument() {
    let invocation = ProcessInvocation::new(
        "fake-child",
        "unit-test",
        fixture_fake_child().into_os_string(),
        vec![
            OsString::from("stdout"),
            OsString::from_vec(b"a\0b".to_vec()),
        ],
        WorkingDirectory::Inherit,
        Environment::Inherit {
            set: Vec::new(),
            unset: Vec::new(),
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let err = validate_invocation(&invocation, std::env::var_os("PATH").as_deref())
        .expect_err("nul argument must fail validation");
    assert!(matches!(
        err,
        ProcessError::InvalidInvocation {
            reason: INVALID_ARGUMENT_NUL,
            ..
        }
    ));
}

#[test]
fn invalid_invocation_rejects_nul_environment_value() {
    let invocation = ProcessInvocation::new(
        "fake-child",
        "unit-test",
        fixture_fake_child().into_os_string(),
        vec![OsString::from("exit"), OsString::from("0")],
        WorkingDirectory::Inherit,
        Environment::Inherit {
            set: vec![(OsString::from("NAME"), OsString::from_vec(b"a\0b".to_vec()))],
            unset: Vec::new(),
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let err = validate_invocation(&invocation, std::env::var_os("PATH").as_deref())
        .expect_err("nul environment value must fail validation");
    assert!(matches!(
        err,
        ProcessError::InvalidInvocation {
            reason: INVALID_ENV_VALUE_NUL,
            ..
        }
    ));
}

#[test]
fn invalid_invocation_rejects_set_unset_environment_overlap() {
    let invocation = ProcessInvocation::new(
        "fake-child",
        "unit-test",
        fixture_fake_child().into_os_string(),
        vec![OsString::from("exit"), OsString::from("0")],
        WorkingDirectory::Inherit,
        Environment::Inherit {
            set: vec![(OsString::from("NAME"), OsString::from("1"))],
            unset: vec![OsString::from("NAME")],
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let err = validate_invocation(&invocation, std::env::var_os("PATH").as_deref())
        .expect_err("set/unset overlap must fail validation");
    assert!(matches!(
        err,
        ProcessError::InvalidInvocation {
            reason: INVALID_ENV_SET_UNSET_OVERLAP,
            ..
        }
    ));
}

#[test]
fn invalid_invocation_rejects_bare_program_without_path_in_empty_environment() {
    let invocation = ProcessInvocation::new(
        "fake-child",
        "unit-test",
        OsString::from("fake-child"),
        vec![OsString::from("exit"), OsString::from("0")],
        WorkingDirectory::Inherit,
        Environment::Empty { set: Vec::new() },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let err = validate_invocation(&invocation, Some(OsStr::new("/bin")))
        .expect_err("bare program must fail without PATH");
    assert!(matches!(
        err,
        ProcessError::InvalidInvocation {
            reason: INVALID_BARE_PROGRAM_NO_PATH,
            ..
        }
    ));
}

#[test]
fn invalid_invocation_rejects_bare_program_without_inherited_path() {
    let invocation = ProcessInvocation::new(
        "fake-child",
        "unit-test",
        OsString::from("fake-child"),
        vec![OsString::from("exit"), OsString::from("0")],
        WorkingDirectory::Inherit,
        Environment::Inherit {
            set: Vec::new(),
            unset: Vec::new(),
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let err = validate_invocation(&invocation, None)
        .expect_err("bare program must fail when caller PATH is missing");
    assert!(matches!(
        err,
        ProcessError::InvalidInvocation {
            reason: INVALID_BARE_PROGRAM_NO_PATH,
            ..
        }
    ));
}

#[test]
fn invalid_invocation_rejects_bare_program_when_inherited_path_is_unset() {
    let invocation = ProcessInvocation::new(
        "fake-child",
        "unit-test",
        OsString::from("fake-child"),
        vec![OsString::from("exit"), OsString::from("0")],
        WorkingDirectory::Inherit,
        Environment::Inherit {
            set: Vec::new(),
            unset: vec![OsString::from("PATH")],
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let err = validate_invocation(&invocation, Some(OsStr::new("/bin")))
        .expect_err("bare program must fail when PATH is removed");
    assert!(matches!(
        err,
        ProcessError::InvalidInvocation {
            reason: INVALID_BARE_PROGRAM_NO_PATH,
            ..
        }
    ));
}

#[test]
fn metacharacter_arguments_stay_literal() {
    let temp_dir = unique_temp_dir("metachar");
    let mut invocation = base_invocation("args", &["a b;$(touch pwn)", "\"q\"", "`backtick`"]);
    invocation.working_directory = WorkingDirectory::Dir(temp_dir.clone());

    let output = run(&invocation).expect("invocation must succeed");
    let text = String::from_utf8(output.stdout).expect("output should be utf-8");
    assert_eq!(text, "<a b;$(touch pwn)>\n<\"q\">\n<`backtick`>\n");
    assert!(!temp_dir.join("pwn").exists());

    remove_dir(&temp_dir);
}

#[test]
fn uses_given_working_directory() {
    let temp_dir = unique_temp_dir("cwd");
    let mut invocation = base_invocation("pwd", &[]);
    invocation.working_directory = WorkingDirectory::Dir(temp_dir.clone());

    let output = run(&invocation).expect("invocation must succeed");
    let cwd = String::from_utf8(output.stdout).expect("cwd output should be utf-8");
    let expected = fs::canonicalize(&temp_dir).expect("expected path should canonicalize");
    let actual = fs::canonicalize(cwd.trim_end()).expect("child path should canonicalize");
    assert_eq!(actual, expected);

    remove_dir(&temp_dir);
}

#[test]
fn missing_working_directory_fails_before_spawn() {
    let mut invocation = base_invocation("exit", &["0"]);
    invocation.working_directory =
        WorkingDirectory::Dir(unique_temp_dir("missing").join("not-here"));

    let err = run(&invocation).expect_err("missing directory must fail");
    assert!(matches!(err, ProcessError::InvalidWorkingDirectory { .. }));
}

#[test]
fn inherited_environment_with_override_keeps_path() {
    let mut invocation = base_invocation("env", &["FOO", "BAR", "PATH"]);
    invocation.environment = Environment::Inherit {
        set: vec![(OsString::from("FOO"), OsString::from("1"))],
        unset: vec![OsString::from("BAR")],
    };

    let output = run(&invocation).expect("invocation must succeed");
    let text = String::from_utf8(output.stdout).expect("env output should be utf-8");

    assert!(text.contains("FOO=1\n"));
    assert!(!text.contains("BAR="));

    if let Some(path) = std::env::var_os("PATH") {
        let path_text = path.to_string_lossy();
        assert!(text.contains(&format!("PATH={path_text}\n")));
    }
}

#[test]
fn empty_environment_only_has_requested_values() {
    let mut invocation = base_invocation("env", &["FOO", "PATH", "HOME"]);
    invocation.environment = Environment::Empty {
        set: vec![(OsString::from("FOO"), OsString::from("1"))],
    };

    let output = run(&invocation).expect("invocation must succeed");
    let text = String::from_utf8(output.stdout).expect("env output should be utf-8");
    assert!(text.contains("FOO=1\n"));
    assert!(!text.contains("PATH="));
    assert!(!text.contains("HOME="));
}

#[test]
fn path_lookup_uses_invocation_environment() {
    let invocation = ProcessInvocation::new(
        "fake-child",
        "unit-test",
        OsString::from("fake-child"),
        vec![OsString::from("stdout"), OsString::from("ok")],
        WorkingDirectory::Inherit,
        Environment::Inherit {
            set: vec![(OsString::from("PATH"), fixture_dir().into_os_string())],
            unset: Vec::new(),
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let output = run(&invocation).expect("path lookup must succeed");
    assert_eq!(output.stdout, b"ok");
}

#[test]
fn supplied_stdin_is_passed_to_child() {
    let mut invocation = base_invocation("echo-stdin", &[]);
    invocation.stdin = InputStream::Bytes(b"abc\0xyz".to_vec());

    let output = run_with_timeout(invocation).expect("invocation must succeed");
    assert_eq!(output.stdout, b"abc\0xyz");
    assert_eq!(output.stderr, Vec::<u8>::new());
}

#[test]
fn captured_streams_stay_separate() {
    let invocation = base_invocation("stdout-stderr", &["left", "right"]);
    let output = run(&invocation).expect("invocation must succeed");
    assert_eq!(output.stdout, b"left");
    assert_eq!(output.stderr, b"right");
}

#[test]
fn null_streams_discard_child_output() {
    let mut invocation = base_invocation("stdout-stderr", &["left", "right"]);
    invocation.stdout = OutputStream::Null;
    invocation.stderr = OutputStream::Null;

    let output = run(&invocation).expect("invocation must succeed");
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}

#[test]
fn inherited_streams_are_not_captured() {
    let mut invocation = base_invocation("exit", &["0"]);
    invocation.stdout = OutputStream::Inherit;
    invocation.stderr = OutputStream::Inherit;

    let output = run(&invocation).expect("invocation must succeed");
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}

#[test]
fn non_utf8_bytes_are_preserved() {
    let invocation = base_invocation("stdout-bytes", &["377", "376", "012"]);
    let output = run(&invocation).expect("invocation must succeed");
    assert_eq!(output.stdout, vec![0xff, 0xfe, 0x0a]);
}

#[test]
fn large_output_on_both_streams_is_captured() {
    let invocation = base_invocation("big-both", &["4", "65536"]);
    let output = run_with_timeout(invocation).expect("invocation must succeed");
    assert_eq!(output.stdout.len(), 4 * 65536);
    assert_eq!(output.stderr.len(), 4 * 65536);
}

#[test]
fn broken_pipe_is_ignored_when_child_exits_zero() {
    let mut invocation = base_invocation("exit-without-reading", &["0"]);
    invocation.stdin = InputStream::Bytes(vec![b'x'; 1024 * 1024]);

    let output = run_with_timeout(invocation).expect("invocation must succeed");
    assert_eq!(output.code, 0);
}

#[test]
fn broken_pipe_is_ignored_when_child_exits_nonzero() {
    let mut invocation = base_invocation("exit-without-reading", &["3"]);
    invocation.stdin = InputStream::Bytes(vec![b'x'; 1024 * 1024]);

    let err = run_with_timeout(invocation).expect_err("invocation must fail");
    assert!(matches!(err, ProcessError::NonZeroExit { code: 3, .. }));
}

#[test]
fn missing_executable_is_distinct() {
    let temp_dir = unique_temp_dir("missing-exec");
    let missing = temp_dir.join("not-found-program");
    let invocation = ProcessInvocation::new(
        "missing",
        "run",
        missing.into_os_string(),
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

    let err = run(&invocation).expect_err("missing executable must fail");
    assert!(matches!(err, ProcessError::MissingExecutable { .. }));

    remove_dir(&temp_dir);
}

#[test]
fn not_executable_file_is_start_failure() {
    let temp_dir = unique_temp_dir("not-executable");
    let script = temp_dir.join("plain-file");
    fs::write(&script, "not executable").expect("must write plain file");
    let mut perms = fs::metadata(&script)
        .expect("metadata must be available")
        .permissions();
    perms.set_mode(0o644);
    fs::set_permissions(&script, perms).expect("must set permissions");

    let invocation = ProcessInvocation::new(
        "plain",
        "run",
        script.into_os_string(),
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

    let err = run(&invocation).expect_err("non executable file must fail");
    assert!(matches!(err, ProcessError::Start { .. }));

    remove_dir(&temp_dir);
}

#[test]
fn expected_negative_code_is_classified() {
    let invocation = base_invocation("exit", &["2"]).with_negative_exit_codes(vec![2]);
    let err = run(&invocation).expect_err("invocation must fail");
    assert!(matches!(
        err,
        ProcessError::ExpectedNegative { code: 2, .. }
    ));
}

#[test]
fn cancellation_code_is_classified() {
    let invocation = base_invocation("exit", &["130"]).with_cancel_exit_codes(vec![130]);
    let err = run(&invocation).expect_err("invocation must fail");
    assert!(matches!(err, ProcessError::Cancelled { code: 130, .. }));
}

#[test]
fn unconfigured_special_codes_are_nonzero_exit() {
    let negative = base_invocation("exit", &["2"]);
    let err = run(&negative).expect_err("invocation must fail");
    assert!(matches!(err, ProcessError::NonZeroExit { code: 2, .. }));

    let cancelled = base_invocation("exit", &["130"]);
    let err = run(&cancelled).expect_err("invocation must fail");
    assert!(matches!(err, ProcessError::NonZeroExit { code: 130, .. }));
}

#[test]
fn nonzero_exit_preserves_captured_stderr() {
    let invocation = base_invocation("stderr-exit", &["128", "fatal: repository not found"]);
    let err = run(&invocation).expect_err("invocation must fail");

    match err {
        ProcessError::NonZeroExit { code, output, .. } => {
            assert_eq!(code, 128);
            assert_eq!(output.stderr, b"fatal: repository not found");
        }
        other => panic!("expected nonzero exit, got {other:?}"),
    }
}

#[test]
fn signal_terminated_is_not_cancellation() {
    let invocation = base_invocation("kill-self-kill", &[]).with_cancel_exit_codes(vec![137]);
    let err = run(&invocation).expect_err("invocation must fail");

    assert!(matches!(
        err,
        ProcessError::SignalTerminated { signal: 9, .. }
    ));
}

#[test]
fn malformed_output_helper_keeps_captured_bytes() {
    let output = ProcessOutput {
        code: 0,
        stdout: b"data".to_vec(),
        stderr: b"warn".to_vec(),
    };
    let err = output.malformed("tool", "parse", "invalid payload");

    assert!(matches!(
        err,
        ProcessError::MalformedOutput {
            reason: "invalid payload",
            code: 0,
            ..
        }
    ));
    let captured = err
        .output()
        .expect("malformed output should preserve bytes");
    assert_eq!(captured.stdout, b"data");
    assert_eq!(captured.stderr, b"warn");
}

#[test]
fn io_error_can_expose_captured_output_when_available() {
    let output = std::process::Output {
        status: std::process::ExitStatus::from_raw(0),
        stdout: b"left".to_vec(),
        stderr: b"right".to_vec(),
    };

    let err = ProcessError::io_with_output(
        &base_invocation("exit", &["0"]),
        "fixed reason",
        Some(io::ErrorKind::Other),
        output,
    );

    match err {
        ProcessError::Io {
            child_code,
            child_signal,
            output,
            ..
        } => {
            assert_eq!(child_code, Some(0));
            assert_eq!(child_signal, None);
            let captured = output.expect("io error should keep captured output");
            assert_eq!(captured.stdout, b"left");
            assert_eq!(captured.stderr, b"right");
        }
        other => panic!("expected io error, got {other:?}"),
    }
}

#[test]
fn formatted_errors_do_not_leak_arguments_environment_or_output() {
    let temp_dir = unique_temp_dir("redaction");
    let secret_url = "https://user:s3cret@host/repo";
    let child_message = format!("child echoed {secret_url} with token abc123");

    let mut invocation = ProcessInvocation::new(
        "git",
        "fetch",
        fixture_fake_child().into_os_string(),
        vec![
            OsString::from("stderr-exit"),
            OsString::from("128"),
            OsString::from(child_message.as_str()),
            OsString::from(secret_url),
        ],
        WorkingDirectory::Dir(temp_dir.clone()),
        Environment::Inherit {
            set: vec![(OsString::from("GH_TOKEN"), OsString::from("abc123"))],
            unset: Vec::new(),
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );
    invocation = invocation.with_negative_exit_codes(vec![]);

    let err = run(&invocation).expect_err("invocation must fail");

    let display = err.to_string();
    let debug = format!("{err:?}");
    for formatted in [&display, &debug] {
        assert!(!formatted.contains("s3cret"));
        assert!(!formatted.contains(secret_url));
        assert!(!formatted.contains("abc123"));
        assert!(!formatted.contains("GH_TOKEN"));
        assert!(!formatted.contains(temp_dir.to_string_lossy().as_ref()));
        assert!(!formatted.contains(&child_message));
    }

    remove_dir(&temp_dir);
}

#[test]
fn start_and_io_errors_expose_only_fixed_reason_or_error_kind() {
    let start = ProcessError::start(
        &base_invocation("exit", &["0"]),
        io::ErrorKind::PermissionDenied,
    );
    let io_error = ProcessError::io(
        &base_invocation("exit", &["0"]),
        "fixed reason",
        Some(io::ErrorKind::BrokenPipe),
    );

    let start_text = start.to_string();
    let io_text = io_error.to_string();
    assert!(start_text.contains("PermissionDenied"));
    assert!(io_text.contains("fixed reason"));
    assert!(io_text.contains("BrokenPipe"));

    assert!(Error::source(&start).is_none());
    assert!(Error::source(&io_error).is_none());
}

#[test]
fn invocation_debug_includes_only_tool_and_operation() {
    let invocation = base_invocation("exit", &["0"]);
    let text = format!("{invocation:?}");
    assert!(text.contains("fake-child"));
    assert!(text.contains("unit-test"));
    assert!(!text.contains("program"));
}

#[test]
fn output_debug_uses_sizes_only() {
    let output = ProcessOutput {
        code: 0,
        stdout: vec![1, 2, 3],
        stderr: vec![4, 5],
    };
    let text = format!("{output:?}");
    assert!(text.contains("stdout_bytes"));
    assert!(text.contains("stderr_bytes"));
    assert!(!text.contains("1, 2, 3"));
}

#[test]
fn fixture_script_is_executable() {
    let metadata = fs::metadata(fixture_fake_child()).expect("fixture should exist");
    let perms = metadata.permissions().mode();
    assert_eq!(perms & 0o111, 0o111);
}

#[test]
fn missing_working_directory_does_not_depend_on_program_name() {
    let missing_dir = unique_temp_dir("missing-cwd-program").join("none");
    let invocation = ProcessInvocation::new(
        "tool",
        "run",
        OsString::from("definitely-not-present"),
        Vec::new(),
        WorkingDirectory::Dir(missing_dir),
        Environment::Inherit {
            set: Vec::new(),
            unset: Vec::new(),
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let err = run(&invocation).expect_err("invalid directory must fail first");
    assert!(matches!(err, ProcessError::InvalidWorkingDirectory { .. }));
}

#[test]
fn invalid_invocation_does_not_spawn_program() {
    let temp_dir = unique_temp_dir("invalid-no-spawn");
    let marker = temp_dir.join("spawned-marker");
    let script = temp_dir.join("would-spawn");
    make_executable(&script, "#!/bin/sh\nprintf 'spawned' > \"$1\"\n");

    let invocation = ProcessInvocation::new(
        "tool",
        "run",
        script.into_os_string(),
        vec![
            marker.clone().into_os_string(),
            OsString::from_vec(b"a\0b".to_vec()),
        ],
        WorkingDirectory::Inherit,
        Environment::Inherit {
            set: Vec::new(),
            unset: Vec::new(),
        },
        InputStream::Null,
        OutputStream::Capture,
        OutputStream::Capture,
    );

    let err = run(&invocation).expect_err("must fail validation before spawn");
    assert!(matches!(
        err,
        ProcessError::InvalidInvocation {
            reason: INVALID_ARGUMENT_NUL,
            ..
        }
    ));
    assert!(
        !marker.exists(),
        "invalid invocation must not spawn program"
    );

    remove_dir(&temp_dir);
}
