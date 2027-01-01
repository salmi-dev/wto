# POSIX shell helper for the Phase 1 differential and interop gate (issue #16,
# openspec change phase1-differential-interop-gate); loaded with
# `load differential_helper.sh` after test_helper.sh and characterization_helper.sh.
# Policy: AGENTS.md (POSIX sh, no Bash-only constructs, no Python). Every side of
# a run lives in its own subdirectory of the per-test directory with its own
# isolation, shims, stub directory, and fixture; the sides share nothing.

# Each side runs in a subshell that overrides BATS_TEST_TMPDIR on purpose: the
# harness builders derive every path from it.
# shellcheck disable=SC2030,SC2031

# Fixed Git identity and dates, so commits made by the fixture builders have the
# same object names on every side.
differential_git_identity() {
	GIT_AUTHOR_NAME=Test
	GIT_AUTHOR_EMAIL=test@example.com
	GIT_COMMITTER_NAME=Test
	GIT_COMMITTER_EMAIL=test@example.com
	GIT_AUTHOR_DATE='2001-01-01T00:00:00+00:00'
	GIT_COMMITTER_DATE='2001-01-01T00:00:00+00:00'
	export GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL GIT_AUTHOR_DATE GIT_COMMITTER_DATE
}

# Print the scenario table and the interop cell table.
differential_scenarios_file() {
	printf '%s/test/fixtures/phase1-differential-scenarios.txt\n' "$(harness_repo_root)"
}

differential_cells_file() {
	printf '%s/test/fixtures/phase1-interop-cells.txt\n' "$(harness_repo_root)"
}

# Read stdin and replace every occurrence of the text $2 by $3, without treating
# any of them as a pattern (a path is never parsed as shell source or regex).
differential_replace() {
	DIFFERENTIAL_NEEDLE=$1 DIFFERENTIAL_REPLACEMENT=$2 awk '
		BEGIN { needle = ENVIRON["DIFFERENTIAL_NEEDLE"]; repl = ENVIRON["DIFFERENTIAL_REPLACEMENT"]; n = length(needle) }
		{
			line = $0
			out = ""
			while (n > 0 && (i = index(line, needle)) > 0) {
				out = out substr(line, 1, i - 1) repl
				line = substr(line, i + n)
			}
			print out line
		}
	'
}

# Replace the side root $1 (its logical and its physical path) by <ROOT> in
# standard input.
differential_normalize() {
	differential_phys=$(cd "$1" 2>/dev/null && pwd -P) || differential_phys=$1
	differential_replace "$1" '<ROOT>' | differential_replace "$differential_phys" '<ROOT>'
}

# Build the fixture of setup description $1: steps separated by `+`, run in the
# current (side) environment.
#   managed            origin, managed base, main worktree
#   origin             origin only
#   plain              nothing (an empty fixture directory)
#   remote:<b>         origin branch <b>
#   branch:<b>         origin branch <b> and a tracking worktree at <b>
#   dirty:<b>          like branch:<b> plus an untracked file
#   unpushed:<b>       like branch:<b> plus one unpushed commit
#   noupstream:<b>     worktree <b> without upstream
#   session:<n>=<dir>  tmux session <n> whose directory is $FX_BASE/<dir>
#   control            worktree with control characters in its name
differential_build_fixture() {
	differential_steps=$1
	differential_old_ifs=$IFS
	IFS=+
	# shellcheck disable=SC2086 # split on `+` on purpose
	set -- $differential_steps
	IFS=$differential_old_ifs
	for differential_step in "$@"; do
		differential_arg=${differential_step#*:}
		case $differential_step in
			managed) characterization_make_managed ;;
			origin) characterization_make_origin ;;
			plain) ;;
			remote:*) characterization_origin_add_branch "$differential_arg" ;;
			branch:*) characterization_add_branch_worktree "$differential_arg" ;;
			dirty:*) characterization_make_risky dirty "$differential_arg" ;;
			unpushed:*) characterization_make_risky unpushed "$differential_arg" ;;
			noupstream:*) characterization_make_risky no-upstream "$differential_arg" ;;
			session:*) characterization_tmux_session "${differential_arg%%=*}" "$FX_BASE/${differential_arg#*=}" ;;
			control)
				characterization_origin_add_branch feature/ctl &&
					git --git-dir="$FX_BARE" fetch -q origin &&
					git --git-dir="$FX_BARE" worktree add -q -b feature/ctl "$FX_BASE/$(characterization_control_worktree_name)" origin/feature/ctl
				;;
			*)
				printf 'differential: unknown setup step: %s\n' "$differential_step" >&2
				return 1
				;;
		esac || {
			printf 'differential: setup step failed: %s\n' "$differential_step" >&2
			return 1
		}
	done
}

# Prepare the current shell as one isolated side: harness isolation and shims,
# fixed Git identity, plain output, no prompts or network, and the fixture paths.
differential_side_env() {
	harness_isolate_env || return 1
	harness_build_shims || return 1
	WTO_COLOR=never
	GIT_TERMINAL_PROMPT=0
	GIT_SSH_COMMAND=false
	WTO_REAL_GIT=$HARNESS_REAL_GIT
	export WTO_COLOR GIT_TERMINAL_PROMPT GIT_SSH_COMMAND WTO_REAL_GIT
	differential_git_identity
	git config --global user.email test@example.com &&
		git config --global user.name Test || return 1
	characterization_define_paths
	mkdir -p "$FX"
}

