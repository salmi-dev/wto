#!/bin/sh
set -eu

SCRIPT_PATH=$0
SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$SCRIPT_PATH")" && pwd -P)
# shellcheck disable=SC1091
# shellcheck source=./lib/common.sh
. "$SCRIPT_DIR/lib/common.sh"

[ "$#" -eq 2 ] || baseline_fail "usage: $0 <work-dir> <artifact-dir>"
WORK_DIR=$1
ARTIFACT_DIR=$2

baseline_require_cmd git
baseline_require_cmd awk
baseline_require_cmd sha256sum

FIXTURE_ROOT=$WORK_DIR/fixtures
IDENTITIES_FILE=$ARTIFACT_DIR/fixture-identities.tsv

rm -rf "$FIXTURE_ROOT"
mkdir -p "$FIXTURE_ROOT" "$ARTIFACT_DIR"
printf 'fixture_id\tworktree_count\tidentity\n' >"$IDENTITIES_FILE"

export GIT_AUTHOR_NAME='Baseline Bot'
export GIT_AUTHOR_EMAIL='baseline@example.com'
export GIT_COMMITTER_NAME='Baseline Bot'
export GIT_COMMITTER_EMAIL='baseline@example.com'
export GIT_AUTHOR_DATE='2000-01-01T00:00:00Z'
export GIT_COMMITTER_DATE='2000-01-01T00:00:00Z'

add_branch_commit() {
	src=$1
	branch=$2
	content=$3
	git -C "$src" checkout -q main
	git -C "$src" checkout -q -B "$branch"
	printf '%s\n' "$content" >"$src/$branch.txt"
	git -C "$src" add "$branch.txt"
	git -C "$src" commit -q -m "branch $branch"
	git -C "$src" checkout -q main
}

make_managed_fixture() {
	fixture_dir=$1
	branch_total=$2
	worktree_total=$3
	mkdir -p "$fixture_dir"
	src=$fixture_dir/src
	origin=$fixture_dir/origin.git
	managed=$fixture_dir/managed
	bare=$managed/.bare

	git init -q "$src"
	git -C "$src" config user.email baseline@example.com
	git -C "$src" config user.name 'Baseline Bot'
	printf 'seed\n' >"$src/README.md"
	git -C "$src" add README.md
	git -C "$src" commit -q -m init
	git -C "$src" branch -M main

	idx=1
	while [ "$idx" -le "$branch_total" ]; do
		branch=$(printf 'feature-%02d' "$idx")
		add_branch_commit "$src" "$branch" "feature $idx"
		idx=$((idx + 1))
	done

	git clone -q --bare "$src" "$origin"
	git --git-dir="$origin" symbolic-ref HEAD refs/heads/main

	mkdir -p "$managed"
	git clone -q --bare "$origin" "$bare"
	git --git-dir="$bare" config remote.origin.fetch '+refs/heads/*:refs/remotes/origin/*'
	git --git-dir="$bare" fetch -q origin --prune
	for local_ref in $(git --git-dir="$bare" for-each-ref --format='%(refname)' refs/heads); do
		git --git-dir="$bare" update-ref -d "$local_ref" || return 1
	done
	git --git-dir="$bare" remote set-head origin -a >/dev/null 2>&1 || true
	git --git-dir="$bare" worktree add -q -b main "$managed/managed-main" origin/main

	work_idx=1
	while [ "$work_idx" -lt "$worktree_total" ]; do
		branch=$(printf 'feature-%02d' "$work_idx")
		git --git-dir="$bare" worktree add -q -b "$branch" "$managed/$branch" "origin/$branch"
		work_idx=$((work_idx + 1))
	done
}

write_status_stub() {
	fixture_dir=$1
	stub=$fixture_dir/stub-state
	mkdir -p "$stub"
	cat >"$stub/gh-pr-list.tsv" <<'EOF'
feature-01	#101	OPEN	https://example.invalid/pr/101
feature-02	#102	MERGED	https://example.invalid/pr/102
feature-03	#103	CLOSED	https://example.invalid/pr/103
EOF
}

assert_worktree_count() {
	fixture_dir=$1
	expected=$2
	actual=$(git --git-dir="$fixture_dir/managed/.bare" worktree list --porcelain | awk '/^worktree / { if ($2 !~ /\/\.bare$/) c += 1 } END { print c + 0 }')
	[ "$actual" -eq "$expected" ] || baseline_fail "fixture $fixture_dir has worktree count $actual (expected $expected)"
}

