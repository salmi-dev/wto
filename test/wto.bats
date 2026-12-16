#!/usr/bin/env bats

setup() {
	REPO_ROOT=$(cd "$BATS_TEST_DIRNAME/.." && pwd -P)
	WTO="$REPO_ROOT/wto"
	VERSION=$(sed -n 's/^VERSION=//p' "$WTO")
}

@test "version prints only semver when stdout is not a terminal" {
	run "$WTO" version

	[ "$status" -eq 0 ]
	[ "$output" = "$VERSION" ]
}

@test "--version prints only semver when stdout is not a terminal" {
	run "$WTO" --version

	[ "$status" -eq 0 ]
	[ "$output" = "$VERSION" ]
}

@test "help includes banner, version, and commands" {
	run env WTO_COLOR=never "$WTO" --help

	[ "$status" -eq 0 ]
	[[ "$output" == *"██╗    ██╗████████╗ ██████╗"* ]]
	[[ "$output" == *"wto v$VERSION - WorkTree Organizer"* ]]
	[[ "$output" == *"wto [status] [--format table|json]"* ]]
	[[ "$output" == *"wto init [directory]"* ]]
	[[ "$output" == *"wto new [-y] <branch> [--from <branch>]"* ]]
	[[ "$output" == *"wto worktree version"* ]]
	[[ "$output" == *"Status table icons"* ]]
	[[ "$output" == *"✓  Clean worktree"* ]]
	[[ "$output" == *"⚠  Uncommitted changes"* ]]
	[[ "$output" == *"✗  Worktree path is missing"* ]]
	[[ "$output" == *"↑N Commits ahead"* ]]
	[[ "$output" == *"↓N Commits behind"* ]]
}

@test "unknown command prints a clear error and compact hint" {
	run env WTO_COLOR=never "$WTO" asdasd

	[ "$status" -eq 1 ]
	[[ "$output" == *"error Unknown command: asdasd"* ]]
	[[ "$output" == *"Usage: wto <command> [options]"* ]]
	[[ "$output" == *"Run 'wto --help' for full usage."* ]]
	[[ "$output" != *"Structure:"* ]]
}

@test "unknown worktree command prints a clear error and compact hint" {
	run env WTO_COLOR=never "$WTO" worktree nope

	[ "$status" -eq 1 ]
	[[ "$output" == *"error Unknown worktree command: nope"* ]]
	[[ "$output" == *"Worktree: wto worktree <status|init|new|create|tmux|version|close|agent>"* ]]
	[[ "$output" != *"Structure:"* ]]
}

make_managed_repo() {
	tmp=$1
	src="$tmp/src"
	origin="$tmp/origin.git"
	managed="$tmp/managed"

	git init "$src" >/dev/null
	git -C "$src" config user.email test@example.com
	git -C "$src" config user.name Test
	printf 'hello\n' >"$src/README.md"
	git -C "$src" add README.md
	git -C "$src" commit -m init >/dev/null
	git -C "$src" branch -M main
	git -C "$src" checkout -b feature/status >/dev/null 2>&1
	printf 'feature\n' >"$src/feature.txt"
	git -C "$src" add feature.txt
	git -C "$src" commit -m feature >/dev/null
	git clone --bare "$src" "$origin" >/dev/null 2>&1
	git --git-dir="$origin" symbolic-ref HEAD refs/heads/main

	mkdir -p "$managed"
	git clone --bare "$origin" "$managed/.bare" >/dev/null 2>&1
	git --git-dir="$managed/.bare" config remote.origin.fetch '+refs/heads/*:refs/remotes/origin/*'
	git --git-dir="$managed/.bare" fetch origin --prune >/dev/null
	git --git-dir="$managed/.bare" update-ref -d refs/heads/main
	git --git-dir="$managed/.bare" update-ref -d refs/heads/feature/status
	git --git-dir="$managed/.bare" worktree add -b main "$managed/managed-main" origin/main >/dev/null
	git --git-dir="$managed/.bare" worktree add -b feature/status "$managed/feature/status" origin/feature/status >/dev/null
}

