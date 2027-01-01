#!/usr/bin/env bats
# Shell-oracle characterization for issue #10 (owner decision Option A: no
# pseudo-terminal; tmux is characterized through the recording `tmux` stub).
# Every test name starts with the stable test ID of the rust-parity contract.

bats_require_minimum_version 1.5.0

setup() {
	load test_helper.sh
	load characterization_helper.sh
	characterization_setup
}

# --- R-GRM: grammar ---------------------------------------------------------

@test "T-GRM-05b create #abc and create # fail with Invalid PR selector and change nothing" {
	characterization_make_managed
	characterization_take_snapshot
	cd "$FX_BASE"

	run "$WTO" create '#abc' </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Invalid PR selector: #abc"* ]]

	run "$WTO" create '#' </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Invalid PR selector: #"* ]]

	characterization_assert_snapshot_unchanged
	[ ! -e "$WTO_STUB_DIR/gh.calls" ]
}

@test "T-GRM-05c create x --bogus fails with Unknown create option and changes nothing" {
	characterization_make_managed
	characterization_take_snapshot
	cd "$FX_BASE"

	run "$WTO" create x --bogus </dev/null

	[ "$status" -eq 1 ]
	[[ "$output" == *"Unknown create option: --bogus"* ]]
	characterization_assert_snapshot_unchanged

	# The shell inspects only the first post-target argument. Once that
	# recognized session flag is consumed, later tokens are ignored.
	characterization_origin_add_branch feature/trailing-extra
	run "$WTO" create feature/trailing-extra --tmux --bogus </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/feature/trailing-extra" branch --show-current)" = feature/trailing-extra ]
	harness_tmux_calls_contain new-session -d -s '200| managed | feature/trailing-extra' -c "$FX_BASE/feature/trailing-extra"
}

@test "T-GRM-05d create main, create <branch>, and create #<n> on a fixture origin" {
	characterization_make_origin
	characterization_origin_add_branch feature/login
	characterization_origin_add_pr 7
	characterization_make_base
	printf 'feature/seven\n' >"$WTO_STUB_DIR/gh-pr-7-head"
	cd "$FX_BASE"

	run "$WTO" create main --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/managed-main" branch --show-current)" = main ]

	run "$WTO" create feature/login --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/feature/login" branch --show-current)" = feature/login ]

	run "$WTO" create '#7' --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/pr/feature/seven" branch --show-current)" = managed-PR7 ]
	[ "$(git -C "$FX_BASE/pr/feature/seven" rev-parse HEAD)" = "$(git --git-dir="$FX_ORIGIN" rev-parse refs/pull/7/head)" ]
}

@test "T-GRM-06a close main, close #<n>, and close <branch> resolve to the correct paths" {
	characterization_make_managed
	characterization_origin_add_branch feature/status
	git --git-dir="$FX_BARE" fetch -q origin
	characterization_add_worktree feature/status feature/status
	characterization_add_pr_worktree 7 seven
	cd "$FX_BASE"

	run "$WTO" close -y main </dev/null
	[ "$status" -eq 0 ]
	[ ! -e "$FX_BASE/managed-main" ]
	[ -d "$FX_BASE/feature/status" ]
	[ -d "$FX_BASE/pr/seven" ]

	run "$WTO" close -y '#7' </dev/null
	[ "$status" -eq 0 ]
	[ ! -e "$FX_BASE/pr/seven" ]
	[ -d "$FX_BASE/feature/status" ]
	run ! git --git-dir="$FX_BARE" show-ref --verify --quiet refs/heads/managed-PR7

	run "$WTO" close -y feature/status </dev/null
	[ "$status" -eq 0 ]
	[ ! -e "$FX_BASE/feature/status" ]
	run ! git --git-dir="$FX_BARE" show-ref --verify --quiet refs/heads/feature/status
}

@test "T-GRM-06b an unmatched close selector exits 1 and leaves worktrees and branches unchanged" {
	characterization_make_managed
	characterization_add_pr_worktree 7 seven
	characterization_take_snapshot
	cd "$FX_BASE"

	run "$WTO" close -y no-such-branch </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"No matching worktree for: no-such-branch"* ]]

	run "$WTO" close -y '#99' </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"No matching worktree for: #99"* ]]

	characterization_assert_snapshot_unchanged
}

@test "T-GRM-07d clone with a missing URL, an existing target path, and the default directory prompt" {
	characterization_make_origin
	mkdir -p "$BATS_TEST_TMPDIR/work/taken"
	cd "$BATS_TEST_TMPDIR/work"

	run "$WTO" clone -y </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Missing git URL."* ]]

	run "$WTO" clone -y "$FX_ORIGIN" taken </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Path already exists: taken"* ]]
	[ -z "$(ls -A taken)" ]

	run "$WTO" clone "$FX_ORIGIN" <<<$'\nn'
	[ "$status" -eq 0 ]
	[[ "$output" == *"Directory/basedir [origin]:"* ]]
	[ -d origin/.bare ]

	run "$WTO" clone "$FX_ORIGIN" <<<$'custom-dir\nn'
	[ "$status" -eq 0 ]
	[ -d custom-dir/.bare ]
	[ ! -e custom-dir/custom-dir-main ]
}

@test "clone with an empty resolved directory fails with Directory is required. and creates nothing" {
	# No existing shell or Rust parity test ID covers this edge case
	# (uncharacterized before #14's clone slice): a URL whose basename
	# resolves to nothing usable, and an empty answer at the prompt.
	characterization_make_origin
	mkdir -p "$BATS_TEST_TMPDIR/work"
	cd "$BATS_TEST_TMPDIR/work"

	run "$WTO" clone "$FX_ORIGIN/" <<<''
	[ "$status" -eq 1 ]
	[[ "$output" == *"Directory is required."* ]]
	[ -z "$(ls -A "$BATS_TEST_TMPDIR/work")" ]
}

@test "clone -y with no directory argument still prompts and reads the answer" {
	# No existing shared test exercises this combination: T-GRM-07d's
	# "clone -y </dev/null" has no URL and fails earlier at the missing-URL
	# check. clone's own directory prompt never consults ASSUME_YES
	# (unlike the later main-worktree confirmation, which -y does skip).
	characterization_make_origin
	cd "$BATS_TEST_TMPDIR"

	run "$WTO" clone -y "$FX_ORIGIN" <<<'custom-via-prompt'
	[ "$status" -eq 0 ]
	[[ "$output" == *"Directory/basedir [origin]:"* ]]
	[ -d custom-via-prompt/.bare ]
	[ -d custom-via-prompt/custom-via-prompt-main ]
}

