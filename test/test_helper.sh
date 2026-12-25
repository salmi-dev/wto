# POSIX shell helper for the Bats suites; loaded with `load test_helper.sh`.
# Policy: AGENTS.md (POSIX sh, no Bash-only constructs). Bats supplies
# BATS_TEST_DIRNAME and BATS_TEST_TMPDIR, used here as plain variables.

# Print the repository root (the directory above test/).
harness_repo_root() {
	(cd "$BATS_TEST_DIRNAME/.." && pwd -P)
}

# Succeed when $1 is exactly one MAJOR.MINOR.PATCH line.
harness_is_semver() {
	case $1 in
		*'
'*)
			return 1
			;;
	esac
	printf '%s\n' "$1" | grep -Exq '[0-9]+\.[0-9]+\.[0-9]+'
}

# Print $1 as an absolute path against the current directory (its directory
# is canonicalized when it exists).
harness_absolute_path() {
	harness_dir=$(dirname "$1")
	if harness_resolved=$(cd "$harness_dir" 2>/dev/null && pwd -P); then
		printf '%s/%s\n' "$harness_resolved" "$(basename "$1")"
	else
		printf '%s/%s\n' "$PWD" "$1"
	fi
}

# Print the absolute path of the binary under test: WTO_TEST_BIN when set,
# otherwise the shell wto at the repository root. A relative WTO_TEST_BIN is
# resolved against the current directory. An unusable path fails, naming it.
harness_resolve_binary() {
	if [ -n "${WTO_TEST_BIN:-}" ]; then
		harness_bin=$WTO_TEST_BIN
		harness_source=WTO_TEST_BIN
		case $harness_bin in
			/*) ;;
			*) harness_bin=$(harness_absolute_path "$harness_bin") ;;
		esac
	else
		harness_bin=$(harness_repo_root)/wto
		harness_source=default
	fi
	if [ ! -f "$harness_bin" ] || [ ! -x "$harness_bin" ]; then
		printf 'harness: binary under test is not an executable file: %s (source: %s)\n' "$harness_bin" "$harness_source" >&2
		return 1
	fi
	printf '%s\n' "$harness_bin"
}

# Print the version held by file $1, which must contain exactly one line (no
# extra or trailing blank lines; command substitution would hide them).
harness_read_version_file() {
	harness_record_count=$(awk 'END { print NR }' "$1") || return 1
	if [ "$harness_record_count" -gt 1 ]; then
		printf 'harness: version file must hold exactly one line, found %s: %s\n' "$harness_record_count" "$1" >&2
		return 1
	fi
	cat "$1"
}

# Print the expected version of the shell wto: the tracked test/expected-version
# file of this checkout, ignoring WTO_TEST_BIN and WTO_TEST_EXPECTED_VERSION.
# A missing or malformed file fails, naming it.
harness_shell_expected_version() {
	harness_shell_file=$(harness_repo_root)/test/expected-version
	if [ ! -f "$harness_shell_file" ]; then
		printf 'harness: expected version file is missing: %s\n' "$harness_shell_file" >&2
		return 1
	fi
	harness_shell_version=$(harness_read_version_file "$harness_shell_file") || return 1
	if ! harness_is_semver "$harness_shell_version"; then
		printf 'harness: expected version is not MAJOR.MINOR.PATCH: %s (source: %s)\n' "$harness_shell_version" "$harness_shell_file" >&2
		return 1
	fi
	printf '%s\n' "$harness_shell_version"
}

# Print the expected version: WTO_TEST_EXPECTED_VERSION when set, otherwise the
# tracked test/expected-version file (only when no WTO_TEST_BIN override is
# selected). Never read from wto or from the binary under test. A missing,
# empty, multi-line, or malformed value fails, naming its source.
harness_expected_version() {
	if [ -n "${WTO_TEST_EXPECTED_VERSION+set}" ]; then
		harness_version=$WTO_TEST_EXPECTED_VERSION
		harness_source=WTO_TEST_EXPECTED_VERSION
	elif [ -n "${WTO_TEST_BIN:-}" ]; then
		echo 'harness: WTO_TEST_EXPECTED_VERSION must be provided when WTO_TEST_BIN is set' >&2
		return 1
	else
		harness_source=$(harness_repo_root)/test/expected-version
		if [ ! -f "$harness_source" ]; then
			printf 'harness: expected version file is missing: %s\n' "$harness_source" >&2
			return 1
		fi
		harness_version=$(harness_read_version_file "$harness_source") || return 1
	fi
	if [ -z "$harness_version" ]; then
		printf 'harness: expected version is empty (source: %s)\n' "$harness_source" >&2
		return 1
	fi
	if ! harness_is_semver "$harness_version"; then
		printf 'harness: expected version is not MAJOR.MINOR.PATCH: %s (source: %s)\n' "$harness_version" "$harness_source" >&2
		return 1
	fi
	printf '%s\n' "$harness_version"
}

# Run snippet $1 in a fresh `sh` with this helper loaded. The remaining
# arguments become the positional parameters $1, $2, ... of the snippet, so a
# caller passes paths as arguments and keeps the snippet text static (a path is
# never parsed as shell source). Self-tests use it to exercise helper functions
# under a POSIX shell with a chosen environment.
harness_in_sh() {
	# shellcheck disable=SC2016 # the inner sh expands its own variables
	env BATS_TEST_DIRNAME="$BATS_TEST_DIRNAME" BATS_TEST_TMPDIR="$BATS_TEST_TMPDIR" \
		sh -c '. "$BATS_TEST_DIRNAME/test_helper.sh" && harness_snippet=$1 && shift && eval "$harness_snippet"' sh "$@"
}

# Create a scratch repository root $1 holding a copy of this helper and, when a
# second argument is given, test/expected-version containing it.
harness_make_fake_root() {
	mkdir -p "$1/test" &&
		cp "$BATS_TEST_DIRNAME/test_helper.sh" "$1/test/test_helper.sh" &&
		{ [ "$#" -lt 2 ] || printf '%s\n' "$2" >"$1/test/expected-version"; }
}

# Print the path of the bats executable running the suite, or fail.
harness_find_bats() {
	command -v bats || {
		echo 'harness: bats executable not found on PATH' >&2
		return 1
	}
}

# Succeed when root $1 has a test/expected-version equal to the VERSION= line of
# its wto (the release bump must update both files together).
harness_assert_version_file_matches_wto() {
	harness_wto_version=$(sed -n 's/^VERSION=//p' "$1/wto")
	harness_file_version=$(harness_read_version_file "$1/test/expected-version") || return 1
	if [ -z "$harness_wto_version" ] || [ "$harness_wto_version" != "$harness_file_version" ]; then
		printf 'harness: test/expected-version (%s) differs from VERSION= in wto (%s)\n' "$harness_file_version" "$harness_wto_version" >&2
		return 1
	fi
}

# Succeed when $1 is a path inside the per-test temporary directory.
harness_path_inside_test_tmp() {
	case $1 in
		"$BATS_TEST_TMPDIR"/*) return 0 ;;
	esac
	return 1
}

# Confine HOME, XDG_*, TMPDIR, tmux, and Git configuration to the per-test
# temporary directory. Idempotent: it only creates what is missing.
# Git command-scope configuration (GIT_CONFIG_COUNT/KEY_n/VALUE_n/PARAMETERS/
# GIT_CONFIG), repository-location variables (including the object directory
# and common directory), the template directory (it can install hooks into
# fixture repositories), the GIT_TRACE* outputs (they can append to an
# inherited path), GIT_ALLOW_PROTOCOL (a restrictive value forbids the
# local-file transport the fixtures clone and fetch through), and
# GIT_PROTOCOL_FROM_USER (0 marks the transport as not user-initiated, which
# forbids the user-restricted protocols) are removed, because ignoring the
# global and system files alone would not stop them from reaching Git or from writing outside the test
# directory.
harness_isolate_env() {
	[ -n "${HARNESS_REAL_HOME+set}" ] || HARNESS_REAL_HOME=${HOME:-}
	harness_home_root=$BATS_TEST_TMPDIR
	mkdir -p "$harness_home_root/home" "$harness_home_root/config" "$harness_home_root/data" \
		"$harness_home_root/cache" "$harness_home_root/state" "$harness_home_root/runtime" \
		"$harness_home_root/tmux" "$harness_home_root/tmp" "$harness_home_root/stub" || return 1
	chmod 700 "$harness_home_root/runtime"

	eval "$(env | awk -F= '/^GIT_(CONFIG_(KEY|VALUE)_[0-9]+|TRACE[A-Za-z0-9_]*)=/ { print "unset " $1 }')"
	eval "$(env | awk -F= '/^XDG_[A-Za-z0-9_]*=/ && $1 !~ /^XDG_(CONFIG_HOME|DATA_HOME|CACHE_HOME|STATE_HOME|RUNTIME_DIR|CONFIG_DIRS|DATA_DIRS)$/ { print "unset " $1 }')"
	unset GIT_CONFIG GIT_CONFIG_PARAMETERS GIT_CONFIG_COUNT GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_COMMON_DIR GIT_TEMPLATE_DIR GIT_ALLOW_PROTOCOL GIT_PROTOCOL_FROM_USER TMUX TMUX_PANE

	HOME=$harness_home_root/home
	XDG_CONFIG_HOME=$harness_home_root/config
	XDG_DATA_HOME=$harness_home_root/data
	XDG_CACHE_HOME=$harness_home_root/cache
	XDG_STATE_HOME=$harness_home_root/state
	XDG_RUNTIME_DIR=$harness_home_root/runtime
	XDG_CONFIG_DIRS=$harness_home_root/config
	XDG_DATA_DIRS=$harness_home_root/data
	TMUX_TMPDIR=$harness_home_root/tmux
	TMPDIR=$harness_home_root/tmp
	GIT_CONFIG_GLOBAL=$harness_home_root/home/gitconfig
	GIT_CONFIG_NOSYSTEM=1
	export HOME XDG_CONFIG_HOME XDG_DATA_HOME XDG_CACHE_HOME XDG_STATE_HOME XDG_RUNTIME_DIR \
		XDG_CONFIG_DIRS XDG_DATA_DIRS TMUX_TMPDIR TMPDIR GIT_CONFIG_GLOBAL GIT_CONFIG_NOSYSTEM
	[ -e "$GIT_CONFIG_GLOBAL" ] || : >"$GIT_CONFIG_GLOBAL"
}

# Create the per-test shim directory (stub symlinks plus a git link to the real
# Git, resolved before PATH changes), the stub state directory WTO_STUB_DIR, and
# put the shim directory first on PATH. Idempotent: the real Git is recorded in
# HARNESS_REAL_GIT on the first call and kept, so a rebuild (when `git` already
# resolves to the shim link) leaves the link pointing at the real Git.
harness_build_shims() {
	HARNESS_SHIM_DIR=$BATS_TEST_TMPDIR/shims
	if [ -z "${HARNESS_REAL_GIT:-}" ]; then
		HARNESS_REAL_GIT=$(command -v git) || {
			echo 'harness: git not found on PATH' >&2
			return 1
		}
		case $HARNESS_REAL_GIT in
			"$HARNESS_SHIM_DIR"/*)
				echo 'harness: git resolves to the shim directory before the real Git was recorded' >&2
				HARNESS_REAL_GIT=
				return 1
				;;
		esac
	fi
	WTO_STUB_DIR=$BATS_TEST_TMPDIR/stub
	export WTO_STUB_DIR
	mkdir -p "$HARNESS_SHIM_DIR" "$WTO_STUB_DIR" || return 1
	for harness_tool in gh fzf tmux; do
		ln -sf "$(harness_repo_root)/test/stubs/$harness_tool" "$HARNESS_SHIM_DIR/$harness_tool" || return 1
	done
	ln -sf "$HARNESS_REAL_GIT" "$HARNESS_SHIM_DIR/git" || return 1
	case :$PATH: in
		:"$HARNESS_SHIM_DIR":*) ;;
		*)
			PATH=$HARNESS_SHIM_DIR:$PATH
			export PATH
			;;
	esac
}

# Replace shim $1 with a copy of executable $2, atomically (the shim entry is
# never absent), so the replacement is what PATH resolves first.
harness_replace_shim() {
	cp "$2" "$HARNESS_SHIM_DIR/$1.replacement" &&
		mv -f "$HARNESS_SHIM_DIR/$1.replacement" "$HARNESS_SHIM_DIR/$1"
}

# Run the PR query `wto status` issues through the shim gh: `gh pr list "$@"
# --state all ...`, so a caller may pass `--repo <name>` as arguments.
harness_gh_status_query() {
	gh pr list "$@" --state all --limit 100 --json number,headRefName,state,url \
		--template '{{range .}}{{printf "%s\t#%v\t%s\t%s\n" .headRefName .number .state .url}}{{end}}'
}

# Run the open-PR query of the `wto new` branch chooser through the shim gh.
# The stub has no fixture for it, so the call is unexpected.
harness_gh_open_query() {
	gh pr list --state open --limit 100 --json number,headRefName,updatedAt \
		--template '{{range .}}{{printf "%s\t%v\t%s\n" .headRefName .number .updatedAt}}{{end}}'
}

# Run the Git template hook scenario: a scratch template holds the tracked
# static hook fixture, which reports through the exported HARNESS_HOOK_MARKER
# path (a path is never written into the hook source). A control commit before
# the isolation runs the hook and writes the trace; after the isolation a managed
# fixture runs no hook and writes no trace.
harness_template_hook_scenario() {
	harness_hook_template=$BATS_TEST_TMPDIR/external-template
	HARNESS_HOOK_MARKER=$BATS_TEST_TMPDIR/hook-ran
	harness_hook_trace=$BATS_TEST_TMPDIR/trace-output
	mkdir -p "$harness_hook_template/hooks" &&
		cp "$(harness_repo_root)/test/fixtures/git-template-post-commit-hook" "$harness_hook_template/hooks/post-commit" || return 1
	export HARNESS_HOOK_MARKER GIT_TEMPLATE_DIR="$harness_hook_template" GIT_TRACE="$harness_hook_trace" GIT_TRACE2="$harness_hook_trace" GIT_TRACE_SETUP="$harness_hook_trace"
	(
		git init -q "$BATS_TEST_TMPDIR/control" &&
			git -C "$BATS_TEST_TMPDIR/control" -c user.email=test@example.com -c user.name=Test commit -q --allow-empty -m control
	) 2>/dev/null || return 1
	[ -e "$HARNESS_HOOK_MARKER" ] && [ -s "$harness_hook_trace" ] || {
		echo 'harness: the control commit did not run the hook and write the trace' >&2
		return 1
	}
	rm "$HARNESS_HOOK_MARKER" "$harness_hook_trace" || return 1
	harness_isolate_env || return 1
	[ -z "${GIT_TEMPLATE_DIR+set}${GIT_TRACE+set}${GIT_TRACE2+set}${GIT_TRACE_SETUP+set}" ] || return 1
	harness_make_managed_fixture "$BATS_TEST_TMPDIR/fixture" || return 1
	[ ! -e "$HARNESS_HOOK_MARKER" ] && [ ! -e "$harness_hook_trace" ]
}

# Print the record block the tmux stub writes for the argument vector "$@".
harness_tmux_record_block() {
	printf 'call\n'
	for harness_arg in "$@"; do
		printf 'arg=%s\n' "$harness_arg"
	done
}

# Succeed when $WTO_STUB_DIR/tmux.calls holds one record that is exactly the
# stub's block for the argument vector "$@".
harness_tmux_calls_contain() {
	harness_tmux_record_block "$@" >"$BATS_TEST_TMPDIR/expected-tmux.record"
	[ -f "$WTO_STUB_DIR/tmux.calls" ] || return 1
	awk '
		NR == FNR { want = want $0 "\n"; next }
		$0 == "call" { if (rec == want) found = 1; rec = "" }
		{ rec = rec $0 "\n" }
		END { if (rec == want) found = 1; exit !found }
	' "$BATS_TEST_TMPDIR/expected-tmux.record" "$WTO_STUB_DIR/tmux.calls"
}

# T-DEL-06b (a): invoking the shim tmux with a spaced session name is recorded
# with argument boundaries preserved.
harness_assert_tmux_records_new_session() {
	"$HARNESS_SHIM_DIR/tmux" new-session -d -s 'name with spaces' || return 1
	harness_tmux_calls_contain new-session -d -s 'name with spaces'
}

# Create a minimal wto-managed repository layout under $1 (a bare clone plus a
# main worktree at $1/managed/managed-main).
harness_make_managed_fixture() {
	git init -q "$1/src" &&
		git -C "$1/src" config user.email test@example.com &&
		git -C "$1/src" config user.name Test &&
		printf 'hello\n' >"$1/src/README.md" &&
		git -C "$1/src" add README.md &&
		git -C "$1/src" commit -q -m init &&
		git -C "$1/src" branch -M main &&
		git clone -q --bare "$1/src" "$1/origin.git" &&
		mkdir -p "$1/managed" &&
		git clone -q --bare "$1/origin.git" "$1/managed/.bare" &&
		git --git-dir="$1/managed/.bare" config remote.origin.fetch '+refs/heads/*:refs/remotes/origin/*' &&
		git --git-dir="$1/managed/.bare" fetch -q origin --prune &&
		git --git-dir="$1/managed/.bare" update-ref -d refs/heads/main &&
		git --git-dir="$1/managed/.bare" worktree add -q -b main "$1/managed/managed-main" origin/main
}

# T-DEL-06b (b): an actual `wto status` run through the PATH-replacing pattern of
# the existing tests reaches the stub tmux (recorded list-sessions call), and no
# real tmux server socket directory appears under TMUX_TMPDIR.
harness_assert_status_uses_recording_tmux() {
	case $(command -v tmux) in
		"$HARNESS_SHIM_DIR"/*) ;;
		*)
			echo 'harness: tmux does not resolve to the shim directory' >&2
			return 1
			;;
	esac
	harness_make_managed_fixture "$BATS_TEST_TMPDIR/status-fixture" || return 1
	printf 'work\t%s\n' "$BATS_TEST_TMPDIR/status-fixture/managed/managed-main" >"$WTO_STUB_DIR/tmux-sessions.tsv"
	(cd "$BATS_TEST_TMPDIR/status-fixture/managed" &&
		env WTO_COLOR=never PATH="$(dirname "$(command -v git)"):/usr/bin:/bin" "$WTO" status >/dev/null) || return 1
	harness_tmux_calls_contain list-sessions -F "$(printf '#S\t#{session_path}')" || return 1
	for harness_socket_dir in "$TMUX_TMPDIR"/tmux-*; do
		if [ -e "$harness_socket_dir" ]; then
			printf 'harness: a tmux server socket directory exists: %s\n' "$harness_socket_dir" >&2
			return 1
		fi
	done
}

# Write a throwaway Bats probe $1 whose single test runs body $2 after the
# normal harness setup, and run it with the bats that runs the suite. The probe
# loads the helper from test directory $3 (default: BATS_TEST_DIRNAME) and the
# nested run keeps its temporary directory under $4 (default:
# $BATS_TEST_TMPDIR/nested). Both directories reach the probe through
# environment variables, so the generated source is static and a path is never
# parsed as shell source. When WTO_TEST_BIN is set, the probe receives the
# already-resolved absolute binary ($WTO) and the expected version ($VERSION),
# so a relative override still resolves in the nested run.
harness_run_probe() {
	harness_probe_test_dir=${3:-$BATS_TEST_DIRNAME}
	harness_probe_tmp_dir=${4:-$BATS_TEST_TMPDIR/nested}
	{
		cat <<'SETUP'
setup() {
	BATS_TEST_DIRNAME=$HARNESS_PROBE_TEST_DIR
	load "$HARNESS_PROBE_TEST_DIR/test_helper.sh"
	harness_setup
}

SETUP
		printf '@test "probe" {\n%s\n}\n' "$2"
	} >"$1" || return 1
	mkdir -p "$harness_probe_tmp_dir" || return 1
	harness_probe_bats=$(harness_find_bats) || return 1
	if [ -n "${WTO_TEST_BIN:-}" ]; then
		env HARNESS_PROBE_TEST_DIR="$harness_probe_test_dir" TMPDIR="$harness_probe_tmp_dir" \
			WTO_TEST_BIN="$WTO" WTO_TEST_EXPECTED_VERSION="$VERSION" \
			"$harness_probe_bats" --no-tempdir-cleanup "$1"
	else
		env HARNESS_PROBE_TEST_DIR="$harness_probe_test_dir" TMPDIR="$harness_probe_tmp_dir" \
			"$harness_probe_bats" --no-tempdir-cleanup "$1"
	fi
}

# Run the whole suite (`bats test`) from the repository root against the binary
# `./wto`, a path relative to that directory, with the expected version of the
# shell wto. HARNESS_NESTED_SUITE marks the nested run, so the test that calls
# this function skips itself there instead of recursing.
harness_run_suite_with_relative_binary() {
	harness_suite_bats=$(harness_find_bats) || return 1
	harness_suite_version=$(harness_shell_expected_version) || return 1
	harness_suite_tmp=$BATS_TEST_TMPDIR/nested-suite
	mkdir -p "$harness_suite_tmp" || return 1
	(
		cd "$(harness_repo_root)" &&
			env WTO_TEST_BIN=./wto WTO_TEST_EXPECTED_VERSION="$harness_suite_version" \
				HARNESS_NESTED_SUITE=1 TMPDIR="$harness_suite_tmp" "$harness_suite_bats" test
	)
}

# Print the body of the T-DEL-06b negative-proof probe: it replaces the shim
# tmux with the tracked failing sentinel, checks that tmux still resolves inside
# the shim directory, and runs the same assertions as the positive test.
harness_tmux_sentinel_probe_body() {
	cat <<'BODY'
	harness_replace_shim tmux "$BATS_TEST_DIRNAME/fixtures/fake-tmux-sentinel"
	case "$(command -v tmux)" in
		"$HARNESS_SHIM_DIR"/*) ;;
		*) false ;;
	esac
	new_session=0
	status_run=0
	harness_assert_tmux_records_new_session || new_session=1
	harness_assert_status_uses_recording_tmux || status_run=1
	echo "new_session=$new_session status_run=$status_run"
	[ "$new_session$status_run" = 00 ]
BODY
}

# Print the body of the probe that checks a checkout and a temporary directory
# whose names hold spaces and shell syntax: setup, the shim and tmux assertions,
# and the real `wto status` run must all work there.
harness_paths_probe_body() {
	cat <<'BODY'
	checkout=$(cd "$HARNESS_PROBE_TEST_DIR/.." && pwd -P)
	[ "$REPO_ROOT" = "$checkout" ]
	harness_path_inside_test_tmp "$HOME"
	[ "$(harness_in_sh 'unset WTO_TEST_BIN; harness_resolve_binary')" = "$checkout/wto" ]
	harness_assert_tmux_records_new_session
	harness_assert_status_uses_recording_tmux
	[ ! -e "$WTO_STUB_DIR/unexpected.calls" ]
BODY
}

# Path of the divergence allowlist.
harness_divergence_allowlist() {
	printf '%s/test/divergences.txt\n' "$(harness_repo_root)"
}

# Print the IDs of allowlist file $1 (comments and blank lines ignored), sorted.
harness_allowlist_ids() {
	grep -vE '^[[:space:]]*(#|$)' "$1" | sort -u
}

# Print the DIV- row IDs of divergence register file $1, sorted.
harness_contract_divergence_ids() {
	sed -n 's/^| \(DIV-[A-Za-z0-9]*\) .*/\1/p' "$1" | sort -u
}