@test "init creates a bare repo and an unborn main worktree in wto layout" {
	tmp=$(mktemp -d)
	target="$tmp/my-project"
	mkdir -p "$target"
	printf 'keep me\n' >"$target/existing.txt"

	run env WTO_COLOR=never "$WTO" init "$target"

	[ "$status" -eq 0 ]
	[ -d "$target/.bare" ]
	[ -f "$target/existing.txt" ]
	[ -f "$target/my-project-main/.git" ]
	[ "$(git --git-dir="$target/.bare" rev-parse --is-bare-repository)" = true ]
	[ "$(git -C "$target/my-project-main" branch --show-current)" = main ]
	[[ "$(git -C "$target/my-project-main" status --short --branch)" == *"No commits yet on main"* ]]
}

@test "init defaults to the current directory and refuses to replace an existing managed repo" {
	tmp=$(mktemp -d)
	cd "$tmp"
	run env WTO_COLOR=never "$WTO" init

	[ "$status" -eq 0 ]
	[ -d "$tmp/.bare" ]
	[ -d "$tmp/$(basename "$tmp")-main" ]

	run env WTO_COLOR=never "$WTO" init
	[ "$status" -eq 1 ]
	[[ "$output" == *"Bare repository already exists"* ]]
}

@test "status is the default command and prints json when stdout is not a terminal" {
	tmp=$(mktemp -d)
	make_managed_repo "$tmp"
	git_dir=$(dirname "$(command -v git)")

	cd "$tmp/managed"
	run env WTO_COLOR=never PATH="$git_dir:/usr/bin:/bin" "$WTO"

	[ "$status" -eq 0 ]
	[[ "$output" == \{\"baseDir\":* ]]
	[[ "$output" == *"\"worktrees\":["* ]]
	[[ "$output" == *"\"name\":\"managed-main\""* ]]
	[[ "$output" == *"\"branch\":\"main\""* ]]
	[[ "$output" == *"\"remoteBranch\":\"origin/main\""* ]]
	[[ "$output" == *"\"name\":\"feature/status\""* ]]
	[[ "$output" == *"\"branch\":\"feature/status\""* ]]
	[[ "$output" == *"\"state\":\"clean\""* ]]
}

@test "status --format table prints a banner and box-drawing table" {
	tmp=$(mktemp -d)
	make_managed_repo "$tmp"
	git_dir=$(dirname "$(command -v git)")
	managed_path=$(cd "$tmp/managed" && pwd -P)

	cd "$tmp/managed"
	run env WTO_COLOR=never PATH="$git_dir:/usr/bin:/bin" "$WTO" status --format table

	[ "$status" -eq 0 ]
	[[ "$output" == *"██╗    ██╗████████╗ ██████╗"* ]]
	[[ "$output" == *"status $managed_path"* ]]
	[[ "$output" == *"┌"* ]]
	[[ "$output" == *"│ here │ worktree"* ]]
	[[ "$output" == *"├"* ]]
	[[ "$output" == *"└"* ]]
	[[ "$output" == *"managed-main"* ]]
	[[ "$output" == *"feature/status"* ]]
	[[ "$output" == *"-> origin/main"* ]]
	[[ "$output" == *"-> origin/feature/status"* ]]

	# Every table row must retain all five column boundaries and every line
	# must have the same rendered width, including the multiline worktree rows.
	printf '%s\n' "$output" | awk '
		/^[┌│├└]/ {
			line = $0
			if (line ~ /^│/) {
				count = gsub(/│/, "&", line)
				if (count != 5) failed = 1
				body++
			}
			if (line ~ /^├/) separators++
			gsub("┌", "+", line); gsub("┬", "+", line); gsub("┐", "+", line)
			gsub("├", "+", line); gsub("┼", "+", line); gsub("┤", "+", line)
			gsub("└", "+", line); gsub("┴", "+", line); gsub("┘", "+", line)
			gsub("─", "-", line); gsub("│", "|", line)
			gsub("✓", "v", line); gsub("⚠", "!", line); gsub("✗", "x", line)
			gsub("↑", "^", line); gsub("↓", "v", line)
			if (width == 0) width = length(line)
			if (length(line) != width) failed = 1
		}
		END { if (failed || body != 5 || separators != 2) exit 1 }
	'
}

@test "status table shows dirty and ahead badges inline in the worktree column" {
	tmp=$(mktemp -d)
	make_managed_repo "$tmp"
	git_dir=$(dirname "$(command -v git)")
	worktree="$tmp/managed/feature/status"
	git -C "$worktree" config user.email test@example.com
	git -C "$worktree" config user.name Test

	printf 'ahead commit\n' >>"$worktree/feature.txt"
	git -C "$worktree" add feature.txt
	git -C "$worktree" commit -m ahead >/dev/null
	printf 'uncommitted change\n' >>"$worktree/feature.txt"
	git -C "$tmp/src" remote add origin "$tmp/origin.git"
	printf 'remote advance\n' >"$tmp/src/remote.txt"
	git -C "$tmp/src" add remote.txt
	git -C "$tmp/src" commit -m remote >/dev/null
	git -C "$tmp/src" push origin feature/status >/dev/null
	git --git-dir="$tmp/managed/.bare" fetch origin >/dev/null 2>&1
	cd "$tmp/managed"
	run env WTO_COLOR=always PATH="$git_dir:/usr/bin:/bin" "$WTO" status --format table

	[ "$status" -eq 0 ]
	[[ "$output" == *$'\033[33m⚠\033[0m'* ]]
	[[ "$output" == *$'\033[33m↑1\033[0m'* ]]
	[[ "$output" == *$'\033[33m↓1\033[0m'* ]]
	[[ "$output" != *"│ state "* ]]
	[[ "$output" != *"│ ahead "* ]]
	[[ "$output" != *"│ behind "* ]]
}

@test "status table distinguishes the remote prefix and divergent local branch with color" {
	tmp=$(mktemp -d)
	make_managed_repo "$tmp"
	git_dir=$(dirname "$(command -v git)")
	managed="$tmp/managed"

	git --git-dir="$managed/.bare" worktree add -b local/status "$managed/local/status" origin/feature/status >/dev/null
	git -C "$managed/local/status" branch --set-upstream-to=origin/feature/status >/dev/null
	git --git-dir="$managed/.bare" worktree add -b missing/status "$managed/missing/status" origin/main >/dev/null
	rm -rf "$managed/missing/status"
	cd "$managed"
	run env WTO_COLOR=always PATH="$git_dir:/usr/bin:/bin" "$WTO" status --format table

	[ "$status" -eq 0 ]
	[[ "$output" == *$'\033[32m✓\033[0m'* ]]
	[[ "$output" == *$'\033[31m✗\033[0m'* ]]
	[[ "$output" == *$'\033[34morigin/'* ]]
	[[ "$output" == *$'\033[36mfeature/status\033[0m'* ]]
	[[ "$output" == *$'\033[33m+ local/status'* ]]
}

@test "--format can force default status output without naming status" {
	tmp=$(mktemp -d)
	make_managed_repo "$tmp"
	git_dir=$(dirname "$(command -v git)")

	cd "$tmp/managed"
	run env WTO_COLOR=never PATH="$git_dir:/usr/bin:/bin" "$WTO" --format table

	[ "$status" -eq 0 ]
	[[ "$output" == *"│ here │ worktree"* ]]
	[[ "$output" == *"managed-main"* ]]
}

@test "failed clone reports the failed wto operation and exit code" {
	tmp=$(mktemp -d)

	run env WTO_COLOR=never "$WTO" clone /definitely/not/a/repo "$tmp/managed"

	[ "$status" -eq 1 ]
	[[ "$output" == *"fatal: repository '/definitely/not/a/repo' does not exist"* ]]
	[[ "$output" == *"error Failed to clone bare repository into"* ]]
	[[ "$output" == *"(exit 128)."* ]]
}

@test "missing remote branch reports the branch that failed to fetch" {
	tmp=$(mktemp -d)
	src="$tmp/src"
	origin="$tmp/origin.git"
	managed="$tmp/managed"

	git init "$src" >/dev/null
	git -C "$src" config user.email test@example.com
	git -C "$src" config user.name Test
	printf 'hello\n' >"$src/README.md"
	git -C "$src" add README.md
	git -C "$src" commit -m init >/dev/null
	git -C "$src" branch -M main
	git clone --bare "$src" "$origin" >/dev/null 2>&1
	git --git-dir="$origin" symbolic-ref HEAD refs/heads/main

	printf 'n\n' | env WTO_COLOR=never "$WTO" clone "$origin" "$managed" >/dev/null

	cd "$managed"
	run env WTO_COLOR=never "$WTO" create no-such-branch

	[ "$status" -eq 1 ]
	[[ "$output" == *"fatal: couldn't find remote ref refs/heads/no-such-branch"* ]]
	[[ "$output" == *"error Failed to fetch branch 'no-such-branch' from origin (exit 128)."* ]]
}

make_new_branch_fixture() {
	tmp=$1
	make_managed_repo "$tmp"
	git -C "$tmp/src" checkout -b next main >/dev/null 2>&1
	printf 'next\n' >"$tmp/src/next.txt"
	git -C "$tmp/src" add next.txt
	git -C "$tmp/src" commit -m next >/dev/null
	git -C "$tmp/src" push "$tmp/origin.git" next >/dev/null 2>&1
	git --git-dir="$tmp/managed/.bare" fetch origin >/dev/null 2>&1
	git --git-dir="$tmp/managed/.bare" symbolic-ref refs/remotes/origin/HEAD refs/remotes/origin/main
}

@test "new without --from starts from the default branch and pushes it" {
	tmp=$(mktemp -d)
	make_new_branch_fixture "$tmp"
	bare="$tmp/managed/.bare"
	main_sha=$(git --git-dir="$bare" rev-parse origin/main)

	cd "$tmp/managed"
	run env WTO_COLOR=never "$WTO" new feat/x --no-tmux

	[ "$status" -eq 0 ]
	[ "$(git -C "$tmp/managed/feat/x" rev-parse HEAD)" = "$main_sha" ]
	[ "$(git --git-dir="$tmp/origin.git" rev-parse refs/heads/feat/x)" = "$main_sha" ]
	[ "$(git --git-dir="$bare" config branch.feat/x.remote)" = origin ]
}

@test "new --from starts from the selected origin branch and pushes it" {
	tmp=$(mktemp -d)
	make_new_branch_fixture "$tmp"
	bare="$tmp/managed/.bare"
	next_sha=$(git --git-dir="$tmp/origin.git" rev-parse refs/heads/next)
	main_sha=$(git --git-dir="$bare" rev-parse origin/main)
	[ "$next_sha" != "$main_sha" ]

	cd "$tmp/managed"
	run env WTO_COLOR=never "$WTO" new feat/x --from next --no-tmux

	[ "$status" -eq 0 ]
	[ "$(git -C "$tmp/managed/feat/x" rev-parse HEAD)" = "$next_sha" ]
	[ "$(git --git-dir="$tmp/origin.git" rev-parse refs/heads/feat/x)" = "$next_sha" ]
	[ "$(git --git-dir="$bare" config branch.feat/x.remote)" = origin ]
	[ "$(git --git-dir="$bare" config branch.feat/x.merge)" = refs/heads/feat/x ]
}

@test "new --no-push creates the worktree without pushing or tracking the branch" {
	tmp=$(mktemp -d)
	make_new_branch_fixture "$tmp"
	bare="$tmp/managed/.bare"
	main_sha=$(git --git-dir="$bare" rev-parse origin/main)

	cd "$tmp/managed"
	run env WTO_COLOR=never "$WTO" new feat/x --no-push --no-tmux

	[ "$status" -eq 0 ]
	[ "$(git -C "$tmp/managed/feat/x" rev-parse HEAD)" = "$main_sha" ]
	! git --git-dir="$tmp/origin.git" show-ref --verify --quiet refs/heads/feat/x
	[ -z "$(git --git-dir="$bare" config branch.feat/x.remote)" ]
	[ -z "$(git --git-dir="$bare" config branch.feat/x.merge)" ]
	[[ "$output" != *"branch pushed to origin"* ]]
}

@test "new accepts --from=<branch> and --from before the branch name" {
	tmp=$(mktemp -d)
	make_new_branch_fixture "$tmp"
	next_sha=$(git --git-dir="$tmp/origin.git" rev-parse refs/heads/next)

	cd "$tmp/managed"
	run env WTO_COLOR=never "$WTO" new feat/a --from=next --no-tmux
	[ "$status" -eq 0 ]
	[ "$(git -C "$tmp/managed/feat/a" rev-parse HEAD)" = "$next_sha" ]

	run env WTO_COLOR=never "$WTO" new --no-tmux --from next feat/b
	[ "$status" -eq 0 ]
	[ "$(git -C "$tmp/managed/feat/b" rev-parse HEAD)" = "$next_sha" ]
}

@test "worktree new accepts --from" {
	tmp=$(mktemp -d)
	make_new_branch_fixture "$tmp"
	next_sha=$(git --git-dir="$tmp/origin.git" rev-parse refs/heads/next)

	cd "$tmp/managed"
	run env WTO_COLOR=never "$WTO" worktree new feat/x --from next --no-tmux

	[ "$status" -eq 0 ]
	[ "$(git -C "$tmp/managed/feat/x" rev-parse HEAD)" = "$next_sha" ]
}

@test "new --from with a missing origin branch fails without creating anything" {
	tmp=$(mktemp -d)
	make_new_branch_fixture "$tmp"
	bare="$tmp/managed/.bare"

	cd "$tmp/managed"
	run env WTO_COLOR=never "$WTO" new feat/x --from does-not-exist --no-tmux

	[ "$status" -eq 1 ]
	[[ "$output" == *"Source branch not found on origin: does-not-exist"* ]]
	[ ! -e "$tmp/managed/feat/x" ]
	! git --git-dir="$bare" show-ref --verify --quiet refs/heads/feat/x
	! git --git-dir="$tmp/origin.git" show-ref --verify --quiet refs/heads/feat/x
}

@test "new --from does not match a nested origin branch ending in the same name" {
	tmp=$(mktemp -d)
	make_managed_repo "$tmp"
	git -C "$tmp/src" checkout -b feature/next main >/dev/null 2>&1
	git -C "$tmp/src" push "$tmp/origin.git" feature/next >/dev/null 2>&1
	git --git-dir="$tmp/managed/.bare" fetch origin >/dev/null 2>&1
	git --git-dir="$tmp/managed/.bare" symbolic-ref refs/remotes/origin/HEAD refs/remotes/origin/main
	bare="$tmp/managed/.bare"
	! git --git-dir="$tmp/origin.git" show-ref --verify --quiet refs/heads/next

	cd "$tmp/managed"
	run env WTO_COLOR=never "$WTO" new feat/x --from next --no-tmux

	[ "$status" -eq 1 ]
	[[ "$output" == *"Source branch not found on origin: next"* ]]
	[ ! -e "$tmp/managed/feat/x" ]
	! git --git-dir="$bare" show-ref --verify --quiet refs/heads/feat/x
	! git --git-dir="$tmp/origin.git" show-ref --verify --quiet refs/heads/feat/x
}

@test "new --from reports an unreachable origin as a verification failure, not a missing branch" {
	tmp=$(mktemp -d)
	make_new_branch_fixture "$tmp"
	bare="$tmp/managed/.bare"
	git --git-dir="$bare" config remote.origin.url "$tmp/no-such-origin.git"

	cd "$tmp/managed"
	run env WTO_COLOR=never "$WTO" new feat/x --from next --no-tmux

	[ "$status" -eq 1 ]
	[[ "$output" == *"Could not verify source branch 'next' on origin"* ]]
	[[ "$output" != *"not found on origin"* ]]
	[[ "$output" != *"no-such-origin"* ]]
	[ ! -e "$tmp/managed/feat/x" ]
	! git --git-dir="$bare" show-ref --verify --quiet refs/heads/feat/x
	! git --git-dir="$tmp/origin.git" show-ref --verify --quiet refs/heads/feat/x
}

@test "new --from rejects a missing, empty, or invalid value without creating anything" {
	tmp=$(mktemp -d)
	make_new_branch_fixture "$tmp"

	cd "$tmp/managed"
	run env WTO_COLOR=never "$WTO" new feat/x --from
	[ "$status" -eq 1 ]
	[[ "$output" == *"--from requires a branch name."* ]]

	run env WTO_COLOR=never "$WTO" new feat/x --from=
	[ "$status" -eq 1 ]
	[[ "$output" == *"--from requires a branch name."* ]]

	run env WTO_COLOR=never "$WTO" new feat/x --from "bad..name" --no-tmux
	[ "$status" -eq 1 ]
	[[ "$output" == *"Invalid source branch name: bad..name"* ]]

	[ ! -e "$tmp/managed/feat/x" ]
	! git --git-dir="$tmp/origin.git" show-ref --verify --quiet refs/heads/feat/x
}

@test "new still rejects unknown trailing options" {
	tmp=$(mktemp -d)
	make_new_branch_fixture "$tmp"

	cd "$tmp/managed"
	run env WTO_COLOR=never "$WTO" new feat/x --bogus

	[ "$status" -eq 1 ]
	[[ "$output" == *"Unknown new option: --bogus"* ]]
}

@test "agent guide documents new --from" {
	run env WTO_COLOR=never "$WTO" agent

	[ "$status" -eq 0 ]
	[[ "$output" == *"new --yes <branch> [--from <origin-branch>]"* ]]
}