# Print the tree under directory $1 (the bare repository excluded): one
# `== <path>` header per entry and the content of each regular file.
differential_tree() {
	[ -d "$1" ] || {
		echo none
		return 0
	}
	(
		cd "$1" || exit 1
		find . -path ./.bare -prune -o -print | LC_ALL=C sort | while IFS= read -r differential_path; do
			if [ -d "$differential_path" ]; then
				printf '== %s/\n' "$differential_path"
			else
				printf '== %s\n' "$differential_path"
				cat "$differential_path"
			fi
		done
	)
}

# Capture every comparison dimension of the current side into directory $1 from
# the repository under $FX/$2, normalizing the side root $3.
differential_capture() {
	differential_out=$1
	differential_repo=$FX/$2
	differential_side_root=$3
	differential_bare=$differential_repo/.bare
	differential_tree "$differential_repo" | differential_normalize "$differential_side_root" >"$differential_out/tree"
	if [ -d "$differential_bare" ]; then
		git --git-dir="$differential_bare" worktree list --porcelain | differential_normalize "$differential_side_root" >"$differential_out/worktrees"
		git --git-dir="$differential_bare" for-each-ref --format='%(refname) %(objectname)' | differential_normalize "$differential_side_root" >"$differential_out/refs"
		git --git-dir="$differential_bare" config --get-regexp '^branch\.' | LC_ALL=C sort | differential_normalize "$differential_side_root" >"$differential_out/upstreams"
	else
		echo none >"$differential_out/worktrees"
		echo none >"$differential_out/refs"
		echo none >"$differential_out/upstreams"
	fi
	if [ -d "$FX_ORIGIN" ]; then
		git --git-dir="$FX_ORIGIN" for-each-ref --format='%(refname) %(objectname)' | differential_normalize "$differential_side_root" >"$differential_out/origin-refs"
	else
		echo none >"$differential_out/origin-refs"
	fi
	for differential_record in tmux.calls:tmux gh.calls:gh fzf.calls:fzf fzf.stdin:fzf-stdin; do
		differential_record_file=$WTO_STUB_DIR/${differential_record%%:*}
		if [ -f "$differential_record_file" ]; then
			differential_normalize "$differential_side_root" <"$differential_record_file" >"$differential_out/${differential_record#*:}"
		else
			echo none >"$differential_out/${differential_record#*:}"
		fi
	done
}

# Derive the parsed JSON dimension from the normalized stdout $1 into $2:
# `n/a` when $3 is not `json`, the `jq -S .` canonical form, or UNPARSEABLE.
DIFFERENTIAL_JQ=$(command -v jq || true)

# Fail clearly when `jq` is missing: the parsed JSON dimension and the DIV-D8a
# expectation cannot be evaluated without it.
differential_require_jq() {
	[ -n "$DIFFERENTIAL_JQ" ] && [ -x "$DIFFERENTIAL_JQ" ] || {
		echo 'differential: jq is required (pinned in mise.toml; run through mise x --)' >&2
		return 1
	}
}

differential_json_dimension() {
	if [ "$3" != json ]; then
		echo n/a >"$2"
	elif ! "${DIFFERENTIAL_JQ:-jq}" -S . <"$1" >"$2" 2>/dev/null; then
		echo UNPARSEABLE >"$2"
	fi
}

# Run the command words "$@" of one step in directory $FX/$differential_exec_cwd
# with the recorded stdin and optional env word. It runs under the bounded runner
# of the harness, so a blocked binary cannot hang the suite.
differential_exec_inner() {
	cd "$FX/$differential_exec_cwd" || return 1
	# shellcheck disable=SC2086 # the optional env word is split on purpose
	env $differential_exec_env "$differential_exec_bin" "$@" <"$differential_exec_in" >"$differential_out/stdout.raw" 2>"$differential_out/stderr.raw"
}

# Run binary $1 in directory $FX/$2 with the comma-separated answers $3 as
# standard input (`-` for none), the optional VAR=value word $4 (`-` for none),
# and the argv words $5 (split on spaces, @ORIGIN@ replaced by the fixture
# origin). The result goes to exit, stdout.raw, and stderr.raw in $differential_out.
differential_exec() {
	differential_exec_words=$(printf '%s\n' "$5" | differential_replace @ORIGIN@ "$FX_ORIGIN")
	differential_exec_in=/dev/null
	if [ "$3" != - ]; then
		printf '%s\n' "$3" | tr , '\n' >"$differential_out/answers"
		differential_exec_in=$differential_out/answers
	fi
	differential_exec_env=$4
	[ "$differential_exec_env" != - ] || differential_exec_env=
	differential_exec_bin=$1
	differential_exec_cwd=$2
	set -f
	# shellcheck disable=SC2086 # the argv words are split on purpose
	set -- $differential_exec_words
	set +f
	differential_exec_status=0
	harness_run_bounded 120 differential_exec_inner "$@" || differential_exec_status=$?
	printf '%s\n' "$differential_exec_status" >"$differential_out/exit"
}