# Succeed when the allowlist ($1, default test/divergences.txt) holds exactly the
# divergence IDs of the contract register ($2, default the rust-parity-decisions
# spec); otherwise print the missing and extra IDs.
harness_assert_allowlist_matches_contract() {
	harness_allow_file=${1:-$(harness_divergence_allowlist)}
	harness_spec_file=${2:-$(harness_repo_root)/openspec/specs/rust-parity-decisions/spec.md}
	[ -f "$harness_allow_file" ] || {
		printf 'harness: allowlist not found: %s\n' "$harness_allow_file" >&2
		return 1
	}
	[ -f "$harness_spec_file" ] || {
		printf 'harness: divergence register not found: %s\n' "$harness_spec_file" >&2
		return 1
	}
	harness_allowlist_ids "$harness_allow_file" >"$BATS_TEST_TMPDIR/allowlist.ids"
	harness_contract_divergence_ids "$harness_spec_file" >"$BATS_TEST_TMPDIR/contract.ids"
	[ -s "$BATS_TEST_TMPDIR/contract.ids" ] || {
		printf 'harness: no DIV- rows found in %s\n' "$harness_spec_file" >&2
		return 1
	}
	harness_missing=$(comm -13 "$BATS_TEST_TMPDIR/allowlist.ids" "$BATS_TEST_TMPDIR/contract.ids")
	harness_extra=$(comm -23 "$BATS_TEST_TMPDIR/allowlist.ids" "$BATS_TEST_TMPDIR/contract.ids")
	if [ -n "$harness_missing" ] || [ -n "$harness_extra" ]; then
		printf 'harness: allowlist differs from the contract register\n  missing from allowlist: %s\n  extra in allowlist: %s\n' \
			"$(printf '%s' "$harness_missing" | tr '\n' ' ')" "$(printf '%s' "$harness_extra" | tr '\n' ' ')" >&2
		return 1
	fi
}

