# POSIX shell helper for test/characterization.bats (issue #10); loaded with
# `load characterization_helper.sh` after test_helper.sh. Policy: AGENTS.md (POSIX
# sh, no Bash-only constructs). Every fixture is a local repository under
# $BATS_TEST_TMPDIR: no network, no real tmux, gh, or fzf.

# Define the fixture layout used by every builder below. The paths are fixed
# relative to the per-test directory:
#   FX_SRC     working repository the origin is cloned from
#   FX_ORIGIN  bare origin repository (the remote of the managed repository)
#   FX_BASE    managed base directory (its basename, `managed`, is the repo name)
#   FX_BARE    FX_BASE/.bare
# shellcheck disable=SC2034 # FX_SRC is read by the Bats tests.
characterization_define_paths() {
	FX=$BATS_TEST_TMPDIR/fx
	FX_SRC=$FX/src
	FX_ORIGIN=$FX/origin.git
	FX_BASE=$FX/managed
	FX_BARE=$FX_BASE/.bare
	export FX FX_SRC FX_ORIGIN FX_BASE FX_BARE
}

# Per-test setup: the harness isolation and stubs, plain wto output, a commit
# identity in the isolated global Git configuration, no terminal prompts, and a
# failing ssh so that nothing can reach a network.
characterization_setup() {
	harness_setup || return 1
	WTO_COLOR=never
	GIT_TERMINAL_PROMPT=0
	GIT_SSH_COMMAND=false
	WTO_REAL_GIT=$HARNESS_REAL_GIT
	export WTO_COLOR GIT_TERMINAL_PROMPT GIT_SSH_COMMAND WTO_REAL_GIT
	git config --global user.email test@example.com &&
		git config --global user.name Test || return 1
	characterization_define_paths
	mkdir -p "$FX"
}

# Print the number of `tmux-*` socket directories under TMUX_TMPDIR.
characterization_tmux_socket_count() {
	characterization_sockets=0
	for characterization_socket in "$TMUX_TMPDIR"/tmux-*; do
		[ ! -e "$characterization_socket" ] || characterization_sockets=$((characterization_sockets + 1))
	done
	printf '%s\n' "$characterization_sockets"
}

# Per-test teardown: the harness teardown (unmodeled stub calls fail the test)
# and no real tmux server socket directory under TMUX_TMPDIR.
teardown() {
	harness_teardown || return 1
	[ "$(characterization_tmux_socket_count)" -eq 0 ] || {
		echo 'characterization: a tmux server socket directory exists' >&2
		return 1
	}
}

# Create the origin $FX_ORIGIN with default branch $1 (default main), holding
# one commit, and its working repository $FX_SRC.
characterization_make_origin() {
	characterization_default=${1:-main}
	git init -q "$FX_SRC" &&
		printf 'hello\n' >"$FX_SRC/README.md" &&
		git -C "$FX_SRC" add README.md &&
		git -C "$FX_SRC" commit -q -m init &&
		git -C "$FX_SRC" branch -M "$characterization_default" &&
		git clone -q --bare "$FX_SRC" "$FX_ORIGIN" &&
		git --git-dir="$FX_ORIGIN" symbolic-ref HEAD "refs/heads/$characterization_default"
}

# Add branch $1 to the origin with one extra commit on top of the default branch
# (or of branch $2).
characterization_origin_add_branch() {
	characterization_start=${2:-$(git -C "$FX_SRC" symbolic-ref --short HEAD)}
	characterization_origin_return=$(git -C "$FX_SRC" symbolic-ref --short HEAD)
	git -C "$FX_SRC" checkout -q -B "$1" "$characterization_start" &&
		printf '%s\n' "$1" >"$FX_SRC/branch.txt" &&
		git -C "$FX_SRC" add branch.txt &&
		git -C "$FX_SRC" commit -q -m "branch $1" &&
		git -C "$FX_SRC" push -q "$FX_ORIGIN" "$1" &&
		git -C "$FX_SRC" checkout -q "$characterization_origin_return"
}

