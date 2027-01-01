//! Unit tests for the dispatcher (`src/cli/mod.rs`). Covers the full table
//! of bare and `worktree`-prefixed command words, leading-flag and `--`
//! handling, color policy applied to error output, the clap parse-error
//! fallback, and that the grammar is real clap subcommands rather than
//! prefix/fuzzy string matching (an unrelated near-miss word is unknown,
//! not accepted; `-h`/`--help` wins over a trailing subcommand word and in
//! either order with `-y`) — all without launching a process (D3,
//! R-STR-02).

use super::*;

fn ctx(color: bool, stdout_is_terminal: bool) -> Context {
    Context::for_tests("wto", color, stdout_is_terminal)
}

fn args(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

fn run(words: &[&str]) -> Outcome {
    dispatch(&args(words), &ctx(false, false))
}

/// Creates a fresh temporary directory holding an empty `.bare` directory,
/// unique per `label`, so [`crate::layout::discovery::discover_base_dir`]
/// succeeds by walking up for `.bare` alone (no `git` process needed for
/// discovery itself). Table/status tests that need a real, successful
/// discovery use this instead of the always-`/` `Context::for_tests` cwd.
fn managed_base_dir_for_tests(label: &str) -> std::path::PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock should be after unix epoch")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("wto-cli-tests-{label}-{stamp}"));
    std::fs::create_dir_all(dir.join(".bare")).expect("must create .bare directory");
    dir
}

// --- Help, agent, version -------------------------------------------------

#[test]
fn help_flag_prints_help_and_exits_zero() {
    for word in ["-h", "--help"] {
        let out = run(&[word]);
        assert_eq!(out.exit_code, 0);
        assert!(out.stderr.is_empty());
        assert!(out.stdout.contains("wto v"));
        assert!(out.stdout.contains("WorkTree Organizer"));
    }
}

#[test]
fn help_ignores_further_arguments() {
    let out = run(&["--help", "extra", "args"]);
    assert_eq!(out.exit_code, 0);
}

#[test]
fn version_forms_agree_when_stdout_is_not_a_terminal() {
    let outcome = dispatch(&args(&["version"]), &ctx(false, false));
    let dash_v = dispatch(&args(&["-v"]), &ctx(false, false));
    let dash_dash_version = dispatch(&args(&["--version"]), &ctx(false, false));
    for out in [&outcome, &dash_v, &dash_dash_version] {
        assert_eq!(out.exit_code, 0);
        assert!(out.stderr.is_empty());
        assert_eq!(out.stdout, format!("{}\n", text::VERSION));
    }
}

#[test]
fn version_ignores_further_arguments() {
    let out = run(&["version", "extra"]);
    assert_eq!(out.exit_code, 0);
    assert_eq!(out.stdout, format!("{}\n", text::VERSION));
}

#[test]
fn version_on_a_terminal_prints_the_banner_and_dependency_list() {
    let out = dispatch(&args(&["version"]), &ctx(false, true));
    assert_eq!(out.exit_code, 0);
    assert!(out.stderr.is_empty());
    assert!(out.stdout.contains("██╗    ██╗████████╗ ██████╗"));
    assert!(out.stdout.contains(&format!("wto v{}", text::VERSION)));
    assert!(out.stdout.contains("git"));
    assert!(out.stdout.contains("gh"));
    assert!(out.stdout.contains("fzf"));
    assert!(out.stdout.contains("tmux"));
}

#[test]
fn agent_prints_guide_and_exits_zero() {
    let out = run(&["agent"]);
    assert_eq!(out.exit_code, 0);
    assert!(out.stderr.is_empty());
    assert!(
        out.stdout
            .contains("new --yes <branch> [--from <origin-branch>]")
    );
}

#[test]
fn agent_with_arguments_fails() {
    let out = run(&["agent", "x"]);
    assert_eq!(out.exit_code, 1);
    assert!(out.stdout.is_empty());
    assert!(
        out.stderr
            .contains("error agent does not accept arguments.")
    );
}

