#!/usr/bin/env bats

setup() {
	load test_helper.sh
	harness_setup
}

@test "binary resolution defaults to the repository wto when WTO_TEST_BIN is unset" {
	run harness_in_sh 'unset WTO_TEST_BIN; harness_resolve_binary'

	[ "$status" -eq 0 ]
	[ "$output" = "$(harness_repo_root)/wto" ]
}

@test "binary resolution uses WTO_TEST_BIN, resolving a relative path once against the current directory" {
	cp "$BATS_TEST_DIRNAME/fixtures/fake-wto-wrong-version" "$BATS_TEST_TMPDIR/fake-wto"
	run harness_in_sh "WTO_TEST_BIN=\$1 harness_resolve_binary" "$BATS_TEST_TMPDIR/fake-wto"

	[ "$status" -eq 0 ]
	[ "$output" = "$BATS_TEST_TMPDIR/fake-wto" ]

	cd "$BATS_TEST_TMPDIR"
	run harness_in_sh 'WTO_TEST_BIN=./fake-wto harness_resolve_binary'

	[ "$status" -eq 0 ]
	[ "$output" = "$(cd "$BATS_TEST_TMPDIR" && pwd -P)/fake-wto" ]
}

@test "binary resolution fails naming the path for a missing or non-executable binary" {
	: >"$BATS_TEST_TMPDIR/not-executable"
	chmod 644 "$BATS_TEST_TMPDIR/not-executable"

	run harness_in_sh "WTO_TEST_BIN=\$1 harness_resolve_binary" "$BATS_TEST_TMPDIR/missing"
	[ "$status" -ne 0 ]
	[[ "$output" == *"$BATS_TEST_TMPDIR/missing"* ]]

	run harness_in_sh "WTO_TEST_BIN=\$1 harness_resolve_binary" "$BATS_TEST_TMPDIR/not-executable"
	[ "$status" -ne 0 ]
	[[ "$output" == *"$BATS_TEST_TMPDIR/not-executable"* ]]
}

@test "expected version defaults to the tracked test/expected-version file" {
	run harness_in_sh 'unset WTO_TEST_BIN WTO_TEST_EXPECTED_VERSION; harness_expected_version'

	[ "$status" -eq 0 ]
	[ "$output" = "$(cat "$BATS_TEST_DIRNAME/expected-version")" ]
}

@test "expected version comes from WTO_TEST_EXPECTED_VERSION when set, with or without a binary override" {
	run harness_in_sh 'unset WTO_TEST_BIN; WTO_TEST_EXPECTED_VERSION=7.8.9 harness_expected_version'
	[ "$status" -eq 0 ]
	[ "$output" = 7.8.9 ]

	run harness_in_sh 'WTO_TEST_BIN=/x/y WTO_TEST_EXPECTED_VERSION=1.2.3 harness_expected_version'
	[ "$status" -eq 0 ]
	[ "$output" = 1.2.3 ]
}

@test "expected version for an override binary without WTO_TEST_EXPECTED_VERSION fails" {
	run harness_in_sh 'unset WTO_TEST_EXPECTED_VERSION; WTO_TEST_BIN=/x/y harness_expected_version'

	[ "$status" -ne 0 ]
	[[ "$output" == *"WTO_TEST_EXPECTED_VERSION must be provided"* ]]
}

@test "expected version fails naming the source when the file is missing, empty, or malformed" {
	harness_make_fake_root "$BATS_TEST_TMPDIR/missing"
	run harness_in_sh "unset WTO_TEST_BIN WTO_TEST_EXPECTED_VERSION; BATS_TEST_DIRNAME=\$1/test harness_expected_version" "$BATS_TEST_TMPDIR/missing"
	[ "$status" -ne 0 ]
	[[ "$output" == *"$BATS_TEST_TMPDIR/missing/test/expected-version"* ]]

	harness_make_fake_root "$BATS_TEST_TMPDIR/empty" ''
	run harness_in_sh "unset WTO_TEST_BIN WTO_TEST_EXPECTED_VERSION; BATS_TEST_DIRNAME=\$1/test harness_expected_version" "$BATS_TEST_TMPDIR/empty"
	[ "$status" -ne 0 ]
	[[ "$output" == *"empty"* ]]
	[[ "$output" == *"$BATS_TEST_TMPDIR/empty/test/expected-version"* ]]

	harness_make_fake_root "$BATS_TEST_TMPDIR/malformed" 1.2
	run harness_in_sh "unset WTO_TEST_BIN WTO_TEST_EXPECTED_VERSION; BATS_TEST_DIRNAME=\$1/test harness_expected_version" "$BATS_TEST_TMPDIR/malformed"
	[ "$status" -ne 0 ]
	[[ "$output" == *"not MAJOR.MINOR.PATCH"* ]]
	[[ "$output" == *"$BATS_TEST_TMPDIR/malformed/test/expected-version"* ]]

	run harness_in_sh 'unset WTO_TEST_BIN; WTO_TEST_EXPECTED_VERSION=v1 harness_expected_version'
	[ "$status" -ne 0 ]
	[[ "$output" == *"WTO_TEST_EXPECTED_VERSION"* ]]

	run harness_in_sh 'unset WTO_TEST_BIN; WTO_TEST_EXPECTED_VERSION= harness_expected_version'
	[ "$status" -ne 0 ]
	[[ "$output" == *"empty"* ]]
}