# Add an extra commit to origin branch $1, which characterization_origin_add_branch
# created, so that the origin moves ahead of any clone of it.
characterization_origin_advance_branch() {
	characterization_origin_return=$(git -C "$FX_SRC" symbolic-ref --short HEAD)
	git -C "$FX_SRC" checkout -q "$1" &&
		printf 'advanced\n' >>"$FX_SRC/branch.txt" &&
		git -C "$FX_SRC" add branch.txt &&
		git -C "$FX_SRC" commit -q -m "advance $1" &&
		git -C "$FX_SRC" push -q "$FX_ORIGIN" "$1" &&
		git -C "$FX_SRC" checkout -q "$characterization_origin_return"
}

# Add pull request $1 to the origin: refs/pull/$1/head points at a commit that
# is on no branch of the origin.
characterization_origin_add_pr() {
	characterization_origin_return=$(git -C "$FX_SRC" symbolic-ref --short HEAD)
	git -C "$FX_SRC" checkout -q -B "pr-source-$1" "$characterization_origin_return" &&
		printf 'pr %s\n' "$1" >"$FX_SRC/pr.txt" &&
		git -C "$FX_SRC" add pr.txt &&
		git -C "$FX_SRC" commit -q -m "pr $1" &&
		git -C "$FX_SRC" push -q "$FX_ORIGIN" "HEAD:refs/pull/$1/head" &&
		git -C "$FX_SRC" checkout -q "$characterization_origin_return"
}

# Create the bare repository $FX_BARE the way `wto clone` leaves it: fetch
# refspec set, origin branches fetched, no local branch. `origin/HEAD` is set
# unless the first argument is no-origin-head.
characterization_make_base() {
	mkdir -p "$FX_BASE" &&
		git clone -q --bare "$FX_ORIGIN" "$FX_BARE" &&
		git --git-dir="$FX_BARE" config remote.origin.fetch '+refs/heads/*:refs/remotes/origin/*' &&
		git --git-dir="$FX_BARE" fetch -q origin --prune &&
		for characterization_ref in $(git --git-dir="$FX_BARE" for-each-ref --format='%(refname)' refs/heads); do
			git --git-dir="$FX_BARE" update-ref -d "$characterization_ref" || return 1
		done
	if [ "${1:-}" = no-origin-head ]; then
		# newer Git versions create origin/HEAD on fetch: keep it absent
		git --git-dir="$FX_BARE" config remote.origin.followRemoteHEAD never &&
			{ git --git-dir="$FX_BARE" symbolic-ref --delete refs/remotes/origin/HEAD 2>/dev/null || true; }
	else
		git --git-dir="$FX_BARE" remote set-head origin -a >/dev/null
	fi
}

# Add a worktree for origin branch $1 at $FX_BASE/$2 on a new local branch of the
# same name that tracks origin/$1.
characterization_add_worktree() {
	git --git-dir="$FX_BARE" worktree add -q -b "$1" "$FX_BASE/$2" "origin/$1"
}

# The usual fixture: origin (default branch $1, default main), a managed base
# with origin/HEAD set, and the main worktree $FX_BASE/managed-main.
characterization_make_managed() {
	characterization_make_origin "${1:-main}" &&
		characterization_make_base &&
		characterization_add_worktree "${1:-main}" managed-main
}

# Make worktree $1 dirty with an untracked file.
characterization_make_dirty() {
	printf 'dirty\n' >"$1/dirty.txt"
}

# Add one local commit, not pushed, to worktree $1.
characterization_commit_unpushed() {
	git -C "$1" commit -q --allow-empty -m unpushed
}

# Print a snapshot of the repository state: the origin and bare refs, the
# worktree list, and the tree under $FX_BASE except the bare repository.
characterization_snapshot() {
	git --git-dir="$FX_ORIGIN" for-each-ref
	git --git-dir="$FX_BARE" for-each-ref
	git --git-dir="$FX_BARE" worktree list
	(cd "$FX_BASE" && find . -path ./.bare -prune -o -print | sort)
}