# Kill process $1 and all its descendants, children first.
harness_kill_tree() {
	for harness_tree_child in $(pgrep -P "$1" 2>/dev/null); do
		harness_kill_tree "$harness_tree_child"
	done
	kill -KILL "$1" 2>/dev/null
}

# Run command $2... in the background with stdin closed and stdout and stderr
# captured in $BATS_TEST_TMPDIR/bounded.out, for at most $1 seconds. Return the
# command's status, or 124 after killing it (and any child it started) when the
# limit passes, so a command that blocks forever can never hang the suite.
harness_run_bounded() {
	harness_bound_seconds=$1
	shift
	"$@" >"$BATS_TEST_TMPDIR/bounded.out" 2>&1 </dev/null &
	harness_bound_pid=$!
	harness_bound_elapsed=0
	while kill -0 "$harness_bound_pid" 2>/dev/null; do
		if [ "$harness_bound_elapsed" -ge "$harness_bound_seconds" ]; then
			harness_kill_tree "$harness_bound_pid"
			wait "$harness_bound_pid" 2>/dev/null
			return 124
		fi
		sleep 1
		harness_bound_elapsed=$((harness_bound_elapsed + 1))
	done
	wait "$harness_bound_pid"
}

# Directory holding the declarations of the next assert_parity call. Declaration
# N is three files, N.id, N.oracle, and N.candidate, each holding its value as
# one line, so no byte value is reserved as a field separator.
harness_declaration_dir() {
	printf '%s/divergences.declared\n' "$BATS_TEST_TMPDIR"
}

