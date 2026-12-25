# Proposal

## Why

Issue #14 (mutating parity) needs a first, narrowly scoped slice. The Rust binary currently maps every mutating command word, including `init` and `worktree init`, to the shared `error Not implemented yet: <command>` outcome (`src/cli/mod.rs`'s `deferred` helper), so no repository is ever created and nothing is mutated yet. `init` is the smallest mutating command: it needs no picker, `gh`, `tmux`, branch/PR selector, or close-risk machinery, and it is a prerequisite for every other mutating command's manual testing (there is nowhere to `new`/`create`/`close` into without a managed repository). This change implements `init [directory]` only, establishing the mutation call pattern (argv-only `git` invocations through the existing process runner, pre-mutation validation, partial-failure reporting) that later #14 slices (`clone`, `new`, `create`, `tmux`, `close`) will reuse.

## What Changes

- Implement `init [directory]` (bare `wto init` and `wto worktree init`, identical behavior per R-GRM-01): zero arguments targets the current directory, one argument targets that directory, and more than one argument is the existing usage error (already implemented, unchanged).
- When the resolved target directory does not exist, create it with a discrete, argv-only `mkdir -p <target>` invocation through the existing `src/process/runner.rs::run` (no new `Command::new`, no shell string, no `std::fs::create_dir_all`), so a failure reports the real child exit code as `Failed to create target directory '<target>' (exit N).` on stderr, with the child's own stderr visible to the user (R-DEL-01, R-DEL-02, R-STR-02), before any other mutation.
- Before any further mutation, fail safely and without starting any `git` process when a target `.bare` directory or the target main-worktree path already exists (`Bare repository already exists` wording consistent with R-LAY-06's refusal rule), and fail with the standard missing-dependency message when `git` is not available (R-STR-04), all before any filesystem or git mutation.
- On success, run only discrete, argv-only `git` invocations through the existing `src/process/runner.rs::run` (no new `Command::new`, no shell string): `git init --bare` at `<dir>/.bare` with initial branch `main`, `git config` to set `remote.origin.fetch` to `+refs/heads/*:refs/remotes/origin/*`, and the orphan `main` worktree add at `<dir>/<repo>-main` (R-LAY-02, R-LAY-06, R-DEL-02).
- A failed step (the `mkdir -p` target-directory step, or any of the three `git` steps) is reported as `Failed to <action> (exit N).` on stderr using that step's own real child exit code; no silent rollback is performed and nothing already created is removed (consistent with R-SAF-06's "no silent atomicity" principle, applied here to `init`'s own step sequence).
- Progress/result messages and errors go to stderr only; stdout stays empty on success (R-STR-01, R-STR-03); every failure path exits 1, never 2, and never panics (R-STR-02).
- `clone`, `new`, `create`, `tmux`, and `close` (bare and `worktree`-namespaced) remain exactly as deferred as they are today: `error Not implemented yet: <command>`, no process started, no mutation. This change narrows only the `init` arm of the existing blanket deferral.

Out of scope: every other mutating command, `init`'s interaction with a later `clone`/`new` (those commands are still deferred, so there is nothing to integrate with yet), tmux/session behavior (not applicable to `init`), and any change to the signed `rust-parity-*` contract prose (`Status:` lines stay as `planned #14` until the implementation evidence lands and a later task updates only the specific Verification entries that pass, exactly as the prior `rust-cli-status-json-discovery` change did for #13). The shell `wto`, CI, and releases are not modified. This is a proposal only: no `src/` code, no `openspec/specs/rust-parity-*` files, no tracker, PR, `PLAN.md`, or `todo.txt` are changed by this change.

## Capabilities

### New Capabilities
- `rust-cli-init`: what the Rust binary's `init` command does once implemented — argument resolution, pre-mutation safety checks, the exact `git` invocation sequence, partial-failure reporting, and the stream/exit-code contract. Behavior is defined by the existing `rust-parity-*` requirements, referenced here by ID, exactly as `rust-cli-status-json` already does for `status`.

### Modified Capabilities
- `rust-cli-dispatch`: the "Temporary errors for deferred mutating commands" requirement is narrowed so `init` (bare and `worktree`) is no longer unconditionally deferred; `clone`, `new`, `create`, `tmux`, and `close` keep the existing deferred outcome unchanged.

## Impact

- Code (planned, not part of this proposal): a focused `init` implementation module (for example `src/mutate/init.rs` plus `src/mutate/mod.rs`), reusing `src/process/runner.rs` for every `git` invocation and `src/layout/` for repository-name/path derivation where applicable; `src/cli/mod.rs` rewiring of the `init`/`worktree init` dispatch arms to call it instead of `deferred(ctx, "init")`.
- Tests (planned): Rust unit tests using the tracked fake-child fixture (never a real `git`) plus disposable temporary directories for filesystem assertions; existing dispatcher unit tests that assert `init` is deferred are replaced with tests for the newly implemented behavior.
- Dependencies: none added to `Cargo.toml`.
- Users: none. The shell `wto` remains the released tool.
