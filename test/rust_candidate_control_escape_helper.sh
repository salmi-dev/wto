#!/bin/sh
# POSIX shell helper for test/rust_candidate_control_escape.bats (T-JSN-04b,
# issue #13); loaded with `load rust_candidate_control_escape_helper.sh` after
# test_helper.sh and characterization_helper.sh. Policy: AGENTS.md (POSIX sh,
# no Bash-only constructs). Every test using this helper is Rust-candidate-only
# (DIV-D8a): it never calls characterization_setup (which runs real `git
# config --global`), only harness_setup plus characterization_helper.sh's
# pure, no-git characterization_define_paths. No real git, gh, fzf, or tmux
# call happens anywhere in this helper; the git shim is swapped for the
# tracked test/fixtures/fake-child fixture in FAKE_CHILD_MODE=record before
# any worktree is reported.

# The branch name shared by the crafted `git worktree list --porcelain`
# response and the matching `gh-pr-list.tsv` row (R-JSN-05 match-by-branch).
rust_candidate_branch_name() {
	printf 'feature/ctl-escape'
}

# The fictional worktree path: never created on disk (decision 3), so the
# only git call needing a canned response is `worktree list --porcelain`
# itself. Its basename embeds every representable D8a control character
# other than NUL (U+0001-U+0008, U+000B, U+000C, U+000E-U+001F), reusing
# characterization_helper.sh's pure characterization_control_bytes.
rust_candidate_worktree_path() {
	printf '%s/ctl%sx' "$FX_BASE" "$(characterization_control_bytes)"
}

# Write the `git worktree list --porcelain` response describing the one
# fictional worktree above, as `$FAKE_CHILD_RESPONSES_DIR/1.stdout` (the
# first and, for this fixture, only call that reaches fake-child: the
# worktree-list call; the empty `remote.origin.url` and `show-ref` calls
# that follow use fake-child's documented empty/success default, per
# design.md decision 3).
rust_candidate_write_worktree_response() {
	printf 'worktree %s\nbranch refs/heads/%s\n\n' \
		"$(rust_candidate_worktree_path)" "$(rust_candidate_branch_name)" \
		>"$FAKE_CHILD_RESPONSES_DIR/1.stdout"
}

# Write $WTO_STUB_DIR/gh-pr-list.tsv with one row matching
# rust_candidate_branch_name, whose PR URL embeds a NUL byte (U+0000)
# written directly to the file in pieces: POSIX shell variables cannot hold
# a NUL, so the byte is never assigned to one, only `printf`'d straight to
# the file between two plain-text `printf`s.
rust_candidate_write_pr_fixture() {
	{
		printf '%s\t#42\tOPEN\thttps://example.test/pr/42' "$(rust_candidate_branch_name)"
		printf '\000'
		printf 'nul\n'
	} >"$WTO_STUB_DIR/gh-pr-list.tsv"
}

# Build the whole fixture: a fake `.bare` directory (so base-directory
# discovery's filesystem walk succeeds with no `git` call), the `git` shim
# swapped for fake-child in record mode with a per-test calls file and
# responses directory, the one crafted worktree-list response, and the
# gh-pr-list.tsv row with the embedded NUL. Leaves the working directory at
# $FX_BASE.
rust_candidate_setup_fixture() {
	characterization_define_paths
	mkdir -p "$FX_BASE/.bare" || return 1
	cd "$FX_BASE" || return 1
	harness_replace_shim git "$BATS_TEST_DIRNAME/fixtures/fake-child" || return 1
	FAKE_CHILD_MODE=record
	FAKE_CHILD_CALLS_FILE=$BATS_TEST_TMPDIR/fake-child-calls
	FAKE_CHILD_RESPONSES_DIR=$BATS_TEST_TMPDIR/fake-child-responses
	export FAKE_CHILD_MODE FAKE_CHILD_CALLS_FILE FAKE_CHILD_RESPONSES_DIR
	mkdir -p "$FAKE_CHILD_RESPONSES_DIR" || return 1
	rust_candidate_write_worktree_response || return 1
	rust_candidate_write_pr_fixture
}

# The D8a hex codes this fixture must see escaped, lowest to highest: the
# NUL from the PR URL, then every representable non-NUL control character
# from the worktree path (U+0001-U+0008, U+000B, U+000C, U+000E-U+001F).
rust_candidate_d8a_hex_codes() {
	echo '00 01 02 03 04 05 06 07 08 0b 0c 0e 0f 10 11 12 13 14 15 16 17 18 19 1a 1b 1c 1d 1e 1f'
}

# Succeed when JSON text $1 contains the literal lowercase `\u00<code>`
# escape, for the two-hex-digit code $2.
rust_candidate_has_escape() {
	rust_candidate_json=$1
	rust_candidate_escape=$(printf '\\u00%s' "$2")
	case $rust_candidate_json in
		*"$rust_candidate_escape"*) return 0 ;;
	esac
	printf 'rust_candidate: missing escape %s\n' "$rust_candidate_escape" >&2
	return 1
}

# Assert every D8a escape of rust_candidate_d8a_hex_codes is present in JSON
# text $1, and that no uppercase `\u00XX` variant (the second hex digit
# always 0 or 1 in this range, so only the third/fourth digit can carry
# case) appears anywhere in it. Does not decode or round-trip the JSON: that
# proof is the job of the Rust unit test
# status::json::tests::every_remaining_control_character_uses_lowercase_u00xx_and_round_trips.
rust_candidate_assert_escapes() {
	rust_candidate_json=$1
	for rust_candidate_code in $(rust_candidate_d8a_hex_codes); do
		rust_candidate_has_escape "$rust_candidate_json" "$rust_candidate_code" || return 1
	done
	case $rust_candidate_json in
		*'\u00'[01][A-F]*)
			printf 'rust_candidate: an uppercase \\u00XX escape variant is present\n' >&2
			return 1
			;;
	esac
}
