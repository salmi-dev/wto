#!/usr/bin/env bats
# Rust-candidate coverage for issue #14 close. These cases exercise owner-
# approved D1/D1a behavior that intentionally diverges from the shell oracle.

bats_require_minimum_version 1.5.0

setup() {
	load test_helper.sh
	load characterization_helper.sh
	characterization_setup
	[ "$WTO" != "$(harness_repo_root)/wto" ] || skip "Rust-candidate-only close coverage"
}

@test "T-SAF-01b close -y refuses a dirty worktree with no mutation" {
	characterization_make_managed
	characterization_make_risky dirty feature/dirty
	characterization_tmux_session 'dirty session' "$FX_BASE/feature/dirty"
	characterization_take_snapshot
	cd "$FX_BASE"

	run --separate-stderr "$WTO" close -y feature/dirty </dev/null

	[ "$status" -eq 1 ]
	[[ "$stderr" == *"Cannot close with -y:"* ]]
	[[ "$stderr" == *"worktree has uncommitted changes"* ]]
	[[ "$stderr" == *"Use -f"* ]]
	[[ "$stderr" != *"Close this worktree?"* ]]
	characterization_assert_no_kill_session
	characterization_assert_snapshot_unchanged
}

@test "T-SAF-01c close -y refuses unpushed commits with no mutation" {
	characterization_make_managed
	characterization_make_risky unpushed feature/ahead
	characterization_take_snapshot
	cd "$FX_BASE"

	run --separate-stderr "$WTO" close -y feature/ahead </dev/null

	[ "$status" -eq 1 ]
	[[ "$stderr" == *"Branch has 1 commit(s) not pushed"* ]]
	[[ "$stderr" == *"Use -f"* ]]
	characterization_assert_no_kill_session
	characterization_assert_snapshot_unchanged
}

@test "T-SAF-01d close -y refuses a branch with no upstream with no mutation" {
	characterization_make_managed
	characterization_make_risky no-upstream feature/noup
	characterization_take_snapshot
	cd "$FX_BASE"

	run --separate-stderr "$WTO" close -y feature/noup </dev/null

	[ "$status" -eq 1 ]
	[[ "$stderr" == *"Branch has no upstream configured"* ]]
	[[ "$stderr" == *"Use -f"* ]]
	characterization_assert_no_kill_session
	characterization_assert_snapshot_unchanged
}

@test "T-SAF-01e close -f removes dirty and unpushed worktrees and deletes branches" {
	characterization_make_managed
	characterization_make_risky dirty feature/dirty
	characterization_make_risky unpushed feature/ahead
	characterization_make_risky dirty feature/dirty-y-force
	characterization_make_risky no-upstream feature/noup-leading-force
	cd "$FX_BASE"

	run "$WTO" close -f feature/dirty </dev/null
	[ "$status" -eq 0 ]
	characterization_assert_abandoned feature/dirty

	run "$WTO" close -f feature/ahead </dev/null
	[ "$status" -eq 0 ]
	characterization_assert_abandoned feature/ahead

	run "$WTO" close -y -f feature/dirty-y-force </dev/null
	[ "$status" -eq 0 ]
	characterization_assert_abandoned feature/dirty-y-force

	run "$WTO" -f close feature/noup-leading-force </dev/null
	[ "$status" -eq 0 ]
	characterization_assert_abandoned feature/noup-leading-force
}

@test "T-SAF-01f close -y removes a clean fully pushed worktree" {
	characterization_make_managed
	characterization_add_branch_worktree feature/clean
	cd "$FX_BASE"

	run "$WTO" close -y feature/clean </dev/null

	[ "$status" -eq 0 ]
	characterization_assert_abandoned feature/clean
}

@test "T-SAF-01g leading -y close has the same safe refusal as close -y" {
	characterization_make_managed
	characterization_make_risky dirty feature/dirty
	characterization_take_snapshot
	cd "$FX_BASE"

	run --separate-stderr env WTO_COLOR=never "$WTO" -y close feature/dirty </dev/null

	[ "$status" -eq 1 ]
	[[ "$stderr" == *"Cannot close with -y:"* ]]
	characterization_assert_snapshot_unchanged
}

@test "T-TTY-04c close with stdin closed aborts at the default-no prompt" {
	characterization_make_managed
	characterization_add_branch_worktree feature/clean
	characterization_take_snapshot
	cd "$FX_BASE"

	run "$WTO" close feature/clean </dev/null

	[ "$status" -eq 1 ]
	[[ "$output" == *"Close this worktree? [y/N]"* ]]
	[[ "$output" == *"Close aborted."* ]]
	characterization_assert_no_kill_session
	characterization_assert_snapshot_unchanged
}