@test "expected version fails when the file holds more than one line, including trailing blank lines" {
	harness_make_fake_root "$BATS_TEST_TMPDIR/blank" $'1.2.3\n'
	run harness_in_sh "unset WTO_TEST_BIN WTO_TEST_EXPECTED_VERSION; BATS_TEST_DIRNAME=\$1/test harness_expected_version" "$BATS_TEST_TMPDIR/blank"
	[ "$status" -ne 0 ]
	[[ "$output" == *"exactly one line"* ]]
	[[ "$output" == *"$BATS_TEST_TMPDIR/blank/test/expected-version"* ]]

	harness_make_fake_root "$BATS_TEST_TMPDIR/extra" $'1.2.3\n1.2.4'
	run harness_in_sh "unset WTO_TEST_BIN WTO_TEST_EXPECTED_VERSION; BATS_TEST_DIRNAME=\$1/test harness_expected_version" "$BATS_TEST_TMPDIR/extra"
	[ "$status" -ne 0 ]
	[[ "$output" == *"exactly one line"* ]]

	harness_make_fake_root "$BATS_TEST_TMPDIR/single" 1.2.3
	run harness_in_sh "unset WTO_TEST_BIN WTO_TEST_EXPECTED_VERSION; BATS_TEST_DIRNAME=\$1/test harness_expected_version" "$BATS_TEST_TMPDIR/single"
	[ "$status" -eq 0 ]
	[ "$output" = 1.2.3 ]
}

@test "the version fixtures: a wrong-version binary fails the existing version tests and the forwarder passes them" {
	bats=$(harness_find_bats)
	expected=$(harness_shell_expected_version)
	cp "$BATS_TEST_DIRNAME/fixtures/fake-wto-wrong-version" "$BATS_TEST_TMPDIR/fake-wto-wrong-version"
	cp "$BATS_TEST_DIRNAME/fixtures/fake-wto-forwarder" "$BATS_TEST_TMPDIR/fake-wto-forwarder"

	run env WTO_TEST_BIN="$BATS_TEST_TMPDIR/fake-wto-wrong-version" WTO_TEST_EXPECTED_VERSION="$expected" \
		"$bats" --filter 'version prints only semver' "$BATS_TEST_DIRNAME/wto.bats"
	[ "$status" -ne 0 ]
	[[ "$output" == *"not ok 1"* ]]
	[[ "$output" == *"not ok 2"* ]]

	run env WTO_TEST_BIN="$BATS_TEST_TMPDIR/fake-wto-forwarder" WTO_TEST_EXPECTED_VERSION="$expected" \
		WTO_FORWARDER_RECORD="$BATS_TEST_TMPDIR/forwarder.record" WTO_FORWARDER_TARGET="$(harness_repo_root)/wto" \
		"$bats" --filter 'version prints only semver' "$BATS_TEST_DIRNAME/wto.bats"
	[ "$status" -eq 0 ]
	[ -s "$BATS_TEST_TMPDIR/forwarder.record" ]
}

@test "a candidate with a version other than the shell's still passes the nested version proof" {
	bats=$(harness_find_bats)
	candidate_version=0.0.0
	[ "$(harness_shell_expected_version)" != "$candidate_version" ]
	cp "$BATS_TEST_DIRNAME/fixtures/fake-wto-wrong-version" "$BATS_TEST_TMPDIR/fake-wto-candidate"
	[ "$("$BATS_TEST_TMPDIR/fake-wto-candidate")" = "$candidate_version" ]

	run env WTO_TEST_BIN="$BATS_TEST_TMPDIR/fake-wto-candidate" WTO_TEST_EXPECTED_VERSION="$candidate_version" \
		"$bats" --filter 'the version fixtures' "$BATS_TEST_DIRNAME/harness.bats"
	[ "$status" -eq 0 ]
	[[ "$output" == *"ok 1 the version fixtures"* ]]
}

@test "test/expected-version equals the VERSION= line of wto when the default binary is used" {
	[ -z "${WTO_TEST_BIN:-}" ] || skip "WTO_TEST_BIN selects another binary"

	harness_assert_version_file_matches_wto "$(harness_repo_root)"
}

@test "the version consistency check fails when either file is edited alone" {
	mkdir -p "$BATS_TEST_TMPDIR/pair/test"
	cp "$(harness_repo_root)/wto" "$BATS_TEST_TMPDIR/pair/wto"
	cp "$BATS_TEST_DIRNAME/expected-version" "$BATS_TEST_TMPDIR/pair/test/expected-version"
	harness_assert_version_file_matches_wto "$BATS_TEST_TMPDIR/pair"

	printf '9.9.9\n' >"$BATS_TEST_TMPDIR/pair/test/expected-version"
	run harness_assert_version_file_matches_wto "$BATS_TEST_TMPDIR/pair"
	[ "$status" -ne 0 ]
	[[ "$output" == *"9.9.9"* ]]

	cp "$BATS_TEST_DIRNAME/expected-version" "$BATS_TEST_TMPDIR/pair/test/expected-version"
	sed 's/^VERSION=.*/VERSION=9.9.9/' "$(harness_repo_root)/wto" >"$BATS_TEST_TMPDIR/pair/wto"
	run harness_assert_version_file_matches_wto "$BATS_TEST_TMPDIR/pair"
	[ "$status" -ne 0 ]
	[[ "$output" == *"9.9.9"* ]]
}

