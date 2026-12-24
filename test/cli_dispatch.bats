#!/usr/bin/env bats
# Parity cases for the rust-cli-dispatch slice (issue #13, change
# rust-cli-help-agent-version). Every test here passes against the shell
# `wto` (the default binary) and against the Rust binary selected through
# WTO_TEST_BIN, so it stays in the default `bats test` suite.

setup() {
	load test_helper.sh
	harness_setup
}

@test "T-GRM-01b worktree version and worktree agent equal their bare commands" {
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

@test "T-STR-03b error lines added by this slice start with error under WTO_COLOR=never" {
	run env WTO_COLOR=never "$WTO" init a b
	[[ "$output" == "error "* ]]

	run env WTO_COLOR=never "$WTO" agent x
	[[ "$output" == "error "* ]]
}
