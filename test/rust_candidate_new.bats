#!/usr/bin/env bats
# Rust-candidate-only coverage for issue #14 `new` and `create` apply behavior.
# The shell oracle keeps D2 shell-baseline session behavior (T-DEL-07a), while
# the Rust candidate implements owner-approved D2/D2a semantics for `new` and
# `create`; these tests therefore skip outright when the binary under test is
# the repository shell `wto`.

bats_require_minimum_version 1.5.0

setup() {
	load test_helper.sh
	load characterization_helper.sh
	characterization_setup

	[ "$WTO" != "$(harness_repo_root)/wto" ] || skip "Rust-candidate-only new/create coverage"
}

@test "T-GRM-02b -y before/after create is accepted and a trailing -y is rejected as shell" {
	characterization_make_managed
	characterization_origin_add_branch feature/grammar-leading
	characterization_origin_add_branch feature/grammar-local
	cd "$FX_BASE"

	run "$WTO" -y create feature/grammar-leading --no-tmux </dev/null
	[ "$status" -eq 0 ]

	run "$WTO" create -y feature/grammar-local --no-tmux </dev/null
	[ "$status" -eq 0 ]

	run "$WTO" create feature/grammar-local -y </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Unknown create option: -y"* ]]
}

@test "T-GRM-02c -f after new is accepted and ignored" {
	characterization_make_managed
	cd "$FX_BASE"

	run "$WTO" new -f feature/force-ignored --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ ! -e "$WTO_STUB_DIR/tmux.calls" ]
}

@test "T-GRM-02d -- terminates new option parsing for a hyphen branch" {
	characterization_make_managed
	cd "$FX_BASE"

	run "$WTO" new -- -weird-branch --no-tmux </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Invalid branch name: -weird-branch"* ]]
	[[ "$output" != *"Unknown new option"* ]]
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

@test "T-DEL-07b (new/create) -y and leading -y create no tmux session without explicit session flags" {
	characterization_make_managed
	characterization_origin_add_branch feature/no-session-create
	characterization_origin_add_branch feature/no-session-create-leading
	cd "$FX_BASE"

	run "$WTO" new -y feature/no-session </dev/null
	[ "$status" -eq 0 ]
	[ ! -e "$WTO_STUB_DIR/tmux.calls" ]

	run "$WTO" -y new feature/no-session-leading </dev/null
	[ "$status" -eq 0 ]
	[ ! -e "$WTO_STUB_DIR/tmux.calls" ]

	run "$WTO" create -y feature/no-session-create </dev/null
	[ "$status" -eq 0 ]
	[ ! -e "$WTO_STUB_DIR/tmux.calls" ]

	run "$WTO" -y create feature/no-session-create-leading </dev/null
	[ "$status" -eq 0 ]
	[ ! -e "$WTO_STUB_DIR/tmux.calls" ]
}

@test "T-DEL-07c (new/create) explicit --tmux stays detached and --no-tmux performs no session action" {
	characterization_make_managed
	characterization_origin_add_branch feature/create-detached
	characterization_origin_add_branch feature/create-no-tmux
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

	run "$WTO" create -y feature/create-detached --tmux </dev/null
	[ "$status" -eq 0 ]
	subcommands=$(characterization_tmux_subcommands | tr '\n' ' ')
	[[ "$subcommands" == *"new-session "* ]]
	[[ "$subcommands" != *"attach-session"* ]]
	[[ "$subcommands" != *"switch-client"* ]]

	rm -f "$WTO_STUB_DIR/tmux.calls"
	run "$WTO" create -y feature/create-no-tmux --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ ! -e "$WTO_STUB_DIR/tmux.calls" ]
}