@test "isolation confines HOME, XDG_*, TMPDIR, and tmux state to the test directory" {
	[ "$HOME" != "$HARNESS_REAL_HOME" ]
	harness_path_inside_test_tmp "$HOME"
	harness_path_inside_test_tmp "$XDG_CONFIG_HOME"
	harness_path_inside_test_tmp "$XDG_DATA_HOME"
	harness_path_inside_test_tmp "$XDG_CACHE_HOME"
	harness_path_inside_test_tmp "$XDG_STATE_HOME"
	harness_path_inside_test_tmp "$XDG_RUNTIME_DIR"
	harness_path_inside_test_tmp "$TMUX_TMPDIR"
	harness_path_inside_test_tmp "$TMPDIR"
	harness_path_inside_test_tmp "$GIT_CONFIG_GLOBAL"
	[ "$GIT_CONFIG_NOSYSTEM" = 1 ]
	[ -z "${TMUX+set}" ]
}

@test "isolation removes injected Git command-scope configuration and repository variables" {
	printf '[wto]\n\tcanary = leaked\n' >"$BATS_TEST_TMPDIR/hostile-gitconfig"
	export GIT_CONFIG_GLOBAL="$BATS_TEST_TMPDIR/hostile-gitconfig"
	export GIT_CONFIG_COUNT=2 GIT_CONFIG_KEY_0=wto.canary GIT_CONFIG_VALUE_0=leaked
	export GIT_CONFIG_KEY_1=commit.gpgSign GIT_CONFIG_VALUE_1=true
	export GIT_CONFIG_PARAMETERS="'wto.canary=leaked'" GIT_CONFIG=/nonexistent
	export GIT_DIR=/nonexistent GIT_WORK_TREE=/nonexistent GIT_INDEX_FILE=/nonexistent TMUX=/nonexistent,1,0
	harness_isolate_env

	run git config --get wto.canary
	[ "$status" -eq 1 ]
	[ -z "$output" ]
	run git config --get commit.gpgSign
	[ "$status" -eq 1 ]
	[ -z "${GIT_CONFIG_COUNT+set}${GIT_CONFIG_KEY_0+set}${GIT_CONFIG_VALUE_1+set}${GIT_CONFIG_PARAMETERS+set}${GIT_CONFIG+set}" ]
	[ -z "${GIT_DIR+set}${GIT_WORK_TREE+set}${GIT_INDEX_FILE+set}${TMUX+set}" ]

	git init -q "$BATS_TEST_TMPDIR/repo"
	git -C "$BATS_TEST_TMPDIR/repo" config user.email test@example.com
	git -C "$BATS_TEST_TMPDIR/repo" config user.name Test
	git -C "$BATS_TEST_TMPDIR/repo" commit -q --allow-empty -m injected
}

@test "isolation removes the Git object and common directory overrides so fixtures never write outside the test directory" {
	external="$BATS_TEST_TMPDIR/external-scratch"
	mkdir -p "$external/objects" "$external/common"
	export GIT_OBJECT_DIRECTORY="$external/objects" GIT_COMMON_DIR="$external/common"

	(
		unset GIT_COMMON_DIR
		git init -q "$BATS_TEST_TMPDIR/control"
		git -C "$BATS_TEST_TMPDIR/control" -c user.email=test@example.com -c user.name=Test commit -q --allow-empty -m control
	)
	[ -n "$(ls -A "$external/objects")" ]
	rm -rf "$external/objects"
	mkdir -p "$external/objects"

	harness_isolate_env
	[ -z "${GIT_OBJECT_DIRECTORY+set}${GIT_COMMON_DIR+set}" ]
	git init -q "$BATS_TEST_TMPDIR/repo"
	git -C "$BATS_TEST_TMPDIR/repo" config user.email test@example.com
	git -C "$BATS_TEST_TMPDIR/repo" config user.name Test
	git -C "$BATS_TEST_TMPDIR/repo" commit -q --allow-empty -m isolated

	[ -z "$(ls -A "$external/objects")" ]
	[ -z "$(ls -A "$external/common")" ]
	[ -n "$(find "$BATS_TEST_TMPDIR/repo/.git/objects" -type f)" ]
}

@test "isolation removes the Git template directory and trace outputs so fixture commands run no tester hook and write no trace file" {
	harness_template_hook_scenario
}

@test "the Git template hook scenario passes in a temporary directory whose name holds shell syntax, with no path in the hook source" {
	mkdir -p "$BATS_TEST_TMPDIR/cwd"
	cd "$BATS_TEST_TMPDIR/cwd"

	run harness_run_probe "$BATS_TEST_TMPDIR/probe-hook.bats" harness_template_hook_scenario \
		"$BATS_TEST_DIRNAME" "$BATS_TEST_TMPDIR/nested tmp; \$HOME \$(touch pwned-hook) \`touch pwned-tick\` \"q\""

	[ "$status" -eq 0 ]
	[[ "$output" == *"ok 1 probe"* ]]
	[ -z "$(ls -A "$BATS_TEST_TMPDIR/cwd")" ]
	run grep -q "$BATS_TEST_TMPDIR" "$BATS_TEST_DIRNAME/fixtures/git-template-post-commit-hook"
	[ "$status" -eq 1 ]
}