# Run one side in its own subshell with its own BATS_TEST_TMPDIR:
#   differential_side <side> <setup> <base> <json|-> <oracle-bin> <candidate-bin> <env> <stdin> <steps>
# <steps> holds one `<oracle|candidate>|<cwd>|<argv>` line per step; the last
# step is the observed one. <base> is the repository directory under the fixture
# directory that the tree, refs, and upstreams dimensions describe.
differential_side() {
	differential_side_name=$1
	differential_side_setup=$2
	differential_side_base=$3
	differential_side_json=$4
	differential_side_oracle=$5
	differential_side_candidate=$6
	differential_side_envword=$7
	differential_side_stdin=$8
	differential_side_steps=$9
	differential_side_root=$BATS_TEST_TMPDIR/$differential_side_name
	rm -rf "$differential_side_root" && mkdir -p "$differential_side_root/out" || return 1
	printf '%s\n' "$differential_side_steps" >"$differential_side_root/steps"
	(
		BATS_TEST_TMPDIR=$differential_side_root
		export BATS_TEST_TMPDIR
		differential_side_env || exit 1
		differential_build_fixture "$differential_side_setup" || exit 1
		mkdir -p "$differential_side_root/pre" || exit 1
		differential_capture "$differential_side_root/pre" "$differential_side_base" "$differential_side_root"
		differential_out=$differential_side_root/out
		while IFS='|' read -r differential_who differential_cwd differential_argv; do
			case $differential_who in
				oracle) differential_bin=$differential_side_oracle ;;
				candidate) differential_bin=$differential_side_candidate ;;
				*)
					printf 'differential: unknown step binary: %s\n' "$differential_who" >&2
					exit 1
					;;
			esac
			differential_exec "$differential_bin" "$differential_cwd" "$differential_side_stdin" "$differential_side_envword" "$differential_argv"
		done <"$differential_side_root/steps"
		differential_normalize "$differential_side_root" <"$differential_out/stdout.raw" >"$differential_out/stdout"
		differential_normalize "$differential_side_root" <"$differential_out/stderr.raw" >"$differential_out/stderr"
		differential_json_dimension "$differential_out/stdout" "$differential_out/json" "$differential_side_json"
		differential_capture "$differential_out" "$differential_side_base" "$differential_side_root"
		if [ "$(characterization_tmux_socket_count)" -ne 0 ]; then
			echo 'differential: a tmux server socket directory exists' >&2
			exit 1
		fi
		if [ -s "$WTO_STUB_DIR/unexpected.calls" ]; then
			printf 'differential: unsupported stub call on side %s:\n' "$differential_side_name" >&2
			cat "$WTO_STUB_DIR/unexpected.calls" >&2
			exit 1
		fi
	)
}

# Print the values of key $2 in expectation file $1 (`key value` lines).
differential_expect_values() {
	[ -f "$1" ] || return 0
	awk -v key="$2" 'index($0, key " ") == 1 { print substr($0, length(key) + 2) }' "$1"
}

# Print the first value of key $2 in the expectation files $1 and $3 (either side).
differential_expect_any() {
	{
		differential_expect_values "$1" "$2"
		differential_expect_values "$3" "$2"
	} | head -n 1
}

# Print the tmux subcommands recorded in normalized record file $1, comma-separated.
differential_tmux_subcommands() {
	awk '$0 == "call" { want = 1; next } want && /^arg=/ { printf "%s%s", sep, substr($0, 5); sep = ","; want = 0 } END { if (sep == "") printf "none"; print "" }' "$1"
}

# Drop from the tree, worktrees, refs, and upstreams files in directory $1 the
# entries of the excluded branch $2 and path $3 (`-` for none): the entries a
# divergence scenario governs by per-side expectation.
differential_filter_excluded() {
	differential_filter_dir=$1
	for differential_file in tree worktrees refs origin-refs upstreams; do
		cp "$differential_filter_dir/$differential_file" "$differential_filter_dir/$differential_file.filtered"
	done
	if [ "$3" != - ]; then
		awk -v ex="./$3" '
			/^== / { p = substr($0, 4); skip = (p == ex || p == ex "/" || index(p, ex "/") == 1) }
			!skip { print }
		' "$differential_filter_dir/tree" >"$differential_filter_dir/tree.filtered"
		awk -v ex="/$3" '
			BEGIN { RS = ""; ORS = "\n\n" }
			{ n = split($0, l, "\n"); drop = 0; for (i = 1; i <= n; i++) if (substr(l[i], 1, 9) == "worktree ") { p = substr(l[i], 10); if (length(p) >= length(ex) && substr(p, length(p) - length(ex) + 1) == ex) drop = 1 } }
			!drop { print }
		' "$differential_filter_dir/worktrees" >"$differential_filter_dir/worktrees.filtered"
	fi
	if [ "$2" != - ]; then
		awk -v ex="/$2" '{ n = length($1); if (n >= length(ex) && substr($1, n - length(ex) + 1) == ex) next; print }' "$differential_filter_dir/refs" >"$differential_filter_dir/refs.filtered"
		awk -v ex="/$2" '{ n = length($1); if (n >= length(ex) && substr($1, n - length(ex) + 1) == ex) next; print }' "$differential_filter_dir/origin-refs" >"$differential_filter_dir/origin-refs.filtered"
		awk -v ex="branch.$2." 'index($1, ex) != 1 { print }' "$differential_filter_dir/upstreams" >"$differential_filter_dir/upstreams.filtered"
	fi
}

# Compare dimension $3 between the output directories $1 and $2 (the filtered
# file where a divergence scenario excluded entries). Fail naming the dimension.
differential_compare_dimension() {
	differential_left=$1/$3
	differential_right=$2/$3
	[ ! -f "$1/$3.filtered" ] || differential_left=$1/$3.filtered
	[ ! -f "$2/$3.filtered" ] || differential_right=$2/$3.filtered
	cmp -s "$differential_left" "$differential_right" || {
		printf 'differential: dimension %s differs (left %s, right %s)\n' "$3" "$1" "$2" >&2
		diff "$differential_left" "$differential_right" >&2
		return 1
	}
}

# Write to $2 the tmux record $1 without its `list-sessions` calls.
differential_tmux_without_list_sessions() {
	awk '
		function flush() { if (rec != "" && first != "list-sessions") printf "%s", rec; rec = ""; first = ""; n = 0 }
		$0 == "call" { flush(); rec = $0 "\n"; n = 0; next }
		{ n++; rec = rec $0 "\n"; if (n == 1) first = substr($0, 5) }
		END { flush() }
	' "$1" >"$2"
	[ -s "$2" ] || echo none >"$2"
}

