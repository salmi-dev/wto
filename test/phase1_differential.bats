#!/usr/bin/env bats
# Phase 1 differential gate (issue #16, openspec change phase1-differential-interop-gate).
# Every scenario row of test/fixtures/phase1-differential-scenarios.txt has exactly
# one test here, named with `[row <id>]`. Rows run the shell oracle and the
# candidate ($WTO, from WTO_TEST_BIN) on separate fixtures; with no WTO_TEST_BIN
# the candidate is the shell itself, so cross-binary tests skip with a reason.

setup() {
	load test_helper.sh
	load characterization_helper.sh
	load differential_helper.sh
	characterization_setup
}

@test "GATE-16-01a the runner keeps the two sides separate, normalizes roots, and detects a tampered dimension" {
	run differential_run_row new-explicit-tmux "$(harness_repo_root)/wto" "$(harness_repo_root)/wto"
	[ "$status" -eq 0 ]
	differential_assert_separate_sides
	differential_assert_detects_difference
}

@test "GATE-16-01b shell-versus-shell identity passes with no declarations" {
	run differential_run_row status-json-dirty "$(harness_repo_root)/wto" "$(harness_repo_root)/wto"
	[ "$status" -eq 0 ]
}

@test "GATE-16-01c the divergence guards reject unlisted IDs, unconstrained streams, mutations, and wrong decoding" {
	run differential_assert_divergence_guards
	[ "$status" -eq 0 ]
}

@test "GATE-16-02a [row status-json-plain] status JSON on a managed repository" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row status-json-plain "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02a [row status-json-subdir] status JSON from a worktree subdirectory" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row status-json-subdir "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02a [row status-json-dirty] status JSON with a dirty worktree" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row status-json-dirty "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02a [row status-json-no-upstream] status JSON with a worktree without upstream" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row status-json-no-upstream "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02a [row status-outside-base] status outside a managed repository" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row status-outside-base "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02a [row unknown-command] an unknown command" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row unknown-command "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02a [row help-contract] help is checked against the pinned strings" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row help-contract "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02a [row agent-contract] agent is checked against the pinned strings" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row agent-contract "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02a [row version-contract] version is checked against each binary's expected version" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row version-contract "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row new-no-tmux] new --no-tmux" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row new-no-tmux "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row new-from-remote] new --from an origin branch" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row new-from-remote "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row new-explicit-tmux] new --tmux creates a detached session" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row new-explicit-tmux "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row create-branch] create an origin branch" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row create-branch "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row clone-plain] clone" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row clone-plain "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row init-plain] init" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row init-plain "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row tmux-attach-existing] tmux attaches to an existing session" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row tmux-attach-existing "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row close-clean-y] close -y on a clean worktree" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row close-clean-y "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row close-clean-force] close -f on a clean worktree" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row close-clean-force "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row close-clean-prompt-yes] close confirmed at the prompt" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row close-clean-prompt-yes "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row close-dirty-force] close -f on a dirty worktree" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row close-dirty-force "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row close-unpushed-force] close -f on a worktree with an unpushed commit" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row close-unpushed-force "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row close-dirty-abort] close of a dirty worktree declined at the risk prompt" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row close-dirty-abort "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row close-dirty-confirmed] close of a dirty worktree confirmed at both prompts" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row close-dirty-confirmed "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02b [row close-unmatched] close with an unmatched selector" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row close-unmatched "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02c [row close-dirty-yes-flag] DIV-D1 close -y on a dirty worktree" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row close-dirty-yes-flag "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02c [row close-unpushed-yes-flag] DIV-D1 close -y on an unpushed worktree" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row close-unpushed-yes-flag "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02c [row new-yes-implicit-session] DIV-D2 new -y without a session flag" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row new-yes-implicit-session "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-02c [row status-json-control-name] DIV-D8a control characters in a worktree name" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary row"
	differential_run_row status-json-control-name "$(harness_repo_root)/wto" "$WTO"
}