# Declare one approved difference: declare_divergence <ID> <oracle-line>
# <candidate-line>. The ID must be on the allowlist and no argument may contain a
# newline; the declaration is kept for the next assert_parity call.
declare_divergence() {
	if [ "$#" -ne 3 ] || [ -z "$1" ]; then
		echo 'declare_divergence: usage: declare_divergence <ID> <oracle-line> <candidate-line> (missing divergence ID)' >&2
		return 1
	fi
	case $1$2$3 in
		*'
'*)
			echo 'declare_divergence: an argument contains a newline' >&2
			return 1
			;;
	esac
	if ! harness_allowlist_ids "$(harness_divergence_allowlist)" | grep -Fxq -- "$1"; then
		printf 'declare_divergence: divergence ID is not on the allowlist: %s\n' "$1" >&2
		return 1
	fi
	harness_declaration_path=$(harness_declaration_dir)
	mkdir -p "$harness_declaration_path" || return 1
	harness_declaration_number=1
	while [ -e "$harness_declaration_path/$harness_declaration_number.id" ]; do
		harness_declaration_number=$((harness_declaration_number + 1))
	done
	printf '%s\n' "$1" >"$harness_declaration_path/$harness_declaration_number.id" &&
		printf '%s\n' "$2" >"$harness_declaration_path/$harness_declaration_number.oracle" &&
		printf '%s\n' "$3" >"$harness_declaration_path/$harness_declaration_number.candidate"
}

