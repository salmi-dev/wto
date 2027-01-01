#!/usr/bin/env bats
# Phase 1 matrix audit and row coverage (issue #16): independent of the binary under test.

setup() {
	load test_helper.sh
	load characterization_helper.sh
	load differential_helper.sh
	characterization_setup
}

@test "GATE-16-04a the matrix audit reports one disposition per unique ID and fails on an unknown quoted name" {
	run "$(harness_repo_root)/test/phase1_matrix_audit.sh"
	[ "$status" -eq 0 ]
	[[ "$output" == *"unique T- IDs: "* ]]
	[[ "$output" == *"unresolved entries:"* ]]
	[[ "$output" != *"entries quoting a name"* ]]

	run differential_audit_unknown_name_probe "$BATS_TEST_TMPDIR/probe-root"
	[ "$status" -eq 1 ]
	[[ "$output" == *"T-X-01a FAIL-unknown-name"* ]]
}

@test "GATE-16-04b every scenario row and interop cell has its test and every row test has its row" {
	run "$(harness_repo_root)/test/phase1_matrix_audit.sh"
	[ "$status" -eq 0 ]
	[[ "$output" == *"scenario rows: 28; interop cells: 6"* ]]
	[[ "$output" != *"tests differ"* ]]
}
