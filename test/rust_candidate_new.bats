#!/usr/bin/env bats
# Rust-candidate-only coverage for issue #14 `new` apply behavior. The shell
# oracle keeps D2 shell-baseline session behavior (T-DEL-07a), while the Rust
# candidate implements owner-approved D2/D2a semantics for `new`; these tests
# therefore skip outright when the binary under test is the repository shell
# `wto`.

bats_require_minimum_version 1.5.0

setup() {
	load test_helper.sh
	load characterization_helper.sh
	characterization_setup

	[ "$WTO" != "$(harness_repo_root)/wto" ] || skip "Rust-candidate-only new coverage"
}

@test "T-GRM-04g omitted new branch prompts on stderr and reads stdin on the Rust candidate" {
	characterization_make_managed
	cd "$FX_BASE"

	run --separate-stderr "$WTO" new --no-tmux <<<'feature/prompted'

	[ "$status" -eq 0 ]
	[[ "$stderr" == *"New branch:"* ]]
	[ "$(git -C "$FX_BASE/feature/prompted" branch --show-current)" = feature/prompted ]
	git --git-dir="$FX_ORIGIN" show-ref --verify --quiet refs/heads/feature/prompted
}

@test "T-DEL-07b (new portion) -y and leading -y new create no tmux session without explicit session flags" {
	characterization_make_managed
	cd "$FX_BASE"

	run "$WTO" new -y feature/no-session </dev/null
	[ "$status" -eq 0 ]
	[ ! -e "$WTO_STUB_DIR/tmux.calls" ]

	run "$WTO" -y new feature/no-session-leading </dev/null
	[ "$status" -eq 0 ]
	[ ! -e "$WTO_STUB_DIR/tmux.calls" ]
}

@test "T-DEL-07c (new portion) explicit --tmux stays detached and --no-tmux performs no session action" {
	characterization_make_managed
	cd "$FX_BASE"

	run "$WTO" new -y feature/detached --tmux </dev/null
	[ "$status" -eq 0 ]
	subcommands=$(characterization_tmux_subcommands | tr '\n' ' ')
	[[ "$subcommands" == *"new-session "* ]]
	[[ "$subcommands" != *"attach-session"* ]]
	[[ "$subcommands" != *"switch-client"* ]]

	rm -f "$WTO_STUB_DIR/tmux.calls"
	run "$WTO" new -y feature/no-tmux --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ ! -e "$WTO_STUB_DIR/tmux.calls" ]
}

@test "T-DEL-07d (new portion, PTY) prompt default-no keeps no session; y attaches or switches depending on TMUX" {
	harness_find_script >/dev/null || skip "PTY helper requires script (or WTO_PTY_SCRIPT)"

	characterization_make_managed
	cd "$FX_BASE"

	# No session flag and no -y, with EOF under PTY: prompt default is no.
	run harness_run_under_pty env WTO_COLOR=never "$WTO" new feature/pty-default
	[ "$status" -eq 0 ]
	[[ "$output" == *"Create tmux session for this worktree? [y/N]"* ]]
	[ ! -e "$WTO_STUB_DIR/tmux.calls" ]

	# Piped y under PTY: create/reuse then attach.
	characterization_reset_fixture
	characterization_make_managed
	cd "$FX_BASE"
	# shellcheck disable=SC2016 # $1 is expanded by the inner sh -c shell.
	run harness_run_under_pty sh -c 'printf "y\n" | env WTO_COLOR=never "$1" new feature/pty-attach' sh "$WTO"
	[ "$status" -eq 0 ]
	subcommands=$(characterization_tmux_subcommands | tr '\n' ' ')
	[[ "$subcommands" == *"attach-session "* ]]
	[[ "$subcommands" != *"switch-client"* ]]

	# Piped y under PTY while already in tmux: create/reuse then switch-client.
	characterization_reset_fixture
	characterization_make_managed
	cd "$FX_BASE"
	# shellcheck disable=SC2016 # $1 is expanded by the inner sh -c shell.
	run harness_run_under_pty sh -c 'printf "y\n" | env WTO_COLOR=never TMUX=/tmp/stub-tmux,1,0 "$1" new feature/pty-switch' sh "$WTO"
	[ "$status" -eq 0 ]
	subcommands=$(characterization_tmux_subcommands | tr '\n' ' ')
	[[ "$subcommands" == *"switch-client "* ]]
}

@test "T-STR-04c (new portion) missing tmux for requested --tmux fails after git mutation and keeps created artifacts" {
	characterization_make_managed
	characterization_path_with "$BATS_TEST_TMPDIR/bin-without-tmux" git gh fzf
	cd "$FX_BASE"

	run env PATH="$BATS_TEST_TMPDIR/bin-without-tmux" "$WTO" new -y feature/missing-tmux --tmux </dev/null

	[ "$status" -eq 1 ]
	[[ "$output" == *"error Missing dependency: tmux. Run 'wto version' to check dependencies."* ]]
	[ "$(git -C "$FX_BASE/feature/missing-tmux" branch --show-current)" = feature/missing-tmux ]
	git --git-dir="$FX_BARE" show-ref --verify --quiet refs/heads/feature/missing-tmux
	git --git-dir="$FX_ORIGIN" show-ref --verify --quiet refs/heads/feature/missing-tmux
}