@test "isolation removes GIT_ALLOW_PROTOCOL so the local-file fixtures build under a restrictive inherited policy" {
	export GIT_ALLOW_PROTOCOL=https
	git init -q "$BATS_TEST_TMPDIR/control"
	run git clone -q --bare "$BATS_TEST_TMPDIR/control" "$BATS_TEST_TMPDIR/control.git"
	[ "$status" -ne 0 ]
	[[ "$output" == *"transport 'file' not allowed"* ]]

	harness_isolate_env

	[ -z "${GIT_ALLOW_PROTOCOL+set}" ]
	harness_make_managed_fixture "$BATS_TEST_TMPDIR/fixture"
	[ -d "$BATS_TEST_TMPDIR/fixture/managed/managed-main" ]
}

@test "isolation removes GIT_PROTOCOL_FROM_USER so the local-file fixtures build when it is inherited as 0" {
	export GIT_PROTOCOL_FROM_USER=0
	git init -q "$BATS_TEST_TMPDIR/control"
	run git clone -q --bare "$BATS_TEST_TMPDIR/control" "$BATS_TEST_TMPDIR/control.git"
	[ "$status" -ne 0 ]
	[[ "$output" == *"transport 'file' not allowed"* ]]

	harness_isolate_env

	[ -z "${GIT_PROTOCOL_FROM_USER+set}" ]
	harness_make_managed_fixture "$BATS_TEST_TMPDIR/fixture"
	[ -d "$BATS_TEST_TMPDIR/fixture/managed/managed-main" ]
}

@test "rebuilding the shims keeps git linked to the real Git, runnable, and tmux resolving to the shim" {
	real_git=$(readlink "$HARNESS_SHIM_DIR/git")
	[ -n "$real_git" ]
	[ "$real_git" != "$HARNESS_SHIM_DIR/git" ]
	for _ in 1 2 3; do
		harness_build_shims
		[ "$(readlink "$HARNESS_SHIM_DIR/git")" = "$real_git" ]
		[ "$(command -v git)" = "$HARNESS_SHIM_DIR/git" ]
		run git --version
		[ "$status" -eq 0 ]
		[[ "$output" == "git version"* ]]
		[ "$(PATH="$(dirname "$(command -v git)"):/usr/bin:/bin" command -v tmux)" = "$HARNESS_SHIM_DIR/tmux" ]
	done
}

@test "isolation is idempotent" {
	before=$(env | sort)
	harness_isolate_env
	harness_isolate_env
	harness_build_shims
	harness_build_shims

	[ "$(env | sort)" = "$before" ]
	[ "$(printf '%s\n' "$PATH" | tr ':' '\n' | grep -cFx "$HARNESS_SHIM_DIR")" -eq 1 ]
}

@test "stub gh prints the canned pr list for the wto status query and defaults to empty" {
	run harness_gh_status_query
	[ "$status" -eq 0 ]
	[ -z "$output" ]

	printf 'feature/x\t#12\tOPEN\thttps://example.test/pull/12\nfix/y\t#13\tMERGED\thttps://example.test/pull/13\n' >"$WTO_STUB_DIR/gh-pr-list.tsv"
	run harness_gh_status_query
	[ "$status" -eq 0 ]
	[ "${lines[0]}" = "$(printf 'feature/x\t#12\tOPEN\thttps://example.test/pull/12')" ]
	[ "${lines[1]}" = "$(printf 'fix/y\t#13\tMERGED\thttps://example.test/pull/13')" ]
	[ "${#lines[@]}" -eq 2 ]
	run harness_gh_status_query --repo owner/name
	[ "$status" -eq 0 ]
	[ "${#lines[@]}" -eq 2 ]
	[ ! -e "$WTO_STUB_DIR/unexpected.calls" ]
}

@test "stub gh rejects the open-PR chooser query and any other PR list shape as unexpected calls" {
	printf 'feature/x\t#12\tOPEN\thttps://example.test/pull/12\n' >"$WTO_STUB_DIR/gh-pr-list.tsv"

	run harness_gh_open_query
	[ "$status" -eq 97 ]
	[[ "$output" == *"unmodeled invocation"* ]]
	[[ "$output" != *"feature/x"* ]]
	[ -s "$WTO_STUB_DIR/unexpected.calls" ]
	rm "$WTO_STUB_DIR/unexpected.calls"

	run gh pr list --state all --limit 100 --json number,headRefName,state,url --template x
	[ "$status" -eq 97 ]
	run harness_gh_status_query --limit 50
	[ "$status" -eq 97 ]
	run gh pr list --template '{{range .}}{{end}}'
	[ "$status" -eq 97 ]
	[ "$(grep -c '^call$' "$WTO_STUB_DIR/unexpected.calls")" -eq 3 ]
	rm "$WTO_STUB_DIR/unexpected.calls"
}