# Compare every dimension of the output directories $1 and $2 except the
# comma-separated list $3 of dimensions governed by a per-side expectation.
# The read-only `status` (command words $4) does not make the same number of
# `list-sessions` calls in both binaries, which is not user-visible and not a
# contract assertion: for `status` only those calls are dropped from the tmux
# record before it is compared, every other tmux call is still compared.
differential_compare_all() {
	for differential_dim in exit stdout stderr json tree worktrees refs origin-refs upstreams tmux gh fzf fzf-stdin; do
		case ,$3, in
			*,"$differential_dim",*) continue ;;
		esac
		if [ "$differential_dim" = tmux ]; then
			case $4 in
				status | status\ *)
					differential_tmux_without_list_sessions "$1/tmux" "$1/tmux.filtered"
					differential_tmux_without_list_sessions "$2/tmux" "$2/tmux.filtered"
					;;
			esac
		fi
		differential_compare_dimension "$1" "$2" "$differential_dim" || return 1
	done
}

# Print standard input with hexadecimal object names of 7 or more digits replaced
# by <HASH> and every control character replaced by `?`, so that an exact stream
# expectation is a plain text file and does not pin an abbreviated commit name.
differential_exact_view() {
	LC_ALL=C sed -e 's/[0-9a-f]\{7,\}/<HASH>/g' -e 's/[[:cntrl:]]/?/g'
}

# Succeed when file $1 (a normalized stream) equals expectation text file $2 in
# the exact view; print a diff naming $3 otherwise.
differential_assert_exact() {
	differential_exact_view <"$1" >"$BATS_TEST_TMPDIR/exact.actual" || return 1
	differential_exact_view <"$2" >"$BATS_TEST_TMPDIR/exact.expected" || return 1
	if ! cmp -s "$BATS_TEST_TMPDIR/exact.actual" "$BATS_TEST_TMPDIR/exact.expected"; then
		printf 'differential: %s differs from its expectation file %s\n' "$3" "$2" >&2
		diff "$BATS_TEST_TMPDIR/exact.expected" "$BATS_TEST_TMPDIR/exact.actual" >&2
		return 1
	fi
}

# Check the decoded control-character worktree name and path of the JSON stdout
# $1 (jq -j decodes the escapes): both must equal the raw bytes of the name.
differential_assert_decoded_control_name() {
	printf '%s' "$(characterization_control_worktree_name)" >"$BATS_TEST_TMPDIR/ctl.expected" &&
		printf '<ROOT>/fx/managed/%s' "$(characterization_control_worktree_name)" >"$BATS_TEST_TMPDIR/ctl.expected.path" &&
		"$DIFFERENTIAL_JQ" -j '.worktrees[] | select(.branch == "feature/ctl") | .name' "$1" >"$BATS_TEST_TMPDIR/ctl.actual" &&
		"$DIFFERENTIAL_JQ" -j '.worktrees[] | select(.branch == "feature/ctl") | .path' "$1" >"$BATS_TEST_TMPDIR/ctl.actual.path" &&
		[ -s "$BATS_TEST_TMPDIR/ctl.actual" ] &&
		cmp -s "$BATS_TEST_TMPDIR/ctl.expected" "$BATS_TEST_TMPDIR/ctl.actual" &&
		cmp -s "$BATS_TEST_TMPDIR/ctl.expected.path" "$BATS_TEST_TMPDIR/ctl.actual.path"
}

# Succeed when the state dimensions of output directory $1 (tree, worktrees,
# refs, origin refs, upstreams) equal the ones captured before the step.
differential_assert_unchanged() {
	for differential_state_dim in tree worktrees refs origin-refs upstreams; do
		cmp -s "${1%/out}/pre/$differential_state_dim" "$1/$differential_state_dim" || {
			printf 'differential: dimension %s changed in a run that must not mutate\n' "$differential_state_dim" >&2
			diff "${1%/out}/pre/$differential_state_dim" "$1/$differential_state_dim" >&2
			return 1
		}
	done
}

# Succeed when the expectation file $1 holds a key line for each dimension of
# the comma-separated list $2 that it declares divergent: exit for `exit`,
# stdout_exact or stdout_empty for `stdout` (likewise `stderr`), tmux_record for
# `tmux`, and json for `json`. A divergent dimension without its per-side key
# would accept any output, so it is an error.
differential_assert_dimensions_expected() {
	for differential_dim in $(printf '%s\n' "$2" | tr , ' '); do
		case $differential_dim in
			exit) differential_pattern='^exit ' ;;
			stdout) differential_pattern='^(stdout_exact |stdout_empty$)' ;;
			stderr) differential_pattern='^(stderr_exact |stderr_empty$)' ;;
			tmux) differential_pattern='^tmux_record ' ;;
			json) differential_pattern='^json ' ;;
			*) differential_pattern='^-never-matches-$' ;;
		esac
		grep -Eq -- "$differential_pattern" "$1" || {
			printf 'differential: %s declares divergent dimension %s without a per-side expectation\n' "$1" "$differential_dim" >&2
			return 1
		}
	done
}

