#!/usr/bin/env bats
# Phase 1 interop gate (issue #16): six cells of test/fixtures/phase1-interop-cells.txt,
# each a producer on one binary and a consumer on the other, compared with the
# same sequence run entirely on the producer's binary. Cells skip with a reason
# when the candidate is the shell (no WTO_TEST_BIN).

setup() {
	load test_helper.sh
	load characterization_helper.sh
	load differential_helper.sh
	characterization_setup
}

@test "GATE-16-03a [cell I-a1] shell-created worktree read by the candidate" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary cell"
	differential_run_cell I-a1 "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-03a [cell I-a2] candidate-created worktree read by the shell" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary cell"
	differential_run_cell I-a2 "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-03a [cell I-b1] shell-cloned repository read by the candidate" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary cell"
	differential_run_cell I-b1 "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-03a [cell I-b2] candidate-cloned repository read by the shell" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary cell"
	differential_run_cell I-b2 "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-03a [cell I-c1] shell-created worktree closed by the candidate" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary cell"
	differential_run_cell I-c1 "$(harness_repo_root)/wto" "$WTO"
}

@test "GATE-16-03a [cell I-c2] candidate-created worktree closed by the shell" {
	differential_has_candidate || skip "no WTO_TEST_BIN: cross-binary cell"
	differential_run_cell I-c2 "$(harness_repo_root)/wto" "$WTO"
}
