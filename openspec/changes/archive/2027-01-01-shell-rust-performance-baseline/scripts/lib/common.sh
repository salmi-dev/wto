# Shared helpers for the shell-rust performance baseline scripts.

baseline_fail() {
	printf 'baseline: %s\n' "$*" >&2
	exit 1
}

baseline_require_cmd() {
	command -v "$1" >/dev/null 2>&1 || baseline_fail "required command not found: $1"
}

baseline_repo_root() {
	script_dir=$(CDPATH='' cd -- "$(dirname -- "$1")" && pwd -P) || return 1
	dir=$script_dir
	while [ "$dir" != '/' ]; do
		if [ -d "$dir/.git" ] || [ -f "$dir/.git" ]; then
			printf '%s\n' "$dir"
			return 0
		fi
		dir=$(dirname -- "$dir")
	done
	return 1
}

baseline_sha256_file() {
	sha256sum "$1" | awk '{ print $1 }'
}

baseline_copy_dir() {
	src=$1
	dst=$2
	rm -rf "$dst"
	mkdir -p "$dst"
	cp -a "$src"/. "$dst"/
}

baseline_tool_path() {
	git_path=$(command -v git) || return 1
	git_dir=$(dirname -- "$git_path") || return 1
	printf '%s:%s\n' "$git_dir" '/usr/bin:/bin'
}

baseline_find_pty_script() {
	if [ -n "${WTO_PTY_SCRIPT:-}" ]; then
		if [ -f "$WTO_PTY_SCRIPT" ] && [ -x "$WTO_PTY_SCRIPT" ]; then
			printf '%s\n' "$WTO_PTY_SCRIPT"
			return 0
		fi
		baseline_fail "WTO_PTY_SCRIPT is not an executable file: $WTO_PTY_SCRIPT"
	fi
	if command -v script >/dev/null 2>&1; then
		command -v script
		return 0
	fi
	return 1
}

baseline_supports_epoch_ns() {
	command -v date >/dev/null 2>&1 || return 1
	probe=$(date +%s%N 2>/dev/null || true)
	case $probe in
		'' | *[!0-9]*)
			return 1
			;;
	esac
	[ "${#probe}" -ge 11 ] || return 1
	return 0
}

baseline_now_epoch_ns() {
	date +%s%N
}

baseline_elapsed_seconds_from_ns() {
	start_ns=$1
	end_ns=$2
	diff_ns=$((end_ns - start_ns))
	if [ "$diff_ns" -lt 0 ]; then
		diff_ns=0
	fi
	awk -v ns="$diff_ns" 'BEGIN { printf "%.9f\n", ns / 1000000000 }'
}

baseline_command_version() {
	command_name=$1
	shift
	if command -v "$command_name" >/dev/null 2>&1; then
		"$command_name" "$@" 2>&1 | awk 'NR == 1 { print; exit }'
	else
		printf 'unavailable\n'
	fi
}

baseline_percentile_nearest_rank() {
	percent=$1
	file=$2
	count=$(wc -l <"$file" | awk '{ print $1 }')
	[ "$count" -gt 0 ] || return 1
	rank=$(((percent * count + 99) / 100))
	sort -n "$file" | awk -v want="$rank" 'NR == want { print; exit }'
}

baseline_escape_tabs() {
	printf '%s' "$1" | tr '\t' ' '
}