# Succeed when the stub record file $1 holds one record equal to the call whose
# arguments are the remaining ones (the tmux stub's `call`/`arg=` format).
characterization_record_contains() {
	characterization_record_file=$1
	shift
	harness_tmux_record_block "$@" >"$BATS_TEST_TMPDIR/expected.record"
	[ -f "$characterization_record_file" ] || return 1
	awk '
		NR == FNR { want = want $0 "\n"; next }
		$0 == "call" { if (rec == want) found = 1; rec = "" }
		{ rec = rec $0 "\n" }
		END { if (rec == want) found = 1; exit !found }
	' "$BATS_TEST_TMPDIR/expected.record" "$characterization_record_file"
}

# Succeed when the gh stub recorded a call with exactly the arguments "$@".
characterization_gh_called() {
	characterization_record_contains "$WTO_STUB_DIR/gh.calls" "$@"
}

# Print the first argument of every recorded tmux call, one per line, in order.
characterization_tmux_subcommands() {
	[ -f "$WTO_STUB_DIR/tmux.calls" ] || return 0
	awk '$0 == "call" { want = 1; next } want && /^arg=/ { print substr($0, 5); want = 0 }' "$WTO_STUB_DIR/tmux.calls"
}

# Succeed when no recorded tmux call is `kill-session`.
characterization_assert_no_kill_session() {
	if [ -f "$WTO_STUB_DIR/tmux.calls" ] && grep -Fxq arg=kill-session "$WTO_STUB_DIR/tmux.calls"; then
		echo 'characterization: unexpected tmux kill-session call' >&2
		return 1
	fi
}

# Print the value after `--repo` of the first recorded gh call, or `none`.
characterization_gh_repo_argument() {
	[ -f "$WTO_STUB_DIR/gh.calls" ] || {
		echo none
		return 0
	}
	awk '
		$0 == "arg=--repo" { getline; print substr($0, 5); found = 1; exit }
		END { if (!found) print "none" }
	' "$WTO_STUB_DIR/gh.calls"
}

# Print the selectable value (second tab-separated field) of every line the fzf
# stub received on standard input.
characterization_fzf_values() {
	awk -F '\t' '{ print $2 }' "$WTO_STUB_DIR/fzf.stdin"
}

# Print the first tab-separated field of the fzf input line whose value is $1.
characterization_fzf_label_for() {
	awk -F '\t' -v want="$1" '$2 == want { print $1; exit }' "$WTO_STUB_DIR/fzf.stdin"
}

# Succeed when the JSON line in file $1 has a worktree object named $2 holding
# the text $3 (a `"key":value` fragment).
characterization_json_object_has() {
	characterization_object=$(CHARACTERIZATION_NAME=$2 awk '
		BEGIN { want = "\"name\":\"" ENVIRON["CHARACTERIZATION_NAME"] "\"" }
		{
			rest = $0
			while (rest != "") {
				cut = index(rest, "},{")
				if (cut) {
					object = substr(rest, 1, cut)
					rest = substr(rest, cut + 2)
				} else {
					object = rest
					rest = ""
				}
				if (index(object, want)) {
					print object
					found = 1
					exit
				}
			}
		}
		END { exit !found }
	' "$1") || return 1
	case $characterization_object in
		*"$3"*) return 0 ;;
	esac
	printf 'characterization: object for %s lacks %s: %s\n' "$2" "$3" "$characterization_object" >&2
	return 1
}

# Create directory $1 holding links to the named tools ($2...), each resolved on
# the current PATH, so a command run with PATH=$1 sees exactly those tools.
characterization_tool_dir() {
	characterization_dir=$1
	shift
	mkdir -p "$characterization_dir" || return 1
	for characterization_tool in "$@"; do
		characterization_target=$(command -v "$characterization_tool") || {
			printf 'characterization: tool not found: %s\n' "$characterization_tool" >&2
			return 1
		}
		ln -sf "$characterization_target" "$characterization_dir/$characterization_tool" || return 1
	done
}

