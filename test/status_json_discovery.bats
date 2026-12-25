#!/usr/bin/env bats
# Bats coverage for the `rust-cli-status-json-discovery` change (issue #13):
# base-directory discovery (R-LAY-01) and the complete `status` JSON pipeline
# (R-JSN-01..05, R-DEL-03, R-DEL-08, R-SAF-07, R-STR-01, R-STR-04, R-GRM-03).
# Every test here passes against the shell `wto` (the default binary) and the
# Rust binary selected through WTO_TEST_BIN, so it stays in the default
# `bats test` suite. The status **table** renderer and terminal (PTY)
# behavior stay out of scope (still an explicit, temporary deferral in the
# Rust binary; see `src/cli/tests.rs`'s Rust-only unit tests), as does the
# `\u00xx`-vs-raw control-character divergence (DIV-D8a, T-JSN-04c): that
# divergence is intentional, so it cannot be a shared cross-binary test and
# stays Rust-unit-test-only (not claimed here).

bats_require_minimum_version 1.5.0

setup() {
	load test_helper.sh
	load characterization_helper.sh
	characterization_setup
}

# --- R-LAY-01: base directory discovery -------------------------------------

@test "T-LAY-01a status reports the same baseDir from the base dir, a nested worktree subdirectory, and a symlinked path" {
	characterization_make_managed
	mkdir -p "$FX_BASE/managed-main/nested/deeper"
	ln -s "$FX_BASE" "$FX/managed-symlink"

	cd "$FX_BASE"
	run env WTO_COLOR=never "$WTO" status --format json
	[ "$status" -eq 0 ]
	base_dir_from_base=$(printf '%s' "$output" | sed -n 's/.*"baseDir":"\([^"]*\)".*/\1/p')

	cd "$FX_BASE/managed-main/nested/deeper"
	run env WTO_COLOR=never "$WTO" status --format json
	[ "$status" -eq 0 ]
	base_dir_from_nested=$(printf '%s' "$output" | sed -n 's/.*"baseDir":"\([^"]*\)".*/\1/p')

	cd "$FX/managed-symlink"
	run env WTO_COLOR=never "$WTO" status --format json
	[ "$status" -eq 0 ]
	base_dir_from_symlink=$(printf '%s' "$output" | sed -n 's/.*"baseDir":"\([^"]*\)".*/\1/p')

	[ -n "$base_dir_from_base" ]
	[ "$base_dir_from_base" = "$base_dir_from_nested" ]
	[ "$base_dir_from_base" = "$base_dir_from_symlink" ]
}

@test "T-LAY-01b status outside any managed repository fails with the documented message and exit 1" {
	mkdir -p "$BATS_TEST_TMPDIR/unmanaged"
	cd "$BATS_TEST_TMPDIR/unmanaged"

	run env WTO_COLOR=never "$WTO" status --format json

	[ "$status" -eq 1 ]
	[[ "$output" == *"Run this inside a managed worktree or a directory containing .bare."* ]]
}

@test "T-LAY-01c status finds the base dir via the git common-dir fallback from a worktree outside the base dir's own parent chain" {
	characterization_make_managed
	git --git-dir="$FX_BARE" worktree add -q -b other origin/main "$FX/external-worktree" 2>/dev/null ||
		git --git-dir="$FX_BARE" worktree add -q -b other "$FX/external-worktree" origin/main
	expected_base_dir=$(cd "$FX_BASE" && pwd -P)

	cd "$FX/external-worktree"
	run env WTO_COLOR=never "$WTO" status --format json

	[ "$status" -eq 0 ]
	[[ "$output" == *"\"baseDir\":\"$expected_base_dir\""* ]]
}

# --- R-JSN: status JSON document shape and value semantics ------------------