// --- worktree namespace: version and agent equal the bare command ---------

#[test]
fn worktree_version_equals_version() {
    let bare = dispatch(&args(&["version"]), &ctx(false, false));
    let namespaced = dispatch(&args(&["worktree", "version"]), &ctx(false, false));
    assert_eq!(bare.stdout, namespaced.stdout);
    assert_eq!(bare.stderr, namespaced.stderr);
    assert_eq!(bare.exit_code, namespaced.exit_code);
}

#[test]
fn worktree_agent_equals_agent() {
    let bare = run(&["agent"]);
    let namespaced = run(&["worktree", "agent"]);
    assert_eq!(bare.stdout, namespaced.stdout);
    assert_eq!(bare.stderr, namespaced.stderr);
    assert_eq!(bare.exit_code, namespaced.exit_code);
}

#[test]
fn worktree_agent_with_arguments_fails_like_agent() {
    let bare = run(&["agent", "x"]);
    let namespaced = run(&["worktree", "agent", "x"]);
    assert_eq!(bare.stderr, namespaced.stderr);
    assert_eq!(bare.exit_code, namespaced.exit_code);
}

// --- Unknown command / unknown worktree subcommand (R-GRM-08) -------------

#[test]
fn unknown_command_reports_the_word_and_the_compact_hint() {
    let out = run(&["asdasd"]);
    assert_eq!(out.exit_code, 1);
    assert!(out.stdout.is_empty());
    assert!(out.stderr.contains("error Unknown command: asdasd"));
    assert!(out.stderr.contains("Run 'wto --help' for full usage."));
    assert!(!out.stderr.contains("Structure:"));
}

#[test]
fn unknown_worktree_command_reports_the_word_and_the_compact_hint() {
    let out = run(&["worktree", "nope"]);
    assert_eq!(out.exit_code, 1);
    assert!(out.stderr.contains("error Unknown worktree command: nope"));
    assert!(
        out.stderr
            .contains("Worktree: wto worktree <status|init|new|create|tmux|version|close|agent>")
    );
    assert!(!out.stderr.contains("Structure:"));
}

// --- init usage error (R-GRM-07) ------------------------------------------

#[test]
fn init_with_two_arguments_fails_with_usage_error() {
    for words in [
        ["init", "a", "b"].as_slice(),
        ["worktree", "init", "a", "b"].as_slice(),
    ] {
        let out = run(words);
        assert_eq!(out.exit_code, 1);
        assert!(out.stderr.contains("error Usage: wto init [directory]"));
    }
}

#[test]
fn init_with_zero_or_one_argument_runs_the_mutate_init_implementation() {
    // `Context::for_tests` injects guaranteed-absent `git`/`mkdir` program
    // names (never a real `git`), so both forms reach the same
    // missing-dependency failure; `src/mutate/init/tests.rs` covers the
    // full success/failure behavior directly against the tracked
    // fake-child fixture.
    for words in [["init"].as_slice(), ["init", "dir"].as_slice()] {
        let out = run(words);
        assert_eq!(out.exit_code, 1);
        assert!(
            out.stderr.contains(
                "error Missing dependency: git. Run 'wto version' to check dependencies."
            ),
            "stderr: {}",
            out.stderr
        );
        assert!(!out.stderr.contains("Not implemented yet: init"));
    }
}

fn fixture_fake_child_program() -> OsString {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test/fixtures/fake-child")
        .into_os_string()
}

