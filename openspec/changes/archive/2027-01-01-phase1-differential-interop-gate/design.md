# Design

## Context

Issue #16 needs executable evidence, not sign-off prose. Existing pieces: `harness_make_managed_fixture`, the `characterization_*` builders, `harness_build_shims` with recording stubs, `harness_compare_outputs`, `declare_divergence`, `assert_parity`. Constraints found in review:

- `status --format json`, tree contents (worktree `.git` files hold absolute `gitdir:` pointers), and recorded tmux calls (`new-session -c <path>`) contain absolute fixture paths, and the two sides necessarily have different roots.
- Commits are created with wall-clock dates, so refs differ across two separately built fixtures.
- `declare_divergence` covers one stdout/stderr line pair, and the comparator fails on any line-count change; it cannot express exit status, tree, refs, JSON, or tmux-record divergences.
- `harness_build_shims` and the characterization builders use per-test globals (`WTO_STUB_DIR`, `HARNESS_SHIM_DIR`, `FX_*`).
- With no `WTO_TEST_BIN` the "candidate" is the shell, so candidate expectations would fail the default run.
- The contract pins help/agent strings (R-GRM-09, D8) but not byte equality; D5 added per-subcommand `--help`.

## Matrix audit at proposal time (unique IDs)

160 unique `T-` IDs: 147 `existing`, 13 `planned`.

- `planned #8` (11): `T-DEC-01a`, `T-DEC-01b`, `T-DEC-02a`, `T-DEC-04a`, `T-DEC-05a`, `T-DEC-06a`, `T-TRC-01a`, `T-TRC-01b`, `T-TRC-02a`, `T-TRC-03a`, `T-TRC-04a`. Review checks; `T-DEC-05a` is an owner action on #8.
- `planned #9` (2): `T-DEC-03a`, `T-DEL-06b`; exact-named tests exist in `test/harness.bats`, so the status is stale.
- Five `existing` entries have no quoted name: `T-SAF-06a`, `T-SAF-06b`, `T-STR-04a`, `T-STR-04b` (their `@test` names begin with the ID) and `T-SAF-06c` (no test of its own; its text does not cite the shared `T-SAF-06b` test).
- A sampled check found quoted names match `@test` names; the audit script checks all of them.
- NG-01 to NG-11 are registered. `T-JSN-04b` is `existing` (candidate-only test).
- PTY IDs `T-TTY-01b`, `T-TTY-01c`, `T-TTY-02c`, `T-DEL-07d`, `T-SAF-02d` need `script` or `WTO_PTY_SCRIPT`; `terminal_output.bats` has no skip guard and is not edited.

## Decisions

**D1 — Scenario table and per-side subshells.** Scenarios live in `test/fixtures/phase1-differential-scenarios.txt` (ID, class, argv per binary, matrix IDs covered, divergence ID or `-`, per-side expectation file for divergent rows). `test/differential_helper.sh` runs each side in a subshell with its own `BATS_TEST_TMPDIR` subdirectory and re-runs `harness_isolate_env` and `harness_build_shims` there, so stub and tmux records are never shared. The `.bats` files are thin glue, one `@test` per row; audit check GATE-16-04b fails when a row has no matching `@test` (and the reverse).

**D2 — Normalization and determinism.** The runner replaces each side's fixture root with `<ROOT>` in captured stdout, stderr, JSON, tree listings, compared file contents (including worktree `.git` pointer files), and every compared stub record (tmux, gh, fzf). `.bare` internals are excluded from the tree and refs are compared separately by name and SHA. Fixed `GIT_AUTHOR_*`/`GIT_COMMITTER_*` names, emails, and dates are exported for fixture building and both runs.

**D3 — Parsed JSON with jq.** Canonicalize with `jq -S .`. `jq` 1.8.1 is pinned in `mise.toml`; `ci.yml` installs `jq` by apt unconditionally (it does not use mise and runs only for `main`); `rust-ci.yml` gets it via mise. A `jq` parse failure on a side is a comparison result, never a runner error: it is expected only where a per-side expectation says so (D4).

**D4 — Divergence by per-side expectation.** A divergent row names one ID that must be on `test/divergences.txt`; its class must be `div` (and only `div` rows name an ID). Each side has an expectation file (`test/fixtures/phase1-expectations/<row>.oracle|.candidate`) that repeats the ID and lists the dimensions it declares divergent with `diverges`. Every declared dimension needs its per-side key: `exit`, `stdout_exact <file>` or `stdout_empty`, `stderr_exact <file>` or `stderr_empty`, `tmux_record <file>`, `json <outcome>`; a declared dimension without one fails. Exact stream files are compared after replacing abbreviated object names (7 or more hex digits) by `<HASH>` and control characters by `?`. State expectations are `path_exists`/`path_missing`/`branch_exists`/`branch_missing`, and `unchanged all` compares the tree, worktrees, refs, origin refs, and upstreams after the run with those captured before it (the DIV-D1 candidate, so a refusal is proven not to mutate). All other dimensions are compared across sides. For DIV-D8a: the shell side expects its exact stdout (raw control characters, T-JSN-04c baseline) and a `jq` parse failure; the candidate side expects its exact stdout and the outcome `decoded_control_name`: `jq -j` decodes `.name` and `.path` of the `feature/ctl` worktree to the original raw bytes. `declare_divergence`/`assert_parity` are used only for single line-pair differences, with separate declaration sets for stdout and stderr because `assert_parity` consumes declarations on each call.