@test "T-JSN-01b status --format json output is one line with a trailing newline, in baseDir then worktrees key order" {
	characterization_make_managed
	cd "$FX_BASE"

	run env WTO_COLOR=never "$WTO" status --format json
	[ "$status" -eq 0 ]
	printf '%s\n' "$output" >"$BATS_TEST_TMPDIR/status.json"

	[ "$(wc -l <"$BATS_TEST_TMPDIR/status.json")" -eq 1 ]
	base_dir_pos=$(grep -bo '"baseDir":' "$BATS_TEST_TMPDIR/status.json" | head -1 | cut -d: -f1)
	worktrees_pos=$(grep -bo '"worktrees":' "$BATS_TEST_TMPDIR/status.json" | head -1 | cut -d: -f1)
	[ "$base_dir_pos" -lt "$worktrees_pos" ]
}

@test "T-JSN-01c status --format json excludes the bare repository from worktrees" {
	characterization_make_managed
	cd "$FX_BASE"

	run env WTO_COLOR=never "$WTO" status --format json

	[ "$status" -eq 0 ]
	[[ "$output" != *'"name":".bare"'* ]]
	[[ "$output" != *"\"path\":\"$FX_BARE\""* ]]
}

@test "T-JSN-02a every worktree object holds exactly the twelve documented keys, in order, with ahead/behind as numbers" {
	characterization_make_managed
	cd "$FX_BASE/managed-main"

	run --separate-stderr env WTO_COLOR=never "$WTO" status --format json

	[ "$status" -eq 0 ]
	[ -z "$stderr" ]
	[[ "$output" == '{"baseDir":"'*'","worktrees":['* ]]
	[[ "$output" == *'"current":true,"name":"managed-main","branch":"main","remoteBranch":"origin/main","pr":"-","prState":"-","prUrl":"","tmuxSession":"-","state":"clean","ahead":0,"behind":0,"path":"'* ]]
	[[ "$output" != *'"ahead":"'* ]]
	[[ "$output" != *'"behind":"'* ]]
}

@test "T-JSN-03d current is true only for the worktree containing a subdirectory two levels below its root" {
	characterization_make_managed
	characterization_origin_add_branch feature/x
	git --git-dir="$FX_BARE" fetch -q origin
	characterization_add_worktree feature/x feature/x
	mkdir -p "$FX_BASE/managed-main/a/b"
	cd "$FX_BASE/managed-main/a/b"

	run env WTO_COLOR=never "$WTO" status --format json
	[ "$status" -eq 0 ]
	printf '%s\n' "$output" >"$BATS_TEST_TMPDIR/status.json"

	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" managed-main '"current":true'
	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" feature/x '"current":false'
}

@test "T-JSN-04a a worktree path containing a double quote or a backslash round-trips through status --format json" {
	characterization_make_managed
	git --git-dir="$FX_BARE" worktree add -q -b quote-branch "$FX_BASE/weird\"quote" origin/main
	git --git-dir="$FX_BARE" worktree add -q -b backslash-branch "$FX_BASE/weird\\slash" origin/main
	cd "$FX_BASE/managed-main"

	run env WTO_COLOR=never "$WTO" status --format json

	[ "$status" -eq 0 ]
	[[ "$output" == *'"name":"weird\"quote"'* ]]
	[[ "$output" == *"\"path\":\"$FX_BASE/weird\\\"quote\""* ]]
	[[ "$output" == *'"name":"weird\\slash"'* ]]
	[[ "$output" == *"\"path\":\"$FX_BASE/weird\\\\slash\""* ]]
}

@test "T-JSN-05a a matching gh PR record populates pr, prState, and prUrl for only the matching worktree" {
	characterization_make_managed
	characterization_origin_add_branch feature/x
	git --git-dir="$FX_BARE" fetch -q origin
	characterization_add_worktree feature/x feature/x
	printf 'feature/x\t#9\tOPEN\thttps://example.test/pr/9\n' >"$WTO_STUB_DIR/gh-pr-list.tsv"
	cd "$FX_BASE"

	run env WTO_COLOR=never "$WTO" status --format json
	[ "$status" -eq 0 ]
	printf '%s\n' "$output" >"$BATS_TEST_TMPDIR/status.json"

	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" feature/x \
		'"pr":"#9","prState":"OPEN","prUrl":"https://example.test/pr/9"'
	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" managed-main \
		'"pr":"-","prState":"-","prUrl":""'
}