#[test]
fn dispatcher_threads_context_git_and_mkdir_to_the_correct_init_parameter() {
    // Guards against a parameter swap at `init_outcome`'s call into
    // `mutate::init::run`: `ctx.programs.git` must reach the
    // `git_program` position (checked first, by the upfront `git`
    // dependency probe) and `ctx.programs.mkdir` the `mkdir_program`
    // position (used only once a missing target directory needs
    // creating). A real `git` plus a guaranteed-absent `mkdir`, on a
    // target that does not exist, reaches the mkdir-specific failure
    // only when the two are not swapped; swapped, the upfront `git`
    // check would see the absent program instead and fail with the
    // unrelated `Missing dependency: git` message, which this test
    // would then catch.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock should be after unix epoch")
        .as_nanos();
    let target = std::env::temp_dir()
        .join(format!("wto-cli-dispatch-wiring-{stamp}"))
        .join("missing-child");

    let mut test_ctx = ctx(false, false);
    test_ctx.programs = crate::status::Programs {
        git: fixture_fake_child_program(),
        gh: OsString::from("wto-test-unused-gh-does-not-exist"),
        tmux: OsString::from("wto-test-unused-tmux-does-not-exist"),
        mkdir: OsString::from("wto-test-missing-mkdir-dispatch-wiring-does-not-exist"),
        extra_env: Vec::new(),
    };

    let out = dispatch(
        &args(&["init", target.to_str().expect("utf-8 temp path")]),
        &test_ctx,
    );

    assert_eq!(out.exit_code, 1);
    assert!(
        !out.stderr.contains("Missing dependency: git"),
        "a parameter swap would reach the upfront git check instead: {}",
        out.stderr
    );
    assert_eq!(
        out.stderr,
        format!(
            "error Failed to create target directory '{}': mkdir create-target-directory: missing executable.\n",
            target.display()
        )
    );
    assert!(!target.exists());
}

#[test]
fn dispatcher_threads_context_extra_env_to_every_mutate_init_invocation() {
    // The target already exists, so only the three `git` steps run (no
    // `mkdir` step); the fake-child fixture only enters its
    // argv-recording mode when `FAKE_CHILD_MODE=record` is present in its
    // own environment, so a successful run with a populated calls file
    // proves `ctx.programs.extra_env` reached every invocation
    // `mutate::init::run` issued, alongside `ctx.programs.git`.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock should be after unix epoch")
        .as_nanos();
    let target = std::env::temp_dir().join(format!("wto-cli-dispatch-existing-{stamp}"));
    std::fs::create_dir_all(&target).expect("must create target directory");
    let calls_file = target.join("calls");

    let mut test_ctx = ctx(false, false);
    test_ctx.programs = crate::status::Programs {
        git: fixture_fake_child_program(),
        gh: OsString::from("wto-test-unused-gh-does-not-exist"),
        tmux: OsString::from("wto-test-unused-tmux-does-not-exist"),
        mkdir: fixture_fake_child_program(),
        extra_env: vec![
            (OsString::from("FAKE_CHILD_MODE"), OsString::from("record")),
            (
                OsString::from("FAKE_CHILD_CALLS_FILE"),
                calls_file.clone().into_os_string(),
            ),
        ],
    };

    let out = dispatch(
        &args(&["init", target.to_str().expect("utf-8 temp path")]),
        &test_ctx,
    );

    assert_eq!(out.exit_code, 0, "stderr: {}", out.stderr);
    let calls_text = std::fs::read_to_string(&calls_file).expect("calls file must be written");
    assert!(
        calls_text.contains("arg=--bare") && calls_text.contains("arg=--initial-branch=main"),
        "ctx.programs.git and ctx.programs.extra_env must both reach the git steps: {calls_text}"
    );

    std::fs::remove_dir_all(&target).ok();
}

// --- Deferred commands (temporary outcome of this slice) -------------------

#[test]
fn close_is_still_deferred() {
    let out = run(&["close", "-y", "feat/x"]);
    assert_eq!(out.exit_code, 1);
    assert!(out.stdout.is_empty());
    assert!(out.stderr.contains("error Not implemented yet: close"));
}