# Print `newline` when file $1 is empty or its last byte is a newline, and
# `none` otherwise. A read failure fails, naming the file. The last byte goes
# through a uniquely named scratch file and od, so a trailing NUL byte is not
# mistaken for no byte and the scratch file can never be an input file.
harness_final_newline_state() {
	harness_last_byte_file=$(mktemp "$BATS_TEST_TMPDIR/last-byte.XXXXXX") || {
		echo 'assert_parity: cannot create a scratch file' >&2
		return 1
	}
	if ! tail -c 1 "$1" >"$harness_last_byte_file"; then
		rm -f "$harness_last_byte_file"
		printf 'assert_parity: cannot read output file: %s\n' "$1" >&2
		return 1
	fi
	if [ ! -s "$harness_last_byte_file" ]; then
		rm -f "$harness_last_byte_file"
		echo newline
		return 0
	fi
	harness_last_byte_hex=$(od -An -tx1 "$harness_last_byte_file")
	harness_od_status=$?
	rm -f "$harness_last_byte_file"
	if [ "$harness_od_status" -ne 0 ]; then
		printf 'assert_parity: cannot read output file: %s\n' "$1" >&2
		return 1
	fi
	case $harness_last_byte_hex in
		0a | " 0a") echo newline ;;
		*) echo none ;;
	esac
}

