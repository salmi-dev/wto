# Proposal

## Why

Issue #14 still defers `new` in both dispatch paths (`error Not implemented yet: new`) after the completed `init` + `clone` + standalone `tmux` slices. The next parity slice is to implement **`new` only** (bare and `worktree new`) without widening to `create` or `close`.

`new` is the first remaining mutating command that combines:

- branch grammar and `--from` source resolution,
- pre-mutation branch/path/local/remote safety checks,
- multi-step git mutation (`fetch` -> `worktree add` -> `push`),
- and D2/D2a session behavior (`-y` alone creates no session; explicit `--tmux`/`--no-tmux`; interactive default-no session prompt).

The owner has now approved the dependency-order clarification for this area (D11): optional tmux for `new`/`create` is checked at the point of use, not as a global pre-mutation gate, and D6 keeps completed git state when tmux fails after mutation.

## What Changes

- Implement `new` and `worktree new` (R-GRM-01 / R-GRM-04) in Rust.
- Keep top-level and command-local automation flag behavior aligned with shell grammar (R-GRM-02), including:
  - leading `-y`/`--yes` and `-f`/`--force` before the subcommand;
  - `new`-local parsing of `-y`/`--yes`, `-f`/`--force`, `--tmux`, `--no-tmux`, `--from <branch>`, `--from=<branch>`, and `--`.
- Implement omitted-branch prompt behavior (`New branch`) on stderr with stdin read semantics from R-TTY-04; empty/EOF follows the existing prompt contract.
- Implement `new` preflight checks before mutation (R-SAF-05):
  - branch required,
  - branch ref-format validation,
  - target path non-existence,
  - local branch non-existence,
  - remote branch non-existence,
  - source branch validation for `--from`.
- Reuse shared default-branch detection from `mutate::main_worktree::default_branch` when `--from` is omitted (R-LAY-05 chain already established).
- Implement git mutation order through the shared process runner (`src/process/runner.rs` as sole spawn point):
  1. fetch source branch from origin with explicit refspec,
  2. create the new worktree/branch from `origin/<source>`,
  3. push `-u origin <branch>`.
- Preserve D6 partial-failure semantics (R-SAF-06): a rejected push reports the failed step and leaves created local branch + worktree in place (no silent rollback).
- Apply D11 for optional tmux dependency in `new`:
  - missing `git` still fails before mutation,
  - missing `tmux` for requested session actions fails with the standard message at the session step,
  - when that tmux failure occurs after git mutation, created branch/worktree remain (no rollback), matching shell behavior and D6.
- Implement D2/D2a session behavior for `new` using shared prompt/session modules (R-DEL-07):
  - `-y` alone: no session creation,
  - explicit `--tmux`: detached session creation, no attach/switch,
  - explicit `--no-tmux`: no session,
  - no session flag and no `-y`: prompt with default no; `y/yes` creates then attach/switches; empty/EOF/n/no/other decline.
- Keep stream and exit contract (R-STR-01 / R-STR-02 / R-STR-04):
  - command output/progress/prompt/error on stderr,
  - command stdout empty,
  - success exit 0, failure exit 1,
  - missing dependency wording unchanged.
- Keep scope bounded: `create` and `close` remain deferred and unchanged.

## Capabilities

### New Capabilities

- `rust-cli-new`: defines Rust `new` command parity behavior (grammar, validation, git delegation order, D6 failure model, D2/D2a session behavior, D11 optional-tmux dependency timing, and stream/exit contracts).

### Modified Capabilities

- `rust-cli-dispatch`: narrow deferred mutating command behavior so `new` (bare and `worktree`) is no longer deferred; `create` and `close` remain deferred.
- `rust-parity-terminal-io`: qualify R-STR-04 for optional tmux in `new`/`create` so tmux is checked at point of use and can fail after completed git mutation.
- `rust-parity-safety`: qualify R-SAF-06 so requested-session tmux failure after `new` git mutation keeps created artifacts.
- `rust-parity-decisions`: record D11 and resolved OQ-DEP-1.
- `rust-parity-traceability`: update matrix rows and add planned #14 coverage ID T-STR-04c.

## Impact

- Code (planned, not in this proposal): add `src/mutate/new.rs`, wire `src/cli/mod.rs` dispatch arms, and reuse existing shared modules (`support`, `main_worktree`, `prompt`, `session`) without introducing a second process spawn path.
- Tests (planned):
  - Rust unit tests with fake-child and fake prompter only (no real git/gh/tmux/fzf/network),
  - candidate Bats / PTY coverage for assigned IDs only,
  - mapping limited to existing IDs such as: T-GRM-02b/02c/02d, T-GRM-04a–g, T-DEL-01b, T-DEL-02c (new portion only; stays planned until create/close portions are also done), T-DEL-07b/c/d, T-SAF-05e, T-SAF-06a, T-TTY-05a (new portion), T-STR-01b, T-STR-02a,
  - plus new planned ID: T-STR-04c for `new -y <branch> --tmux` with tmux absent after git mutation (retained artifacts); `create` can extend this coverage in its later slice.
- Dependencies: none added.
- Explicit deferral: `create` and `close` behavior/spec status remain unchanged in this slice.