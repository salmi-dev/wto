#!/usr/bin/env bats
# Rust-candidate-only coverage for `worktree clone`, the owner-approved D5
# grammar addition (R-GRM-01/R-GRM-07: "worktree clone is OWNER APPROVED,
# approved as recommended: strict superset of the shell grammar"): the
# shell oracle's own `worktree)` dispatch case (`wto:1958-2001`) has no
# `clone)` arm, so `wto worktree clone ...` fails there with `Unknown
# worktree command: clone` and creates nothing. Every test in this file is
# therefore Rust-candidate-only, unlike `test/characterization.bats`'s own
# shared `T-GRM-07d` (which covers bare `clone` identically on both
# binaries and is left unmodified): it `skip`s outright under the default
# shell `wto` instead of asserting a success state the shell cannot reach.
# It is not a shared shell/Rust parity test and documents no change to any
# `clone` behavior requirement; bare `clone`'s own grammar/safety/stream
# behavior stays covered by the shared tests.

bats_require_minimum_version 1.5.0

setup() {
	load test_helper.sh
	load characterization_helper.sh
	characterization_setup
}

@test "worktree clone -y <url> <dir> creates a real managed repository on the Rust candidate and skips entirely for the shell oracle" {
	# Detects the shell oracle by resolved binary path, not by whether
	# WTO_TEST_BIN is merely set, mirroring
	# test/rust_candidate_control_escape.bats's own guard.
	[ "$WTO" != "$(harness_repo_root)/wto" ] || skip "the binary under test is the repository shell wto: worktree clone is a Rust-only D5 grammar addition the shell dispatcher does not implement"

	characterization_make_origin
	cd "$BATS_TEST_TMPDIR"

	run "$WTO" worktree clone -y "$FX_ORIGIN" aliased
	[ "$status" -eq 0 ]
	[ -d aliased/.bare ]
	[ -d aliased/aliased-main ]
}
