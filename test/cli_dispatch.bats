#!/usr/bin/env bats
# Parity cases for the rust-cli-dispatch slice (issue #13, change
# rust-cli-help-agent-version). Every test here passes against the shell
# `wto` (the default binary) and against the Rust binary selected through
# WTO_TEST_BIN, so it stays in the default `bats test` suite.

setup() {
	load test_helper.sh
	load characterization_helper.sh
	characterization_setup
}

@test "T-GRM-01b worktree status, init, version, and agent equal their bare commands" {
	run env WTO_COLOR=never "$WTO" version
	bare_version_status=$status
	bare_version_output=$output

	run env WTO_COLOR=never "$WTO" worktree version
	[ "$status" -eq "$bare_version_status" ]
	[ "$output" = "$bare_version_output" ]

	run env WTO_COLOR=never "$WTO" agent
	bare_agent_status=$status
	bare_agent_output=$output

	run env WTO_COLOR=never "$WTO" worktree agent
	[ "$status" -eq "$bare_agent_status" ]
	[ "$output" = "$bare_agent_output" ]

	characterization_make_managed
	cd "$FX_BASE"

	run env WTO_COLOR=never "$WTO" status --format json
	bare_status_status=$status
	bare_status_output=$output

	run env WTO_COLOR=never "$WTO" worktree status --format json
	[ "$status" -eq "$bare_status_status" ]
	[ "$output" = "$bare_status_output" ]

	run env WTO_COLOR=never "$WTO" init a b
	bare_init_status=$status
	bare_init_output=$output

	run env WTO_COLOR=never "$WTO" worktree init a b
	[ "$status" -eq "$bare_init_status" ]
	[ "$output" = "$bare_init_output" ]
}

@test "T-GRM-01d bare worktree and worktree --format json behave as status" {
	characterization_make_managed
	cd "$FX_BASE"

	run env WTO_COLOR=never "$WTO" status --format json
	bare_status_status=$status
	bare_status_output=$output

	run env WTO_COLOR=never "$WTO" worktree
	[ "$status" -eq "$bare_status_status" ]
	[ "$output" = "$bare_status_output" ]

	run env WTO_COLOR=never "$WTO" worktree --format json
	[ "$status" -eq "$bare_status_status" ]
	[ "$output" = "$bare_status_output" ]
}

@test "T-GRM-02a -y status is accepted and status -y fails with Unknown status option: -y" {
	characterization_make_managed
	cd "$FX_BASE"

	run env WTO_COLOR=never "$WTO" status --format json
	plain_status=$status
	plain_output=$output

	run env WTO_COLOR=never "$WTO" -y status --format json
	[ "$status" -eq "$plain_status" ]
	[ "$output" = "$plain_output" ]

	run env WTO_COLOR=never "$WTO" status -y
	[ "$status" -eq 1 ]
	[[ "$output" == *"error Unknown status option: -y"* ]]
}

@test "T-STR-02d read-only and grammar failures exit 1, never 2" {
	run env WTO_COLOR=never "$WTO" status --format bogus
	[ "$status" -eq 1 ]

	run env WTO_COLOR=never "$WTO" status --format
	[ "$status" -eq 1 ]

	run env WTO_COLOR=never "$WTO" status -y
	[ "$status" -eq 1 ]

	run env WTO_COLOR=never "$WTO" asdasd
	[ "$status" -eq 1 ]

	run env WTO_COLOR=never "$WTO" worktree nope
	[ "$status" -eq 1 ]

	run env WTO_COLOR=never "$WTO" init a b
	[ "$status" -eq 1 ]

	run env WTO_COLOR=never "$WTO" agent x
	[ "$status" -eq 1 ]

	mkdir -p "$BATS_TEST_TMPDIR/unmanaged"
	cd "$BATS_TEST_TMPDIR/unmanaged"
	run env WTO_COLOR=never "$WTO" status --format json
	[ "$status" -eq 1 ]
}

@test "T-GRM-07e init a b and agent x fail with the contract usage errors" {
	run env WTO_COLOR=never "$WTO" init a b
	[ "$status" -eq 1 ]
	[[ "$output" == *"error Usage: wto init [directory]"* ]]

	run env WTO_COLOR=never "$WTO" worktree init a b
	[ "$status" -eq 1 ]
	[[ "$output" == *"error Usage: wto init [directory]"* ]]

	run env WTO_COLOR=never "$WTO" agent x
	[ "$status" -eq 1 ]
	[[ "$output" == *"error agent does not accept arguments."* ]]
}

@test "T-GRM-09c agent guide documents every command line and exits 0" {
	run env WTO_COLOR=never "$WTO" agent

	[ "$status" -eq 0 ]
	[[ "$output" == *"wto status --format json"* ]]
	[[ "$output" == *"wto init <directory>"* ]]
	[[ "$output" == *"wto clone --yes <git-url> <directory>"* ]]
	[[ "$output" == *"wto new --yes <branch> [--from <origin-branch>]"* ]]
	[[ "$output" == *"wto create --yes <branch|#PR|main> --tmux"* ]]
	[[ "$output" == *"wto close --yes <branch|#PR|main>"* ]]
	[[ "$output" == *"wto -y create feature/login"* ]]
}

@test "T-TTY-03a WTO_COLOR=always emits ANSI escapes on piped output" {
	run env WTO_COLOR=always "$WTO" asdasd

	[ "$status" -eq 1 ]
	[[ "$output" == *$'\033['* ]]
}

@test "T-TTY-03b WTO_COLOR=never, NO_COLOR, and TERM=dumb emit no ANSI escapes" {
	run env WTO_COLOR=never "$WTO" asdasd
	[ "$status" -eq 1 ]
	[[ "$output" != *$'\033['* ]]

	run env NO_COLOR=1 TERM=xterm "$WTO" asdasd
	[ "$status" -eq 1 ]
	[[ "$output" != *$'\033['* ]]

	run env TERM=dumb "$WTO" asdasd
	[ "$status" -eq 1 ]
	[[ "$output" != *$'\033['* ]]
}

@test "T-TTY-03c default auto color with TERM=xterm emits ANSI escapes on piped stderr" {
	run env -u WTO_COLOR -u NO_COLOR TERM=xterm "$WTO" asdasd

	[ "$status" -eq 1 ]
	[[ "$output" == *$'\033['* ]]
}

@test "T-STR-03b read-only status and usage error lines start with error under WTO_COLOR=never" {
	run env WTO_COLOR=never "$WTO" init a b
	[[ "$output" == "error "* ]]

	run env WTO_COLOR=never "$WTO" agent x
	[[ "$output" == "error "* ]]

	run env WTO_COLOR=never "$WTO" status --format bogus
	[[ "$output" == "error "* ]]

	run env WTO_COLOR=never "$WTO" status -y
	[[ "$output" == "error "* ]]

	mkdir -p "$BATS_TEST_TMPDIR/unmanaged"
	cd "$BATS_TEST_TMPDIR/unmanaged"
	run env WTO_COLOR=never "$WTO" status --format json
	[[ "$output" == "error "* ]]
}
