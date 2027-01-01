#!/bin/sh
set -eu

SCRIPT_PATH=$0
SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$SCRIPT_PATH")" && pwd -P)
# shellcheck disable=SC1091
# shellcheck source=./lib/common.sh
. "$SCRIPT_DIR/lib/common.sh"

[ "$#" -eq 1 ] || baseline_fail "usage: $0 <artifact-dir>"
ARTIFACT_DIR=$1

[ -d "$ARTIFACT_DIR" ] || baseline_fail "artifact directory not found: $ARTIFACT_DIR"

status=0

for file in "$ARTIFACT_DIR"/*.tsv; do
	[ -f "$file" ] || continue
	header=$(head -n 1 "$file")
	if printf '%s\n' "$header" | tr '\t' '\n' | grep -Eiq '(budget|threshold|pass[-_ ]?fail|regression|tuning|target)'; then
		printf 'budget-field-check: forbidden field detected in header: %s\n' "$file" >&2
		status=1
	fi
done

[ "$status" -eq 0 ]