@test "T-JSN-05b status still exits 0 with pr/prState/prUrl fallbacks when gh pr list fails" {
	characterization_make_managed
	characterization_gh_fails
	cd "$FX_BASE"

	run env WTO_COLOR=never "$WTO" status --format json

	[ "$status" -eq 0 ]
	[[ "$output" == *'"pr":"-"'* ]]
	[[ "$output" == *'"prState":"-"'* ]]
}

@test "T-JSN-05c status's gh pr list argv contains --state all --limit 100" {
	characterization_make_managed
	cd "$FX_BASE"

	run env WTO_COLOR=never "$WTO" status --format json

	[ "$status" -eq 0 ]
	[ -f "$WTO_STUB_DIR/gh.calls" ]
	grep -q '^arg=--state$' "$WTO_STUB_DIR/gh.calls"
	grep -q '^arg=all$' "$WTO_STUB_DIR/gh.calls"
	grep -q '^arg=--limit$' "$WTO_STUB_DIR/gh.calls"
	grep -q '^arg=100$' "$WTO_STUB_DIR/gh.calls"
}

# --- R-DEL-03: gh --repo scoping reused by status ---------------------------

@test "T-DEL-03a status's gh pr list argv carries --repo scoping across remote URL forms, alongside --state all --limit 100" {
	characterization_make_managed
	cd "$FX_BASE"

	for url in 'git@example.test:owner/repo.git' 'https://example.test/owner/repo.git' '/srv/git/owner/repo.git' repo; do
		git --git-dir="$FX_BARE" config remote.origin.url "$url"
		rm -f "$WTO_STUB_DIR/gh.calls"

		run env WTO_COLOR=never "$WTO" status --format json
		[ "$status" -eq 0 ]

		case $url in
			repo) [ "$(characterization_gh_repo_argument)" = none ] ;;
			/srv/*) [ "$(characterization_gh_repo_argument)" = /srv/git/owner/repo ] ;;
			*) [ "$(characterization_gh_repo_argument)" = owner/repo ] ;;
		esac
		grep -q '^arg=--state$' "$WTO_STUB_DIR/gh.calls"
		grep -q '^arg=all$' "$WTO_STUB_DIR/gh.calls"
		grep -q '^arg=--limit$' "$WTO_STUB_DIR/gh.calls"
		grep -q '^arg=100$' "$WTO_STUB_DIR/gh.calls"
	done
}

# --- R-DEL-08: read-only tmux session lookup --------------------------------

@test "T-DEL-08a status exits 0 and every tmuxSession field is - when tmux is absent" {
	characterization_make_managed
	characterization_path_with "$BATS_TEST_TMPDIR/bin-without-tmux" git gh fzf
	cd "$FX_BASE"

	run env WTO_COLOR=never PATH="$BATS_TEST_TMPDIR/bin-without-tmux" "$WTO" status --format json

	[ "$status" -eq 0 ]
	[[ "$output" == *'"tmuxSession":"-"'* ]]
	[[ "$output" != *'"tmuxSession":""'* ]]
}

@test "T-DEL-08b status reports the session name from a recording tmux stub and issues no session-creating or killing call" {
	harness_assert_status_uses_recording_tmux
}

# --- R-SAF-07 / R-STR-01 / R-STR-04 ------------------------------------------

@test "T-SAF-07a status, version, agent, and --help leave a fixture's worktree tree and refs unchanged" {
	characterization_make_managed
	cd "$FX_BASE"
	characterization_take_snapshot

	run env WTO_COLOR=never "$WTO" status --format json
	[ "$status" -eq 0 ]
	run env WTO_COLOR=never "$WTO" version
	[ "$status" -eq 0 ]
	run env WTO_COLOR=never "$WTO" agent
	[ "$status" -eq 0 ]
	run env WTO_COLOR=never "$WTO" --help
	[ "$status" -eq 0 ]

	characterization_assert_snapshot_unchanged
}

@test "T-SAF-07b a recording tmux stub sees only list-sessions during status, never a session-creating or killing call" {
	characterization_make_managed
	characterization_tmux_session mysession "$FX_BASE/managed-main"
	cd "$FX_BASE"

	run env WTO_COLOR=never "$WTO" status --format json
	[ "$status" -eq 0 ]
	[[ "$output" == *'"tmuxSession":"mysession"'* ]]

	[ -f "$WTO_STUB_DIR/tmux.calls" ]
	run characterization_tmux_subcommands
	[ "$status" -eq 0 ]
	for subcommand in "${lines[@]}"; do
		[ "$subcommand" = list-sessions ]
	done
}

@test "T-STR-01a status --format json leaves stderr empty on a healthy fixture" {
	characterization_make_managed
	cd "$FX_BASE"

	run --separate-stderr env WTO_COLOR=never "$WTO" status --format json

	[ "$status" -eq 0 ]
	[ -z "$stderr" ]
}

@test "T-STR-04b status succeeds with gh absent from PATH, with no PR data" {
	characterization_make_managed
	characterization_path_with "$BATS_TEST_TMPDIR/bin-without-gh" git fzf tmux
	cd "$FX_BASE"

	run env WTO_COLOR=never PATH="$BATS_TEST_TMPDIR/bin-without-gh" "$WTO" status --format json

	[ "$status" -eq 0 ]
	[[ "$output" != *"Missing dependency: gh"* ]]
	[[ "$output" == *'"pr":"-"'* ]]
}

# --- R-GRM-03: status format grammar and --help -----------------------------

@test "T-GRM-03c status format validation: missing value, invalid value, and unknown option" {
	characterization_make_managed
	cd "$FX_BASE"

	run env WTO_COLOR=never "$WTO" status --format
	[ "$status" -eq 1 ]
	[[ "$output" == *"Missing value for --format."* ]]

	run env WTO_COLOR=never "$WTO" status --format yaml
	[ "$status" -eq 1 ]
	[[ "$output" == *"Invalid format: yaml. Expected table or json."* ]]

	run env WTO_COLOR=never "$WTO" status --bogus-flag
	[ "$status" -eq 1 ]
	[[ "$output" == *"Unknown status option: --bogus-flag"* ]]
}

@test "T-GRM-03d status --help and worktree status --help print usage and exit 0" {
	characterization_make_managed
	cd "$FX_BASE"

	run env WTO_COLOR=never "$WTO" status --help
	[ "$status" -eq 0 ]
	[[ "$output" == *"--format table|json"* ]]

	run env WTO_COLOR=never "$WTO" worktree status --help
	[ "$status" -eq 0 ]
	[[ "$output" == *"--format table|json"* ]]
}

# --- R-JSN every JSON entry point agrees ------------------------------------

@test "T-JSN every JSON entry point agrees: explicit status --format json, piped bare wto, and worktree status --format json" {
	characterization_make_managed
	cd "$FX_BASE"

	run env WTO_COLOR=never "$WTO" status --format json
	[ "$status" -eq 0 ]
	status_output=$output

	run env WTO_COLOR=never "$WTO"
	[ "$status" -eq 0 ]
	bare_output=$output

	run env WTO_COLOR=never "$WTO" worktree status --format json
	[ "$status" -eq 0 ]
	worktree_output=$output

	[ "$status_output" = "$bare_output" ]
	[ "$status_output" = "$worktree_output" ]
}