@test "stub gh answers repo view and pr view only from canned state and reports a fixed version" {
	printf 'main\n' >"$WTO_STUB_DIR/gh-repo-default-branch"
	printf 'feature/x\n' >"$WTO_STUB_DIR/gh-pr-12-head"

	run gh repo view --json defaultBranchRef --template '{{.defaultBranchRef.name}}'
	[ "$status" -eq 0 ]
	[ "$output" = main ]
	run gh pr view 12 --json headRefName --template '{{.headRefName}}'
	[ "$status" -eq 0 ]
	[ "$output" = feature/x ]
	run gh --version
	[ "$status" -eq 0 ]
	[ "${lines[0]}" = 'gh version 0.0.0 (harness stub)' ]
	[ ! -e "$WTO_STUB_DIR/unexpected.calls" ]
}

@test "stub gh records an unsupported invocation, prints it, and exits 97" {
	run gh --bogus 'two words'

	[ "$status" -eq 97 ]
	[[ "$output" == *"unmodeled invocation"* ]]
	[ "$(cat "$WTO_STUB_DIR/unexpected.calls")" = "$(printf 'call\nstub=gh\narg=--bogus\narg=two words')" ]
	rm "$WTO_STUB_DIR/unexpected.calls"
}

@test "stub tmux answers list-sessions and has-session from canned sessions and never needs a server" {
	run tmux list-sessions -F '#S'
	[ "$status" -eq 0 ]
	[ -z "$output" ]

	printf 'alpha\t/work/alpha\nbeta\t/work/beta\n' >"$WTO_STUB_DIR/tmux-sessions.tsv"
	run tmux list-sessions -F '#S'
	[ "$output" = "$(printf 'alpha\nbeta')" ]
	run tmux list-sessions -F "$(printf '#S\t#{session_path}')"
	[ "${lines[1]}" = "$(printf 'beta\t/work/beta')" ]
	run tmux has-session -t beta
	[ "$status" -eq 0 ]
	run tmux has-session -t gamma
	[ "$status" -eq 1 ]
	run tmux -V
	[ "$status" -eq 0 ]
	[ ! -e "$WTO_STUB_DIR/unexpected.calls" ]
}

@test "stub tmux treats an unmodeled command or a newline argument as unexpected" {
	run tmux kill-server
	[ "$status" -eq 97 ]
	run tmux new-session -s "$(printf 'a\nb')"
	[ "$status" -eq 97 ]
	[ "$(cat "$WTO_STUB_DIR/unexpected.calls")" = "$(printf 'call\nstub=tmux\narg=kill-server\ncall with newline argument')" ]
	[ ! -e "$WTO_STUB_DIR/tmux.calls" ]
	rm "$WTO_STUB_DIR/unexpected.calls"
}

@test "stub fzf prints the canned selection, exits 1 without one, and reports a fixed version" {
	run fzf --prompt='x> ' </dev/null
	[ "$status" -eq 1 ]

	printf 'chosen\n' >"$WTO_STUB_DIR/fzf-selection"
	run fzf --prompt='x> ' </dev/null
	[ "$status" -eq 0 ]
	[ "$output" = chosen ]
	run fzf --version
	[ "$status" -eq 0 ]
}

@test "the shim directory holds the stubs and a git link, and is first on PATH" {
	[ "$(command -v gh)" = "$HARNESS_SHIM_DIR/gh" ]
	[ "$(command -v fzf)" = "$HARNESS_SHIM_DIR/fzf" ]
	[ "$(command -v tmux)" = "$HARNESS_SHIM_DIR/tmux" ]
	[ "$(command -v git)" = "$HARNESS_SHIM_DIR/git" ]
	[ "$(dirname "$(command -v git)")" = "$HARNESS_SHIM_DIR" ]
	[ "$(PATH="$(dirname "$(command -v git)"):/usr/bin:/bin" command -v tmux)" = "$HARNESS_SHIM_DIR/tmux" ]
	run git --version
	[ "$status" -eq 0 ]
}

@test "teardown fails a test that ignores an unsupported stub call, and passes a supported one" {
	probe="$BATS_TEST_TMPDIR/probe-unsupported.bats"
	run harness_run_probe "$probe" '	gh --bogus || true'
	[ "$status" -ne 0 ]
	[[ "$output" == *"not ok 1 probe"* ]]
	[[ "$output" == *"arg=--bogus"* ]]

	probe="$BATS_TEST_TMPDIR/probe-supported.bats"
	run harness_run_probe "$probe" '	harness_gh_status_query'
	[ "$status" -eq 0 ]
	[[ "$output" == *"ok 1 probe"* ]]
}

@test "T-DEL-06b recording tmux stub preserves argument boundaries and is used by a real wto status run" {
	harness_assert_tmux_records_new_session
	[ "$(grep -c '^arg=name with spaces$' "$WTO_STUB_DIR/tmux.calls")" -eq 1 ]

	harness_assert_status_uses_recording_tmux
	[ -z "$(ls -A "$TMUX_TMPDIR")" ]
	[ ! -e "$WTO_STUB_DIR/unexpected.calls" ]
}

