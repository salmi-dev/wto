#!/bin/sh
set -eu

SCRIPT_PATH=$0
SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$SCRIPT_PATH")" && pwd -P)
# shellcheck disable=SC1091
# shellcheck source=./lib/common.sh
. "$SCRIPT_DIR/lib/common.sh"

[ "$#" -eq 1 ] || baseline_fail "usage: $0 <artifact-dir>"
ARTIFACT_DIR=$1

WORKLOAD_FILE=$ARTIFACT_DIR/workloads.tsv
MANIFEST_FILE=$ARTIFACT_DIR/command-manifest.tsv
RAW_FILE=$ARTIFACT_DIR/raw-samples.tsv
SUMMARY_FILE=$ARTIFACT_DIR/summary.tsv
META_FILE=$ARTIFACT_DIR/metadata.tsv
CAVEATS_FILE=$ARTIFACT_DIR/caveats.tsv

for required in "$WORKLOAD_FILE" "$MANIFEST_FILE" "$RAW_FILE" "$SUMMARY_FILE" "$META_FILE" "$CAVEATS_FILE"; do
	[ -f "$required" ] || baseline_fail "missing artifact file: $required"
done

required_workloads='version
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

binary_ids=$(awk -F '\t' 'NR > 1 { print $1 }' "$WORKLOAD_FILE" | LC_ALL=C sort -u)

for binary_id in $binary_ids; do
	for workload_id in $required_workloads; do
		awk -F '\t' -v b="$binary_id" -v w="$workload_id" 'NR > 1 && $1 == b && $2 == w { found = 1 } END { exit !found }' "$WORKLOAD_FILE" ||
			baseline_fail "missing workload entry for $binary_id/$workload_id"
	done
done

awk -F '\t' 'NR > 1 && $3 == "not-measured" && $4 == "" {
		printf "not-measured workload missing reason: %s/%s\n", $1, $2 >"/dev/stderr"
		exit 1
	}' "$WORKLOAD_FILE" || baseline_fail "workloads file has not-measured rows without reasons"

if printf '%s\n' "$binary_ids" | grep -Fxq shell && printf '%s\n' "$binary_ids" | grep -Fxq rust; then
	awk -F '\t' 'NR > 1 {
			key = $2 FS $3 FS $4 FS $5 FS $6 FS $7 FS $8 FS $9
			rows[$1 FS $2] = key
		}
		END {
			for (k in rows) {
				split(k, a, FS)
				b = a[1]
				w = a[2]
				if (b == "shell") {
					r = "rust" FS w
					if (rows[r] != rows[k]) {
						printf "manifest mismatch for workload %s\n", w >"/dev/stderr"
						exit 1
					}
				}
			}
		}' "$MANIFEST_FILE" || baseline_fail "manifest mismatch across binaries"
fi

awk -F '\t' 'NR > 1 {
		if ($7 == "" || $8 == "" || $9 == "" || $10 == "" || $11 == "") {
			printf "raw sample row missing required metric/status field at %s/%s sample %s\n", $2, $3, $4 >"/dev/stderr"
			exit 1
		}
		if ($11 == "unavailable" && $12 == "") {
			printf "raw sample unavailable child metrics missing reason at %s/%s sample %s\n", $2, $3, $4 >"/dev/stderr"
			exit 1
		}
		if ($11 == "available" && ($9 == "unavailable" || $10 == "unavailable")) {
			printf "raw sample child metrics marked available but values unavailable at %s/%s sample %s\n", $2, $3, $4 >"/dev/stderr"
			exit 1
		}
	}' "$RAW_FILE" || baseline_fail "raw sample rows do not consistently mark measured vs unavailable child metrics"

awk -F '\t' 'NR == 1 { next } {
		if ($4 == "" || $5 == "") {
			printf "missing parent percentiles for %s/%s\n", $1, $2 >"/dev/stderr"
			exit 1
		}
	}' "$SUMMARY_FILE" || baseline_fail "summary missing percentiles"

pty_script=$(awk -F '\t' 'NR > 1 && $1 == "pty_script" { print $2; exit }' "$META_FILE")
if [ "$pty_script" = unavailable ]; then
	for binary_id in $binary_ids; do
		awk -F '\t' -v b="$binary_id" 'NR > 1 && $1 == b && $2 == "first-tui-frame" && $3 == "not-measured" { found = 1 }
			END { exit !found }' "$WORKLOAD_FILE" || baseline_fail "first-tui-frame must be not-measured when PTY helper is unavailable ($binary_id)"
	done
fi

for binary_id in $binary_ids; do
	awk -F '\t' -v b="$binary_id" 'NR > 1 && $1 == "workload" && $2 == "picker-create" && $3 == b && $4 ~ /proxy/ { found = 1 }
		END { exit !found }' "$CAVEATS_FILE" || baseline_fail "picker-create proxy caveat missing for $binary_id"
done

if printf '%s\n' "$binary_ids" | grep -Fxq shell; then
	awk -F '\t' 'NR > 1 && $1 == "shell_artifact_size_bytes" { found = 1 } END { exit !found }' "$META_FILE" ||
		baseline_fail "shell artifact size missing from metadata"
fi
if printf '%s\n' "$binary_ids" | grep -Fxq rust; then
	awk -F '\t' 'NR > 1 && $1 == "rust_artifact_size_bytes" { found = 1 } END { exit !found }' "$META_FILE" ||
		baseline_fail "rust artifact size missing from metadata"
fi
