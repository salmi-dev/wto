#!/bin/sh
set -eu

SCRIPT_PATH=$0
SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$SCRIPT_PATH")" && pwd -P)
# shellcheck disable=SC1091
# shellcheck source=./lib/common.sh
. "$SCRIPT_DIR/lib/common.sh"

[ "$#" -eq 1 ] || baseline_fail "usage: $0 <artifact-dir>"
ARTIFACT_DIR=$1
WORK_DIR=$(mktemp -d)
cleanup() {
	rm -rf "$WORK_DIR"
}
trap cleanup EXIT INT TERM

mkdir -p "$ARTIFACT_DIR"

"$SCRIPT_DIR/generate-fixtures.sh" "$WORK_DIR" "$ARTIFACT_DIR"
"$SCRIPT_DIR/run-workloads.sh" "$WORK_DIR" "$ARTIFACT_DIR"
"$SCRIPT_DIR/summarize-metrics.sh" "$ARTIFACT_DIR"
"$SCRIPT_DIR/check-no-budgets.sh" "$ARTIFACT_DIR"
"$SCRIPT_DIR/verify-artifacts.sh" "$ARTIFACT_DIR"