# Compare oracle file $1 with candidate file $2 against the declarations
# (see assert_parity). Paths and the declaration directory reach awk through
# environment variables, never through program text.
harness_compare_outputs() {
	for harness_output_file in "$1" "$2"; do
		if [ ! -r "$harness_output_file" ]; then
			printf 'assert_parity: output file is missing or unreadable: %s\n' "$harness_output_file" >&2
			return 1
		fi
		if [ ! -f "$harness_output_file" ]; then
			printf 'assert_parity: cannot read output file: %s (not a regular file)\n' "$harness_output_file" >&2
			return 1
		fi
	done
	harness_parity_ok=0
	harness_oracle_final=$(harness_final_newline_state "$1") || return 1
	harness_candidate_final=$(harness_final_newline_state "$2") || return 1
	if [ "$harness_oracle_final" != "$harness_candidate_final" ]; then
		printf 'final newline differs: oracle ends with %s, candidate ends with %s\n' "$harness_oracle_final" "$harness_candidate_final"
		harness_parity_ok=1
	fi
	harness_declaration_path=$(harness_declaration_dir)
	harness_declaration_count=0
	while [ -e "$harness_declaration_path/$((harness_declaration_count + 1)).id" ]; do
		harness_declaration_count=$((harness_declaration_count + 1))
	done
	env LC_ALL=C HARNESS_ORACLE_FILE="$1" HARNESS_CANDIDATE_FILE="$2" \
		HARNESS_DECLARATION_DIR="$harness_declaration_path" HARNESS_DECLARATION_COUNT="$harness_declaration_count" \
		awk '
		function read_failure(file) {
			printf "assert_parity: cannot read file: %s\n", file > "/dev/stderr"
			exit 2
		}
		function first_line(file,   line, status) {
			line = ""
			status = getline line < file
			if (status < 1) read_failure(file)
			close(file)
			return line ""
		}
		function read_lines(file, into,   line, count, status) {
			count = 0
			while ((status = getline line < file) > 0) into[++count] = line ""
			if (status < 0) read_failure(file)
			close(file)
			return count
		}
		BEGIN {
			n = ENVIRON["HARNESS_DECLARATION_COUNT"] + 0
			dir = ENVIRON["HARNESS_DECLARATION_DIR"]
			for (k = 1; k <= n; k++) {
				id[k] = first_line(dir "/" k ".id")
				declared_oracle[k] = first_line(dir "/" k ".oracle")
				declared_candidate[k] = first_line(dir "/" k ".candidate")
			}
			o = read_lines(ENVIRON["HARNESS_ORACLE_FILE"], oracle)
			c = read_lines(ENVIRON["HARNESS_CANDIDATE_FILE"], candidate)
			if (o != c) {
				printf "line count differs: oracle %d, candidate %d\n", o, c
				exit 1
			}
			for (i = 1; i <= o; i++) {
				if (oracle[i] == candidate[i]) continue
				matched = 0
				for (k = 1; k <= n; k++) {
					if (declared_oracle[k] == oracle[i] && declared_candidate[k] == candidate[i]) {
						used[k] = 1
						matched = 1
						break
					}
				}
				if (!matched) {
					printf "unlisted difference at line %d:\n  oracle:    %s\n  candidate: %s\n", i, oracle[i], candidate[i]
					bad = 1
				}
			}
			for (k = 1; k <= n; k++) {
				if (!used[k]) {
					printf "stale declaration %s matches no difference:\n  oracle:    %s\n  candidate: %s\n", id[k], declared_oracle[k], declared_candidate[k]
					bad = 1
				}
			}
			exit bad
		}' || harness_parity_ok=1
	return "$harness_parity_ok"
}