# Check output directory $1 against expectation file $2 (lines `key value`).
# Every dimension the file declares divergent must carry its own key.
differential_check_expectation() {
	differential_check_dir=$1
	[ -f "$2" ] || {
		printf 'differential: expectation file is missing: %s\n' "$2" >&2
		return 1
	}
	differential_expect_dir=$(dirname "$2")
	differential_assert_dimensions_expected "$2" "$(differential_expect_values "$2" diverges | head -n 1)" || return 1
	while IFS= read -r differential_line; do
		differential_key=${differential_line%% *}
		differential_value=${differential_line#* }
		case $differential_key in
			exit) [ "$(cat "$differential_check_dir/exit")" = "$differential_value" ] ;;
			stdout_exact) differential_assert_exact "$differential_check_dir/stdout" "$differential_expect_dir/$differential_value" stdout ;;
			stderr_exact) differential_assert_exact "$differential_check_dir/stderr" "$differential_expect_dir/$differential_value" stderr ;;
			stdout_empty) [ ! -s "$differential_check_dir/stdout" ] ;;
			stderr_empty) [ ! -s "$differential_check_dir/stderr" ] ;;
			branch_exists) awk -v want="refs/heads/$differential_value" '$1 == want { f = 1 } END { exit !f }' "$differential_check_dir/refs" ;;
			branch_missing) ! awk -v want="refs/heads/$differential_value" '$1 == want { f = 1 } END { exit !f }' "$differential_check_dir/refs" ;;
			path_exists) grep -Fxq -- "== ./$differential_value/" "$differential_check_dir/tree" ;;
			path_missing) ! grep -Fxq -- "== ./$differential_value/" "$differential_check_dir/tree" ;;
			tmux_record) cmp -s "$differential_check_dir/tmux" "$differential_expect_dir/$differential_value" ;;
			unchanged) differential_assert_unchanged "$differential_check_dir" ;;
			json) case $differential_value in
				unparseable) [ "$(cat "$differential_check_dir/json")" = UNPARSEABLE ] ;;
				parseable) [ "$(cat "$differential_check_dir/json")" != UNPARSEABLE ] && [ "$(cat "$differential_check_dir/json")" != n/a ] ;;
				decoded_control_name) [ "$(cat "$differential_check_dir/json")" != UNPARSEABLE ] && differential_assert_decoded_control_name "$differential_check_dir/stdout" ;;
				*) false ;;
			esac ;;
			divergence | diverges | exclude_branch | exclude_path) true ;;
			*)
				printf 'differential: unknown expectation key: %s\n' "$differential_key" >&2
				return 1
				;;
		esac || {
			printf 'differential: expectation failed (%s): %s\n' "$differential_check_dir" "$differential_line" >&2
			return 1
		}
	done <"$2"
}

# Load scenario row $1 of the scenario table into the DIFFERENTIAL_ROW_* variables.
differential_load_row() {
	# shellcheck disable=SC2034 # MATRIX and DIV document the row and are not read here
	while IFS='|' read -r DIFFERENTIAL_ROW_ID DIFFERENTIAL_ROW_BASE DIFFERENTIAL_ROW_SETUP DIFFERENTIAL_ROW_CWD DIFFERENTIAL_ROW_STDIN DIFFERENTIAL_ROW_ENV DIFFERENTIAL_ROW_ARGV DIFFERENTIAL_ROW_MATRIX DIFFERENTIAL_ROW_DIV DIFFERENTIAL_ROW_CLASS; do
		case $DIFFERENTIAL_ROW_ID in '' | '#'*) continue ;; esac
		[ "$DIFFERENTIAL_ROW_ID" != "$1" ] || return 0
	done <"$(differential_scenarios_file)"
	printf 'differential: no scenario row: %s\n' "$1" >&2
	return 1
}

# Succeed when file $1 holds every fixed string of the remaining arguments.
differential_assert_contains() {
	differential_assert_file=$1
	shift
	for differential_assert_text in "$@"; do
		grep -Fq -- "$differential_assert_text" "$differential_assert_file" || {
			printf 'differential: %s lacks: %s\n' "$differential_assert_file" "$differential_assert_text" >&2
			return 1
		}
	done
}

# Check the contract row kind $2 (help, agent, version) on output directory $1,
# for a binary whose expected version is $3: exit 0, an empty stderr, and the
# pinned strings (R-GRM-09), not stdout byte equality.
differential_contract_check() {
	[ "$(cat "$1/exit")" = 0 ] && [ ! -s "$1/stderr" ] || {
		printf 'differential: contract row needs exit 0 and empty stderr in %s\n' "$1" >&2
		return 1
	}
	case $2 in
		version) [ "$(cat "$1/stdout")" = "$3" ] ;;
		help) differential_assert_contains "$1/stdout" 'wto v'"$3"' - WorkTree Organizer' 'wto [status] [--format table|json]' 'wto init [directory]' 'wto new [-y] <branch> [--from <branch>]' ;;
		agent) differential_assert_contains "$1/stdout" 'wto status --format json' 'wto init <directory>' 'wto clone --yes <git-url> <directory>' 'wto new --yes <branch> [--from <origin-branch>]' 'wto close --yes <branch|#PR|main>' ;;
		*)
			printf 'differential: unknown contract kind: %s\n' "$2" >&2
			return 1
			;;
	esac
}