@test "a checkout and a temporary directory with spaces and shell syntax in their names are never parsed as shell source" {
	mkdir -p "$BATS_TEST_TMPDIR/cwd"
	cd "$BATS_TEST_TMPDIR/cwd"
	checkout="$BATS_TEST_TMPDIR/check out; \$(touch pwned-checkout) \`touch pwned-tick\` 'q'"
	mkdir -p "$checkout"
	cp "$(harness_repo_root)/wto" "$checkout/wto"
	cp -R "$BATS_TEST_DIRNAME" "$checkout/test"

	run harness_run_probe "$BATS_TEST_TMPDIR/probe-paths.bats" "$(harness_paths_probe_body)" \
		"$checkout/test" "$BATS_TEST_TMPDIR/nested tmp; \$(touch pwned-tmp) \"q\""

	[ "$status" -eq 0 ]
	[[ "$output" == *"ok 1 probe"* ]]
	[ -z "$(ls -A "$BATS_TEST_TMPDIR/cwd")" ]
}

@test "a relative WTO_TEST_BIN override passes the whole suite, including the nested checkout-path probe" {
	[ -z "${HARNESS_NESTED_SUITE:-}" ] || skip "this is the nested suite run"

	run harness_run_suite_with_relative_binary

	[ "$status" -eq 0 ]
	[[ "$output" != *"not ok"* ]]
	[[ "$output" == *"ok "*"a checkout and a temporary directory with spaces"* ]]
}

@test "T-DEL-06b negative proof: a failing sentinel in the shim makes the recorded-call assertions fail without any real tmux" {
	run harness_run_probe "$BATS_TEST_TMPDIR/probe-sentinel.bats" "$(harness_tmux_sentinel_probe_body)"

	[ "$status" -ne 0 ]
	[[ "$output" == *"new_session=1 status_run=1"* ]]
	sentinel=$(find "$BATS_TEST_TMPDIR/nested" -name sentinel.called)
	[ -n "$sentinel" ]
	[ "$(cat "$sentinel")" = "sentinel called" ]
	[ ! -e "$(dirname "$sentinel")/tmux.calls" ]
	[ -z "$(find "$BATS_TEST_TMPDIR/nested" -type d -name 'tmux-*')" ]
}

@test "T-DEC-03a identical outputs pass and a declared, allowlisted difference passes" {
	printf 'one\ntwo\n' >"$BATS_TEST_TMPDIR/oracle"
	printf 'one\ntwo\n' >"$BATS_TEST_TMPDIR/candidate"
	assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"

	printf 'removed worktree feature/x\nsame\n' >"$BATS_TEST_TMPDIR/oracle"
	printf 'error: close -y requires -f\nsame\n' >"$BATS_TEST_TMPDIR/candidate"
	declare_divergence DIV-D1 'removed worktree feature/x' 'error: close -y requires -f'
	assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"
}

@test "T-DEC-03a a difference declared with an unknown ID or no ID is rejected" {
	run declare_divergence DIV-X9 'removed worktree feature/x' 'error: close -y requires -f'
	[ "$status" -ne 0 ]
	[[ "$output" == *"DIV-X9"* ]]

	run declare_divergence '' 'removed worktree feature/x' 'error: close -y requires -f'
	[ "$status" -ne 0 ]
	[[ "$output" == *"missing divergence ID"* ]]

	run declare_divergence 'removed worktree feature/x' 'error: close -y requires -f'
	[ "$status" -ne 0 ]
	[[ "$output" == *"missing divergence ID"* ]]

	printf 'removed worktree feature/x\n' >"$BATS_TEST_TMPDIR/oracle"
	printf 'error: close -y requires -f\n' >"$BATS_TEST_TMPDIR/candidate"
	run assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"
	[ "$status" -ne 0 ]
	[[ "$output" == *"unlisted difference at line 1"* ]]
}

@test "T-DEC-03a an unlisted difference, an extra difference beside a listed one, a stale declaration, and a line-count change fail" {
	printf 'one\ntwo\n' >"$BATS_TEST_TMPDIR/oracle"
	printf 'one\nTWO\n' >"$BATS_TEST_TMPDIR/candidate"
	run assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"
	[ "$status" -ne 0 ]
	[[ "$output" == *"unlisted difference at line 2"* ]]

	printf 'removed worktree feature/x\ntwo\n' >"$BATS_TEST_TMPDIR/oracle"
	printf 'error: close -y requires -f\nTWO\n' >"$BATS_TEST_TMPDIR/candidate"
	declare_divergence DIV-D1 'removed worktree feature/x' 'error: close -y requires -f'
	run assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"
	[ "$status" -ne 0 ]
	[[ "$output" == *"unlisted difference at line 2"* ]]
	[[ "$output" != *"unlisted difference at line 1"* ]]

	printf 'one\n' >"$BATS_TEST_TMPDIR/oracle"
	printf 'one\n' >"$BATS_TEST_TMPDIR/candidate"
	declare_divergence DIV-D1 'removed worktree feature/x' 'error: close -y requires -f'
	run assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"
	[ "$status" -ne 0 ]
	[[ "$output" == *"stale declaration DIV-D1"* ]]

	printf 'one\ntwo\n' >"$BATS_TEST_TMPDIR/candidate"
	run assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"
	[ "$status" -ne 0 ]
	[[ "$output" == *"line count differs"* ]]
}

