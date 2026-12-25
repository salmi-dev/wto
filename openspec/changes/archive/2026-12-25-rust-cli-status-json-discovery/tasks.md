# Tasks

## 1. Base directory discovery

- [x] 1.1 Add a discovery module (e.g. `src/layout/discovery.rs`) that walks up from the current directory to the first `.bare`, falling back to `git rev-parse --git-common-dir` through `src/process/runner.rs` when no `.bare` is found in the parent chain, and fails with `Run this inside a managed worktree or a directory containing .bare.` otherwise, running no worktree enumeration, `gh`, or `tmux` query after that failure (the common-dir fallback query itself may have run); verify with unit tests (using a temp directory tree and the tracked fake-child stub standing in for `git`) covering the base dir itself, a nested worktree subdirectory, a symlinked path, discovery via the git common-dir fallback, and failure outside any managed repository (T-LAY-01a, T-LAY-01b, T-LAY-01c)
- [x] 1.2 Add Rustdoc for the discovery module and its public items; verify `RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc --locked --no-deps` exits 0

## 2. Worktree enumeration and state

- [x] 2.1 Add a module that runs `git worktree list` through the runner and parses it into an ordered list excluding the bare repository entry
- [x] 2.2 Compute per-worktree `branch`, `remoteBranch`, `state`, `ahead`, `behind`, and `current` via `git status --porcelain` and `git rev-list` through the runner; verify with unit tests (fake-child stub) for clean, dirty, missing-path, detached, ahead/behind, no-upstream, and `current` true inside a nested subdirectory of exactly one worktree (T-JSN-02a, T-JSN-03d)

## 3. JSON document assembly and escaping

- [x] 3.1 Implement the ordered-field JSON serializer (no new dependency) producing the exact `baseDir`/`worktrees` document shape and the twelve-key worktree object in the documented order; verify with unit tests asserting one line, trailing newline, key order, and an empty `worktrees` array with no worktrees (T-JSN-01b, T-JSN-01c)
- [x] 3.2 Implement R-JSN-04 escaping (canonical short escapes for backslash/quote/tab/CR/newline; lowercase `\u00xx` for every other control character U+0000–U+001F); verify with unit tests for a branch/path containing `"` and `\`, and for each remaining control value, each asserting the output parses and round-trips to the original string (T-JSN-04a, T-JSN-04b). T-JSN-04a is additionally claimed `existing` with a shared Bats test (quote/backslash escaping does not diverge between the two binaries); T-JSN-04b stays `planned #13` in the spec/matrix even though its unit test passes, because the shell's raw-control-character output diverges by design (DIV-D8a) and no single Bats test can pass against both binaries.

## 4. gh PR enrichment and tmux lookup