@test "T-DEL-07d (new/create, PTY) prompt default-no keeps no session; y attaches or switches depending on TMUX" {
	harness_find_script >/dev/null || skip "PTY helper requires script (or WTO_PTY_SCRIPT)"

	characterization_make_managed
	characterization_origin_add_branch feature/create-pty-default
	cd "$FX_BASE"

	# No session flag and no -y, with EOF under PTY: prompt default is no.
	run harness_run_under_pty env WTO_COLOR=never "$WTO" new feature/pty-default
	[ "$status" -eq 0 ]
	[[ "$output" == *"Create tmux session for this worktree? [y/N]"* ]]
	[ ! -e "$WTO_STUB_DIR/tmux.calls" ]

	run harness_run_under_pty env WTO_COLOR=never "$WTO" create feature/create-pty-default
	[ "$status" -eq 0 ]
	[[ "$output" == *"Create tmux session for this worktree? [y/N]"* ]]
	[ ! -e "$WTO_STUB_DIR/tmux.calls" ]

	# Piped y under PTY: create/reuse then attach.
	characterization_reset_fixture
	characterization_make_managed
	characterization_origin_add_branch feature/create-pty-attach
	cd "$FX_BASE"
	# shellcheck disable=SC2016 # $1 is expanded by the inner sh -c shell.
	run harness_run_under_pty sh -c 'printf "y\n" | env WTO_COLOR=never "$1" new feature/pty-attach' sh "$WTO"
	[ "$status" -eq 0 ]
	subcommands=$(characterization_tmux_subcommands | tr '\n' ' ')
	[[ "$subcommands" == *"attach-session "* ]]
	[[ "$subcommands" != *"switch-client"* ]]

	rm -f "$WTO_STUB_DIR/tmux.calls"
	# shellcheck disable=SC2016 # $1 is expanded by the inner sh -c shell.
	run harness_run_under_pty sh -c 'printf "y\n" | env WTO_COLOR=never "$1" create feature/create-pty-attach' sh "$WTO"
	[ "$status" -eq 0 ]
	subcommands=$(characterization_tmux_subcommands | tr '\n' ' ')
	[[ "$subcommands" == *"attach-session "* ]]
	[[ "$subcommands" != *"switch-client"* ]]

	# Piped y under PTY while already in tmux: create/reuse then switch-client.
	characterization_reset_fixture
	characterization_make_managed
	characterization_origin_add_branch feature/create-pty-switch
	cd "$FX_BASE"
	# shellcheck disable=SC2016 # $1 is expanded by the inner sh -c shell.
	run harness_run_under_pty sh -c 'printf "y\n" | env WTO_COLOR=never TMUX=/tmp/stub-tmux,1,0 "$1" new feature/pty-switch' sh "$WTO"
	[ "$status" -eq 0 ]
	subcommands=$(characterization_tmux_subcommands | tr '\n' ' ')
	[[ "$subcommands" == *"switch-client "* ]]

	rm -f "$WTO_STUB_DIR/tmux.calls"
	# shellcheck disable=SC2016 # $1 is expanded by the inner sh -c shell.
	run harness_run_under_pty sh -c 'printf "y\n" | env WTO_COLOR=never TMUX=/tmp/stub-tmux,1,0 "$1" create feature/create-pty-switch' sh "$WTO"
	[ "$status" -eq 0 ]
	subcommands=$(characterization_tmux_subcommands | tr '\n' ' ')
	[[ "$subcommands" == *"switch-client "* ]]
}

@test "T-DEL-02c recording Git argv covers mutating steps for new create and close" {
	characterization_make_managed
	characterization_origin_add_branch feature/record-create
	harness_replace_shim git "$BATS_TEST_DIRNAME/fixtures/recording-git-forwarder"
	cd "$FX_BASE"

	run "$WTO" new -y feature/record-new --no-tmux </dev/null
	[ "$status" -eq 0 ]
	characterization_record_contains "$WTO_STUB_DIR/git.calls" \
		"--git-dir=$FX_BARE" fetch origin '+refs/heads/main:refs/remotes/origin/main'
	characterization_record_contains "$WTO_STUB_DIR/git.calls" \
		"--git-dir=$FX_BARE" worktree add -b feature/record-new "$FX_BASE/feature/record-new" origin/main
	characterization_record_contains "$WTO_STUB_DIR/git.calls" \
		-C "$FX_BASE/feature/record-new" push -u origin feature/record-new

	: >"$WTO_STUB_DIR/git.calls"
	run "$WTO" create -y feature/record-create --no-tmux </dev/null
	[ "$status" -eq 0 ]
	characterization_record_contains "$WTO_STUB_DIR/git.calls" \
		"--git-dir=$FX_BARE" fetch origin '+refs/heads/feature/record-create:refs/remotes/origin/feature/record-create'
	characterization_record_contains "$WTO_STUB_DIR/git.calls" \
		"--git-dir=$FX_BARE" worktree add -b feature/record-create "$FX_BASE/feature/record-create" origin/feature/record-create

	: >"$WTO_STUB_DIR/git.calls"
	run "$WTO" close -y feature/record-new </dev/null
	[ "$status" -eq 0 ]
	characterization_record_contains "$WTO_STUB_DIR/git.calls" \
		"--git-dir=$FX_BARE" worktree remove "$FX_BASE/feature/record-new"
	characterization_record_contains "$WTO_STUB_DIR/git.calls" \
		"--git-dir=$FX_BARE" branch -D feature/record-new
}

@test "T-STR-04c (new/create) missing tmux for requested --tmux fails after git mutation and keeps created artifacts" {
	characterization_make_managed
	characterization_origin_add_branch feature/missing-tmux-create
	characterization_path_with "$BATS_TEST_TMPDIR/bin-without-tmux" git gh fzf
	cd "$FX_BASE"

	run env PATH="$BATS_TEST_TMPDIR/bin-without-tmux" "$WTO" new -y feature/missing-tmux --tmux </dev/null

	[ "$status" -eq 1 ]
	[[ "$output" == *"error Missing dependency: tmux. Run 'wto version' to check dependencies."* ]]
	[ "$(git -C "$FX_BASE/feature/missing-tmux" branch --show-current)" = feature/missing-tmux ]
	git --git-dir="$FX_BARE" show-ref --verify --quiet refs/heads/feature/missing-tmux
	git --git-dir="$FX_ORIGIN" show-ref --verify --quiet refs/heads/feature/missing-tmux

	run env PATH="$BATS_TEST_TMPDIR/bin-without-tmux" "$WTO" create -y feature/missing-tmux-create --tmux </dev/null

	[ "$status" -eq 1 ]
	[[ "$output" == *"error Missing dependency: tmux. Run 'wto version' to check dependencies."* ]]
	[ "$(git -C "$FX_BASE/feature/missing-tmux-create" branch --show-current)" = feature/missing-tmux-create ]
	git --git-dir="$FX_BARE" show-ref --verify --quiet refs/heads/feature/missing-tmux-create
}
