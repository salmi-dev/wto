# Proposal

## Why

Issue #16 is the Phase 1 exit gate. It needs executable evidence that the Rust candidate and the shell oracle agree on the same scenarios, that state created by one binary works under the other in both directions, and that every remaining difference is an approved divergence. Today the repository has the pieces but not the evidence: the harness compares prepared files and validates the allowlist, the candidate suites (#13, #14) assert behavior per binary, and nothing runs both binaries through one scenario table on separate fixtures or exchanges state between them.

Owner decisions for this change:

1. Prefer a truthful, non-passed gate over a false success. The expected outcome is **evidence recorded, gate may be NOT PASSED**.
2. Leave the signed `rust-parity-*` specs and the traceability matrix unchanged; report every existing `planned` or unmapped entry as an open item.
3. Pin `jq` 1.8.1 in `mise.toml` and add `jq` to `.github/workflows/ci.yml` unconditionally.
4. Run the gate on a PTY-capable host or CI (`script` present, or `WTO_PTY_SCRIPT` set). There is no red-suite exception.
5. No tracker edits by this change.

## What Changes

- Add one capability, `phase1-differential-interop`: the differential runner, the bidirectional interop suite, the matrix audit, and the gate record, built on the #9 harness, stubs, and fixtures.
- Differential runs execute each scenario twice, once per binary, each in its own subshell with its own fixture root, shim directory, stub directory, and tmux record. Before comparing, the runner replaces the fixture root with a placeholder in stdout, stderr, JSON, tree listings and file contents, and in every recorded stub call (tmux, gh, fzf), and pins Git author/committer names, emails, and dates. Dimensions compared: exit status, stdout, stderr, parsed JSON, worktree/filesystem tree, refs, upstreams, and the tmux call record.
- Acceptance route: non-divergent scenarios compare the two runs directly. A scenario governed by `DIV-D1`, `DIV-D2`, or `DIV-D8a` names that ID once and gives a per-side expectation set for the whole divergent outcome (exit, streams, parsed JSON, tree, refs, tmux record), because `declare_divergence` handles only one stdout/stderr line pair and the comparator rejects a line-count change. Untouched dimensions are still compared across sides. `test/divergences.txt` is unchanged.
- `help`, `--help`, and `agent` output is checked by the R-GRM-09 contract assertions (pinned strings and structure), not byte equality, because the contract does not promise byte parity.
- Cross-binary tests skip with a named reason when the candidate resolves to the repository shell `wto` (the default `bats test` run). One shell-versus-shell identity scenario with no declarations always runs, so the default suite stays green.
- Interop: an explicit table of six cells (three transitions, two directions) with a defined reference run.
- A POSIX matrix audit (`grep`/`awk`) assigns every unique `T-` ID one disposition and lists unresolved entries. It reports; it does not edit specs.
- Pin `jq` 1.8.1 in `mise.toml` for canonical JSON comparison (`jq -S .`); add `jq` to the apt install of `.github/workflows/ci.yml` (which does not use mise; the distribution `jq` is used there and `jq -S .` output is expected to match). `rust-ci.yml` gets `jq` through the mise pin. `ci.yml` does not run for PRs to `next`, so it gates only `main`.
- Link the destructive `close` evidence and the accepted #15 baseline with caveats unchanged. Record the gate result in `PLAN.md` and `todo.txt` only after the runs execute.

## Capabilities

### New Capabilities

- `phase1-differential-interop`: differential runs, comparison dimensions and normalization, per-side divergence expectations, interop cells, matrix audit, and the gate record for #16.

### Modified Capabilities

- None. No `rust-parity-*` requirement, status, test ID, decision, divergence ID, or matrix row changes. Gate labels use the non-`T-` form `GATE-16-NNx`, so R-TRC-02's `T-<AREA>-<NN><letter>` pattern and area list stay intact; they live only in this capability.

## Impact

- Added: `test/differential_helper.sh`, `test/phase1_matrix_audit.sh`, `test/fixtures/phase1-differential-scenarios.txt` (plus per-side expectation files), `test/phase1_differential.bats`, `test/phase1_interop.bats` (thin glue), all POSIX under repository policy.
- Edited: `mise.toml` (jq pin), `.github/workflows/ci.yml` (jq apt install), `PLAN.md`, `todo.txt`.
- Not edited: `wto`, Rust sources, existing Bats suites, `test/divergences.txt`, signed `rust-parity-*` specs and matrix.
- No performance budget (#22), no product behavior change, no tracker edit, no push/merge before owner approval.
- Verification before the owner gate: default `mise x -- bats test` on a PTY-capable host; the differential/interop suites with `WTO_TEST_BIN` and `WTO_TEST_EXPECTED_VERSION` set to the candidate; Rust fmt/clippy/test/doc; `openspec validate --strict`; no-Python and shell policy checks.

## Expected outcome

Measured at proposal time on `next`: 160 unique `T-` IDs in `rust-parity-*`, 147 `existing` and **13 `planned`**:

- `planned #8` (11): `T-DEC-01a`, `T-DEC-01b`, `T-DEC-02a`, `T-DEC-04a`, `T-DEC-05a`, `T-DEC-06a`, `T-TRC-01a`, `T-TRC-01b`, `T-TRC-02a`, `T-TRC-03a`, `T-TRC-04a`. Review checks; `T-DEC-05a` is an owner action on #8.
- `planned #9` (2): `T-DEC-03a`, `T-DEL-06b`, whose exact-named tests exist in `test/harness.bats` (stale status, left unchanged and reported).
- `existing` without a quoted name (5): `T-SAF-06a`, `T-SAF-06b`, `T-STR-04a`, `T-STR-04b`, `T-SAF-06c` (`T-SAF-06c` has no test of its own). Reported, not edited.
- `T-JSN-04b` is `existing` (candidate-only test), not planned.

The gate record therefore marks "every parity matrix cell is tested or a non-goal" as **not met** while these remain, marks full contract sign-off (R-DEC-05) as an outstanding owner action, and never states that all acceptance criteria are met while any remain. `PLAN.md` wording on the #8 sign-off conflicts with R-DEC-05's OPEN status; the record reports the conflict and does not resolve it by editing the tracker.

## Assumptions

- Interop is limited to three transitions: `new --no-tmux`, `clone`, and `close -f` of a clean worktree, in both directions. Other transitions are non-goals for this gate.
- The #15 caveats (unavailable child timing/spawn metrics, unavailable first-TUI capture, picker stub proxy, non-monotonic parent clock) are quoted unchanged; the last one is sourced from `PLAN.md` and `todo.txt`.
- The PTY-only IDs (`T-TTY-01b`, `T-TTY-01c`, `T-TTY-02c`, `T-DEL-07d`, `T-SAF-02d`) need `script` or `WTO_PTY_SCRIPT`. If the gate cannot be run on such a host, those cells are recorded not run and the gate is not passed.