# Print the tools wto needs besides git, gh, fzf, and tmux.
characterization_core_tools() {
	echo 'awk basename cat mkdir mktemp rm sed sort'
}

# Create directory $1 holding the core tools and the named extra tools ($2...).
characterization_path_with() {
	characterization_path_dir=$1
	shift
	# shellcheck disable=SC2046 # the tool list is split on purpose
	characterization_tool_dir "$characterization_path_dir" $(characterization_core_tools) "$@"
}

# Replace the shim git with the wrapper fixture that refuses `fetch`.
characterization_git_refuses_fetch() {
	harness_replace_shim git "$BATS_TEST_DIRNAME/fixtures/fake-git-fail-fetch"
}

# Make the fixture origin reject every push.
characterization_origin_rejects_pushes() {
	mkdir -p "$FX_ORIGIN/hooks" &&
		cp "$BATS_TEST_DIRNAME/fixtures/origin-pre-receive-reject" "$FX_ORIGIN/hooks/pre-receive" &&
		chmod +x "$FX_ORIGIN/hooks/pre-receive"
}

# Make every gh call the stub models fail with exit 1.
characterization_gh_fails() {
	: >"$WTO_STUB_DIR/gh-fail"
}

# Make the fzf stub answer with exit status $1 and no selection.
characterization_fzf_exits() {
	printf '%s\n' "$1" >"$WTO_STUB_DIR/fzf-exit"
}

# Make the fzf stub select the first input line containing the fixed text $1.
characterization_fzf_picks() {
	printf '%s\n' "$1" >"$WTO_STUB_DIR/fzf-pick"
}

# Register the tmux session $1 whose working directory is $2.
characterization_tmux_session() {
	printf '%s\t%s\n' "$1" "$2" >>"$WTO_STUB_DIR/tmux-sessions.tsv"
}

# Remove every fixture so that a test can build a fresh one (several scenarios
# need an independent repository per case).
characterization_reset_fixture() {
	cd "$BATS_TEST_TMPDIR" || return 1
	harness_teardown || return 1
	rm -rf "$FX" "$WTO_STUB_DIR"
	mkdir -p "$FX" "$WTO_STUB_DIR"
}

# Take a snapshot of the repository state under the name $BATS_TEST_TMPDIR/before.
characterization_take_snapshot() {
	characterization_snapshot >"$BATS_TEST_TMPDIR/before"
}

# Succeed when the repository state equals the snapshot taken earlier; otherwise
# print the difference.
characterization_assert_snapshot_unchanged() {
	characterization_snapshot >"$BATS_TEST_TMPDIR/after"
	diff "$BATS_TEST_TMPDIR/before" "$BATS_TEST_TMPDIR/after"
}

# Add the worktree of pull request $1 at $FX_BASE/pr/$2: the local branch
# managed-PR$1 starts at origin/main.
characterization_add_pr_worktree() {
	git --git-dir="$FX_BARE" worktree add -q -b "managed-PR$1" "$FX_BASE/pr/$2" origin/main
}

# Add a detached worktree of origin/main at $FX_BASE/$1.
characterization_add_detached_worktree() {
	git --git-dir="$FX_BARE" worktree add -q --detach "$FX_BASE/$1" origin/main
}

# Succeed when the `About to close` summary text $1 holds the field $2 with the
# exact value $3.
characterization_summary_has() {
	printf '%s\n' "$1" | grep -Fxq -- "$(printf '  %-12s %s' "$2" "$3")"
}

# Succeed when line $1 appears before line $2 in text $3 (both exact lines).
characterization_line_before() {
	printf '%s\n' "$3" | awk -v first="$1" -v second="$2" '
		$0 == first && !a { a = NR }
		$0 == second && !b { b = NR }
		END { exit !(a && b && a < b) }
	'
}