# Check the divergence declaration of the loaded scenario row before anything
# runs: a `div` row names exactly one ID of test/divergences.txt and a row of any
# other class names none; a `div` row has an oracle and a candidate expectation
# file that each repeat that ID and declare the same divergent dimensions and
# exclusions; a row of another class has no expectation file.
differential_validate_row_divergence() {
	differential_expect_dir=$(harness_repo_root)/test/fixtures/phase1-expectations
	differential_expect_oracle=$differential_expect_dir/$DIFFERENTIAL_ROW_ID.oracle
	differential_expect_candidate=$differential_expect_dir/$DIFFERENTIAL_ROW_ID.candidate
	if [ "$DIFFERENTIAL_ROW_CLASS" != div ]; then
		[ "$DIFFERENTIAL_ROW_DIV" = - ] && [ ! -e "$differential_expect_oracle" ] && [ ! -e "$differential_expect_candidate" ] || {
			printf 'differential: row %s is not a div row but names a divergence or has expectation files\n' "$DIFFERENTIAL_ROW_ID" >&2
			return 1
		}
		return 0
	fi
	harness_allowlist_ids "$(harness_divergence_allowlist)" | grep -Fxq -- "$DIFFERENTIAL_ROW_DIV" || {
		printf 'differential: row %s names a divergence that is not on the allowlist: %s\n' "$DIFFERENTIAL_ROW_ID" "$DIFFERENTIAL_ROW_DIV" >&2
		return 1
	}
	for differential_expect_file in "$differential_expect_oracle" "$differential_expect_candidate"; do
		[ -f "$differential_expect_file" ] || {
			printf 'differential: row %s lacks expectation file %s\n' "$DIFFERENTIAL_ROW_ID" "$differential_expect_file" >&2
			return 1
		}
		[ "$(differential_expect_values "$differential_expect_file" divergence)" = "$DIFFERENTIAL_ROW_DIV" ] || {
			printf 'differential: %s does not declare divergence %s\n' "$differential_expect_file" "$DIFFERENTIAL_ROW_DIV" >&2
			return 1
		}
	done
	for differential_expect_key in diverges exclude_branch exclude_path; do
		[ "$(differential_expect_values "$differential_expect_oracle" "$differential_expect_key")" = "$(differential_expect_values "$differential_expect_candidate" "$differential_expect_key")" ] || {
			printf 'differential: row %s expectation files disagree on %s\n' "$DIFFERENTIAL_ROW_ID" "$differential_expect_key" >&2
			return 1
		}
	done
	differential_require_no_mutation_expectation "$differential_expect_candidate" "$DIFFERENTIAL_ROW_DIV" "$DIFFERENTIAL_ROW_ARGV"
}

# DIV-D1 (`close -y`): the candidate side must promise no mutation, i.e. its
# expectation file $1 carries `unchanged all` (divergence $2, argv $3). Other
# divergences and commands need no such line.
differential_require_no_mutation_expectation() {
	case $2 in DIV-D1) ;; *) return 0 ;; esac
	case $3 in 'close '*' -y '* | 'close -y'*) ;; *) return 0 ;; esac
	[ "$(differential_expect_values "$1" unchanged)" = all ] || {
		printf 'differential: %s must declare the line: unchanged all (DIV-D1 candidate: no mutation)\n' "$1" >&2
		return 1
	}
}

# Run scenario row $1 on the oracle binary $2 and the candidate binary $3, each
# on its own side, then compare by the row's class:
#   cmp       every dimension is compared across the sides
#   contract  each side is checked against the pinned contract strings
#   div       each side is checked against its expectation file
#             (test/fixtures/phase1-expectations/<row>.oracle|.candidate) and every
#             dimension not listed as `diverges` is compared, with the excluded
#             branch and path removed from the state dimensions
differential_run_row() {
	differential_require_jq && differential_load_row "$1" && differential_validate_row_divergence || return 1
	differential_json=-
	case $DIFFERENTIAL_ROW_ARGV in *json*) differential_json=json ;; esac
	differential_step_oracle="oracle|$DIFFERENTIAL_ROW_CWD|$DIFFERENTIAL_ROW_ARGV"
	differential_step_candidate="candidate|$DIFFERENTIAL_ROW_CWD|$DIFFERENTIAL_ROW_ARGV"
	differential_side "oracle-side" "$DIFFERENTIAL_ROW_SETUP" "$DIFFERENTIAL_ROW_BASE" "$differential_json" "$2" "$3" "$DIFFERENTIAL_ROW_ENV" "$DIFFERENTIAL_ROW_STDIN" "$differential_step_oracle" || return 1
	differential_side "candidate-side" "$DIFFERENTIAL_ROW_SETUP" "$DIFFERENTIAL_ROW_BASE" "$differential_json" "$2" "$3" "$DIFFERENTIAL_ROW_ENV" "$DIFFERENTIAL_ROW_STDIN" "$differential_step_candidate" || return 1
	differential_o=$BATS_TEST_TMPDIR/oracle-side/out
	differential_c=$BATS_TEST_TMPDIR/candidate-side/out
	case $DIFFERENTIAL_ROW_CLASS in
		cmp) differential_compare_all "$differential_o" "$differential_c" '' "$DIFFERENTIAL_ROW_ARGV" ;;
		contract-*)
			differential_kind=${DIFFERENTIAL_ROW_CLASS#contract-}
			differential_contract_check "$differential_o" "$differential_kind" "$(harness_shell_expected_version)" &&
				differential_contract_check "$differential_c" "$differential_kind" "$VERSION"
			;;
		div)
			differential_expect_dir=$(harness_repo_root)/test/fixtures/phase1-expectations
			differential_check_expectation "$differential_o" "$differential_expect_dir/$1.oracle" &&
				differential_check_expectation "$differential_c" "$differential_expect_dir/$1.candidate" || return 1
			differential_diverges=$(differential_expect_any "$differential_expect_dir/$1.oracle" diverges "$differential_expect_dir/$1.candidate")
			differential_ex_branch=$(differential_expect_any "$differential_expect_dir/$1.oracle" exclude_branch "$differential_expect_dir/$1.candidate")
			differential_ex_path=$(differential_expect_any "$differential_expect_dir/$1.oracle" exclude_path "$differential_expect_dir/$1.candidate")
			differential_filter_excluded "$differential_o" "${differential_ex_branch:--}" "${differential_ex_path:--}"
			differential_filter_excluded "$differential_c" "${differential_ex_branch:--}" "${differential_ex_path:--}"
			differential_compare_all "$differential_o" "$differential_c" "$differential_diverges" "$DIFFERENTIAL_ROW_ARGV"
			;;
		*)
			printf 'differential: unknown row class: %s\n' "$DIFFERENTIAL_ROW_CLASS" >&2
			return 1
			;;
	esac
}