**D5 — tmux record.** A compared dimension for session-behavior rows (`new`, `create`, `tmux`, `close`): matching (normalized) records are required, except DIV-D2 rows (shell: `new-session -d` then `attach-session -t`; candidate: no session call for `-y` alone). For read-only `status` rows and interop consumers only the `list-sessions` calls are dropped from both records before comparison: the shell calls `list-sessions` once per worktree and the candidate once, a read-only count that is not user-visible and is not asserted by any contract scenario (owner decision; no divergence is added); any other tmux call is still compared. The DIV-D2 expectation files hold the exact recorded calls, including `-d`, `-s`, `-c`, and `-t` arguments. gh, fzf, and fzf standard-input records are compared as well.

**D5a — Runner limits.** Every binary run goes through `harness_run_bounded` (120 s), and the runner fails with a message naming `jq` when `jq` is missing, rather than letting both sides degrade to `UNPARSEABLE`.

**D6 — Default run.** Cross-binary tests skip when `$WTO` equals `$(harness_repo_root)/wto` (pattern of `rust_candidate_close.bats`), with a named reason. One shell-versus-shell identity scenario without declarations always runs.

**D7 — Interop cells.** Six cells, each on its own fixture, with a producer reference on a third fixture (same sequence entirely on the producer's binary):

| Cell | Producer → consumer | Producer commands | Consumer command | Compared observable |
|---|---|---|---|---|
| I-a1 | shell → Rust | `new -y --no-tmux feature/x` | `status --format json` | parsed JSON vs the producer's own `status --format json` on the same state; refs/upstreams unchanged |
| I-a2 | Rust → shell | `new -y --no-tmux feature/x` | `status --format json` | same |
| I-b1 | shell → Rust | `clone -y <origin> <dir>` | `status --format json` in `<dir>` | parsed JSON, refs, upstreams |
| I-b2 | Rust → shell | `clone -y <origin> <dir>` | `status --format json` in `<dir>` | same |
| I-c1 | shell → Rust | `new -y --no-tmux feature/y` | `close -f feature/y` | final tree, refs, upstreams vs the producer-only reference (`new` then `close -f` on the shell) |
| I-c2 | Rust → shell | `new -y --no-tmux feature/y` | `close -f feature/y` | final tree, refs, upstreams vs the reference on the Rust binary |

Bare `clone` (`wto:1929`) is used; `worktree clone` is a Rust-only addition and stays out of interop. Only `--no-tmux` is used, so DIV-D2 is not exercised.

**D8 — Labels.** Gate test labels are `GATE-16-NN<letter>`, not `T-` IDs, so R-TRC-02's pattern and area list are untouched. They appear only in this capability and are not in the matrix.

**D9 — Candidate-only, shell-only.** `worktree clone` and `T-JSN-04b` run only on the candidate and skip for the shell; `T-JSN-04c` is shell-only. Reported as documented exceptions, never as parity passes.

**D10 — Help and agent.** Differential rows for `--help`, `help`, and `agent` assert exit status, stream placement, and the R-GRM-09 pinned strings on each binary, not stdout byte equality.

**D11 — Traceability gaps are reported, not fixed.** Signed `rust-parity-*` specs and the matrix are not edited. The audit reports the 13 `planned` entries, the five unquoted `existing` entries, and the sign-off conflict; the gate record lists them as open items and the gate may be NOT PASSED.

**D12 — PTY prerequisite.** The gate run uses a host or CI with `script` (or `WTO_PTY_SCRIPT`). No red-suite exception is recorded; if no such host is available the PTY cells are recorded not run and the gate is not passed.

**D13 — Sequencing.** Apply, verify, then the owner approval gate; no separate proposal gate. The gate record is written after the verification runs, then checks are re-run.

## Risks

- The candidate may not match on every scenario; failures are reported as failures or explicit non-goals, never silently skipped.
- `PLAN.md` wording on the #8 sign-off conflicts with R-DEC-05 (OPEN); reported, not resolved here.
- Distribution `jq` in `ci.yml` may differ from the pinned 1.8.1; canonical `jq -S .` output is expected to match.
- Change size: runner, audit, tool pin, and record. If apply shows it too large, split the audit from the runner and ask the owner.

## Non-goals

No product behavior change, no new command, no performance budget, no release/cutover work, no `test/divergences.txt` change, no signed-spec or matrix edit, no GitHub write, no merge or push.