#[test]
fn new_is_no_longer_deferred_and_runs_its_mutating_entrypoint() {
    // `Context::for_tests` injects a guaranteed-absent `git`, so `new`
    // reaches its own missing-dependency path. Like `clone`, `new` writes
    // command-owned stderr through its prompter, so the returned `Outcome`
    // keeps stderr empty. A deferred command would instead return a non-empty
    // `Not implemented yet` message in `Outcome.stderr`.
    for words in [
        ["new", "-y", "feat/x", "--no-tmux"].as_slice(),
        ["worktree", "new", "-y", "feat/x", "--no-tmux"].as_slice(),
    ] {
        let out = run(words);
        assert_eq!(out.exit_code, 1, "words {words:?}");
        assert!(out.stdout.is_empty(), "words {words:?}");
        assert!(out.stderr.is_empty(), "words {words:?}: {:?}", out.stderr);
    }
}

#[test]
fn create_is_no_longer_deferred_and_runs_its_mutating_entrypoint() {
    // `Context::for_tests` injects guaranteed-absent `git` and `gh`, so
    // `create` reaches its own missing-dependency path. Like `clone` and
    // `new`, `create` writes command-owned stderr through its prompter, so
    // the returned `Outcome` keeps stderr empty.
    for words in [
        ["create", "-y", "feat/x", "--no-tmux"].as_slice(),
        ["worktree", "create", "-y", "feat/x", "--no-tmux"].as_slice(),
    ] {
        let out = run(words);
        assert_eq!(out.exit_code, 1, "words {words:?}");
        assert!(out.stdout.is_empty(), "words {words:?}");
        assert!(out.stderr.is_empty(), "words {words:?}: {:?}", out.stderr);
    }
}

#[test]
fn status_table_renders_on_both_terminal_and_non_terminal_stdout() {
    // `--format table` always renders (R-JSN-06), regardless of whether
    // stdout is a terminal; it no longer defers. An empty managed base
    // directory (no real `git`) is enough: discovery only needs `.bare` to
    // exist on disk, and worktree enumeration tolerates a missing `git`
    // (R-DEL-08), rendering a header-only table.
    let base_dir = managed_base_dir_for_tests("table-render");
    for stdout_is_terminal in [false, true] {
        let mut test_ctx = ctx(false, stdout_is_terminal);
        test_ctx.cwd = base_dir.clone();
        let out = dispatch(&args(&["status", "--format", "table"]), &test_ctx);
        assert_eq!(out.exit_code, 0, "stdout_is_terminal={stdout_is_terminal}");
        assert!(
            out.stderr.is_empty(),
            "stdout_is_terminal={stdout_is_terminal}"
        );
        assert!(
            out.stdout.contains("│ here │ worktree"),
            "stdout_is_terminal={stdout_is_terminal}: {:?}",
            out.stdout
        );
    }
    std::fs::remove_dir_all(&base_dir).ok();
}

#[test]
fn bare_default_status_renders_the_table_on_a_terminal_and_json_otherwise() {
    let base_dir = managed_base_dir_for_tests("bare-default");
    let mut terminal_ctx = ctx(false, true);
    terminal_ctx.cwd = base_dir.clone();
    let terminal_out = dispatch(&args(&[]), &terminal_ctx);
    assert_eq!(terminal_out.exit_code, 0);
    assert!(terminal_out.stdout.contains("│ here │ worktree"));

    let mut piped_ctx = ctx(false, false);
    piped_ctx.cwd = base_dir.clone();
    let piped_out = dispatch(&args(&[]), &piped_ctx);
    assert_eq!(piped_out.exit_code, 0);
    assert!(piped_out.stdout.starts_with("{\"baseDir\":"));

    std::fs::remove_dir_all(&base_dir).ok();
}