@test "T-SAF-02c close summary and first prompt match the shell transcript" {
	characterization_make_managed
	characterization_add_branch_worktree feature/clean
	characterization_add_pr_worktree 7 seven
	characterization_add_branch_worktree feature/session
	characterization_tmux_session '200| managed | feature/session' "$FX_BASE/feature/session"
	cd "$FX_BASE"

	run --separate-stderr "$WTO" close feature/clean <<<n
	[ "$status" -eq 1 ]
	[[ "$stderr" == *"About to close"* ]]
	[[ "$stderr" == *"Close this worktree? [y/N]"* ]]
	characterization_summary_has "$stderr" worktree feature/clean
	characterization_summary_has "$stderr" branch feature/clean
	characterization_summary_has "$stderr" PR -
	characterization_summary_has "$stderr" state clean
	characterization_summary_has "$stderr" unpushed 'none detected'
	characterization_summary_has "$stderr" tmux none
	characterization_summary_has "$stderr" path "$FX_BASE/feature/clean"
	characterization_assert_kept feature/clean
}

@test "T-SAF-03a close honors risk that appears after the first prompt" {
	characterization_make_managed
	characterization_add_branch_worktree feature/fresh-risk
	harness_replace_shim git "$BATS_TEST_DIRNAME/fixtures/git-close-dirty-on-second-status"
	cd "$FX_BASE"

	run --separate-stderr env CLOSE_RISK_TARGET="$FX_BASE/feature/fresh-risk" "$WTO" close feature/fresh-risk <<<y

	[ "$status" -eq 1 ]
	[[ "$stderr" == *"About to close"* ]]
	[[ "$stderr" == *"state        clean"* ]]
	[[ "$stderr" == *"warn worktree has uncommitted changes"* ]]
	[[ "$stderr" == *"Abandon this worktree anyway? [y/N]"* ]]
	[[ "$stderr" == *"Close aborted."* ]]
	characterization_assert_kept feature/fresh-risk
	[ -f "$FX_BASE/feature/fresh-risk/dirty-after-prompt.txt" ]
}

@test "T-SAF-04c close revalidates tmux path identity immediately before kill" {
	characterization_make_managed
	characterization_add_branch_worktree feature/status
	characterization_tmux_session '200| managed | feature/status' "$FX_BASE/feature/status"
	printf '200| managed | feature/status\t%s\n' "$FX_BASE/elsewhere" >"$WTO_STUB_DIR/tmux-sessions-on-second-list.tsv"
	cd "$FX_BASE"

	run "$WTO" close -y feature/status </dev/null

	[ "$status" -eq 0 ]
	characterization_assert_no_kill_session
	characterization_assert_abandoned feature/status
}

@test "close kill failure is best effort; remove/branch failures preserve only state not yet removed" {
	characterization_make_managed
	characterization_add_branch_worktree feature/kill-fails
	characterization_tmux_session 'kill session' "$FX_BASE/feature/kill-fails"
	printf '31\n' >"$WTO_STUB_DIR/tmux-kill-exit"
	cd "$FX_BASE"

	run "$WTO" close -y feature/kill-fails </dev/null
	[ "$status" -eq 0 ]
	[[ "$output" != *"Failed to kill tmux session"* ]]
	characterization_assert_abandoned feature/kill-fails

	rm -f "$WTO_STUB_DIR/tmux-kill-exit" "$WTO_STUB_DIR/tmux.calls"
	characterization_add_branch_worktree feature/remove-fails
	harness_replace_shim git "$BATS_TEST_DIRNAME/fixtures/git-fail-close-step"
	run env GIT_FAIL_CLOSE_STEP=remove "$WTO" close -y feature/remove-fails </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Failed to remove worktree"* ]]
	characterization_assert_kept feature/remove-fails

	: >"$WTO_STUB_DIR/tmux.calls"
	characterization_add_branch_worktree feature/branch-fails
	run env GIT_FAIL_CLOSE_STEP=branch "$WTO" close -y feature/branch-fails </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Failed to delete local branch 'feature/branch-fails'"* ]]
	[ ! -e "$FX_BASE/feature/branch-fails" ]
	git --git-dir="$FX_BARE" show-ref --verify --quiet refs/heads/feature/branch-fails
}

@test "T-GRM-01c worktree new/create/close equal bare commands on fixture worktrees" {
	characterization_make_managed
	characterization_origin_add_branch feature/create-bare
	characterization_origin_add_branch feature/create-namespaced
	cd "$FX_BASE"

	run "$WTO" new -y feature/new-bare --no-tmux </dev/null
	bare_status=$status
	[ "$bare_status" -eq 0 ]

	run "$WTO" worktree new -y feature/new-namespaced --no-tmux </dev/null
	[ "$status" -eq "$bare_status" ]

	run "$WTO" create -y feature/create-bare --no-tmux </dev/null
	bare_status=$status
	[ "$bare_status" -eq 0 ]

	run "$WTO" worktree create -y feature/create-namespaced --no-tmux </dev/null
	[ "$status" -eq "$bare_status" ]

	run "$WTO" close -y feature/new-bare </dev/null
	bare_status=$status
	[ "$bare_status" -eq 0 ]
	characterization_assert_abandoned feature/new-bare

	run "$WTO" worktree close -y feature/new-namespaced </dev/null
	[ "$status" -eq "$bare_status" ]
	characterization_assert_abandoned feature/new-namespaced
}