@test "T-DEC-03a a missing oracle or candidate file fails even when the other side is empty" {
	: >"$BATS_TEST_TMPDIR/empty"

	run assert_parity "$BATS_TEST_TMPDIR/missing-oracle" "$BATS_TEST_TMPDIR/empty"
	[ "$status" -ne 0 ]
	[[ "$output" == *"missing or unreadable: $BATS_TEST_TMPDIR/missing-oracle"* ]]

	run assert_parity "$BATS_TEST_TMPDIR/empty" "$BATS_TEST_TMPDIR/missing-candidate"
	[ "$status" -ne 0 ]
	[[ "$output" == *"missing or unreadable: $BATS_TEST_TMPDIR/missing-candidate"* ]]

	run assert_parity "$BATS_TEST_TMPDIR/missing-oracle" "$BATS_TEST_TMPDIR/missing-candidate"
	[ "$status" -ne 0 ]

	assert_parity "$BATS_TEST_TMPDIR/empty" "$BATS_TEST_TMPDIR/empty"
}

@test "T-DEC-03a numeric-looking lines compare as strings, undeclared and against a declaration" {
	printf '01\n' >"$BATS_TEST_TMPDIR/oracle"
	printf '1\n' >"$BATS_TEST_TMPDIR/candidate"
	run assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"
	[ "$status" -ne 0 ]
	[[ "$output" == *"unlisted difference at line 1"* ]]

	printf '1\n' >"$BATS_TEST_TMPDIR/oracle"
	printf '1.0\n' >"$BATS_TEST_TMPDIR/candidate"
	run assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"
	[ "$status" -ne 0 ]
	[[ "$output" == *"unlisted difference at line 1"* ]]

	printf '1.0\n' >"$BATS_TEST_TMPDIR/oracle"
	printf '2\n' >"$BATS_TEST_TMPDIR/candidate"
	declare_divergence DIV-D1 1 2
	run assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"
	[ "$status" -ne 0 ]
	[[ "$output" == *"unlisted difference at line 1"* ]]
	[[ "$output" == *"stale declaration DIV-D1"* ]]

	declare_divergence DIV-D1 1.0 2
	assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"

	printf '01\n' >"$BATS_TEST_TMPDIR/oracle"
	printf '1\n' >"$BATS_TEST_TMPDIR/candidate"
	declare_divergence DIV-D1 01 1
	assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"
}

@test "T-DEC-03a an output file that cannot be read fails naming the file, even beside an empty file" {
	: >"$BATS_TEST_TMPDIR/empty"
	mkdir "$BATS_TEST_TMPDIR/directory"

	run assert_parity "$BATS_TEST_TMPDIR/directory" "$BATS_TEST_TMPDIR/empty"
	[ "$status" -ne 0 ]
	[[ "$output" == *"cannot read output file: $BATS_TEST_TMPDIR/directory"* ]]

	run assert_parity "$BATS_TEST_TMPDIR/empty" "$BATS_TEST_TMPDIR/directory"
	[ "$status" -ne 0 ]
	[[ "$output" == *"cannot read output file: $BATS_TEST_TMPDIR/directory"* ]]

	if [ "$(id -u)" -ne 0 ]; then
		: >"$BATS_TEST_TMPDIR/unreadable"
		chmod 000 "$BATS_TEST_TMPDIR/unreadable"
		run assert_parity "$BATS_TEST_TMPDIR/unreadable" "$BATS_TEST_TMPDIR/empty"
		[ "$status" -ne 0 ]
		[[ "$output" == *"missing or unreadable: $BATS_TEST_TMPDIR/unreadable"* ]]
	fi
}

@test "T-DEC-03a a FIFO in place of an output file is rejected as not a regular file and never blocks" {
	: >"$BATS_TEST_TMPDIR/empty"
	mkfifo "$BATS_TEST_TMPDIR/fifo"

	harness_run_bounded 5 assert_parity "$BATS_TEST_TMPDIR/fifo" "$BATS_TEST_TMPDIR/empty" && status=0 || status=$?
	[ "$status" -ne 0 ]
	[ "$status" -ne 124 ]
	grep -qF "cannot read output file: $BATS_TEST_TMPDIR/fifo (not a regular file)" "$BATS_TEST_TMPDIR/bounded.out"

	harness_run_bounded 5 assert_parity "$BATS_TEST_TMPDIR/empty" "$BATS_TEST_TMPDIR/fifo" && status=0 || status=$?
	[ "$status" -ne 0 ]
	[ "$status" -ne 124 ]
	grep -qF "cannot read output file: $BATS_TEST_TMPDIR/fifo (not a regular file)" "$BATS_TEST_TMPDIR/bounded.out"
}

@test "T-DEC-03a the final-byte scratch file never aliases an input: a nonempty oracle at the old scratch path against an empty candidate fails and stays unchanged" {
	printf 'one\n' >"$BATS_TEST_TMPDIR/last-byte"
	: >"$BATS_TEST_TMPDIR/empty"

	run assert_parity "$BATS_TEST_TMPDIR/last-byte" "$BATS_TEST_TMPDIR/empty"

	[ "$status" -ne 0 ]
	[[ "$output" == *"line count differs"* ]]
	[ "$(cat "$BATS_TEST_TMPDIR/last-byte")" = one ]
	[ "$(wc -c <"$BATS_TEST_TMPDIR/last-byte")" -eq 4 ]
	[ -z "$(find "$BATS_TEST_TMPDIR" -maxdepth 1 -name 'last-byte.*')" ]
}

