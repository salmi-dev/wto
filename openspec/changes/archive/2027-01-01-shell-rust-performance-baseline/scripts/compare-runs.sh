#!/bin/sh
set -eu

SCRIPT_PATH=$0
SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$SCRIPT_PATH")" && pwd -P)
# shellcheck disable=SC1091
# shellcheck source=./lib/common.sh
. "$SCRIPT_DIR/lib/common.sh"

[ "$#" -eq 3 ] || baseline_fail "usage: $0 <run-a-dir> <run-b-dir> <output-file>"
RUN_A=$1
RUN_B=$2
OUTPUT_FILE=$3

for required in fixture-identities.tsv workloads.tsv command-manifest.tsv summary.tsv; do
	[ -f "$RUN_A/$required" ] || baseline_fail "missing file in run A: $required"
	[ -f "$RUN_B/$required" ] || baseline_fail "missing file in run B: $required"
done

{
	echo '# Reproducibility comparison'
	echo
	echo '## Fixture identities'
	if diff -u "$RUN_A/fixture-identities.tsv" "$RUN_B/fixture-identities.tsv" >/dev/null 2>&1; then
		echo '- identical'
	else
		echo '- different (see diff below)'
		diff -u "$RUN_A/fixture-identities.tsv" "$RUN_B/fixture-identities.tsv" || true
	fi
	echo
	echo '## Workload inventory'
	if diff -u "$RUN_A/workloads.tsv" "$RUN_B/workloads.tsv" >/dev/null 2>&1; then
		echo '- identical'
	else
		echo '- different (see diff below)'
		diff -u "$RUN_A/workloads.tsv" "$RUN_B/workloads.tsv" || true
	fi
	echo
	echo '## Command manifest'
	if diff -u "$RUN_A/command-manifest.tsv" "$RUN_B/command-manifest.tsv" >/dev/null 2>&1; then
		echo '- identical'
	else
		echo '- different (see diff below)'
		diff -u "$RUN_A/command-manifest.tsv" "$RUN_B/command-manifest.tsv" || true
	fi
	echo
	echo '## Summary data'
	echo '- timing and RSS values are expected to vary across runs; compare manually if needed.'
} >"$OUTPUT_FILE"