#[test]
fn status_table_discovery_failure_reports_the_documented_message_with_no_table() {
    // Outside any managed repository (the `ctx()` fixture's cwd is `/`),
    // explicit `--format table` and the terminal default both fail with
    // the discovery message, not a rendered table.
    for words in [
        ["status", "--format", "table"].as_slice(),
        ["worktree", "status", "--format", "table"].as_slice(),
    ] {
        let out = run(words);
        assert_eq!(out.exit_code, 1, "words {words:?}");
        assert!(out.stdout.is_empty(), "words {words:?}");
        assert!(
            out.stderr
                .contains("Run this inside a managed worktree or a directory containing .bare."),
            "words {words:?}: {:?}",
            out.stderr
        );
    }

    let on_terminal = dispatch(&args(&["status"]), &ctx(false, true));
    assert_eq!(on_terminal.exit_code, 1);
    assert!(on_terminal.stdout.is_empty());
    assert!(
        on_terminal
            .stderr
            .contains("Run this inside a managed worktree or a directory containing .bare.")
    );
}

#[test]
fn worktree_close_is_still_deferred_and_reports_the_bare_command_name() {
    let out = run(&["worktree", "close", "-y", "feat/x"]);
    assert_eq!(out.exit_code, 1);
    assert!(out.stderr.contains("error Not implemented yet: close"));
}

#[test]
fn tmux_is_not_deferred_in_either_namespace() {
    for words in [["tmux"].as_slice(), ["worktree", "tmux"].as_slice()] {
        let out = run(words);
        assert_eq!(out.exit_code, 1, "words {words:?}");
        assert!(
            out.stderr
                .contains("Run this inside a managed worktree or a directory containing .bare."),
            "words {words:?}: {:?}",
            out.stderr
        );
        assert!(
            !out.stderr.contains("Not implemented yet: tmux"),
            "words {words:?}: {:?}",
            out.stderr
        );
    }
}

#[test]
fn default_command_is_json_status_when_not_outside_a_managed_repository_fails_with_discovery_message()
 {
    // The default form is no longer unconditionally deferred: it now runs
    // the real discovery + JSON pipeline (R-LAY-01), which fails with the
    // documented message outside any managed repository (the `ctx()` test
    // fixture's cwd is `/`, never a managed repository).
    for words in [
        [].as_slice(),
        ["--format", "json"].as_slice(),
        ["worktree"].as_slice(),
        ["worktree", "--format", "json"].as_slice(),
    ] {
        let out = run(words);
        assert_eq!(out.exit_code, 1, "words {words:?}");
        assert!(
            out.stderr
                .contains("Run this inside a managed worktree or a directory containing .bare."),
            "words {words:?}: {:?}",
            out.stderr
        );
    }
}

// --- Leading automation flags and `--` (R-GRM-02, scoped to this slice) ---

#[test]
fn leading_flags_and_terminator_have_no_effect_on_an_implemented_command() {
    let plain = dispatch(&args(&["version"]), &ctx(false, false));
    let flagged = dispatch(&args(&["-y", "-f", "--", "version"]), &ctx(false, false));
    assert_eq!(plain.stdout, flagged.stdout);
    assert_eq!(plain.exit_code, flagged.exit_code);
}

#[test]
fn terminator_ends_flag_parsing_so_the_next_token_is_the_command_word() {
    let out = run(&["--", "-y"]);
    assert_eq!(out.exit_code, 1);
    assert!(out.stderr.contains("error Unknown command: -y"));
}

// --- Non-UTF-8 arguments never panic (task 1.3) ---------------------------

#[cfg(unix)]
#[test]
fn non_utf8_command_word_does_not_panic_and_exits_one() {
    use std::os::unix::ffi::OsStrExt;
    let bad = std::ffi::OsStr::from_bytes(&[0x66, 0x6f, 0xff, 0x6f]).to_os_string();
    let out = dispatch(&[bad], &ctx(false, false));
    assert_eq!(out.exit_code, 1);
}

// --- Empty command word is the default (already covered above), explicit test

