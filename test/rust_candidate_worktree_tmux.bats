#!/usr/bin/env bats
# Rust-candidate-only tmux coverage for issue #14's standalone tmux slice.
# The shared characterization still carries shell baseline IDs that mix
# deferred commands (for example T-DEL-06c includes `create --tmux`), so
# this file isolates standalone tmux behavior on the Rust candidate only.

bats_require_minimum_version 1.5.0

setup() {
	load test_helper.sh
	load characterization_helper.sh
	characterization_setup

	# The default binary under test is the repository shell oracle; these
	# tests are Rust-candidate-only and skip there.
	[ "$WTO" != "$(harness_repo_root)/wto" ] || skip "standalone tmux candidate coverage"
}

@test "T-LAY-07b tmux session names and numbering match the shell baseline on the Rust candidate" {
	characterization_make_managed
	characterization_origin_add_branch feature/status
	git --git-dir="$FX_BARE" fetch -q origin
	characterization_add_worktree feature/status feature/status
	characterization_add_pr_worktree 7 seven
	characterization_add_detached_worktree detached-wt
	cd "$FX_BASE"

	run "$WTO" tmux main </dev/null
	[ "$status" -eq 0 ]
	harness_tmux_calls_contain new-session -d -s '100| managed | Main' -c "$FX_BASE/managed-main"

	rm "$WTO_STUB_DIR/tmux.calls"
	run "$WTO" tmux '#7' </dev/null
	[ "$status" -eq 0 ]
	harness_tmux_calls_contain new-session -d -s '200| managed | PR#7' -c "$FX_BASE/pr/seven"

	rm "$WTO_STUB_DIR/tmux.calls"
	characterization_tmux_session '200| managed | one' "$BATS_TEST_TMPDIR/elsewhere-one"
	characterization_tmux_session '201| managed | two' "$BATS_TEST_TMPDIR/elsewhere-two"
	run "$WTO" tmux feature/status </dev/null
	[ "$status" -eq 0 ]
	harness_tmux_calls_contain new-session -d -s '202| managed | feature/status' -c "$FX_BASE/feature/status"

	rm "$WTO_STUB_DIR/tmux.calls"
	characterization_fzf_picks '(detached)'
	run "$WTO" tmux </dev/null
	[ "$status" -eq 0 ]
	harness_tmux_calls_contain new-session -d -s '202| managed | detached-wt' -c "$FX_BASE/detached-wt"

	rm "$WTO_STUB_DIR/tmux.calls" "$WTO_STUB_DIR/fzf-pick"
	characterization_tmux_session '100| managed | Main' "$BATS_TEST_TMPDIR/elsewhere-main"
	run "$WTO" tmux main </dev/null
	[ "$status" -eq 0 ]
	harness_tmux_calls_contain new-session -d -s '101| managed | Main' -c "$FX_BASE/managed-main"
}

@test "explicit tmux selectors resolve, fail when unmatched, and never invoke fzf" {
	characterization_make_managed
	characterization_origin_add_branch feature/new
	git --git-dir="$FX_BARE" fetch -q origin
	characterization_add_worktree feature/new feature/new
	characterization_tmux_session 'main session' "$FX_BASE/managed-main"
	characterization_tmux_session 'feature session' "$FX_BASE/feature/new"
	cd "$FX_BASE"

	run "$WTO" tmux main </dev/null
	[ "$status" -eq 0 ]
	harness_tmux_calls_contain attach-session -t 'main session'

	rm "$WTO_STUB_DIR/tmux.calls"
	run "$WTO" tmux feature/new </dev/null
	[ "$status" -eq 0 ]
	harness_tmux_calls_contain attach-session -t 'feature session'

	rm "$WTO_STUB_DIR/tmux.calls"
	run "$WTO" tmux does-not-exist </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"No matching worktree for: does-not-exist"* ]]

	[ ! -e "$WTO_STUB_DIR/fzf.calls" ]
}

@test "tmux picker cancel exits 1 with no mutation" {
	characterization_make_managed
	characterization_origin_add_branch feature/new
	characterization_fzf_exits 130
	characterization_take_snapshot
	cd "$FX_BASE"

	run "$WTO" tmux </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"No tmux target selected."* ]]

	characterization_assert_snapshot_unchanged
}

@test "tmux picker routes session and worktree rows in standalone candidate coverage" {
	characterization_make_managed
	characterization_origin_add_branch feature/new
	git --git-dir="$FX_BARE" fetch -q origin
	characterization_add_worktree feature/new feature/new
	characterization_tmux_session 'existing session' "$FX_BASE/managed-main"
	cd "$FX_BASE"

	characterization_fzf_picks 'existing session'
	run "$WTO" tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(characterization_tmux_subcommands | tr '\n' ' ')" = 'list-sessions attach-session ' ]

	rm "$WTO_STUB_DIR/tmux.calls"
	characterization_fzf_picks feature/new
	run "$WTO" tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(characterization_tmux_subcommands | tr '\n' ' ')" = 'list-sessions list-sessions list-sessions has-session new-session attach-session ' ]
	harness_tmux_calls_contain new-session -d -s '200| managed | feature/new' -c "$FX_BASE/feature/new"
}
