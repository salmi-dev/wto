#!/usr/bin/env bats
# Rust-candidate-only coverage for T-JSN-04b (R-JSN-04, D8a; issue #13):
# every test in this file is Rust-candidate-only, unlike every other Bats
# file under test/ (test/status_json_discovery.bats, test/cli_dispatch.bats,
# test/terminal_output.bats all pass against both the shell `wto` and the
# Rust candidate). The shell oracle (`json_escape`) emits D8a's remaining
# control characters raw instead of the Rust candidate's lowercase `\u00xx`
# escape (DIV-D8a), so no test here can pass unmodified against both
# binaries; each test `skip`s outright under the default shell `wto` instead
# of weakening or duplicating the assertion. It is not a shared shell/Rust
# parity test and documents no change to any `status --format json` behavior
# requirement.

bats_require_minimum_version 1.5.0

setup() {
	load test_helper.sh
	load characterization_helper.sh
	load rust_candidate_control_escape_helper.sh
	harness_setup
}

@test "T-JSN-04b the Rust candidate's status --format json escapes every remaining D8a control character as lowercase u00xx, including a NUL in the PR URL, and skips entirely for the shell oracle" {
	# Detects the shell oracle by resolved binary path, not by whether
	# WTO_TEST_BIN is merely set: test/harness.bats's own nested self-test
	# sets WTO_TEST_BIN=./wto (a relative override of the shell binary
	# itself) to prove relative-path overrides work, and that run must
	# still skip here (DIV-D8a applies to the shell oracle regardless of
	# how it was selected).
	[ "$WTO" != "$(harness_repo_root)/wto" ] || skip "the binary under test is the repository shell wto: the shell oracle diverges by design (DIV-D8a)"

	rust_candidate_setup_fixture

	run env WTO_COLOR=never "$WTO" status --format json

	[ "$status" -eq 0 ]
	rust_candidate_assert_escapes "$output"
}
