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
REPO_ROOT=$(baseline_repo_root "$SCRIPT_PATH") || baseline_fail "cannot locate repository root"

FIXTURE_ROOT=$WORK_DIR/fixtures
[ -d "$FIXTURE_ROOT" ] || baseline_fail "fixture root missing: $FIXTURE_ROOT"

SHELL_BIN=${WTO_BASELINE_SHELL_BIN:-$REPO_ROOT/wto}
RUST_BIN=${WTO_BASELINE_RUST_BIN:-$REPO_ROOT/target/release/wto}
ITERATIONS=${WTO_BASELINE_ITERATIONS:-5}
WARMUP=${WTO_BASELINE_WARMUP:-1}
BINARIES=${WTO_BASELINE_BINARIES:-shell,rust}
RUN_ID=${WTO_BASELINE_RUN_ID:-manual}

[ -x "$SHELL_BIN" ] || baseline_fail "shell binary is not executable: $SHELL_BIN"
[ -x "$RUST_BIN" ] || baseline_fail "rust binary is not executable: $RUST_BIN"

baseline_require_cmd git
baseline_require_cmd awk
baseline_require_cmd sed
[ -x /usr/bin/time ] || baseline_fail "required command not found: /usr/bin/time"

HAS_STRACE=no
if command -v strace >/dev/null 2>&1; then
	HAS_STRACE=yes
fi

PTY_SCRIPT=
if baseline_find_pty_script >/dev/null 2>&1; then
	PTY_SCRIPT=$(baseline_find_pty_script)
fi

PARENT_ELAPSED_MODE=time-percent-e
PARENT_ELAPSED_RESOLUTION_S=0.01
PARENT_ELAPSED_NOTE='derived from /usr/bin/time %e; rounded to centiseconds so 0.00 means below timer resolution'
if baseline_supports_epoch_ns; then
	PARENT_ELAPSED_MODE=gnu-date-epoch-ns
	PARENT_ELAPSED_RESOLUTION_S=0.000000001
	PARENT_ELAPSED_NOTE='derived from GNU date +%s%N around command execution; /usr/bin/time is retained for peak RSS'
fi

RUSTC_VERSION=$(baseline_command_version rustc --version)
CARGO_VERSION=$(baseline_command_version cargo --version)
MISE_VERSION=$(baseline_command_version mise --version)
GIT_VERSION=$(baseline_command_version git --version)
TIME_VERSION='version flag unsupported'
if /usr/bin/time --version >/dev/null 2>&1; then
	TIME_VERSION=$(/usr/bin/time --version 2>&1 | awk 'NR == 1 { print; exit }')
fi
DATE_VERSION='version flag unsupported'
if command -v date >/dev/null 2>&1; then
	if date --version >/dev/null 2>&1; then
		DATE_VERSION=$(date --version 2>&1 | awk 'NR == 1 { print; exit }')
	fi
fi
STRACE_VERSION=unavailable
if [ "$HAS_STRACE" = yes ]; then
	STRACE_VERSION=$(baseline_command_version strace --version)
fi

RAW_FILE=$ARTIFACT_DIR/raw-samples.tsv
WORKLOAD_FILE=$ARTIFACT_DIR/workloads.tsv
MANIFEST_FILE=$ARTIFACT_DIR/command-manifest.tsv
CAVEATS_FILE=$ARTIFACT_DIR/caveats.tsv
META_FILE=$ARTIFACT_DIR/metadata.tsv

printf 'run_id\tbinary_id\tworkload_id\tsample_index\tfixture_id\tcommand_status\tparent_elapsed_s\tpeak_rss_kib\tchild_elapsed_s\tchild_spawn_count\tchild_metrics_status\tchild_metrics_reason\n' >"$RAW_FILE"
printf 'binary_id\tworkload_id\tmeasurement_status\treason\n' >"$WORKLOAD_FILE"
printf 'binary_id\tworkload_id\tfixture_id\tcwd_relative\targv\tenv_signature\titerations\twarmup\tneeds_pty\n' >"$MANIFEST_FILE"
printf 'scope\tworkload_id\tbinary_id\treason\n' >"$CAVEATS_FILE"
printf 'key\tvalue\n' >"$META_FILE"