#[test]
fn empty_argument_list_is_the_default_command() {
    let out = dispatch(&[], &ctx(false, false));
    assert_eq!(out.exit_code, 1);
    assert!(
        out.stderr
            .contains("Run this inside a managed worktree or a directory containing .bare.")
    );
}

// --- Color policy applied to error output (R-TTY-03) ----------------------

#[test]
fn color_enabled_adds_ansi_escapes_to_error_output() {
    let out = dispatch(&args(&["asdasd"]), &ctx(true, false));
    assert!(out.stderr.contains('\u{1b}'));
}

#[test]
fn color_disabled_has_no_ansi_escapes_anywhere() {
    let out = dispatch(&args(&["asdasd"]), &ctx(false, false));
    assert!(!out.stderr.contains('\u{1b}'));
    let help = dispatch(&args(&["--help"]), &ctx(false, false));
    assert!(!help.stdout.contains('\u{1b}'));
}

// --- clap parse error fallback (task 1.2) ---------------------------------

#[test]
fn a_clap_parse_error_uses_the_contract_wording_not_claps_own_text() {
    // `--yes` takes no value; clap rejects `--yes=true` with its own usage
    // text and would normally exit 2. The dispatcher must intercept this.
    let out = run(&["--yes=true"]);
    assert_eq!(out.exit_code, 1);
    assert!(out.stderr.contains("error Invalid arguments."));
    assert!(!out.stderr.contains("Usage: wto [OPTIONS]"));
    assert!(!out.stderr.to_lowercase().contains("unexpected value"));
}

// --- Every bare and worktree command word compiles to a non-panicking path

#[test]
fn every_known_command_word_dispatches_without_panicking() {
    let words = [
        "status", "init", "clone", "new", "create", "tmux", "version", "close", "agent", "worktree",
    ];
    for word in words {
        let _ = run(&[word]);
        let _ = run(&["worktree", word]);
    }
}

// --- Real grammar, not string prefix/fuzzy matching (the fix this change makes) ---

#[test]
fn a_word_that_only_shares_a_prefix_with_a_command_is_unknown_not_fuzzy_matched() {
    // Clap's "did you mean" suggestion machinery must never substitute for
    // this contract's own "Unknown command" wording, and a near-miss word
    // must never be accepted as the command it resembles.
    let out = run(&["initfoo"]);
    assert_eq!(out.exit_code, 1);
    assert!(out.stderr.contains("error Unknown command: initfoo"));
    assert!(!out.stderr.contains("error Not implemented yet: init"));
}

#[test]
fn a_worktree_word_that_only_shares_a_prefix_with_a_subcommand_is_unknown() {
    let out = run(&["worktree", "versionx"]);
    assert_eq!(out.exit_code, 1);
    assert!(
        out.stderr
            .contains("error Unknown worktree command: versionx")
    );
}

#[test]
fn help_flag_takes_priority_over_a_recognized_subcommand_that_follows_it() {
    // The grammar declares `-h`/`--help` as flags, not a hand-matched first
    // word, so they must win regardless of a real subcommand following.
    let out = run(&["--help", "status"]);
    assert_eq!(out.exit_code, 0);
    assert!(out.stdout.contains("WorkTree Organizer"));
}

#[test]
fn help_and_automation_flags_are_accepted_in_either_order() {
    for words in [["-y", "-h"].as_slice(), ["-h", "-y"].as_slice()] {
        let out = run(words);
        assert_eq!(out.exit_code, 0, "words {words:?}");
        assert!(out.stdout.contains("WorkTree Organizer"));
    }
}

#[test]
fn format_flag_with_no_value_is_a_missing_value_error_inside_the_worktree_namespace() {
    let out = run(&["worktree", "--format"]);
    assert_eq!(out.exit_code, 1);
    assert!(out.stderr.contains("error Missing value for --format."));
}

