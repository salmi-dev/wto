# Proposal

## Why

Issue #14 still defers `create` in Rust dispatch (`error Not implemented yet: create`) after `init`, `clone`, `tmux`, and `new` were implemented on this branch/PR. The next bounded slice is **`create` only** (bare and `worktree create`) while `close` remains deferred.

`create` is the remaining mutating command that combines picker selection (`git` + `gh` + `fzf`), `main`/branch/PR target resolution, and post-mutation session behavior (D2/D2a + D11). Implementing it now closes the `create` parity gap without widening to close-risk/delete semantics from `close`.

## What Changes

- Implement `create` and `worktree create` entry points (R-GRM-01).
- Implement shell-compatible grammar for `create` (R-GRM-02, R-GRM-05):
  - leading `-y`/`--yes`, `-f`/`--force`, `--tmux`, `--no-tmux`, `--`;
  - target forms: `main`, `<branch>`, `#<pr-number>`, or omitted target (picker);
  - invalid `#` selector (`#` or non-numeric) fails `Invalid PR selector: <target>`;
  - unknown first argument after an explicit target fails `Unknown create option: <opt>`;
  - once that optional session flag is recognized, later tokens are ignored, matching the shell oracle.
- Preserve shell dependency gating (R-STR-04, R-DEL-03):
  - `git` and `gh` are required for `create` even when target is explicit;
  - `fzf` is required only for omitted-target picker flow;
  - optional `tmux` is checked at the requested session step (D11).
- Implement target-specific mutation paths through shared helpers/modules:
  - `main` target reuses `mutate::main_worktree::create_main_worktree` (R-LAY-05);
  - branch target uses fetch + worktree-add path from shared support conventions;
  - PR target fetches `refs/pull/<n>/head` into `<repo>-PR<n>` and resolves path from `gh pr view` headRefName with fallback `PR<n>` (R-LAY-04).
- Enforce existing-path preflight before fetch for branch/PR/main target paths (R-SAF-05, R-LAY-04).
- Implement omitted-target picker flow (R-DEL-04, R-DEL-05, D10):
  - run `git fetch origin --prune` before listing choices (ignore failure);
  - combine remote branches with open PR list (`gh pr list --state open --limit 100 ...`);
  - open `fzf` with `create> ` prompt;
  - cancellation/non-zero picker exits with `No target selected.` and no mutation.
- Implement D2/D2a session behavior for `create` via shared `mutate::session` + `mutate::prompt`:
  - `-y` alone creates no session;
  - explicit `--tmux` creates/reuses detached session only;
  - explicit `--no-tmux` performs no session action;
  - no session flag and no `-y` prompts `Create tmux session for this worktree?` with default no.
- Apply D11/D6 for requested session actions after successful git mutation:
  - if `tmux` is missing at the session step, fail with standard missing dependency text;
  - keep created worktree/branch artifacts (no rollback).
- Preserve stream/exit behavior (R-STR-01, R-STR-02): stdout empty, command messages/prompts/errors on stderr, success exit 0, failure exit 1.
- Keep scope bounded: `close` remains deferred in dispatch.

## Capabilities

### New Capabilities

- `rust-cli-create`: defines Rust `create` parity behavior (grammar, dependencies, picker flow, target mutation paths, D2/D2a session rules, D11 partial-failure timing, and stream/exit contracts).

### Modified Capabilities

- `rust-cli-dispatch`: narrow deferred mutating command behavior so `create` (bare and `worktree`) is no longer deferred; `close` remains deferred.

## Impact

- Code (planned, not in this proposal): add `src/mutate/create/` (`mod.rs`, `picker.rs`, `targets.rs`) + focused tests, wire `src/cli/mod.rs` dispatch arms, and reuse existing shared modules (`main_worktree`, `session`, `prompt`, `support`) and process runner invocation conventions.
- Tests (planned):
  - Rust unit tests use fake-child fixtures and prompt/session fakes only (no real git/gh/fzf/tmux/network);
  - Bats coverage extends existing #14 IDs for `create` behavior;
  - cross-command IDs remain accurate while `close` is still deferred.
- Traceability status notes for mixed IDs:
  - keep `T-DEL-02c` planned until all mutating-command portions (`new` + `create` + `close`) are complete;
  - keep `T-TTY-05a` planned until all listed command portions are complete (notably `close`);
  - keep `T-DEL-07b`/`T-DEL-07c`/`T-DEL-07d` planned in this proposal stage; they can move only when all applicable `new`+`create` evidence is complete in apply;
  - keep `T-STR-04c` planned in this proposal stage; it can move only when both `new` and `create` portions are evidenced;
  - keep `T-DEL-06c` treated as shell-characterization mixed baseline text, not as a standalone Rust-completion claim for this slice.
- No tracker/PR/issue/project edits in this proposal step.