# Compare oracle stdout file $1 with candidate stdout file $2 line by line. Both
# files must exist; their final-newline state must match; the line counts must
# match; every differing pair must equal exactly a declared difference; and a
# declared difference that matches no pair is stale and fails. The declarations
# are consumed by the call.
assert_parity() {
	if [ "$#" -ne 2 ]; then
		echo 'assert_parity: usage: assert_parity <oracle-file> <candidate-file>' >&2
		return 1
	fi
	harness_compare_outputs "$1" "$2"
	harness_parity_status=$?
	rm -rf "$(harness_declaration_dir)"
	return "$harness_parity_status"
}

# Print $1 single-quoted for POSIX shell, with any embedded single quote
# escaped as '\'' (the standard POSIX quoting trick): the inverse of shell
# word-splitting, so a value with spaces or shell metacharacters survives
# being rebuilt into one command string.
harness_quote_one() {
	harness_quoted_body=$(printf '%s' "$1" | sed "s/'/'\\\\''/g")
	printf "'%s'" "$harness_quoted_body"
}

# Print "$@" joined into one space-separated, POSIX-shell-quoted command
# string (each argument independently quoted by harness_quote_one), for a
# command runner (`script -c`) that only accepts a single string.
harness_quote_command() {
	harness_quoted_command=
	for harness_quote_arg in "$@"; do
		harness_quoted_command="$harness_quoted_command $(harness_quote_one "$harness_quote_arg")"
	done
	printf '%s' "$harness_quoted_command"
}