#[test]
fn the_deferred_close_subcommand_ignores_an_unrecognized_flag_after_it() {
    // The remaining deferred leaf command (`close`) still accepts
    // arbitrary trailing arguments, including unknown flags, because the
    // catch-all argument (not clap's own flag validation) absorbs them.
    let out = run(&["close", "--bogus-flag"]);
    assert_eq!(out.exit_code, 1);
    assert!(out.stderr.contains("error Not implemented yet: close"));
}

#[test]
fn status_reports_an_unknown_option_for_an_unrecognized_flag() {
    // Unlike a deferred leaf command, `status` now validates its own
    // grammar (R-GRM-03) instead of ignoring an unrecognized flag.
    let out = run(&["status", "--bogus-flag"]);
    assert_eq!(out.exit_code, 1);
    assert!(
        out.stderr
            .contains("error Unknown status option: --bogus-flag")
    );
}

#[cfg(unix)]
#[test]
fn non_utf8_worktree_subcommand_word_does_not_panic_and_exits_one() {
    use std::os::unix::ffi::OsStrExt;
    let bad = std::ffi::OsStr::from_bytes(&[0x66, 0x6f, 0xff, 0x6f]).to_os_string();
    let out = dispatch(&[OsString::from("worktree"), bad], &ctx(false, false));
    assert_eq!(out.exit_code, 1);
}

// --- Leaf subcommands never fall through to clap's own help/version (R-GRM-07, R-TTY-02) ---

#[test]
fn agent_help_flags_are_extra_arguments_not_claps_own_help() {
    // Without `leaf_subcommand` disabling clap's auto `-h`/`--help`, these
    // would print clap-generated help text and exit 0 instead of this
    // contract's "agent does not accept arguments" error.
    for words in [
        ["agent", "--help"].as_slice(),
        ["agent", "-h"].as_slice(),
        ["worktree", "agent", "--help"].as_slice(),
    ] {
        let out = run(words);
        assert_eq!(out.exit_code, 1, "words {words:?}");
        assert!(out.stdout.is_empty(), "words {words:?}: {:?}", out.stdout);
        assert!(
            out.stderr
                .contains("error agent does not accept arguments."),
            "words {words:?}: {:?}",
            out.stderr
        );
        assert!(!out.stderr.contains("Usage:"), "words {words:?}");
        assert!(!out.stderr.contains("Print help"), "words {words:?}");
    }
}

#[test]
fn version_help_and_version_flags_are_ignored_extra_arguments_not_claps_own_handling() {
    // Without `leaf_subcommand` disabling clap's auto `-h`/`--help` and
    // `-V`/`--version`, these would be intercepted by clap itself (its own
    // help/version text, and a non-zero exit distinct from this slice's
    // exit 1) instead of being ignored like any other trailing argument.
    for words in [
        ["version", "--help"].as_slice(),
        ["version", "-h"].as_slice(),
        ["version", "--version"].as_slice(),
        ["version", "-V"].as_slice(),
        ["worktree", "version", "--version"].as_slice(),
    ] {
        let out = run(words);
        assert_eq!(out.exit_code, 0, "words {words:?}");
        assert!(out.stderr.is_empty(), "words {words:?}: {:?}", out.stderr);
        assert_eq!(
            out.stdout,
            format!("{}\n", text::VERSION),
            "words {words:?}"
        );
    }
}

#[test]
fn leaf_subcommands_never_exit_two() {
    // clap's own usage errors and its auto `-V` exit 0, but if either auto
    // flag were ever re-enabled on a leaf subcommand, clap's default exit
    // code for a usage error is 2 (D3 forbids this binary from using exit
    // 2 at all).
    for words in [
        ["agent", "--help"].as_slice(),
        ["agent", "-h"].as_slice(),
        ["version", "--version"].as_slice(),
        ["version", "-V"].as_slice(),
        ["status", "--help"].as_slice(),
        ["init", "--help"].as_slice(),
    ] {
        let out = run(words);
        assert_ne!(out.exit_code, 2, "words {words:?}");
    }
}
