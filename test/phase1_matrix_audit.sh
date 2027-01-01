#!/bin/sh
# Phase 1 matrix audit (issue #16, openspec change phase1-differential-interop-gate).
# Reads openspec/specs/rust-parity-*/spec.md and assigns every unique T- ID one
# disposition, then checks that every row of the differential scenario table and
# every interop cell has a matching @test (GATE-16-04b). Usage, from anywhere:
#   test/phase1_matrix_audit.sh [--strict]
# Exit status: 1 when an `existing` entry quotes a name that matches no @test name,
# or a scenario row or cell lacks its test (or the reverse); with --strict, 2 when
# entries remain unresolved (planned, or existing without a name or ID prefix).
# Prints the dispositions and the unresolved list; never edits a file.

root=$(cd "$(dirname "$0")/.." && pwd -P)
tmp=$(mktemp -d) || exit 1
trap 'rm -rf "$tmp"' EXIT HUP INT TERM
status=0

# @test names, with \" unescaped
grep -h '^@test "' "$root"/test/*.bats |
	sed 's/^@test "//; s/" {$//; s/\\"/"/g' >"$tmp/tests"

# verification entries: ID, kind, rest of the line
cat "$root"/openspec/specs/rust-parity-*/spec.md |
	grep -E '^- (T-[A-Z]+-[0-9]+[a-z]|NG-[0-9]+) · ' >"$tmp/entries"

# registered non-goals
grep -ho '^| NG-[0-9]*' "$root/openspec/specs/rust-parity-traceability/spec.md" | sed 's/^| //' | sort -u >"$tmp/ng"

# unique IDs: a later line for the same ID keeps the first disposition found
awk -v tests="$tmp/tests" -v ngfile="$tmp/ng" '
	BEGIN {
		while ((getline line < tests) > 0) names[++n] = line
		while ((getline line < ngfile) > 0) ng[line] = 1
	}
	{
		id = $2
		if (id in seen) next
		seen[id] = 1
		order[++count] = id
		rest = $0
		sub(/^- [^ ]+ · /, "", rest)
		if (id ~ /^NG-/) {
			disp[id] = (id in ng) ? "non-goal" : "MISSING-NG"
			next
		}
		kind = rest
		sub(/ ·.*/, "", kind)
		if (kind ~ /^planned/) { disp[id] = "unresolved-planned"; next }
		if (kind != "existing") { disp[id] = "unresolved-other"; next }
		hasquote = index(rest, "\"") > 0
		matched = 0
		prefix = 0
		for (i = 1; i <= n; i++) {
			if (hasquote && index(rest, "\"" names[i] "\"") > 0) matched = 1
			if (index(names[i], id " ") == 1) prefix = 1
		}
		if (matched) disp[id] = "existing-named"
		else if (hasquote) disp[id] = "FAIL-unknown-name"
		else if (prefix) disp[id] = "existing-by-prefix"
		else disp[id] = "unresolved-unnamed"
	}
	END { for (i = 1; i <= count; i++) print order[i], disp[order[i]] }
' "$tmp/entries" >"$tmp/dispositions"

# a T- ID may also be cited by another spec as non-goal only; count unique T- IDs
grep -c '^T-' "$tmp/dispositions" | sed 's/^/unique T- IDs: /'
for d in existing-named existing-by-prefix unresolved-planned unresolved-unnamed unresolved-other FAIL-unknown-name; do
	printf '%s: %s\n' "$d" "$(grep -c "^T-[^ ]* $d\$" "$tmp/dispositions")"
done
printf 'non-goals cited: %s\n' "$(grep -c "^NG-[0-9]* non-goal\$" "$tmp/dispositions")"
grep "^NG-[0-9]* MISSING-NG\$" "$tmp/dispositions" | sed 's/^/unregistered non-goal: /'

echo 'unresolved entries:'
grep -E ' unresolved-' "$tmp/dispositions" | sed 's/^/  /'
unresolved=$(grep -cE ' unresolved-' "$tmp/dispositions")

if grep -q " FAIL-unknown-name\$" "$tmp/dispositions"; then
	echo 'entries quoting a name that matches no @test:'
	grep " FAIL-unknown-name\$" "$tmp/dispositions" | sed 's/^/  /'
	status=1
fi
if grep -q " MISSING-NG\$" "$tmp/dispositions"; then
	status=1
fi

# GATE-16-04b: scenario rows and interop cells have matching tests
row_ids=$(grep -v '^#' "$root/test/fixtures/phase1-differential-scenarios.txt" | grep . | cut -d'|' -f1 | sort)
test_rows=$(grep -h '^@test ".*\[row [^]]*\]' "$root/test/phase1_differential.bats" | sed 's/.*\[row \([^]]*\)\].*/\1/' | sort)
cell_ids=$(grep -v '^#' "$root/test/fixtures/phase1-interop-cells.txt" | grep . | cut -d'|' -f1 | sort)
test_cells=$(grep -h '^@test ".*\[cell [^]]*\]' "$root/test/phase1_interop.bats" | sed 's/.*\[cell \([^]]*\)\].*/\1/' | sort)
[ "$row_ids" = "$test_rows" ] || {
	echo 'scenario rows and [row ...] tests differ:'
	printf '%s\n%s\n' "$row_ids" "$test_rows" | sort | uniq -u | sed 's/^/  /'
	status=1
}
[ "$cell_ids" = "$test_cells" ] || {
	echo 'interop cells and [cell ...] tests differ:'
	printf '%s\n%s\n' "$cell_ids" "$test_cells" | sort | uniq -u | sed 's/^/  /'
	status=1
}
printf 'scenario rows: %s; interop cells: %s\n' "$(printf '%s\n' "$row_ids" | grep -c .)" "$(printf '%s\n' "$cell_ids" | grep -c .)"

if [ "$status" -eq 0 ] && [ "$unresolved" -gt 0 ] && [ "${1:-}" = --strict ]; then
	status=2
fi
exit "$status"