# Succeed when the candidate binary ($WTO) is a different binary than the shell
# oracle; otherwise the calling test skips.
differential_has_candidate() {
	[ "$WTO" != "$(harness_repo_root)/wto" ]
}

# Self-check of the runner after a row ran (GATE-16-01a): the two sides have
# different roots, bare repositories, and stub directories, and the normalized
# records hold the placeholder and no side root.
differential_assert_separate_sides() {
	[ -d "$BATS_TEST_TMPDIR/oracle-side/fx/managed/.bare" ] && [ -d "$BATS_TEST_TMPDIR/candidate-side/fx/managed/.bare" ] || return 1
	[ -d "$BATS_TEST_TMPDIR/oracle-side/stub" ] && [ -d "$BATS_TEST_TMPDIR/candidate-side/stub" ] || return 1
	[ ! -e "$BATS_TEST_TMPDIR/oracle-side/out/candidate-side" ] || return 1
	! grep -Fq "$BATS_TEST_TMPDIR/oracle-side" "$BATS_TEST_TMPDIR/oracle-side/out/tree" || return 1
	! grep -Fq "$BATS_TEST_TMPDIR/candidate-side" "$BATS_TEST_TMPDIR/candidate-side/out/tmux" || return 1
	grep -Fq '<ROOT>' "$BATS_TEST_TMPDIR/oracle-side/out/tmux" &&
		grep -Fq '<ROOT>' "$BATS_TEST_TMPDIR/candidate-side/out/tree"
}

# Load interop cell $1 into the DIFFERENTIAL_CELL_* variables.
differential_load_cell() {
	while IFS='|' read -r DIFFERENTIAL_CELL_ID DIFFERENTIAL_CELL_DIRECTION DIFFERENTIAL_CELL_BASE DIFFERENTIAL_CELL_SETUP DIFFERENTIAL_CELL_PCWD DIFFERENTIAL_CELL_PARGV DIFFERENTIAL_CELL_CCWD DIFFERENTIAL_CELL_CARGV; do
		case $DIFFERENTIAL_CELL_ID in '' | '#'*) continue ;; esac
		[ "$DIFFERENTIAL_CELL_ID" != "$1" ] || return 0
	done <"$(differential_cells_file)"
	printf 'differential: no interop cell: %s\n' "$1" >&2
	return 1
}

# Run interop cell $1: the producer then the consumer on one fixture, and the
# same sequence entirely on the producer's binary on a third fixture; the
# consumer's observed result and the state dimensions must match the reference.
# Arguments: cell, shell binary, candidate binary.
differential_run_cell() {
	differential_require_jq && differential_load_cell "$1" || return 1
	case $DIFFERENTIAL_CELL_DIRECTION in
		shell-to-candidate)
			differential_producer=oracle
			differential_consumer=candidate
			;;
		candidate-to-shell)
			differential_producer=candidate
			differential_consumer=oracle
			;;
		*)
			printf 'differential: unknown direction: %s\n' "$DIFFERENTIAL_CELL_DIRECTION" >&2
			return 1
			;;
	esac
	differential_json=-
	case $DIFFERENTIAL_CELL_CARGV in *json*) differential_json=json ;; esac
	differential_cell_steps="$differential_producer|$DIFFERENTIAL_CELL_PCWD|$DIFFERENTIAL_CELL_PARGV
$differential_consumer|$DIFFERENTIAL_CELL_CCWD|$DIFFERENTIAL_CELL_CARGV"
	differential_ref_steps="$differential_producer|$DIFFERENTIAL_CELL_PCWD|$DIFFERENTIAL_CELL_PARGV
$differential_producer|$DIFFERENTIAL_CELL_CCWD|$DIFFERENTIAL_CELL_CARGV"
	differential_side cell "$DIFFERENTIAL_CELL_SETUP" "$DIFFERENTIAL_CELL_BASE" "$differential_json" "$2" "$3" - - "$differential_cell_steps" || return 1
	differential_side reference "$DIFFERENTIAL_CELL_SETUP" "$DIFFERENTIAL_CELL_BASE" "$differential_json" "$2" "$3" - - "$differential_ref_steps" || return 1
	differential_compare_all "$BATS_TEST_TMPDIR/cell/out" "$BATS_TEST_TMPDIR/reference/out" '' "$DIFFERENTIAL_CELL_CARGV"
}

# Self-check of the comparator (GATE-16-01a): a tampered copy of the oracle
# output must fail naming the refs and the tree dimensions, and worktree `.git`
# pointer files must hold the root placeholder.
differential_assert_detects_difference() {
	differential_tamper=$BATS_TEST_TMPDIR/tampered
	rm -rf "$differential_tamper" && cp -R "$BATS_TEST_TMPDIR/oracle-side/out" "$differential_tamper" || return 1
	grep -Fq 'gitdir: <ROOT>/fx/managed/.bare/worktrees/' "$BATS_TEST_TMPDIR/oracle-side/out/tree" || return 1
	printf 'refs/heads/tampered 0000\n' >>"$differential_tamper/refs"
	differential_tamper_message=$(differential_compare_dimension "$BATS_TEST_TMPDIR/oracle-side/out" "$differential_tamper" refs 2>&1) && return 1
	case $differential_tamper_message in *'dimension refs differs'*) ;; *) return 1 ;; esac
	printf 'tampered\n' >>"$differential_tamper/tree"
	differential_tamper_message=$(differential_compare_dimension "$BATS_TEST_TMPDIR/oracle-side/out" "$differential_tamper" tree 2>&1) && return 1
	case $differential_tamper_message in *'dimension tree differs'*) ;; *) return 1 ;; esac
}