@test "clone -y <url> <dir> completes with stdin closed and no pseudo-terminal" {
	# T-TTY-05a's clone sub-case (R-TTY-05): every value supplied plus -y
	# needs no stdin at all, unlike the omitted-directory case above.
	characterization_make_origin
	cd "$BATS_TEST_TMPDIR"

	run "$WTO" clone -y "$FX_ORIGIN" explicit </dev/null
	[ -d explicit/.bare ]
	[[ "$output" != *"Directory/basedir"* ]]
}

# --- R-DEL: external tools, pickers, tmux -----------------------------------

@test "T-DEL-01a new and create handle a branch with spaces or a dollar sign literally and let git decide validity" {
	new_branch=$(characterization_branch_with_dollar my)
	created_branch=$(characterization_branch_with_dollar lit)
	characterization_make_managed
	characterization_origin_add_branch "$created_branch"
	cd "$FX_BASE"

	run "$WTO" new 'has space' --no-tmux </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Invalid branch name: has space"* ]]

	run "$WTO" create 'has space' --no-tmux </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Failed to fetch branch 'has space' from origin (exit 128)."* ]]
	[ ! -e "$FX_BASE/br/has space" ]

	run "$WTO" new "$new_branch" --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/br/$new_branch" branch --show-current)" = "$new_branch" ]
	git --git-dir="$FX_ORIGIN" show-ref --verify --quiet "refs/heads/$new_branch"

	run "$WTO" create "$created_branch" --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/br/$created_branch" branch --show-current)" = "$created_branch" ]
}

@test "T-DEL-01b new and create pass a literal dollar branch as one Git argv element" {
	new_branch=$(characterization_branch_with_dollar record-new)
	created_branch=$(characterization_branch_with_dollar record-create)
	characterization_make_managed
	characterization_origin_add_branch "$created_branch"
	harness_replace_shim git "$BATS_TEST_DIRNAME/fixtures/recording-git-forwarder"
	cd "$FX_BASE"

	: >"$WTO_STUB_DIR/git.calls"
	run "$WTO" new -y "$new_branch" --no-tmux </dev/null
	[ "$status" -eq 0 ]
	characterization_record_contains "$WTO_STUB_DIR/git.calls" \
		check-ref-format --branch "$new_branch"
	characterization_record_contains "$WTO_STUB_DIR/git.calls" \
		"--git-dir=$FX_BARE" ls-remote --exit-code --heads origin "$new_branch"
	characterization_record_contains "$WTO_STUB_DIR/git.calls" \
		--git-dir="$FX_BARE" worktree add -b "$new_branch" "$FX_BASE/br/$new_branch" origin/main
	characterization_record_contains "$WTO_STUB_DIR/git.calls" \
		-C "$FX_BASE/br/$new_branch" push -u origin "$new_branch"

	: >"$WTO_STUB_DIR/git.calls"
	run "$WTO" create -y "$created_branch" --no-tmux </dev/null
	[ "$status" -eq 0 ]
	characterization_record_contains "$WTO_STUB_DIR/git.calls" \
		--git-dir="$FX_BARE" fetch origin "+refs/heads/$created_branch:refs/remotes/origin/$created_branch"
	characterization_record_contains "$WTO_STUB_DIR/git.calls" \
		--git-dir="$FX_BARE" worktree add -b "$created_branch" "$FX_BASE/br/$created_branch" "origin/$created_branch"

	[ ! -e "$FX_BASE/pwn" ]
}

@test "T-DEL-03b create picker runs gh pr list with --state open --limit 100 and the chooser fields" {
	characterization_make_managed
	: >"$WTO_STUB_DIR/gh-pr-open.tsv"
	characterization_fzf_exits 130
	cd "$FX_BASE"

	run "$WTO" create </dev/null

	[ "$status" -eq 1 ]
	characterization_gh_called pr list --repo "$FX/origin" --state open --limit 100 --json number,headRefName,updatedAt --template '{{range .}}{{printf "%s\t%v\t%s\n" .headRefName .number .updatedAt}}{{end}}'
}

