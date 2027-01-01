#!/bin/sh
set -eu

SCRIPT_PATH=$0
SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$SCRIPT_PATH")" && pwd -P)
# shellcheck disable=SC1091
# shellcheck source=./lib/common.sh
. "$SCRIPT_DIR/lib/common.sh"

[ "$#" -eq 1 ] || baseline_fail "usage: $0 <artifact-dir>"
ARTIFACT_DIR=$1
RAW_FILE=$ARTIFACT_DIR/raw-samples.tsv
SUMMARY_FILE=$ARTIFACT_DIR/summary.tsv

[ -f "$RAW_FILE" ] || baseline_fail "raw samples not found: $RAW_FILE"

printf 'binary_id\tworkload_id\tsample_count\tparent_p50_s\tparent_p95_s\tchild_p50_s\tchild_p95_s\tspawn_p50\tspawn_p95\trss_p50_kib\trss_p95_kib\tchild_metrics_status\n' >"$SUMMARY_FILE"

pairs_file=$ARTIFACT_DIR/.pairs.tmp
TAB=$(printf '\t')
awk -F '\t' 'NR > 1 { print $2 "\t" $3 }' "$RAW_FILE" | LC_ALL=C sort -u >"$pairs_file"

while IFS="$TAB" read -r binary_id workload_id; do
	[ -n "$binary_id" ] || continue
	group_file=$ARTIFACT_DIR/.group.tmp
	awk -F '\t' -v b="$binary_id" -v w="$workload_id" 'NR > 1 && $2 == b && $3 == w { print $0 }' "$RAW_FILE" >"$group_file"

	count=$(wc -l <"$group_file" | awk '{ print $1 }')
	if [ "$count" -eq 0 ]; then
		continue
	fi

	parent_file=$ARTIFACT_DIR/.parent.tmp
	child_file=$ARTIFACT_DIR/.child.tmp
	spawn_file=$ARTIFACT_DIR/.spawn.tmp
	rss_file=$ARTIFACT_DIR/.rss.tmp

	awk -F '\t' '{ print $7 }' "$group_file" >"$parent_file"
	awk -F '\t' '$9 != "unavailable" { print $9 }' "$group_file" >"$child_file"
	awk -F '\t' '$10 != "unavailable" { print $10 }' "$group_file" >"$spawn_file"
	awk -F '\t' '{ print $8 }' "$group_file" >"$rss_file"

	parent_p50=$(baseline_percentile_nearest_rank 50 "$parent_file")
	parent_p95=$(baseline_percentile_nearest_rank 95 "$parent_file")
	rss_p50=$(baseline_percentile_nearest_rank 50 "$rss_file")
	rss_p95=$(baseline_percentile_nearest_rank 95 "$rss_file")

	child_status=available
	if [ -s "$child_file" ]; then
		child_p50=$(baseline_percentile_nearest_rank 50 "$child_file")
		child_p95=$(baseline_percentile_nearest_rank 95 "$child_file")
		spawn_p50=$(baseline_percentile_nearest_rank 50 "$spawn_file")
		spawn_p95=$(baseline_percentile_nearest_rank 95 "$spawn_file")
	else
		child_status=unavailable
		child_p50=unavailable
		child_p95=unavailable
		spawn_p50=unavailable
		spawn_p95=unavailable
	fi

	printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
		"$binary_id" "$workload_id" "$count" "$parent_p50" "$parent_p95" "$child_p50" "$child_p95" "$spawn_p50" "$spawn_p95" "$rss_p50" "$rss_p95" "$child_status" >>"$SUMMARY_FILE"
done <"$pairs_file"

rm -f "$pairs_file" "$ARTIFACT_DIR/.group.tmp" "$ARTIFACT_DIR/.parent.tmp" "$ARTIFACT_DIR/.child.tmp" "$ARTIFACT_DIR/.spawn.tmp" "$ARTIFACT_DIR/.rss.tmp"
