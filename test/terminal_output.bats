#!/usr/bin/env bats
# PTY Bats coverage for the rust-cli-terminal-status-version change (issue
# #13): the status table under a pseudo-terminal (T-TTY-01b/c) and the
# terminal `version` banner and dependency list (T-TTY-02c). Every test here
# passes against the shell `wto` (the default binary) and the Rust binary
# selected through WTO_TEST_BIN, so it stays in the default `bats test`
# suite. The pseudo-terminal (allocated by `harness_run_under_pty`, built on
# `script`) only makes the binary under test observe isatty(stdout) == true;
# no test sends a keystroke, resizes the terminal, or reads the allocated
# terminal's input side (NG-06).

setup() {
	load test_helper.sh
	load characterization_helper.sh
	characterization_setup
}

@test "T-TTY-01b under a pseudo-terminal, bare status and bare wto print the banner and box-drawing table" {
	characterization_make_managed
	managed_path=$(cd "$FX_BASE" && pwd -P)
	cd "$FX_BASE"

	run harness_run_under_pty env WTO_COLOR=never "$WTO" status
	[ "$status" -eq 0 ]
	[[ "$output" == *"██╗    ██╗████████╗ ██████╗"* ]]
	[[ "$output" == *"status $managed_path"* ]]
	[[ "$output" == *"│ here │ worktree"* ]]
	[[ "$output" == *"managed-main"* ]]

	run harness_run_under_pty env WTO_COLOR=never "$WTO"
	[ "$status" -eq 0 ]
	[[ "$output" == *"│ here │ worktree"* ]]
	[[ "$output" == *"managed-main"* ]]
}

@test "T-TTY-01c explicit --format overrides the terminal/pipe default in both directions" {
	characterization_make_managed
	cd "$FX_BASE"

	run harness_run_under_pty env WTO_COLOR=never "$WTO" status --format json
	[ "$status" -eq 0 ]
	[[ "$output" == \{\"baseDir\":* ]]
	[[ "$output" == *"\"worktrees\":["* ]]

	run env WTO_COLOR=never "$WTO" status --format table
	[ "$status" -eq 0 ]
	[[ "$output" == *"│ here │ worktree"* ]]
	[[ "$output" != \{\"baseDir\":* ]]
}

@test "T-TTY-02c under a pseudo-terminal, version prints the banner and dependency lines for git, gh, and fzf, with tmux optional" {
	# The normal characterization PATH (harness shims for git/gh/fzf/tmux,
	# which `script` itself also needs to resolve on PATH): the shell's
	# dependency_line prints a resolved version/path when a tool is present
	# rather than the literal "required"/"optional" word (that wording is
	# the absent-tool fallback, already covered by the Rust-only unit tests
	# in `src/cli/text/tests.rs`), so this shared test only asserts that
	# each tool name appears in the dependency list, not that specific word.
	run harness_run_under_pty env WTO_COLOR=never "$WTO" version
	[ "$status" -eq 0 ]
	[[ "$output" == *"██╗    ██╗████████╗ ██████╗"* ]]
	[[ "$output" == *"wto v$VERSION"* ]]
	[[ "$output" == *"dependencies"* ]]
	[[ "$output" == *"git"* ]]
	[[ "$output" == *"gh"* ]]
	[[ "$output" == *"fzf"* ]]
	[[ "$output" == *"tmux"* ]]
}