hash_fixture_identity() {
	fixture_id=$1
	fixture_dir=$2
	manifest=$fixture_dir/identity-manifest.txt
	{
		printf 'fixture_id=%s\n' "$fixture_id"
		git --git-dir="$fixture_dir/origin.git" for-each-ref --format='origin %(refname) %(objectname)' | LC_ALL=C sort
		git --git-dir="$fixture_dir/managed/.bare" for-each-ref --format='bare %(refname) %(objectname)' | LC_ALL=C sort
		git --git-dir="$fixture_dir/managed/.bare" worktree list --porcelain |
			sed "s#${fixture_dir}#<fixture>#g"
		if [ -d "$fixture_dir/stub-state" ]; then
			find "$fixture_dir/stub-state" -type f | LC_ALL=C sort | while IFS= read -r state_file; do
				rel=${state_file#"$fixture_dir/"}
				printf 'stub %s\n' "$rel"
				cat "$state_file"
			done
		fi
	} >"$manifest"
	baseline_sha256_file "$manifest"
}

make_status_fixture() {
	fixture_id=$1
	worktree_total=$2
	branch_total=$3
	fixture_dir=$FIXTURE_ROOT/$fixture_id
	make_managed_fixture "$fixture_dir" "$branch_total" "$worktree_total"
	write_status_stub "$fixture_dir"
	assert_worktree_count "$fixture_dir" "$worktree_total"
	identity=$(hash_fixture_identity "$fixture_id" "$fixture_dir")
	printf '%s\t%s\t%s\n' "$fixture_id" "$worktree_total" "$identity" >>"$IDENTITIES_FILE"
	printf '%s\n' "$identity" >"$fixture_dir/identity.txt"
}

make_picker_fixture() {
	fixture_id=picker
	fixture_dir=$FIXTURE_ROOT/$fixture_id
	make_managed_fixture "$fixture_dir" 12 1
	stub=$fixture_dir/stub-state
	mkdir -p "$stub"
	cat >"$stub/gh-pr-open.tsv" <<'EOF'
feature-03	103	2026-01-03T00:00:00Z
feature-11	111	2026-01-11T00:00:00Z
EOF
	printf '%s\n' 'feature-03' >"$stub/fzf-pick"
	git --git-dir="$fixture_dir/managed/.bare" show-ref --verify --quiet refs/remotes/origin/feature-03 || baseline_fail "picker fixture missing origin/feature-03"
	identity=$(hash_fixture_identity "$fixture_id" "$fixture_dir")
	printf '%s\t%s\t%s\n' "$fixture_id" 1 "$identity" >>"$IDENTITIES_FILE"
	printf '%s\n' "$identity" >"$fixture_dir/identity.txt"
}

make_local_new_fixture() {
	fixture_id=local-new
	fixture_dir=$FIXTURE_ROOT/$fixture_id
	make_managed_fixture "$fixture_dir" 8 1
	remote_url=$(git --git-dir="$fixture_dir/managed/.bare" remote get-url origin)
	case $remote_url in
		/*) ;;
		*) baseline_fail "local-new origin URL is not local path: $remote_url" ;;
	esac
	identity=$(hash_fixture_identity "$fixture_id" "$fixture_dir")
	printf '%s\t%s\t%s\n' "$fixture_id" 1 "$identity" >>"$IDENTITIES_FILE"
	printf '%s\n' "$identity" >"$fixture_dir/identity.txt"
}

make_local_close_fixture() {
	fixture_id=local-close
	fixture_dir=$FIXTURE_ROOT/$fixture_id
	make_managed_fixture "$fixture_dir" 8 2
	bare=$fixture_dir/managed/.bare
	git --git-dir="$bare" worktree add -q -b close-me "$fixture_dir/managed/close-me" origin/feature-01
	assert_worktree_count "$fixture_dir" 3
	identity=$(hash_fixture_identity "$fixture_id" "$fixture_dir")
	printf '%s\t%s\t%s\n' "$fixture_id" 3 "$identity" >>"$IDENTITIES_FILE"
	printf '%s\n' "$identity" >"$fixture_dir/identity.txt"
}

make_status_fixture status-1 1 4
make_status_fixture status-10 10 14
make_status_fixture status-50 50 60
make_picker_fixture
make_local_new_fixture
make_local_close_fixture

printf 'fixture_id\tidentity\n' >"$ARTIFACT_DIR/fixture-identity-check.tsv"
awk 'NR > 1 { print $1 "\t" $3 }' "$IDENTITIES_FILE" >>"$ARTIFACT_DIR/fixture-identity-check.tsv"