# Locate the `script` executable (util-linux), used to allocate a
# pseudo-terminal for the PTY Bats tests (T-TTY-01b/c, T-TTY-02c):
# `WTO_PTY_SCRIPT`, when set, names an absolute path to a `script`-compatible
# binary directly (for a developer image whose normal `PATH` has none;
# `PATH` itself is left untouched, so a value here never widens what the
# program under test can see on `PATH`); otherwise `command -v script` (the
# expected case on CI and a normal host). Fails, naming the problem, when
# neither resolves to an executable file.
harness_find_script() {
	if [ -n "${WTO_PTY_SCRIPT:-}" ]; then
		if [ -f "$WTO_PTY_SCRIPT" ] && [ -x "$WTO_PTY_SCRIPT" ]; then
			printf '%s\n' "$WTO_PTY_SCRIPT"
			return 0
		fi
		printf 'harness: WTO_PTY_SCRIPT is not an executable file: %s\n' "$WTO_PTY_SCRIPT" >&2
		return 1
	fi
	command -v script || {
		echo 'harness: script executable not found on PATH (set WTO_PTY_SCRIPT to an absolute path on a developer image with none)' >&2
		return 1
	}
}

# Run "$@" under a pseudo-terminal allocated by `script` (util-linux), so the
# program under test observes isatty(stdout) == true (R-TTY-01/R-TTY-02's
# terminal branch): prints the program's own stdout and stderr (not any of
# script's own session-log text; the log file is /dev/null) and returns the
# program's own exit status (`-e`/`--return`). No test writes to the
# allocated terminal's input side or resizes it (NG-06): this only makes the
# program under test believe stdout is a terminal.
#
# `script -c` runs the command through `$SHELL` (util-linux), so `SHELL` is
# pinned to `/bin/sh` for this one invocation: a non-POSIX login shell (for
# example zsh with a `zshenv` that edits `PATH`) would otherwise override the
# isolated `PATH` the harness/characterization setup just built, defeating
# the stub/shim isolation those helpers rely on. `sh -c` reads no startup
# file, so this does not reintroduce the same hazard.
harness_run_under_pty() {
	harness_pty_script=$(harness_find_script) || return 1
	harness_pty_command=$(harness_quote_command "$@") || return 1
	SHELL=/bin/sh "$harness_pty_script" -qec "$harness_pty_command" /dev/null
}

# Per-test setup for every suite: resolve the binary and expected version, then
# isolate the environment and install the stubs.
# shellcheck disable=SC2034 # REPO_ROOT, WTO, and VERSION are read by the Bats tests.
harness_setup() {
	REPO_ROOT=$(harness_repo_root)
	WTO=$(harness_resolve_binary) || return 1
	VERSION=$(harness_expected_version) || return 1
	harness_isolate_env || return 1
	harness_build_shims || return 1
}

# Per-test teardown, defined for every suite that loads this helper (Bats looks
# `teardown` up after the test runs): fails the test when a stub recorded an
# unsupported invocation, even if the caller ignored the stub's exit status.
harness_teardown() {
	if [ -n "${WTO_STUB_DIR:-}" ] && [ -s "$WTO_STUB_DIR/unexpected.calls" ]; then
		printf 'harness: unsupported stub invocation(s) recorded in %s:\n' "$WTO_STUB_DIR/unexpected.calls" >&2
		cat "$WTO_STUB_DIR/unexpected.calls" >&2
		return 1
	fi
}

teardown() {
	harness_teardown
}
