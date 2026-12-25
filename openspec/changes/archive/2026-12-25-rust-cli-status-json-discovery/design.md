# Design

## Context

`src/cli/mod.rs` currently maps every `status`-shaped invocation (`None` command, `Some(("status", _))`, and their `worktree` equivalents) straight to `deferred(ctx, "status")`, both in the top-level match and the `worktree` match. `src/process/runner.rs` and its typed invocation/error model exist (from #12) but are not yet called by any command; `#[allow(unused_imports)]` on its re-exports says as much. No module yet locates the managed base directory. The oracle for this slice is the shell's `status` command (base-dir discovery, `git worktree list` walk, `gh pr list`/`tmux` lookups, `json_escape`) and `openspec/specs/rust-parity-layout-naming/spec.md` (R-LAY-01), `rust-parity-status-output/spec.md` (R-JSN-01–05), `rust-parity-delegation/spec.md` (R-DEL-08), `rust-parity-safety/spec.md` (R-SAF-07), `rust-parity-terminal-io/spec.md` (R-STR-01, R-STR-04), and `rust-parity-cli-grammar/spec.md` (R-GRM-03). See proposal.md for scope and `specs/rust-cli-status-json/spec.md` for the new capability's requirements.

Constraints carried over from the first #13 slice: `main.rs` stays thin; every external process call goes through `src/process/runner.rs`, which `src/main/tests.rs` already enforces repo-wide; the binary never exits 2 or panics on a closed pipe; color follows R-TTY-03.

## Goals / Non-Goals

**Goals:**
- Implement base-directory discovery (R-LAY-01) as a standalone, reusable module that later #13/#14 commands can call without depending on status-rendering code.
- Implement the complete `status` JSON pipeline for every non-table entry point: `status --format json`, the implicit default when stdout is not a terminal, piped bare `status`/`wto`, and `worktree status`.
- Implement read-only `gh` PR enrichment and read-only `tmux` session lookup, both tolerant of the tool being absent or failing.
- Keep `status`, `version`, `agent`, `--help` read-only in practice now that `status` does real repository I/O (R-SAF-07), not just in the previous slice's "nothing runs, it's all deferred" sense.

**Non-Goals:**
- The status table renderer (R-JSN-06) and any terminal/PTY behavior of `status` or `version` (T-TTY-01b, T-TTY-01c, T-TTY-02c): all stay the explicit, temporary `Not implemented yet: status table` (or the existing terminal-`version` deferral).
- Any mutating command (`init`, `clone`, `new`, `create`, `tmux`, `close`) or their session creation/kill behavior: unchanged, stays deferred, stays with #14.
- Writing to `gh` or `tmux` in any way (creating sessions, posting comments, etc.): `status` only reads.
- Adding a JSON-parsing/serialization crate to the shipped binary (see Decisions).

## Decisions

### All external calls go through the process runner; no new `Command::new`
Base-directory discovery (`git rev-parse --git-common-dir`), worktree enumeration (`git worktree list`), per-worktree state (`git status --porcelain`, `git rev-list --left-right --count`), PR enrichment (`gh pr list --state all --limit 100`, `--repo` derivation per R-DEL-03's already-signed rule), and session lookup (a read-only `tmux` query by session path) are each one `ProcessInvocation` run through `src/process/runner.rs::run`. `main.rs` and the new modules under `src/status/` and `src/layout/` call only that entry point; `src/main/tests.rs`'s existing repo-wide check that no other `Command::new` exists keeps enforcing this.

### Focused modules, not one status file
Discovery lives in its own module (e.g. `src/layout/discovery.rs`) separate from status rendering, because #14's mutating commands need the same base-directory lookup without depending on JSON assembly. Status itself is split by responsibility: worktree enumeration and git state, `gh` enrichment, `tmux` lookup, and JSON assembly/escaping, following AGENTS.md's guidance to split by responsibility rather than accumulate one large file.

### Hand-rolled JSON serialization, no new dependency
The JSON shape is small, fixed, and specified byte-for-byte (R-JSN-01, R-JSN-02, exact key order; R-JSN-04, exact escaping). A hand-written serializer that builds the object in the declared field order and applies the R-JSN-04 escaping table directly satisfies the contract without adding `serde`/`serde_json` (or another crate) to `Cargo.toml`, avoiding the MSRV-check and lockfile-diff overhead AGENTS.md requires for a new dependency. Round-trip parsing for tests (R-JSN-04's "parsing the output SHALL yield the original value") can use a small test-only parser rather than a production dependency; whether that parser is hand-written or an isolated dev-dependency is left to task execution, not decided here, and must not add a production dependency.

### Format, terminal-mode, and help resolution replaces the blanket deferral
The existing `format_arg` (already declared in `src/cli/mod.rs` for grammar purposes) is read for all four status-shaped entry points. Resolution: explicit `--format json` renders JSON regardless of whether stdout is a terminal (R-GRM-03 only constrains the grammar; nothing restricts an explicit request); explicit `--format table` always defers with `Not implemented yet: status table`; with no `--format`, JSON renders when stdout is not a terminal (R-TTY-01's documented default) and the status-table deferral applies when it is; `-h`/`--help` after `status` (or `worktree status`) prints a short usage line (accepted `--format table|json`, `-h`/`--help`) and exits 0 without discovery, enumeration, or any `git`/`gh`/`tmux` call. `worktree status` and bare `worktree` resolve identically to `status` and bare `wto`. This replaces the current unconditional `deferred(ctx, "status")` arms; the previous slice's unit tests asserting that blanket message for `wto`, `wto --format json`, and `wto worktree` are updated to match the newly implemented paths, keeping only the terminal/table-deferral assertions.

### gh repo scoping is implemented and asserted for status, not just reused
R-JSN-05 requires `status`'s `gh pr list` lookup to be scoped per R-DEL-03's already-signed `--repo` derivation (SSH, HTTPS, path-like, and single-segment remote forms). This change implements that derivation for `status` and asserts it directly (T-DEL-03a), rather than only incidentally relying on logic some other change tests: a recording `gh` stub captures the full argv (`--repo <value>` or its absence, plus `--state all --limit 100`) across the four remote-URL fixtures already used to characterize R-DEL-03 (T-DEL-03c).

### Absence and failure tolerance for gh and tmux
Both PR enrichment and session lookup classify "tool not found" via the process runner's existing `ProcessError::missing_executable` path and any nonzero/failed invocation the same way, falling back per R-JSN-03/R-JSN-05/R-DEL-08 without failing `status`. No new absence-detection mechanism is introduced; the runner's existing typed error model is reused as-is.

### Status-table deferral keeps the same shape as other deferred commands
`status table` is not a new kind of outcome: it reuses the existing `deferred` helper's contract (stderr `error Not implemented yet: <command>`, empty stdout, exit 1, no process started, no mutation), just with the string `status table` instead of `status`, so the "one shared outcome, searchable" property from the first #13 slice's design is preserved.

## Risks / Trade-offs

- [Hand-rolled JSON serializer drifts from the exact R-JSN-04 escaping table] → dedicated unit tests for every control character U+0000–U+001F plus backslash/quote/tab/CR, each asserting a successful round trip, not just that *some* escape was emitted.
- [`git worktree list` / `git status --porcelain` parsing format is an implementation detail the contract does not pin] → left to task execution behind the discovery/enumeration module's own interface; the JSON contract (R-JSN-01–04) is what is pinned and tested, not the intermediate parsing.
- [Existing dispatcher unit tests assert the old blanket `Not implemented yet: status` message] → expected, bounded churn: those assertions move to the four newly implemented entry points (now asserting real JSON output) and to the new `status table` deferral; no assertion is deleted without a replacement.
- [Discovery's own `git rev-parse --git-common-dir` fallback query could be mistaken for a mutation or for "nothing ran"] → the capability spec and this design are explicit that the query may run on the failure path; only worktree enumeration, `gh`, and `tmux` queries are ruled out after discovery fails, and R-SAF-07/T-SAF-07a's fixture-snapshot test still proves no mutation occurred either way.
- [Scope creep into the table renderer or PTY behavior while touching the same dispatch arms] → the `status table` deferral is the explicit boundary; any task that starts rendering a table or handling a PTY is out of this change and needs its own proposal.
- [`status --help` touches the same dispatch arm as format validation] → scoped tightly to a static usage line with no repository access, so it cannot grow into table rendering; its own unit test (T-GRM-03d) asserts exit 0 and that no `git`/`gh`/`tmux` process starts.
- [A required `git` query (`git worktree list`, per-worktree `git status --porcelain`, `git rev-list`) could fail and look like fabricated empty/clean/zero data instead of a real error] → verified empirically against the shell oracle (a fake `git` that fails each of the three calls in turn, and a `PATH` with no `git` at all, run through the real shell `wto status --format json`): the shell itself has no `need_cmd git` guard in `cmd_status`, pipes `worktree_lines` through `awk` (no `pipefail` in `/bin/sh`, so a failed `git worktree list` does not fail the pipeline), and wraps `status_state`/`status_ahead_behind` in explicit `2>/dev/null || true` / `|| printf '0\t0'`. In every one of the three scenarios the shell prints `{"baseDir":...,"worktrees":[]}` or a `clean`/`0`/`0` row and exits 0. This Rust implementation keeps the same tolerant fallback for these three calls (matching the shell's actual, demonstrated behavior) rather than introducing a new divergence; only `gh` and `tmux` absence/failure tolerance is a signed contract requirement (R-JSN-05, R-DEL-08). No code change was made for this; the finding is recorded here as evidence that the existing fallback is intentional parity, not an oversight.