@test "T-DEC-03a a declaration file that cannot be read fails naming the file" {
	printf 'one\n' >"$BATS_TEST_TMPDIR/oracle"
	printf 'one\n' >"$BATS_TEST_TMPDIR/candidate"
	declare_divergence DIV-D1 a b
	rm "$(harness_declaration_dir)/1.oracle"
	mkdir "$(harness_declaration_dir)/1.oracle"

	run assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"

	[ "$status" -ne 0 ]
	[[ "$output" == *"cannot read file: $(harness_declaration_dir)/1.oracle"* ]]
}

@test "T-DEC-03a a final-newline difference fails in both directions and is not a declarable divergence" {
	printf 'one\n' >"$BATS_TEST_TMPDIR/terminated"
	printf 'one' >"$BATS_TEST_TMPDIR/unterminated"

	run assert_parity "$BATS_TEST_TMPDIR/terminated" "$BATS_TEST_TMPDIR/unterminated"
	[ "$status" -ne 0 ]
	[[ "$output" == *"final newline differs"* ]]

	run assert_parity "$BATS_TEST_TMPDIR/unterminated" "$BATS_TEST_TMPDIR/terminated"
	[ "$status" -ne 0 ]
	[[ "$output" == *"final newline differs"* ]]

	assert_parity "$BATS_TEST_TMPDIR/unterminated" "$BATS_TEST_TMPDIR/unterminated"
	assert_parity "$BATS_TEST_TMPDIR/terminated" "$BATS_TEST_TMPDIR/terminated"
}

@test "T-DEC-03a a declaration holding the U+001C control character matches only the exact pair" {
	fs=$(printf '\034')
	printf 'a%sb\n' "$fs" >"$BATS_TEST_TMPDIR/oracle"
	printf 'c\n' >"$BATS_TEST_TMPDIR/candidate"
	declare_divergence DIV-D1 "a${fs}b" c
	assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"

	printf 'a\n' >"$BATS_TEST_TMPDIR/oracle"
	printf 'b%sc\n' "$fs" >"$BATS_TEST_TMPDIR/candidate"
	declare_divergence DIV-D1 "a${fs}b" c
	run assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"
	[ "$status" -ne 0 ]
	[[ "$output" == *"unlisted difference at line 1"* ]]
	[[ "$output" == *"stale declaration DIV-D1"* ]]

	printf 'a%sb\n' "$fs" >"$BATS_TEST_TMPDIR/oracle"
	printf 'c\n' >"$BATS_TEST_TMPDIR/candidate"
	declare_divergence DIV-D1 a "b${fs}c"
	run assert_parity "$BATS_TEST_TMPDIR/oracle" "$BATS_TEST_TMPDIR/candidate"
	[ "$status" -ne 0 ]
	[[ "$output" == *"unlisted difference at line 1"* ]]
}

@test "T-DEC-03a declare_divergence rejects a newline in any argument, including an ID that embeds an allowlisted one" {
	run declare_divergence $'DIV-D1\nDIV-X9' one two
	[ "$status" -ne 0 ]
	[[ "$output" == *"newline"* ]]
	run declare_divergence DIV-D1 $'one\ntwo' two
	[ "$status" -ne 0 ]
	run declare_divergence DIV-D1 one $'two\nthree'
	[ "$status" -ne 0 ]
	[ ! -e "$(harness_declaration_dir)" ]
}

@test "T-DEC-03a the allowlist equals the divergence IDs of the rust-parity-decisions register" {
	harness_assert_allowlist_matches_contract
	[ "$(harness_allowlist_ids "$(harness_divergence_allowlist)")" = "$(printf 'DIV-D1\nDIV-D2\nDIV-D8a')" ]
}

@test "T-DEC-03a the allowlist check names the missing and extra IDs when either side drifts" {
	spec="$(harness_repo_root)/openspec/specs/rust-parity-decisions/spec.md"
	cp "$(harness_divergence_allowlist)" "$BATS_TEST_TMPDIR/allowlist-extra.txt"
	printf 'DIV-X9\n' >>"$BATS_TEST_TMPDIR/allowlist-extra.txt"
	run harness_assert_allowlist_matches_contract "$BATS_TEST_TMPDIR/allowlist-extra.txt" "$spec"
	[ "$status" -ne 0 ]
	[[ "$output" == *"extra in allowlist: DIV-X9"* ]]

	grep -vx 'DIV-D2' "$(harness_divergence_allowlist)" >"$BATS_TEST_TMPDIR/allowlist-missing.txt"
	run harness_assert_allowlist_matches_contract "$BATS_TEST_TMPDIR/allowlist-missing.txt" "$spec"
	[ "$status" -ne 0 ]
	[[ "$output" == *"missing from allowlist: DIV-D2"* ]]

	grep -v '^| DIV-D8a ' "$spec" >"$BATS_TEST_TMPDIR/spec-less.md"
	run harness_assert_allowlist_matches_contract "$(harness_divergence_allowlist)" "$BATS_TEST_TMPDIR/spec-less.md"
	[ "$status" -ne 0 ]
	[[ "$output" == *"extra in allowlist: DIV-D8a"* ]]
}