SHELL_SHA=$(baseline_sha256_file "$SHELL_BIN")
RUST_SHA=$(baseline_sha256_file "$RUST_BIN")
SHELL_SIZE=$(wc -c <"$SHELL_BIN" | awk '{ print $1 }')
RUST_SIZE=$(wc -c <"$RUST_BIN" | awk '{ print $1 }')

{
	printf 'run_id\t%s\n' "$RUN_ID"
	printf 'git_commit\t%s\n' "$(git -C "$REPO_ROOT" rev-parse HEAD)"
	printf 'iterations\t%s\n' "$ITERATIONS"
	printf 'warmup\t%s\n' "$WARMUP"
	printf 'has_strace\t%s\n' "$HAS_STRACE"
	printf 'pty_script\t%s\n' "${PTY_SCRIPT:-unavailable}"
	printf 'shell_binary_path\t%s\n' "${SHELL_BIN#"$REPO_ROOT/"}"
	printf 'rust_binary_path\t%s\n' "${RUST_BIN#"$REPO_ROOT/"}"
	printf 'shell_artifact_size_bytes\t%s\n' "$SHELL_SIZE"
	printf 'rust_artifact_size_bytes\t%s\n' "$RUST_SIZE"
	printf 'shell_artifact_sha256\t%s\n' "$SHELL_SHA"
	printf 'rust_artifact_sha256\t%s\n' "$RUST_SHA"
	printf 'uname_s\t%s\n' "$(uname -s)"
	printf 'uname_r\t%s\n' "$(uname -r)"
	printf 'uname_m\t%s\n' "$(uname -m)"
	printf 'sh_path\t%s\n' "$(command -v sh)"
	printf 'git_version\t%s\n' "$GIT_VERSION"
	printf 'rustc_version\t%s\n' "$RUSTC_VERSION"
	printf 'cargo_version\t%s\n' "$CARGO_VERSION"
	printf 'mise_version\t%s\n' "$MISE_VERSION"
	printf 'date_version\t%s\n' "$DATE_VERSION"
	printf 'time_path\t/usr/bin/time\n'
	printf 'time_version\t%s\n' "$TIME_VERSION"
	printf 'strace_version\t%s\n' "$STRACE_VERSION"
	printf 'parent_elapsed_mode\t%s\n' "$PARENT_ELAPSED_MODE"
	printf 'parent_elapsed_resolution_s\t%s\n' "$PARENT_ELAPSED_RESOLUTION_S"
	printf 'parent_elapsed_note\t%s\n' "$PARENT_ELAPSED_NOTE"
} >>"$META_FILE"

for fixture in status-1 status-10 status-50 picker local-new local-close; do
	identity_file=$FIXTURE_ROOT/$fixture/identity.txt
	if [ -f "$identity_file" ]; then
		printf 'fixture_identity_%s\t%s\n' "$fixture" "$(cat "$identity_file")" >>"$META_FILE"
	fi
done