@test "T-DEL-03c the gh --repo value is derived from ssh, https, and path-like remote URLs and omitted for a single segment" {
	characterization_make_managed
	: >"$WTO_STUB_DIR/gh-pr-open.tsv"
	characterization_fzf_exits 130
	cd "$FX_BASE"

	for url in 'git@example.test:owner/repo.git' 'https://example.test/owner/repo.git' '/srv/git/owner/repo.git' repo; do
		git config --global --add "url.$FX_ORIGIN.insteadOf" "$url"
		git --git-dir="$FX_BARE" config remote.origin.url "$url"
		rm -f "$WTO_STUB_DIR/gh.calls"
		run "$WTO" create </dev/null
		[ "$status" -eq 1 ]
		case $url in
			repo) [ "$(characterization_gh_repo_argument)" = none ] ;;
			/srv/*) [ "$(characterization_gh_repo_argument)" = /srv/git/owner/repo ] ;;
			*) [ "$(characterization_gh_repo_argument)" = owner/repo ] ;;
		esac
	done
}

@test "T-DEL-03d create without gh fails with Missing dependency: gh and changes nothing" {
	characterization_make_managed
	characterization_origin_add_branch feature/new
	characterization_take_snapshot
	characterization_path_with "$BATS_TEST_TMPDIR/bin-without-gh" git fzf tmux
	cd "$FX_BASE"

	run env PATH="$BATS_TEST_TMPDIR/bin-without-gh" "$WTO" create feature/new --no-tmux </dev/null

	[ "$status" -eq 1 ]
	[[ "$output" == *"Missing dependency: gh."* ]]
	characterization_assert_snapshot_unchanged
}

@test "T-DEL-04a the create picker lists origin branches fetched first and open pull requests, in the fzf input" {
	characterization_make_managed
	characterization_origin_add_branch feature/status
	git --git-dir="$FX_BARE" fetch -q origin
	characterization_origin_add_branch feature/new
	run ! git --git-dir="$FX_BARE" show-ref --verify --quiet refs/remotes/origin/feature/new
	printf 'feature/status\t3\t2026-04-01T10:00:00Z\nfeature/pr-only\t12\t2026-05-01T10:00:00Z\n' >"$WTO_STUB_DIR/gh-pr-open.tsv"
	characterization_fzf_exits 130
	cd "$FX_BASE"

	run "$WTO" create </dev/null

	[ "$status" -eq 1 ]
	git --git-dir="$FX_BARE" show-ref --verify --quiet refs/remotes/origin/feature/new
	characterization_fzf_values >"$BATS_TEST_TMPDIR/values"
	grep -Fxq feature/new "$BATS_TEST_TMPDIR/values"
	grep -Fxq feature/status "$BATS_TEST_TMPDIR/values"
	grep -Fxq main "$BATS_TEST_TMPDIR/values"
	grep -Fxq '#12' "$BATS_TEST_TMPDIR/values"
	[[ "$(characterization_fzf_label_for feature/status)" == *"#3"* ]]
	[[ "$(characterization_fzf_label_for '#12')" == *"feature/pr-only"* ]]
	[[ "$(characterization_fzf_label_for feature/new)" == *" -  "* ]]
}

@test "T-DEL-04b a failing fetch does not abort the create picker" {
	characterization_make_managed
	characterization_origin_add_branch feature/status
	git --git-dir="$FX_BARE" fetch -q origin
	printf 'feature/pr-only\t12\t2026-05-01T10:00:00Z\n' >"$WTO_STUB_DIR/gh-pr-open.tsv"
	characterization_fzf_exits 130
	mv "$FX_ORIGIN" "$FX_ORIGIN.gone"
	run ! git --git-dir="$FX_BARE" fetch origin
	cd "$FX_BASE"

	run "$WTO" create </dev/null

	[ "$status" -eq 1 ]
	[[ "$output" == *"No target selected."* ]]
	characterization_fzf_values >"$BATS_TEST_TMPDIR/values"
	grep -Fxq feature/status "$BATS_TEST_TMPDIR/values"
	grep -Fxq '#12' "$BATS_TEST_TMPDIR/values"
}

@test "T-DEL-05a an fzf row selects the target that create and close act on" {
	characterization_make_managed
	characterization_origin_add_branch feature/new
	characterization_origin_add_branch feature/status
	git --git-dir="$FX_BARE" fetch -q origin
	characterization_add_worktree feature/status feature/status
	: >"$WTO_STUB_DIR/gh-pr-open.tsv"
	cd "$FX_BASE"

	characterization_fzf_picks feature/new
	run "$WTO" create --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/feature/new" branch --show-current)" = feature/new ]

	characterization_fzf_picks feature/status
	run "$WTO" close -y '' </dev/null
	[ "$status" -eq 0 ]
	[ ! -e "$FX_BASE/feature/status" ]
	[ -d "$FX_BASE/feature/new" ]
	[ -d "$FX_BASE/managed-main" ]
}

@test "T-DEL-05b an fzf exit 130 makes create and close exit 1 with an error and no mutation" {
	characterization_make_managed
	: >"$WTO_STUB_DIR/gh-pr-open.tsv"
	characterization_fzf_exits 130
	characterization_take_snapshot
	cd "$FX_BASE"

	run "$WTO" create </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"No target selected."* ]]

	run "$WTO" close -y </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"No worktree selected."* ]]

	characterization_assert_snapshot_unchanged
}

@test "T-DEL-05c an explicit selector never runs fzf" {
	characterization_make_managed
	characterization_origin_add_branch feature/new
	cd "$FX_BASE"

	run "$WTO" create feature/new --no-tmux </dev/null
	[ "$status" -eq 0 ]
	run "$WTO" close -y feature/new </dev/null
	[ "$status" -eq 0 ]
	run "$WTO" close -y main </dev/null
	[ "$status" -eq 0 ]

	[ ! -e "$WTO_STUB_DIR/fzf.calls" ]
}

@test "T-DEL-06c tmux attaches to or switches to an existing session, stays detached with --tmux, and needs tmux" {
	characterization_make_managed
	characterization_origin_add_branch feature/new
	characterization_tmux_session 'existing session' "$FX_BASE/managed-main"
	cd "$FX_BASE"

	run "$WTO" tmux main </dev/null
	[ "$status" -eq 0 ]
	[ "$(characterization_tmux_subcommands | tr '\n' ' ')" = 'list-sessions attach-session ' ]
	harness_tmux_calls_contain attach-session -t 'existing session'

	rm "$WTO_STUB_DIR/tmux.calls"
	run env TMUX=/tmp/stub-tmux,1,0 "$WTO" tmux main </dev/null
	[ "$status" -eq 0 ]
	[ "$(characterization_tmux_subcommands | tr '\n' ' ')" = 'list-sessions switch-client ' ]
	harness_tmux_calls_contain switch-client -t 'existing session'

	rm "$WTO_STUB_DIR/tmux.calls"
	characterization_tmux_session 'feature session' "$FX_BASE/feature/new"
	run "$WTO" create feature/new --tmux </dev/null
	[ "$status" -eq 0 ]
	[[ "$output" == *"tmux session already exists: feature session"* ]]
	[ "$(characterization_tmux_subcommands | tr '\n' ' ')" = 'list-sessions ' ]

	characterization_path_with "$BATS_TEST_TMPDIR/bin-without-tmux" git fzf gh
	run env PATH="$BATS_TEST_TMPDIR/bin-without-tmux" "$WTO" tmux main </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Missing dependency: tmux."* ]]
}

@test "T-DEL-07a D2 shell baseline: new -y and create -y without a session flag create a session and attach or switch" {
	[ "$WTO" = "$(harness_repo_root)/wto" ] || skip "shell baseline intentionally diverges from Rust D2"
	characterization_make_managed
	characterization_origin_add_branch feature/created
	cd "$FX_BASE"

	run "$WTO" new -y feature/made </dev/null
	[ "$status" -eq 0 ]
	[ "$(characterization_tmux_subcommands | tr '\n' ' ')" = 'list-sessions list-sessions has-session new-session attach-session ' ]
	harness_tmux_calls_contain new-session -d -s '200| managed | feature/made' -c "$FX_BASE/feature/made"
	harness_tmux_calls_contain attach-session -t '200| managed | feature/made'

	rm "$WTO_STUB_DIR/tmux.calls"
	run "$WTO" create -y feature/created </dev/null
	[ "$status" -eq 0 ]
	[ "$(characterization_tmux_subcommands | tr '\n' ' ')" = 'list-sessions list-sessions has-session new-session attach-session ' ]
	harness_tmux_calls_contain new-session -d -s '200| managed | feature/created' -c "$FX_BASE/feature/created"
	harness_tmux_calls_contain attach-session -t '200| managed | feature/created'

	rm "$WTO_STUB_DIR/tmux.calls"
	run env TMUX=/tmp/stub-tmux,1,0 "$WTO" -y new feature/switched </dev/null
	[ "$status" -eq 0 ]
	[ "$(characterization_tmux_subcommands | tr '\n' ' ')" = 'list-sessions list-sessions has-session new-session switch-client ' ]
	harness_tmux_calls_contain switch-client -t '200| managed | feature/switched'

	rm "$WTO_STUB_DIR/tmux.calls"
	run "$WTO" new -y feature/detached --tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(characterization_tmux_subcommands | tr '\n' ' ')" = 'list-sessions list-sessions has-session new-session ' ]

	rm "$WTO_STUB_DIR/tmux.calls"
	run "$WTO" new -y feature/none --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ ! -e "$WTO_STUB_DIR/tmux.calls" ]
}

# --- R-LAY: layout and naming -----------------------------------------------

@test "T-LAY-02c branches map to paths: main, feat, feature/x, a/b/c, and a/b/c/d" {
	characterization_assert_new_path main br/main
	characterization_assert_new_path feat br/feat
	characterization_assert_new_path feature/x feature/x
	characterization_assert_new_path a/b/c br/a/b/c
	characterization_assert_new_path a/b/c/d br/a/b/c/d
}

@test "T-LAY-02d create <branch> places the worktree at the documented path" {
	characterization_make_managed
	characterization_origin_add_branch feature/login
	characterization_origin_add_branch solo
	characterization_origin_add_branch a/b/c
	cd "$FX_BASE"

	run "$WTO" create feature/login --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/feature/login" branch --show-current)" = feature/login ]

	run "$WTO" create solo --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/br/solo" branch --show-current)" = solo ]

	run "$WTO" create a/b/c --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/br/a/b/c" branch --show-current)" = a/b/c ]
}

@test "T-LAY-03a branches a//b//c, ./x, and a/b/c/ are invalid ref names: new and create fail and change nothing" {
	characterization_make_managed
	characterization_take_snapshot
	cd "$FX_BASE"

	for branch in 'a//b//c' './x' 'a/b/c/'; do
		run "$WTO" new "$branch" --no-tmux </dev/null
		[ "$status" -eq 1 ]
		[[ "$output" == *"Invalid branch name: $branch"* ]]
		run "$WTO" create "$branch" --no-tmux </dev/null
		[ "$status" -eq 1 ]
		[[ "$output" == *"Failed to fetch branch '$branch' from origin (exit 128)."* ]]
	done

	characterization_assert_snapshot_unchanged
}

@test "T-LAY-03b PR head feat//x is stored under pr/feat/x, and ./x and a/b/c/ under pr/x and pr/a/b/c, with the sanitized path reported" {
	characterization_make_origin
	characterization_origin_add_pr 7
	characterization_origin_add_pr 8
	characterization_origin_add_pr 9
	characterization_make_base
	printf 'feat//x\n' >"$WTO_STUB_DIR/gh-pr-7-head"
	printf './x\n' >"$WTO_STUB_DIR/gh-pr-8-head"
	printf 'a/b/c/\n' >"$WTO_STUB_DIR/gh-pr-9-head"
	cd "$FX_BASE"

	run "$WTO" create '#7' --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/pr/feat/x" branch --show-current)" = managed-PR7 ]
	run "$WTO" create '#7' --no-tmux </dev/null
	[ "$status" -eq 1 ]
	[ "${lines[${#lines[@]} - 1]}" = "error Path already exists: $FX_BASE/pr/feat/x" ]

	run "$WTO" create '#8' --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/pr/x" branch --show-current)" = managed-PR8 ]
	run "$WTO" create '#8' --no-tmux </dev/null
	[ "$status" -eq 1 ]
	[ "${lines[${#lines[@]} - 1]}" = "error Path already exists: $FX_BASE/pr/x" ]

	run "$WTO" create '#9' --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/pr/a/b/c" branch --show-current)" = managed-PR9 ]
	run "$WTO" create '#9' --no-tmux </dev/null
	[ "$status" -eq 1 ]
	[ "${lines[${#lines[@]} - 1]}" = "error Path already exists: $FX_BASE/pr/a/b/c" ]
}

@test "T-LAY-04a create #<n> fetches refs/pull/<n>/head into <repo>-PR<n> at pr/<head> using gh pr view" {
	characterization_make_origin
	characterization_origin_add_pr 7
	characterization_make_base
	printf 'feature/seven\n' >"$WTO_STUB_DIR/gh-pr-7-head"
	cd "$FX_BASE"

	run "$WTO" create '#7' --no-tmux </dev/null

	[ "$status" -eq 0 ]
	characterization_gh_called pr view 7 --repo "$FX/origin" --json headRefName --template '{{.headRefName}}'
	[ "$(git -C "$FX_BASE/pr/feature/seven" branch --show-current)" = managed-PR7 ]
	[ "$(git --git-dir="$FX_BARE" rev-parse refs/heads/managed-PR7)" = "$(git --git-dir="$FX_ORIGIN" rev-parse refs/pull/7/head)" ]
}

@test "T-LAY-04b create #<n> with gh failing uses the head name PR<n>" {
	characterization_make_origin
	characterization_origin_add_pr 7
	characterization_make_base
	characterization_gh_fails
	cd "$FX_BASE"

	run "$WTO" create '#7' --no-tmux </dev/null

	[ "$status" -eq 0 ]
	characterization_gh_called pr view 7 --repo "$FX/origin" --json headRefName --template '{{.headRefName}}'
	[ "$(git -C "$FX_BASE/pr/PR7" branch --show-current)" = managed-PR7 ]
}

@test "T-LAY-04c create #<n> with an existing path fails before any fetch" {
	characterization_make_origin
	characterization_origin_add_pr 7
	characterization_make_base
	printf 'feature/seven\n' >"$WTO_STUB_DIR/gh-pr-7-head"
	mkdir -p "$FX_BASE/pr/feature/seven"
	mv "$FX_ORIGIN" "$FX_ORIGIN.gone"
	cd "$FX_BASE"

	run "$WTO" create '#7' --no-tmux </dev/null

	[ "$status" -eq 1 ]
	[[ "$output" == *"Path already exists: $FX_BASE/pr/feature/seven"* ]]
	[[ "$output" != *"Failed to fetch"* ]]
	run ! git --git-dir="$FX_BARE" show-ref --verify --quiet refs/heads/managed-PR7
}

@test "T-LAY-05b the default branch comes from origin/HEAD, then gh, then origin/main, then origin/master, else the command fails" {
	# origin/HEAD present: it wins and gh is not asked
	characterization_make_origin trunk
	characterization_make_base
	cd "$FX_BASE"
	run "$WTO" create main --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/managed-main" branch --show-current)" = trunk ]
	[ ! -e "$WTO_STUB_DIR/gh.calls" ]

	# origin/HEAD absent: gh answers
	characterization_reset_fixture
	characterization_make_origin
	characterization_origin_add_branch develop
	characterization_make_base no-origin-head
	run ! git --git-dir="$FX_BARE" symbolic-ref --quiet refs/remotes/origin/HEAD
	printf 'develop\n' >"$WTO_STUB_DIR/gh-repo-default-branch"
	cd "$FX_BASE"
	run "$WTO" create main --no-tmux </dev/null
	[ "$status" -eq 0 ]
	characterization_gh_called repo view --repo "$FX/origin" --json defaultBranchRef --template '{{.defaultBranchRef.name}}'
	[ "$(git -C "$FX_BASE/managed-main" branch --show-current)" = develop ]

	# origin/HEAD absent and gh failing: origin/main
	characterization_reset_fixture
	characterization_make_origin
	characterization_origin_add_branch master
	characterization_make_base no-origin-head
	run ! git --git-dir="$FX_BARE" symbolic-ref --quiet refs/remotes/origin/HEAD
	characterization_gh_fails
	cd "$FX_BASE"
	run "$WTO" create main --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/managed-main" branch --show-current)" = main ]

	# only origin/master
	characterization_reset_fixture
	characterization_make_origin master
	characterization_make_base no-origin-head
	run ! git --git-dir="$FX_BARE" symbolic-ref --quiet refs/remotes/origin/HEAD
	characterization_gh_fails
	cd "$FX_BASE"
	run "$WTO" create main --no-tmux </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/managed-main" branch --show-current)" = master ]

	# none of them
	characterization_reset_fixture
	characterization_make_origin other
	characterization_make_base no-origin-head
	run ! git --git-dir="$FX_BARE" symbolic-ref --quiet refs/remotes/origin/HEAD
	characterization_gh_fails
	characterization_take_snapshot
	cd "$FX_BASE"
	run "$WTO" create main --no-tmux </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Could not determine default branch."* ]]
	characterization_assert_snapshot_unchanged
}

@test "T-LAY-05c create main on a fixture origin creates <repo>-main on the default branch from origin" {
	characterization_make_origin
	characterization_make_base
	cd "$FX_BASE"

	run "$WTO" create main --no-tmux </dev/null

	[ "$status" -eq 0 ]
	[ "$(git -C "$FX_BASE/managed-main" branch --show-current)" = main ]
	[ "$(git -C "$FX_BASE/managed-main" rev-parse HEAD)" = "$(git --git-dir="$FX_ORIGIN" rev-parse refs/heads/main)" ]
	[ "$(git --git-dir="$FX_BARE" config branch.main.remote)" = origin ]
	[ "$(git --git-dir="$FX_BARE" config branch.main.merge)" = refs/heads/main ]
}

@test "T-LAY-06c after clone refs/heads is empty, the fetch refspec is set, and origin/HEAD is set" {
	characterization_make_origin
	characterization_origin_add_branch feature/x
	cd "$BATS_TEST_TMPDIR"

	run "$WTO" clone "$FX_ORIGIN" cloned <<<n

	[ "$status" -eq 0 ]
	[ -z "$(git --git-dir="$BATS_TEST_TMPDIR/cloned/.bare" for-each-ref refs/heads)" ]
	[ "$(git --git-dir="$BATS_TEST_TMPDIR/cloned/.bare" config remote.origin.fetch)" = '+refs/heads/*:refs/remotes/origin/*' ]
	[ "$(git --git-dir="$BATS_TEST_TMPDIR/cloned/.bare" symbolic-ref refs/remotes/origin/HEAD)" = refs/remotes/origin/main ]
	git --git-dir="$BATS_TEST_TMPDIR/cloned/.bare" show-ref --verify --quiet refs/remotes/origin/feature/x
}

@test "T-LAY-07a tmux session names and numbering: Main from 100, PR, branch, and detached from 200, each one above the highest in its class" {
	characterization_make_managed
	characterization_origin_add_branch feature/status
	git --git-dir="$FX_BARE" fetch -q origin
	characterization_add_worktree feature/status feature/status
	characterization_add_pr_worktree 7 seven
	characterization_add_detached_worktree detached-wt
	cd "$FX_BASE"

	run "$WTO" tmux main </dev/null
	[ "$status" -eq 0 ]
	harness_tmux_calls_contain new-session -d -s '100| managed | Main' -c "$FX_BASE/managed-main"
	harness_tmux_calls_contain attach-session -t '100| managed | Main'

	rm "$WTO_STUB_DIR/tmux.calls"
	run "$WTO" tmux '#7' </dev/null
	[ "$status" -eq 0 ]
	harness_tmux_calls_contain new-session -d -s '200| managed | PR#7' -c "$FX_BASE/pr/seven"

	rm "$WTO_STUB_DIR/tmux.calls"
	run "$WTO" tmux feature/status </dev/null
	[ "$status" -eq 0 ]
	harness_tmux_calls_contain new-session -d -s '200| managed | feature/status' -c "$FX_BASE/feature/status"

	rm "$WTO_STUB_DIR/tmux.calls"
	characterization_fzf_picks '(detached)'
	run "$WTO" tmux </dev/null
	[ "$status" -eq 0 ]
	harness_tmux_calls_contain new-session -d -s '200| managed | detached-wt' -c "$FX_BASE/detached-wt"

	rm "$WTO_STUB_DIR/tmux.calls" "$WTO_STUB_DIR/fzf-pick"
	characterization_tmux_session '100| managed | Main' "$BATS_TEST_TMPDIR/elsewhere-main"
	characterization_tmux_session '200| managed | one' "$BATS_TEST_TMPDIR/elsewhere-one"
	characterization_tmux_session '201| managed | two' "$BATS_TEST_TMPDIR/elsewhere-two"
	run "$WTO" tmux feature/status </dev/null
	[ "$status" -eq 0 ]
	harness_tmux_calls_contain new-session -d -s '202| managed | feature/status' -c "$FX_BASE/feature/status"

	rm "$WTO_STUB_DIR/tmux.calls"
	run "$WTO" tmux '#7' </dev/null
	[ "$status" -eq 0 ]
	harness_tmux_calls_contain new-session -d -s '202| managed | PR#7' -c "$FX_BASE/pr/seven"

	rm "$WTO_STUB_DIR/tmux.calls"
	run "$WTO" tmux main </dev/null
	[ "$status" -eq 0 ]
	harness_tmux_calls_contain new-session -d -s '101| managed | Main' -c "$FX_BASE/managed-main"
}

# --- R-SAF: close, validation, and partial failure --------------------------

@test "T-SAF-01a D1 shell baseline: close -y, -y close, and close -f abandon dirty, unpushed, and no-upstream worktrees and delete the branch" {
	[ "$WTO" = "$(harness_repo_root)/wto" ] || skip "shell baseline intentionally diverges from Rust D1"
	characterization_make_managed
	cd "$FX_BASE"

	characterization_make_risky dirty feature/dirty-a
	run "$WTO" close -y feature/dirty-a </dev/null
	[ "$status" -eq 0 ]
	[[ "$output" == *"warn worktree has uncommitted changes"* ]]
	[[ "$output" == *"ok local branch deleted: feature/dirty-a"* ]]
	characterization_assert_abandoned feature/dirty-a

	characterization_make_risky unpushed feature/ahead-a
	run "$WTO" close -y feature/ahead-a </dev/null
	[ "$status" -eq 0 ]
	[[ "$output" == *"warn Branch has 1 commit(s) not pushed to origin/feature/ahead-a."* ]]
	characterization_assert_abandoned feature/ahead-a

	characterization_make_risky no-upstream feature/noup-a
	run "$WTO" close -y feature/noup-a </dev/null
	[ "$status" -eq 0 ]
	[[ "$output" == *"warn Branch has no upstream configured; unpushed commits cannot be ruled out."* ]]
	characterization_assert_abandoned feature/noup-a

	characterization_make_risky dirty feature/dirty-b
	run "$WTO" -y close feature/dirty-b </dev/null
	[ "$status" -eq 0 ]
	characterization_assert_abandoned feature/dirty-b

	characterization_make_risky unpushed feature/ahead-b
	run "$WTO" -y close feature/ahead-b </dev/null
	[ "$status" -eq 0 ]
	characterization_assert_abandoned feature/ahead-b

	characterization_make_risky dirty feature/dirty-c
	run "$WTO" close -f feature/dirty-c </dev/null
	[ "$status" -eq 0 ]
	characterization_assert_abandoned feature/dirty-c

	characterization_make_risky unpushed feature/ahead-c
	run "$WTO" close -f feature/ahead-c </dev/null
	[ "$status" -eq 0 ]
	characterization_assert_abandoned feature/ahead-c
}

@test "T-SAF-02a close prints the About to close summary fields on stderr for clean, dirty, unpushed, no-upstream, PR, and session worktrees" {
	characterization_make_managed
	characterization_add_branch_worktree feature/clean
	characterization_make_risky dirty feature/dirty
	characterization_make_risky unpushed feature/ahead
	characterization_make_risky no-upstream feature/noup
	characterization_add_pr_worktree 7 seven
	characterization_add_branch_worktree feature/session
	characterization_tmux_session '200| managed | feature/session' "$FX_BASE/feature/session"
	cd "$FX_BASE"
	close_flag=-y
	[ "$WTO" = "$(harness_repo_root)/wto" ] || close_flag=-f

	run --separate-stderr "$WTO" close "$close_flag" feature/clean </dev/null
	[ "$status" -eq 0 ]
	[[ "$output" == "Deleted branch feature/clean (was "* ]]
	[[ "$stderr" == *"About to close"* ]]
	[[ "$output" != *"About to close"* ]]
	characterization_summary_has "$stderr" worktree feature/clean
	characterization_summary_has "$stderr" branch feature/clean
	characterization_summary_has "$stderr" PR -
	[[ "$stderr" =~ last\ commit\ +[0-9]{4}-[0-9]{2}-[0-9]{2} ]]
	characterization_summary_has "$stderr" state clean
	characterization_summary_has "$stderr" unpushed 'none detected'
	characterization_summary_has "$stderr" tmux none
	characterization_summary_has "$stderr" path "$FX_BASE/feature/clean"

	run --separate-stderr "$WTO" close "$close_flag" feature/dirty </dev/null
	[[ "$output" == "Deleted branch feature/dirty (was "* ]]
	characterization_summary_has "$stderr" state dirty
	characterization_summary_has "$stderr" unpushed 'none detected'

	run --separate-stderr "$WTO" close "$close_flag" feature/ahead </dev/null
	[[ "$output" == "Deleted branch feature/ahead (was "* ]]
	characterization_summary_has "$stderr" state clean
	characterization_summary_has "$stderr" unpushed 'Branch has 1 commit(s) not pushed to origin/feature/ahead.'

	run --separate-stderr "$WTO" close "$close_flag" feature/noup </dev/null
	characterization_summary_has "$stderr" unpushed 'Branch has no upstream configured; unpushed commits cannot be ruled out.'

	run --separate-stderr "$WTO" close "$close_flag" '#7' </dev/null
	characterization_summary_has "$stderr" worktree pr/seven
	characterization_summary_has "$stderr" branch managed-PR7
	characterization_summary_has "$stderr" PR '#7'

	run --separate-stderr "$WTO" close "$close_flag" feature/session </dev/null
	characterization_summary_has "$stderr" tmux '200| managed | feature/session'
}

@test "T-SAF-02b a piped n at either close prompt aborts with Close aborted. and exit 1, removing nothing" {
	characterization_make_managed
	characterization_add_branch_worktree feature/clean
	characterization_make_risky dirty feature/dirty
	characterization_make_risky unpushed feature/ahead
	cd "$FX_BASE"

	run "$WTO" close feature/clean <<<n
	[ "$status" -eq 1 ]
	[[ "$output" == *"Close this worktree? [y/N]"* ]]
	[[ "$output" == *"Close aborted."* ]]
	characterization_assert_kept feature/clean

	run "$WTO" close feature/dirty <<<$'y\nn'
	[ "$status" -eq 1 ]
	[[ "$output" == *"Abandon this worktree anyway? [y/N]"* ]]
	[[ "$output" == *"Close aborted."* ]]
	characterization_assert_kept feature/dirty

	run "$WTO" close feature/ahead <<<$'y\nn'
	[ "$status" -eq 1 ]
	[[ "$output" == *"Close aborted."* ]]
	characterization_assert_kept feature/ahead

	run "$WTO" close feature/ahead <<<$'y\n'
	[ "$status" -eq 1 ]
	[[ "$output" == *"Close aborted."* ]]
	characterization_assert_kept feature/ahead

	run "$WTO" close feature/clean </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Close aborted."* ]]
	characterization_assert_kept feature/clean
	run ! grep -Fx arg=kill-session "$WTO_STUB_DIR/tmux.calls"
}

@test "T-SAF-04a close removes the worktree and then runs branch -D, and a detached worktree deletes no branch" {
	characterization_make_managed
	characterization_add_branch_worktree feature/status
	characterization_add_detached_worktree detached-wt
	cd "$FX_BASE"

	run "$WTO" close -y feature/status </dev/null
	[ "$status" -eq 0 ]
	characterization_line_before "ok worktree removed from $FX_BASE/feature/status" 'ok local branch deleted: feature/status' "$output"
	characterization_assert_abandoned feature/status

	git --git-dir="$FX_BARE" for-each-ref refs/heads >"$BATS_TEST_TMPDIR/heads-before"
	characterization_fzf_picks detached-wt
	close_flag=-y
	[ "$WTO" = "$(harness_repo_root)/wto" ] || close_flag=-f
	run --separate-stderr "$WTO" close "$close_flag" </dev/null
	[ "$status" -eq 0 ]
	[ -z "$output" ]
	characterization_summary_has "$stderr" branch detached
	[[ "$stderr" == *"ok worktree removed from $FX_BASE/detached-wt"* ]]
	[[ "$stderr" != *"local branch deleted"* ]]
	[ ! -e "$FX_BASE/detached-wt" ]
	git --git-dir="$FX_BARE" for-each-ref refs/heads >"$BATS_TEST_TMPDIR/heads-after"
	diff "$BATS_TEST_TMPDIR/heads-before" "$BATS_TEST_TMPDIR/heads-after"
}

@test "T-SAF-04b close kills the tmux session of the worktree before the worktree is removed" {
	characterization_make_managed
	characterization_add_branch_worktree feature/status
	characterization_tmux_session '200| managed | feature/status' "$FX_BASE/feature/status"
	printf '%s\n' "$FX_BASE/feature/status" >"$WTO_STUB_DIR/tmux-kill-watch-path"
	cd "$FX_BASE"

	run "$WTO" close -y feature/status </dev/null

	[ "$status" -eq 0 ]
	[ "$(characterization_tmux_subcommands | tr '\n' ' ')" = 'list-sessions list-sessions kill-session ' ]
	harness_tmux_calls_contain kill-session -t '200| managed | feature/status'
	[ "$(cat "$WTO_STUB_DIR/tmux-kill-watch.out")" = exists ]
	characterization_assert_abandoned feature/status
}

@test "T-SAF-05e new refuses an invalid name, an existing path, an existing local branch, and an existing remote branch without mutation" {
	characterization_make_managed
	characterization_origin_add_branch feature/remote
	git --git-dir="$FX_BARE" fetch -q origin
	git --git-dir="$FX_BARE" branch local-only origin/main
	mkdir -p "$FX_BASE/feat/taken"
	characterization_take_snapshot
	cd "$FX_BASE"

	run "$WTO" new 'bad..name' --no-tmux </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Invalid branch name: bad..name"* ]]

	run "$WTO" new feat/taken --no-tmux </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Path already exists: $FX_BASE/feat/taken"* ]]

	run "$WTO" new local-only --no-tmux </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Local branch already exists: local-only"* ]]

	run "$WTO" new feature/remote --no-tmux </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"Remote branch already exists: feature/remote"* ]]

	characterization_assert_snapshot_unchanged
}

@test "T-SAF-06a a rejected push leaves the new local branch and worktree and exits 1" {
	characterization_make_managed
	characterization_origin_rejects_pushes
	cd "$FX_BASE"

	run "$WTO" new feat/x --no-tmux </dev/null

	[ "$status" -eq 1 ]
	[[ "$output" == *"pre-receive: push rejected by the fixture origin"* ]]
	[[ "$output" == *"Failed to push new branch 'feat/x' to origin (exit 1)."* ]]
	[ "$(git -C "$FX_BASE/feat/x" branch --show-current)" = feat/x ]
	git --git-dir="$FX_BARE" show-ref --verify --quiet refs/heads/feat/x
	run ! git --git-dir="$FX_ORIGIN" show-ref --verify --quiet refs/heads/feat/x
}

@test "T-SAF-06b a clone whose fetch fails after the bare clone leaves <dir>/.bare" {
	characterization_make_origin
	characterization_git_refuses_fetch
	cd "$BATS_TEST_TMPDIR"

	run "$WTO" clone -y "$FX_ORIGIN" target </dev/null

	[ "$status" -eq 1 ]
	[[ "$output" == *"Failed to fetch origin branches (exit 1)."* ]]
	[ -f target/.bare/HEAD ]
	[ "$(git --git-dir=target/.bare config remote.origin.fetch)" = '+refs/heads/*:refs/remotes/origin/*' ]
	[ ! -e target/target-main ]
}

# --- R-JSN: status JSON ------------------------------------------------------

@test "T-JSN-03b status JSON values for dirty, missing-path, detached, ahead, behind, and no-upstream worktrees" {
	characterization_make_managed
	characterization_add_branch_worktree feature/dirty
	characterization_make_dirty "$FX_BASE/feature/dirty"
	characterization_add_branch_worktree feature/missing
	rm -rf "$FX_BASE/feature/missing"
	characterization_add_branch_worktree feature/ahead
	characterization_commit_unpushed "$FX_BASE/feature/ahead"
	characterization_add_branch_worktree feature/behind
	characterization_origin_advance_branch feature/behind
	git --git-dir="$FX_BARE" fetch -q origin
	characterization_add_detached_worktree detached-wt
	characterization_make_risky no-upstream feature/noup
	cd "$FX_BASE"

	run "$WTO" status </dev/null

	[ "$status" -eq 0 ]
	printf '%s\n' "$output" >"$BATS_TEST_TMPDIR/status.json"
	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" feature/dirty '"state":"dirty","ahead":0,"behind":0'
	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" feature/missing '"state":"missing","ahead":0,"behind":0'
	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" detached-wt '"branch":"(detached)","remoteBranch":"-"'
	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" detached-wt '"state":"clean","ahead":0,"behind":0'
	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" feature/ahead '"remoteBranch":"origin/feature/ahead"'
	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" feature/ahead '"state":"clean","ahead":1,"behind":0'
	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" feature/behind '"state":"clean","ahead":0,"behind":1'
	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" feature/noup '"branch":"feature/noup","remoteBranch":"-"'
	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" feature/noup '"state":"clean","ahead":0,"behind":0'
}

@test "T-JSN-03c status without gh reports pr #<n> and prState unknown for a <repo>-PR<n> branch" {
	characterization_make_managed
	characterization_add_pr_worktree 7 seven
	characterization_path_with "$BATS_TEST_TMPDIR/bin-without-gh" git tmux fzf
	cd "$FX_BASE"

	run env PATH="$BATS_TEST_TMPDIR/bin-without-gh" "$WTO" status </dev/null

	[ "$status" -eq 0 ]
	printf '%s\n' "$output" >"$BATS_TEST_TMPDIR/status.json"
	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" pr/seven '"branch":"managed-PR7","remoteBranch":"origin/main","pr":"#7","prState":"unknown","prUrl":""'
}

@test "T-JSN-04c D8a shell baseline: control characters are emitted raw, an embedded newline is lost, and NUL cannot occur" {
	[ "$WTO" = "$(harness_repo_root)/wto" ] || skip "shell baseline intentionally diverges from Rust D8a"
	characterization_make_managed
	characterization_origin_add_branch feature/ctl
	characterization_origin_add_branch feature/nl
	git --git-dir="$FX_BARE" fetch -q origin
	characterization_add_control_worktrees
	cd "$FX_BASE"

	run "$WTO" status </dev/null
	[ "$status" -eq 0 ]
	printf '%s\n' "$output" >"$BATS_TEST_TMPDIR/status.json"

	# U+0001-U+0008, U+000B, U+000C, U+000E-U+001F: raw, in both name and path
	grep -Fq "\"name\":\"$(characterization_control_worktree_name)\"" "$BATS_TEST_TMPDIR/status.json"
	grep -Fq "\"path\":\"$FX_BASE/$(characterization_control_worktree_name)\"" "$BATS_TEST_TMPDIR/status.json"
	run grep -c '\\u00' "$BATS_TEST_TMPDIR/status.json"
	[ "$output" -eq 0 ]
	# an embedded newline is split: the head survives as a (missing) worktree, the tail is lost, and no \n escape appears
	characterization_json_object_has "$BATS_TEST_TMPDIR/status.json" nl-head '"state":"missing"'
	run grep -c 'nl-tail' "$BATS_TEST_TMPDIR/status.json"
	[ "$output" -eq 0 ]
	run grep -c '\\n' "$BATS_TEST_TMPDIR/status.json"
	[ "$output" -eq 0 ]
	# NUL cannot occur in a shell string or path
	characterization_has_no_nul "$BATS_TEST_TMPDIR/status.json"
}

# --- R-TTY / R-STR: prompts, streams, exit codes, missing tools --------------
# Standard input is piped (or closed) and no pseudo-terminal is used (owner
# decision Option A); the pseudo-terminal-only IDs keep their #13/#14 owners.

@test "T-STR-01b new -y --no-tmux writes ok result lines to stderr and stdout stays empty" {
	characterization_make_managed
	harness_replace_shim git "$BATS_TEST_DIRNAME/fixtures/git-stdout-to-stderr"
	cd "$FX_BASE"

	run --separate-stderr "$WTO" new -y feature/stream --no-tmux </dev/null

	[ "$status" -eq 0 ]
	[ -z "$output" ]
	[[ "$stderr" == *"ok branch pushed to origin: feature/stream"* ]]
	[[ "$stderr" == *"ok worktree created at $FX_BASE/feature/stream"* ]]
}

@test "T-TTY-04a clone without -y: a piped n skips the main worktree and an empty answer creates it" {
	characterization_make_origin
	cd "$BATS_TEST_TMPDIR"

	run "$WTO" clone "$FX_ORIGIN" declined <<<n
	[ "$status" -eq 0 ]
	[ -d declined/.bare ]
	[ ! -e declined/declined-main ]
	[ -z "$(git --git-dir=declined/.bare for-each-ref refs/heads)" ]

	run "$WTO" clone "$FX_ORIGIN" accepted <<<''
	[ "$status" -eq 0 ]
	[ "$(git -C accepted/accepted-main branch --show-current)" = main ]
	git --git-dir=accepted/.bare show-ref --verify --quiet refs/heads/main

	run "$WTO" clone "$FX_ORIGIN" eof </dev/null
	[ "$status" -eq 0 ]
	[ "$(git -C eof/eof-main branch --show-current)" = main ]
}

@test "T-TTY-04b prompt text appears on stderr and not on stdout" {
	characterization_make_managed
	characterization_origin_add_branch feature/new
	characterization_add_branch_worktree feature/status
	cd "$BATS_TEST_TMPDIR"

	run --separate-stderr "$WTO" clone "$FX_ORIGIN" <<<$'prompted\nn'
	[ "$status" -eq 0 ]
	[ -z "$output" ]
	[[ "$stderr" == *"Directory/basedir [origin]:"* ]]
	[[ "$stderr" == *"Create main worktree now? [Y/n]"* ]]
	# The successful clone's own child diagnostics (git clone --bare's real
	# progress text) stay visible on stderr instead of being captured and
	# silently dropped (R-STR-01: "Child-process diagnostics SHALL pass
	# through to stderr unchanged").
	[[ "$stderr" == *"Cloning into bare repository"* ]]

	cd "$FX_BASE"
	run --separate-stderr "$WTO" create feature/new <<<n
	[ "$status" -eq 0 ]
	[[ "$output" != *"Create tmux session"* ]]
	[[ "$stderr" == *"Create tmux session for this worktree? [y/N]"* ]]

	run --separate-stderr "$WTO" close feature/status <<<n
	[ "$status" -eq 1 ]
	[ -z "$output" ]
	[[ "$stderr" == *"Close this worktree? [y/N]"* ]]
}

@test "T-STR-02c a cancelled picker prints No worktree selected. and an aborted close prints Close aborted., both exit 1" {
	characterization_make_managed
	characterization_add_branch_worktree feature/status
	cd "$FX_BASE"

	characterization_fzf_exits 130
	run "$WTO" close </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"error No worktree selected."* ]]

	rm "$WTO_STUB_DIR/fzf-exit"
	run "$WTO" close </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"error No worktree selected."* ]]

	run "$WTO" close feature/status <<<n
	[ "$status" -eq 1 ]
	[[ "$output" == *"error Close aborted."* ]]
	characterization_assert_kept feature/status
}

@test "T-STR-04a a missing gh (create), fzf (picker), or git (init) reports the dependency, exits 1, and changes nothing" {
	characterization_make_managed
	characterization_take_snapshot
	characterization_path_with "$BATS_TEST_TMPDIR/bin-without-gh" git fzf tmux
	characterization_path_with "$BATS_TEST_TMPDIR/bin-without-fzf" git gh tmux
	characterization_path_with "$BATS_TEST_TMPDIR/bin-without-git" gh fzf tmux
	cd "$FX_BASE"

	run env PATH="$BATS_TEST_TMPDIR/bin-without-gh" "$WTO" create feature/x --no-tmux </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"error Missing dependency: gh."* ]]

	run env PATH="$BATS_TEST_TMPDIR/bin-without-fzf" "$WTO" close </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"error Missing dependency: fzf."* ]]
	characterization_assert_snapshot_unchanged

	run env PATH="$BATS_TEST_TMPDIR/bin-without-git" "$WTO" init "$BATS_TEST_TMPDIR/not-created" </dev/null
	[ "$status" -eq 1 ]
	[[ "$output" == *"error Missing dependency: git."* ]]
	[ ! -e "$BATS_TEST_TMPDIR/not-created" ]
}