# Run `wto new $1 --no-tmux` in a fresh fixture whose default branch is trunk
# (so that `main` is a free branch name) and succeed when the worktree is at
# $FX_BASE/$2 on branch $1.
characterization_assert_new_path() {
	characterization_reset_fixture &&
		characterization_make_managed trunk || return 1
	(cd "$FX_BASE" && "$WTO" new "$1" --no-tmux </dev/null >/dev/null 2>&1) || {
		printf 'characterization: wto new %s failed\n' "$1" >&2
		return 1
	}
	[ "$(git -C "$FX_BASE/$2" branch --show-current)" = "$1" ]
}

# Print the bytes U+0001 through U+0008, U+000B, U+000C, and U+000E through
# U+001F: the control characters the shell emits raw (T-JSN-04c).
characterization_control_bytes() {
	printf '\001\002\003\004\005\006\007\010\013\014\016\017\020\021\022\023\024\025\026\027\030\031\032\033\034\035\036\037'
}

# Succeed when file $1 holds no NUL byte.
characterization_has_no_nul() {
	[ "$(tr -d '\000' <"$1" | wc -c)" -eq "$(wc -c <"$1")" ]
}

# Print the fixture worktree names used by the control-string scenario:
# `ctl<controls>x` holds the raw control characters and `nl-head<LF>nl-tail` an
# embedded newline.
characterization_control_worktree_name() {
	printf 'ctl%sx' "$(characterization_control_bytes)"
}

characterization_newline_worktree_name() {
	printf 'nl-head\nnl-tail'
}

# Add the two worktrees of the control-string scenario (branches feature/ctl and
# feature/nl, tracking the origin) to the fixture.
characterization_add_control_worktrees() {
	git --git-dir="$FX_BARE" worktree add -q -b feature/ctl "$FX_BASE/$(characterization_control_worktree_name)" origin/feature/ctl &&
		git --git-dir="$FX_BARE" worktree add -q -b feature/nl "$FX_BASE/$(characterization_newline_worktree_name)" origin/feature/nl
}

# Print the branch name `$1` followed by a literal `$HOME` (a `$` that is only
# text, never an expansion).
characterization_branch_with_dollar() {
	printf '%s\044HOME' "$1"
}

# Add origin branch $1 (a two-part name, so that its path is $FX_BASE/$1) and a
# worktree for it that tracks the origin.
characterization_add_branch_worktree() {
	characterization_origin_add_branch "$1" &&
		git --git-dir="$FX_BARE" fetch -q origin &&
		characterization_add_worktree "$1" "$1"
}

# Add the worktree $FX_BASE/$2 on branch $2 in the state $1: dirty (an untracked
# file), unpushed (one local commit), or no-upstream (no tracking branch).
characterization_make_risky() {
	case $1 in
		dirty)
			characterization_add_branch_worktree "$2" &&
				characterization_make_dirty "$FX_BASE/$2"
			;;
		unpushed)
			characterization_add_branch_worktree "$2" &&
				characterization_commit_unpushed "$FX_BASE/$2"
			;;
		no-upstream)
			git --git-dir="$FX_BARE" worktree add -q --no-track -b "$2" "$FX_BASE/$2" origin/main
			;;
		*)
			printf 'characterization: unknown risk: %s\n' "$1" >&2
			return 1
			;;
	esac
}

# Succeed when branch $1 (worktree $FX_BASE/$1) was abandoned: the worktree
# directory and the local branch are both gone.
characterization_assert_abandoned() {
	[ ! -e "$FX_BASE/$1" ] || {
		printf 'characterization: worktree still exists: %s\n' "$FX_BASE/$1" >&2
		return 1
	}
	! git --git-dir="$FX_BARE" show-ref --verify --quiet "refs/heads/$1" || {
		printf 'characterization: branch still exists: %s\n' "$1" >&2
		return 1
	}
}

# Succeed when branch $1 (worktree $FX_BASE/$1) is untouched: the worktree
# directory and the local branch both exist.
characterization_assert_kept() {
	[ -d "$FX_BASE/$1" ] || {
		printf 'characterization: worktree is gone: %s\n' "$FX_BASE/$1" >&2
		return 1
	}
	git --git-dir="$FX_BARE" show-ref --verify --quiet "refs/heads/$1"
}