- [x] 4.1 Add `gh pr list --state all --limit 100` lookup through the runner, scoped by the already-signed R-DEL-03 `--repo` derivation, matching a worktree by local branch or `pr/` head name; verify with unit tests (fake-child stub): a matching PR populates `pr`/`prState`/`prUrl` for only that worktree, a failing `gh` leaves the R-JSN-03 fallbacks with `status` still exiting 0, and the recorded argv contains `--state all --limit 100` (T-JSN-05a, T-JSN-05b, T-JSN-05c); additionally, across SSH (`git@host:o/r.git`), HTTPS (`https://host/o/r.git`), path-like, and single-segment `remote.origin.url` fixtures, assert the full argv: `--repo <derived-path>` for each derivable form (per R-DEL-03, reusing T-DEL-03c's fixtures) and no `--repo` flag for the single-segment form, each alongside `--state all --limit 100` (T-DEL-03a)
- [x] 4.2 Add a read-only `tmux` session lookup by worktree path through the runner; verify with unit tests: `tmux` absent leaves every session field `-` with `status` exiting 0, and a stub reporting a session for a worktree path populates that field (T-DEL-08a, T-DEL-08b)

## 5. CLI wiring and grammar

- [x] 5.1 Replace the unconditional `deferred(ctx, "status")` arms (top-level and `worktree`) with: explicit `--format json` renders JSON on any stdout; explicit `--format table` defers with `error Not implemented yet: status table`; no `--format` renders JSON when stdout is not a terminal and defers with `status table` when it is; `worktree status` and bare `worktree` resolve identically to `status` and bare `wto`; update the existing unit tests that asserted the old blanket `Not implemented yet: status` message so each now-implemented entry point asserts real JSON output, keeping only the status-table and PTY-deferral assertions
- [x] 5.2 Add R-GRM-03 format validation (`Missing value for --format.`, `Invalid format: <value>. Expected table or json.`, `Unknown status option: <opt>`) and `status --help`/`worktree status --help` (a static usage line documenting `--format table|json` and `-h`/`--help`, exit 0, no `git`/`gh`/`tmux` process started); verify with unit tests for missing value, invalid value, unknown option (exit 1, exact message), and the help text/exit 0 case (T-GRM-03c, T-GRM-03d)

## 6. Safety and stream checks

- [x] 6.1 Verify, with a fixture repository, that the worktree tree and refs are byte-identical before and after `status`, `version`, `agent`, and `--help`, and that a recording `tmux` stub sees no session-creating or session-killing command during `status` (T-SAF-07a, T-SAF-07b)
- [x] 6.2 Verify `status --format json` leaves stderr empty on a healthy fixture (T-STR-01a) and that `status` succeeds with `gh` absent from `PATH`, with no PR data (T-STR-04b)

## 7. Integration checks

- [x] 7.1 Run `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`; verify each exits 0, that no `Command::new` call site exists outside `src/process/runner.rs`, and that `Cargo.lock`/`Cargo.toml` gained no new production dependency (test-only additions, if any, called out explicitly in the PR)
- [x] 7.2 Run `mise x -- bats test`, the two shell smoke commands (`WTO_COLOR=never ./wto --help`, `WTO_COLOR=never ./wto version`), and the AGENTS.md no-Python check; verify all pass
- [x] 7.3 Run `openspec validate rust-cli-status-json-discovery --strict`; update the Verification entries from `planned #13` to `existing "<exact test name>"` only for: T-LAY-01a, T-LAY-01b, T-LAY-01c (`rust-parity-layout-naming`); T-JSN-01b, T-JSN-01c, T-JSN-02a, T-JSN-02c, T-JSN-03d, T-JSN-04a, T-JSN-05a, T-JSN-05b, T-JSN-05c (`rust-parity-status-output`); T-DEL-03a, T-DEL-08a, T-DEL-08b (`rust-parity-delegation`); T-SAF-07a, T-SAF-07b (`rust-parity-safety`); T-STR-01a, T-STR-04b (`rust-parity-terminal-io`); and T-GRM-03c, T-GRM-03d (`rust-parity-cli-grammar`), each only after its own test passes, and only where an exact-named shared Bats test (run against both the shell `wto` and the Rust candidate) exists for that ID; T-JSN-04b is explicitly excluded from this list and stays `planned #13` (unchanged `Status:`/`Verification` line) even though its behavior is implemented and covered by a Rust unit test, because the shell diverges from the Rust escaping by design (DIV-D8a) and so no shared Bats test can exist for it; leave every other requirement's `Status:` line and prose, and every other test ID (including T-TTY-01b, T-TTY-01c, T-TTY-02c, R-JSN-06's rows, T-GRM-01b, T-GRM-02a), unchanged; regenerate the matrix in `openspec/specs/rust-parity-traceability/spec.md` to match (R-TRC-04); verify `git diff openspec/specs/` touches only those Verification lines and their matrix rows (T-JSN-04b's line is byte-identical to before), and that `wto` did not change

## Workflow follow-up

- The status table renderer and PTY behavior of `status`/`version` are later #13 follow-up work (or move with #14's review of the same dispatch arms); this change must not be archived as if they were done.
- Mutating commands (`init`, `clone`, `new`, `create`, `tmux`, `close`) stay with #14.
- Archive this change after review, once tasks above are actually completed (this proposal records no implementation).