child_metrics_from_trace() {
	trace_file=$1
	awk '
		function to_seconds(ts, a, b, c) {
			split(ts, a, ":")
			split(a[3], b, ".")
			c = (a[1] * 3600) + (a[2] * 60) + b[1]
			if (b[2] != "") {
				c += ("0." b[2])
			}
			return c
		}
		NR == 1 { parent = $1 }
		$3 ~ /^execve\(/ {
			pid = $1
			ts = to_seconds($2)
			if (pid != parent) {
				spawn += 1
				if (!(pid in started)) {
					started[pid] = ts
				}
			}
		}
		$0 ~ /\+\+\+ exited with/ || $0 ~ /\+\+\+ killed by/ {
			pid = $1
			ts = to_seconds($2)
			if (pid != parent && (pid in started)) {
				duration += (ts - started[pid])
				delete started[pid]
			}
		}
		END {
			for (pid in started) {
				leftover = 1
			}
			if (leftover) {
				printf "unavailable\tunavailable\ttrace exited before all child processes were observed\n"
				exit
			}
			printf "%.6f\t%d\t\n", duration, spawn + 0
		}
	' "$trace_file"
}

workload_config() {
	workload_id=$1
	case $workload_id in
		version)
			fixture_id=none
			cwd_mode=repo-root
			needs_pty=no
			argv='version'
			;;
		help)
			fixture_id=none
			cwd_mode=repo-root
			needs_pty=no
			argv='--help'
			;;
		status-json-1)
			fixture_id='status-1'
			cwd_mode=managed
			needs_pty=no
			argv='status --format json'
			;;
		status-json-10)
			fixture_id='status-10'
			cwd_mode=managed
			needs_pty=no
			argv='status --format json'
			;;
		status-json-50)
			fixture_id='status-50'
			cwd_mode=managed
			needs_pty=no
			argv='status --format json'
			;;
		status-table-1)
			fixture_id='status-1'
			cwd_mode=managed
			needs_pty=no
			argv='status --format table'
			;;
		status-table-10)
			fixture_id='status-10'
			cwd_mode=managed
			needs_pty=no
			argv='status --format table'
			;;
		status-table-50)
			fixture_id='status-50'
			cwd_mode=managed
			needs_pty=no
			argv='status --format table'
			;;
		picker-create)
			fixture_id=picker
			cwd_mode=managed
			needs_pty=no
			argv='--yes create --no-tmux'
			;;
		first-tui-frame)
			fixture_id='status-10'
			cwd_mode=managed
			needs_pty=yes
			argv='status'
			;;
		local-new)
			fixture_id='local-new'
			cwd_mode=managed
			needs_pty=no
			argv='--yes new perf-branch --no-tmux'
			;;
		local-close)
			fixture_id='local-close'
			cwd_mode=managed
			needs_pty=no
			argv='--yes close close-me'
			;;
		*)
			baseline_fail "unknown workload id: $workload_id"
			;;
	esac
	WORKLOAD_FIXTURE_ID=$fixture_id
	WORKLOAD_CWD_MODE=$cwd_mode
	WORKLOAD_NEEDS_PTY=$needs_pty
	WORKLOAD_ARGV=$argv
}

initialize_managed_layout() {
	origin=$1
	managed=$2
	fixture_id=$3
	mkdir -p "$managed"
	bare=$managed/.bare
	git clone -q --bare "$origin" "$bare"
	git --git-dir="$bare" config remote.origin.fetch '+refs/heads/*:refs/remotes/origin/*'
	git --git-dir="$bare" fetch -q origin --prune
	for local_ref in $(git --git-dir="$bare" for-each-ref --format='%(refname)' refs/heads); do
		git --git-dir="$bare" update-ref -d "$local_ref" || return 1
	done
	git --git-dir="$bare" remote set-head origin -a >/dev/null 2>&1 || true
	git --git-dir="$bare" worktree add -q -b main "$managed/managed-main" origin/main

	case $fixture_id in
		status-1 | picker | local-new)
			;;
		status-10)
			idx=1
			while [ "$idx" -le 9 ]; do
				branch=$(printf 'feature-%02d' "$idx")
				git --git-dir="$bare" worktree add -q -b "$branch" "$managed/$branch" "origin/$branch"
				idx=$((idx + 1))
			done
			;;
		status-50)
			idx=1
			while [ "$idx" -le 49 ]; do
				branch=$(printf 'feature-%02d' "$idx")
				git --git-dir="$bare" worktree add -q -b "$branch" "$managed/$branch" "origin/$branch"
				idx=$((idx + 1))
			done
			;;
		local-close)
			git --git-dir="$bare" worktree add -q -b feature-01 "$managed/feature-01" origin/feature-01
			git --git-dir="$bare" worktree add -q -b close-me "$managed/close-me" origin/feature-01
			;;
		*)
			baseline_fail "unknown fixture for materialization: $fixture_id"
			;;
	esac
}