@test "T-TTY-05a explicit -y clone/new/create/close command paths finish with stdin closed" {
	characterization_make_origin
	characterization_origin_add_branch feature/create-noninteractive
	mkdir -p "$BATS_TEST_TMPDIR/work"

	cd "$BATS_TEST_TMPDIR/work"
	run "$WTO" clone -y "$FX_ORIGIN" cloned </dev/null
	[ "$status" -eq 0 ]
	[[ "$output" != *"Directory/basedir"* ]]
	[[ "$output" != *"Create main worktree now?"* ]]

	characterization_make_base
	cd "$FX_BASE"
	run "$WTO" new -y feature/new-noninteractive --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[[ "$output" != *"New branch:"* ]]
	[[ "$output" != *"Create tmux session"* ]]

	run "$WTO" create -y feature/create-noninteractive --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[[ "$output" != *"create>"* ]]
	[[ "$output" != *"Create tmux session"* ]]

	run "$WTO" close -y feature/new-noninteractive </dev/null
	[ "$status" -eq 0 ]
	[[ "$output" != *"Close this worktree?"* ]]
	characterization_assert_abandoned feature/new-noninteractive
}

@test "T-SAF-02d close PTY retains the risky abandon prompt and EOF/default semantics" {
	harness_find_script >/dev/null || skip "PTY helper requires script (or WTO_PTY_SCRIPT)"

	characterization_make_managed
	characterization_make_risky dirty feature/dirty
	characterization_make_risky dirty feature/dirty-yes
	characterization_make_risky unpushed feature/ahead
	characterization_make_risky unpushed feature/ahead-no
	characterization_make_risky unpushed feature/ahead-blank
	characterization_make_risky no-upstream feature/noup
	characterization_make_risky dirty feature/dirty-y-only
	characterization_make_risky dirty feature/dirty-force
	cd "$FX_BASE"

	# y at both prompts proceeds.
	# shellcheck disable=SC2016 # $1 is expanded by the inner sh -c shell.
	run harness_run_under_pty sh -c 'printf "y\\ny\\n" | env WTO_COLOR=never "$1" close feature/dirty' sh "$WTO"
	[ "$status" -eq 0 ]
	[[ "$output" == *"Abandon this worktree anyway? [y/N]"* ]]
	characterization_assert_abandoned feature/dirty

	# y then yes also proceeds.
	# shellcheck disable=SC2016 # $1 is expanded by the inner sh -c shell.
	run harness_run_under_pty sh -c 'printf "y\\nyes\\n" | env WTO_COLOR=never "$1" close feature/dirty-yes' sh "$WTO"
	[ "$status" -eq 0 ]
	characterization_assert_abandoned feature/dirty-yes

	# y then n aborts and keeps the worktree.
	# shellcheck disable=SC2016 # $1 is expanded by the inner sh -c shell.
	run harness_run_under_pty sh -c 'printf "y\\nn\\n" | env WTO_COLOR=never "$1" close feature/ahead' sh "$WTO"
	[ "$status" -eq 1 ]
	[[ "$output" == *"Abandon this worktree anyway? [y/N]"* ]]
	[[ "$output" == *"Close aborted."* ]]
	characterization_assert_kept feature/ahead

	# y then no aborts and keeps the worktree.
	# shellcheck disable=SC2016 # $1 is expanded by the inner sh -c shell.
	run harness_run_under_pty sh -c 'printf "y\\nno\\n" | env WTO_COLOR=never "$1" close feature/ahead-no' sh "$WTO"
	[ "$status" -eq 1 ]
	characterization_assert_kept feature/ahead-no

	# y then a blank line uses the default no and aborts.
	# shellcheck disable=SC2016 # $1 is expanded by the inner sh -c shell.
	run harness_run_under_pty sh -c 'printf "y\\n\\n" | env WTO_COLOR=never "$1" close feature/ahead-blank' sh "$WTO"
	[ "$status" -eq 1 ]
	characterization_assert_kept feature/ahead-blank

	# y then EOF uses the abandon prompt's default no and aborts.
	# shellcheck disable=SC2016 # $1 is expanded by the inner sh -c shell.
	run harness_run_under_pty sh -c 'printf "y\\n" | env WTO_COLOR=never "$1" close feature/noup' sh "$WTO"
	[ "$status" -eq 1 ]
	[[ "$output" == *"Close aborted."* ]]
	characterization_assert_kept feature/noup

	# -y alone refuses a risky PTY close without prompting for abandon.
	run harness_run_under_pty env WTO_COLOR=never "$WTO" close -y feature/dirty-y-only
	[ "$status" -eq 1 ]
	[[ "$output" == *"Cannot close with -y:"* ]]
	[[ "$output" != *"Abandon this worktree anyway?"* ]]
	characterization_assert_kept feature/dirty-y-only

	# -f proceeds without either confirmation prompt.
	run harness_run_under_pty env WTO_COLOR=never "$WTO" close -f feature/dirty-force
	[ "$status" -eq 0 ]
	[[ "$output" != *"Close this worktree?"* ]]
	[[ "$output" != *"Abandon this worktree anyway?"* ]]
	characterization_assert_abandoned feature/dirty-force
}
