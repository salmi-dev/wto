# Proposal

## Why

Issue #13 (read-only parity) is Ready, but the Rust binary still treats every form of `status` as deferred: `src/cli/mod.rs` maps bare `wto`, `wto status`, `wto --format json`, and `wto worktree` to the same `error Not implemented yet: status` outcome regardless of `--format` or terminal state. Nothing in the Rust binary yet locates the managed base directory (R-LAY-01), so no later #13 or #14 command has anywhere to start from. This is the second #13 slice: it bounds scope to base-directory discovery plus the complete `status` JSON pipeline (grammar, discovery, worktree enumeration, read-only `gh`/`tmux` enrichment, and JSON serialization), while table rendering and every terminal (PTY) behavior of `status`/`version` stay explicit, temporary deferrals, exactly as the first #13 slice left them for help/agent/version.

## What Changes

- Base-directory discovery (R-LAY-01): walk up from the current directory to the first `.bare`, falling back to `git rev-parse --git-common-dir`; failure outside any managed repository reports the documented message and exit 1. Discovery's own git query may run as part of that fallback; what it rules out is any worktree enumeration, `gh`, or `tmux` query after discovery fails.
- `status --format json`, the implicit default form (`wto`, `wto status`, `wto worktree` with stdout not a terminal, and `--format json` given explicitly on any stdout), piped bare/default `status`, and `worktree status` all produce the complete JSON document: document shape (R-JSN-01), worktree object keys and types (R-JSN-02), value semantics for the one remaining planned scenario (`current` inside a nested subdirectory, R-JSN-03/T-JSN-03d), and string escaping (R-JSN-04).
- Read-only `gh` PR enrichment (R-JSN-05, using the already-signed R-DEL-03 `--repo` derivation and host fallback) and read-only `tmux` session lookup (R-DEL-08): both run through `git`/`gh`/`tmux` via `src/process/runner.rs`, tolerate absence or failure without failing `status`, and never create, kill, or otherwise mutate a session or PR.
- `status` grammar validation (R-GRM-03): `--format` missing value, invalid value, and unknown option errors; `status --help` prints non-table usage text and exits 0 without starting any `git`/`gh`/`tmux` process.
- `status`, `version`, `agent`, and `--help` remain read-only: no worktree, branch, remote, session, or tracked file is created, modified, or deleted (R-SAF-07), confirmed now that `status` does real repository I/O instead of only failing with the deferred message.

Out of scope, left deferred exactly as today: the status **table** renderer (R-JSN-06) and terminal (PTY) behavior of `status` and `version` (T-TTY-01b, T-TTY-01c, T-TTY-02c). Bare/default `status` on a terminal and any explicit `status --format table` instead fail with a new, more specific temporary error, `error Not implemented yet: status table`, under the same stderr-only/exit-1/no-mutation guarantees as every other deferred command. This is still temporary and unreleased; it is not a divergence-register row. All mutating commands (`init`, `clone`, `new`, `create`, `tmux`, `close`) stay deferred and stay with #14.

No behavior change to the signed `rust-parity-*` requirements: their `Status:` prose is untouched by this proposal. This proposal only edits `openspec/specs/rust-cli-dispatch` (narrowing which outcome `status` falls into) and adds the new `rust-cli-status-json` capability, which documents implemented behavior purely by reference to `rust-parity-*` requirement IDs. The shell `wto`, CI, and releases are not modified. This is a proposal only: no `src/` code, no `openspec/specs/rust-parity-*` files, no tracker, PR, `PLAN.md`, or `todo.txt` are changed by this change.

## Capabilities

### New Capabilities

- `rust-cli-status-json`: what the Rust binary's `status` command does once base-directory discovery and JSON output are implemented — which entry points (`status --format json`, the default form, piped bare `status`, `worktree status`) produce the JSON document, and how discovery, `gh` PR enrichment, and `tmux` session lookup behave. Behavior is defined by the existing `rust-parity-*` requirements, referenced here by ID, exactly as `rust-cli-dispatch` already does for the dispatcher.

### Modified Capabilities

- `rust-cli-dispatch`: the "Temporary errors for deferred behavior" requirement is narrowed so `status` is no longer unconditionally deferred; only the status **table** path (terminal default, or explicit `--format table`) keeps a deferred outcome, now with the more specific message `error Not implemented yet: status table`.

## Impact

- Code (planned, not part of this proposal): a base-directory discovery module (e.g. `src/layout/discovery.rs`, reusable by #14), a `src/status/` module split by responsibility (worktree enumeration and git state, `gh` enrichment, `tmux` lookup, JSON assembly/escaping), and `src/cli/mod.rs` rewiring of the `status`-related dispatch arms. All external calls go through `src/process/runner.rs`; no new `Command::new` call site.
- Tests (planned): Rust unit tests per module using the tracked fake-child fixture already used by `src/process/tests.rs` (or an equivalent injected stub), never real `git`/`gh`/`tmux`; existing dispatcher unit tests that assert the old blanket `Not implemented yet: status` message are updated for the newly implemented paths and kept only for the status-table and PTY cases.
- Dependencies: none added to `Cargo.toml` by this proposal; the design records a decision to hand-roll the JSON serializer rather than add a new pinned dependency, and that the exact dependency question (if any, e.g. a test-only parser) is resolved during implementation.
- Users: none. The shell `wto` remains the released tool.

## Traceability

| Contract requirement | Test IDs addressed by this change |
|---|---|
| R-LAY-01 | T-LAY-01a, T-LAY-01b, T-LAY-01c |
| R-JSN-01 | T-JSN-01b, T-JSN-01c |
| R-JSN-02 | T-JSN-02a, T-JSN-02c |
| R-JSN-03 | T-JSN-03d only (T-JSN-03a–c are already existing, shell-based) |
| R-JSN-04 | T-JSN-04a, T-JSN-04b (see note below) |
| R-JSN-05 | T-JSN-05a, T-JSN-05b, T-JSN-05c |
| R-DEL-03 | T-DEL-03a (status's `gh` argv: repo scoping across SSH/HTTPS/path-like/single-segment remotes, plus `--state all --limit 100`) |
| R-DEL-08 | T-DEL-08a, T-DEL-08b |
| R-SAF-07 | T-SAF-07a, T-SAF-07b |
| R-STR-01 | T-STR-01a |
| R-STR-04 | T-STR-04b |
| R-GRM-03 | T-GRM-03c, T-GRM-03d |

Not claimed by this change (left `planned #13`/`#14`, prose unchanged): T-TTY-01b, T-TTY-01c (status table/PTY default), R-JSN-06 and its verification rows (table renderer), T-GRM-01b (`worktree status` equality is exercised, but the ID also covers `init`/`version`/`agent`, out of this slice's scope), T-GRM-02a (`status -y` grammar), T-TTY-02c (terminal `version`).

Note on T-JSN-04b: the exhaustive-control-character escaping behavior it covers is implemented and verified by a Rust unit test (`status::json::tests::every_remaining_control_character_uses_lowercase_u00xx_and_round_trips`), but its Verification entry and traceability-matrix cell stay `planned #13`, unchanged from before this change, rather than becoming `existing`. The project's `existing` status specifically denotes a current, exact-named Bats test shared by both binaries (R-TRC-02); here the shell diverges from the Rust output by design (DIV-D8a: the shell emits non-newline control characters raw instead of `\u00xx`), so no single Bats test can pass against both the shell `wto` and the Rust candidate for this scenario. T-JSN-04a (quote and backslash escaping) has no such divergence and is claimed `existing` with a shared Bats test.