materialize_fixture() {
	fixture_id=$1
	template_dir=$2
	destination=$3
	rm -rf "$destination"
	mkdir -p "$destination"
	cp -a "$template_dir/origin.git" "$destination/origin.git"
	if [ -d "$template_dir/stub-state" ]; then
		cp -a "$template_dir/stub-state" "$destination/stub-state"
	fi
	cp "$template_dir/identity.txt" "$destination/identity.txt"
	initialize_managed_layout "$destination/origin.git" "$destination/managed" "$fixture_id"
}

run_once() {
	binary_path=$1
	needs_pty=$2
	run_cwd=$3
	path_value=$4
	stub_dir=$5
	home_dir=$6
	time_file=$7
	elapsed_file=$8
	trace_file=$9
	stdout_file=${10}
	stderr_file=${11}
	argv_string=${12}

	if [ "$PARENT_ELAPSED_MODE" = gnu-date-epoch-ns ]; then
		start_ns=$(baseline_now_epoch_ns)
	fi

	# shellcheck disable=SC2086
	set -- $argv_string
	if [ "$needs_pty" = yes ]; then
		command_string=$(printf '%s %s' "$(printf '%s' "$binary_path")" "$argv_string")
		if (
			cd "$run_cwd" &&
				WTO_COLOR=never GIT_TERMINAL_PROMPT=0 GIT_SSH_COMMAND=false LC_ALL=C \
					PATH="$path_value" WTO_STUB_DIR="$stub_dir" HOME="$home_dir" \
					/usr/bin/time -f 'elapsed=%e\nrss_kib=%M' -o "$time_file" \
					"$PTY_SCRIPT" -q -e -c "$command_string" /dev/null >"$stdout_file" 2>"$stderr_file"
		); then
			status=0
		else
			status=$?
		fi
	else
		if [ "$HAS_STRACE" = yes ]; then
			if (
				cd "$run_cwd" &&
					WTO_COLOR=never GIT_TERMINAL_PROMPT=0 GIT_SSH_COMMAND=false LC_ALL=C \
						PATH="$path_value" WTO_STUB_DIR="$stub_dir" HOME="$home_dir" \
						/usr/bin/time -f 'elapsed=%e\nrss_kib=%M' -o "$time_file" \
						strace -f -qq -tt -e trace=process -o "$trace_file" \
						"$binary_path" "$@" >"$stdout_file" 2>"$stderr_file"
			); then
				status=0
			else
				status=$?
			fi
		else
			if (
				cd "$run_cwd" &&
					WTO_COLOR=never GIT_TERMINAL_PROMPT=0 GIT_SSH_COMMAND=false LC_ALL=C \
						PATH="$path_value" WTO_STUB_DIR="$stub_dir" HOME="$home_dir" \
						/usr/bin/time -f 'elapsed=%e\nrss_kib=%M' -o "$time_file" \
						"$binary_path" "$@" >"$stdout_file" 2>"$stderr_file"
			); then
				status=0
			else
				status=$?
			fi
		fi
	fi

	if [ "$PARENT_ELAPSED_MODE" = gnu-date-epoch-ns ]; then
		end_ns=$(baseline_now_epoch_ns)
		baseline_elapsed_seconds_from_ns "$start_ns" "$end_ns" >"$elapsed_file"
	fi

	return "$status"
}

workload_ids='version
help
status-json-1
status-json-10
status-json-50
status-table-1
status-table-10
status-table-50
picker-create
first-tui-frame
local-new
local-close'

binary_spec_lines=$(printf '%s\n' "$BINARIES" | tr ',' '\n' | awk 'NF')