# Build a scratch root $1 whose one parity spec quotes a test name that no
# @test has, and whose scenario table and cell table are empty, then run the
# audit there: it must exit 1 and print the ID and the name (GATE-16-04a).
differential_audit_unknown_name_probe() {
	mkdir -p "$1/test/fixtures" "$1/openspec/specs/rust-parity-x" "$1/openspec/specs/rust-parity-traceability" &&
		cp "$(harness_repo_root)/test/phase1_matrix_audit.sh" "$1/test/" &&
		printf '### Requirement: R-X-01\n- T-X-01a · existing · "no such test name"\n' >"$1/openspec/specs/rust-parity-x/spec.md" &&
		printf '| NG-01 | x |\n' >"$1/openspec/specs/rust-parity-traceability/spec.md" &&
		printf '@test "T-X-02a other" {\n' >"$1/test/other.bats" &&
		: >"$1/test/fixtures/phase1-differential-scenarios.txt" &&
		: >"$1/test/fixtures/phase1-interop-cells.txt" &&
		: >"$1/test/phase1_differential.bats" &&
		: >"$1/test/phase1_interop.bats" &&
		sh "$1/test/phase1_matrix_audit.sh"
}

# Self-check of the divergence guards (GATE-16-01c), on synthetic rows and
# directories: an unlisted ID, a class mismatch, a divergent dimension without a
# per-side key, an exact stream mismatch, a mutation in a no-mutation run, a
# wrongly decoded control name, and a non-`list-sessions` tmux difference on
# `status` must all fail, while the tolerated forms must pass.
differential_assert_divergence_guards() {
	differential_guard=$BATS_TEST_TMPDIR/guards
	rm -rf "$differential_guard" && mkdir -p "$differential_guard/x/out" "$differential_guard/x/pre" "$differential_guard/y/out" || return 1
	DIFFERENTIAL_ROW_ID=guard-row DIFFERENTIAL_ROW_CLASS=div DIFFERENTIAL_ROW_DIV=DIV-X9
	differential_validate_row_divergence 2>/dev/null && return 1
	DIFFERENTIAL_ROW_CLASS=cmp DIFFERENTIAL_ROW_DIV=DIV-D1
	differential_validate_row_divergence 2>/dev/null && return 1
	printf 'diverges stdout,exit\nexit 0\n' >"$differential_guard/no-stdout-key"
	differential_assert_dimensions_expected "$differential_guard/no-stdout-key" stdout,exit 2>/dev/null && return 1
	printf 'diverges stdout,exit\nexit 0\nstdout_empty\n' >"$differential_guard/with-keys"
	differential_assert_dimensions_expected "$differential_guard/with-keys" stdout,exit || return 1
	printf 'one\n' >"$differential_guard/actual"
	printf 'two\n' >"$differential_guard/expected"
	differential_assert_exact "$differential_guard/actual" "$differential_guard/expected" guard 2>/dev/null && return 1
	printf 'HEAD is now at abc1234 init\n' >"$differential_guard/actual"
	printf 'HEAD is now at 1234567 init\n' >"$differential_guard/expected"
	differential_assert_exact "$differential_guard/actual" "$differential_guard/expected" guard || return 1
	for differential_state_dim in tree worktrees refs origin-refs upstreams; do
		printf 'same\n' >"$differential_guard/x/pre/$differential_state_dim"
		printf 'same\n' >"$differential_guard/x/out/$differential_state_dim"
	done
	differential_assert_unchanged "$differential_guard/x/out" || return 1
	printf 'mutated\n' >"$differential_guard/x/out/upstreams"
	differential_assert_unchanged "$differential_guard/x/out" 2>/dev/null && return 1
	printf 'divergence DIV-D1\nexit 1\n' >"$differential_guard/no-unchanged"
	differential_require_no_mutation_expectation "$differential_guard/no-unchanged" DIV-D1 'close -y feature/d' 2>/dev/null && return 1
	printf 'divergence DIV-D1\nexit 1\nunchanged all\n' >"$differential_guard/with-unchanged"
	differential_require_no_mutation_expectation "$differential_guard/with-unchanged" DIV-D1 'close -y feature/d' || return 1
	differential_require_no_mutation_expectation "$differential_guard/no-unchanged" DIV-D2 'new -y feature/s' || return 1
	printf '{"worktrees":[{"branch":"feature/ctl","name":"ctl","path":"<ROOT>/fx/managed/ctl"}]}\n' >"$differential_guard/wrong.json"
	differential_assert_decoded_control_name "$differential_guard/wrong.json" && return 1
	printf 'call\narg=list-sessions\ncall\narg=has-session\n' >"$differential_guard/x/out/tmux"
	printf 'call\narg=has-session\n' >"$differential_guard/y/out/tmux"
	differential_tmux_without_list_sessions "$differential_guard/x/out/tmux" "$differential_guard/x/out/tmux.filtered"
	differential_tmux_without_list_sessions "$differential_guard/y/out/tmux" "$differential_guard/y/out/tmux.filtered"
	cmp -s "$differential_guard/x/out/tmux.filtered" "$differential_guard/y/out/tmux.filtered" || return 1
	printf 'call\narg=new-session\n' >"$differential_guard/y/out/tmux"
	differential_tmux_without_list_sessions "$differential_guard/y/out/tmux" "$differential_guard/y/out/tmux.filtered"
	! cmp -s "$differential_guard/x/out/tmux.filtered" "$differential_guard/y/out/tmux.filtered"
}