for bin_name in $binary_spec_lines; do
	case $bin_name in
		shell)
			BINARY_ID=shell
			BINARY_PATH=$SHELL_BIN
			;;
		rust)
			BINARY_ID=rust
			BINARY_PATH=$RUST_BIN
			;;
		*)
			baseline_fail "unknown binary name in WTO_BASELINE_BINARIES: $bin_name"
			;;
	esac

	for workload_id in $workload_ids; do
		workload_config "$workload_id"
		fixture_id=$WORKLOAD_FIXTURE_ID
		cwd_mode=$WORKLOAD_CWD_MODE
		needs_pty=$WORKLOAD_NEEDS_PTY
		argv=$WORKLOAD_ARGV
		env_signature='WTO_COLOR=never;GIT_TERMINAL_PROMPT=0;GIT_SSH_COMMAND=false;LC_ALL=C;PATH=<stubs+system>;WTO_STUB_DIR=<sample>'
		printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
			"$BINARY_ID" "$workload_id" "$fixture_id" "$cwd_mode" "$argv" "$env_signature" "$ITERATIONS" "$WARMUP" "$needs_pty" >>"$MANIFEST_FILE"

		if [ "$needs_pty" = yes ] && [ -z "$PTY_SCRIPT" ]; then
			reason='PTY workload not measured: script utility is unavailable and WTO_PTY_SCRIPT is not set'
			printf '%s\t%s\tnot-measured\t%s\n' "$BINARY_ID" "$workload_id" "$reason" >>"$WORKLOAD_FILE"
			printf 'workload\t%s\t%s\t%s\n' "$workload_id" "$BINARY_ID" "$reason" >>"$CAVEATS_FILE"
			continue
		fi

		printf '%s\t%s\tmeasured\t-\n' "$BINARY_ID" "$workload_id" >>"$WORKLOAD_FILE"
		if [ "$workload_id" = picker-create ]; then
			printf 'workload\t%s\t%s\t%s\n' "$workload_id" "$BINARY_ID" 'deterministic picker-code-path proxy with stubbed selection; excludes interactive fzf/TUI latency' >>"$CAVEATS_FILE"
		fi

		warm=1
		while [ "$warm" -le "$WARMUP" ]; do
			sample_root=$WORK_DIR/samples/$BINARY_ID/$workload_id/warmup-$warm
			rm -rf "$sample_root"
			mkdir -p "$sample_root"

			if [ "$fixture_id" = none ]; then
				run_cwd=$REPO_ROOT
			else
				materialize_fixture "$fixture_id" "$FIXTURE_ROOT/$fixture_id" "$sample_root/fixture"
				run_cwd=$sample_root/fixture/managed
			fi
			stub_dir=$sample_root/stub
			mkdir -p "$stub_dir"
			if [ "$fixture_id" != none ] && [ -d "$sample_root/fixture/stub-state" ]; then
				cp -a "$sample_root/fixture/stub-state"/. "$stub_dir"/
			fi
			path_value="$REPO_ROOT/test/stubs:$(baseline_tool_path)"
			home_dir=$sample_root/home
			mkdir -p "$home_dir"

			stdout_file=$sample_root/stdout.txt
			stderr_file=$sample_root/stderr.txt
			time_file=$sample_root/time.txt
			elapsed_file=$sample_root/elapsed.txt
			trace_file=$sample_root/trace.txt

			if ! run_once "$BINARY_PATH" "$needs_pty" "$run_cwd" "$path_value" "$stub_dir" "$home_dir" "$time_file" "$elapsed_file" "$trace_file" "$stdout_file" "$stderr_file" "$argv"; then
				baseline_fail "workload warmup failed ($BINARY_ID/$workload_id); stderr: $stderr_file"
			fi
			if [ -s "$stub_dir/unexpected.calls" ]; then
				baseline_fail "unmodeled stub invocation during warmup ($BINARY_ID/$workload_id): see $stub_dir/unexpected.calls"
			fi
			warm=$((warm + 1))
		done

		sample=1
		while [ "$sample" -le "$ITERATIONS" ]; do
			sample_root=$WORK_DIR/samples/$BINARY_ID/$workload_id/sample-$sample
			rm -rf "$sample_root"
			mkdir -p "$sample_root"

			if [ "$fixture_id" = none ]; then
				run_cwd=$REPO_ROOT
			else
				materialize_fixture "$fixture_id" "$FIXTURE_ROOT/$fixture_id" "$sample_root/fixture"
				run_cwd=$sample_root/fixture/managed
			fi

			stub_dir=$sample_root/stub
			mkdir -p "$stub_dir"
			if [ "$fixture_id" != none ] && [ -d "$sample_root/fixture/stub-state" ]; then
				cp -a "$sample_root/fixture/stub-state"/. "$stub_dir"/
			fi
			path_value="$REPO_ROOT/test/stubs:$(baseline_tool_path)"
			home_dir=$sample_root/home
			mkdir -p "$home_dir"

			stdout_file=$sample_root/stdout.txt
			stderr_file=$sample_root/stderr.txt
			time_file=$sample_root/time.txt
			elapsed_file=$sample_root/elapsed.txt
			trace_file=$sample_root/trace.txt

			if run_once "$BINARY_PATH" "$needs_pty" "$run_cwd" "$path_value" "$stub_dir" "$home_dir" "$time_file" "$elapsed_file" "$trace_file" "$stdout_file" "$stderr_file" "$argv"; then
				status=0
			else
				status=$?
			fi

			if [ -s "$stub_dir/unexpected.calls" ]; then
				baseline_fail "unmodeled stub invocation during sample ($BINARY_ID/$workload_id): see $stub_dir/unexpected.calls"
			fi
			if [ "$status" -ne 0 ]; then
				baseline_fail "workload failed ($BINARY_ID/$workload_id, sample $sample) with status $status; stderr: $stderr_file"
			fi

			if [ "$PARENT_ELAPSED_MODE" = gnu-date-epoch-ns ] && [ -f "$elapsed_file" ]; then
				parent_elapsed=$(cat "$elapsed_file")
			else
				parent_elapsed=$(awk -F= '/^elapsed=/{print $2}' "$time_file")
			fi
			peak_rss=$(awk -F= '/^rss_kib=/{print $2}' "$time_file")
			child_elapsed=unavailable
			child_spawn=unavailable
			child_status=unavailable
			child_reason='strace not available; child metrics unavailable with current local toolchain'

			if [ "$HAS_STRACE" = yes ] && [ "$needs_pty" = no ]; then
				child_fields=$(child_metrics_from_trace "$trace_file")
				child_elapsed=$(printf '%s\n' "$child_fields" | awk -F'\t' '{ print $1 }')
				child_spawn=$(printf '%s\n' "$child_fields" | awk -F'\t' '{ print $2 }')
				trace_reason=$(printf '%s\n' "$child_fields" | awk -F'\t' '{ print $3 }')
				if [ "$child_elapsed" = unavailable ] || [ "$child_spawn" = unavailable ]; then
					child_status=unavailable
					child_reason=$trace_reason
				else
					child_status=available
					child_reason=
				fi
			fi

			if [ "$needs_pty" = yes ]; then
				child_reason='child metrics unavailable for PTY workload in this harness'
			fi

			printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
				"$RUN_ID" "$BINARY_ID" "$workload_id" "$sample" "$fixture_id" "$status" "$parent_elapsed" "$peak_rss" "$child_elapsed" "$child_spawn" "$child_status" "$(baseline_escape_tabs "$child_reason")" >>"$RAW_FILE"

			sample=$((sample + 1))
		done

		if [ "$HAS_STRACE" = no ]; then
			printf 'metric\t%s\t%s\t%s\n' "$workload_id" "$BINARY_ID" 'child elapsed/spawn not measured because strace is unavailable' >>"$CAVEATS_FILE"
		fi
		if [ "$needs_pty" = yes ]; then
			printf 'metric\t%s\t%s\t%s\n' "$workload_id" "$BINARY_ID" 'child metrics unavailable for PTY workload in this harness' >>"$CAVEATS_FILE"
		fi
	done
done
