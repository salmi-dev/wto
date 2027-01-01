# Proposal

## Why

Issue #14 still defers `tmux` (`error Not implemented yet: tmux`) in both bare and `worktree` dispatch paths. The next slice needs two outcomes at once:

1. Implement the standalone `tmux` command parity (`tmux [selector]` and picker mode).
2. Introduce reusable Rust session primitives that later `new`/`create`/`close` slices can call, without re-deriving tmux naming, lookup, and attach/switch rules.

This slice is intentionally bounded to the standalone command and shared session foundations. It does **not** wire `new`/`create` session flags/prompts (D2/D2a) and does **not** implement `close` kill ordering/revalidation (D7); those stay with their own slices.

## What Changes

- Implement `tmux [main|#<n>|<branch>]` and `worktree tmux [main|#<n>|<branch>]` (R-GRM-01, R-GRM-06):
  - explicit selector resolves through managed worktrees;
  - unmatched selector fails `No matching worktree for: <selector>` before session mutation;
  - omitted selector opens the tmux picker path.
- Implement tmux picker behavior (R-DEL-05) for omitted selector:
  - `fzf --ansi --prompt 'tmux> ' ...` over combined `session` + `worktree` rows;
  - cancel/non-zero `fzf` exits with `No tmux target selected.`;
  - explicit selector never opens picker.
- Implement reusable session lookup primitives:
  - list sessions with `tmux list-sessions -F '#S\t#{session_path}'`;
  - canonical-path identity matching between worktree path and session path;
  - reuse existing session by validated path identity when present.
- Implement reusable session naming/numbering primitives (R-LAY-07 baseline, Rust verification via T-LAY-07b):
  - session name `<num>| <repo> | <label>`;
  - main class numbering starts at 100, non-main class at 200, each one above highest existing value in class;
  - labels: `Main`, `PR#<n>`, branch name, or detached path basename.
- Implement session creation and client movement:
  - create with detached `tmux new-session -d -s <name> -c <worktree-path>`;
  - then attach (`tmux attach-session -t <name>`) when outside tmux;
  - switch (`tmux switch-client -t <name>`) when `TMUX` is active.
- Thread tmux activity state through `main`/`Context`:
  - derive `tmux_is_active` once from `TMUX` in `main`;
  - pass it through CLI dispatch into the tmux mutate path;
  - command modules must not call `std::env::var_os` directly.
- Keep dependency/error/stream contracts aligned:
  - missing `tmux` reports `Missing dependency: tmux. Run 'wto version' to check dependencies.` (R-STR-04);
  - success exits 0, failures exit 1 (R-STR-02);
  - command messages/prompts on stderr, stdout empty (R-STR-01);
  - process stream policies mirror shell redirections exactly: list/picker parse stdout via capture, silent probes suppress output as shell does, and child stderr stays inherited where shell leaves it visible.

## Capabilities

### New Capabilities

- `rust-cli-tmux`: standalone `tmux` command behavior and reusable session primitives for selector resolution, picker orchestration, session lookup, naming/numbering, detached creation, and attach/switch handling.

### Modified Capabilities

- `rust-cli-dispatch`: narrow deferred mutating command behavior so `tmux` (bare and `worktree`) is no longer deferred; `new`, `create`, and `close` remain deferred.

## Impact

- Code (planned, not part of this proposal): add focused `mutate` modules for tmux command orchestration and reusable session primitives; add a `tmux_is_active` bool to CLI context from `main` and thread it into `tmux`/`worktree tmux` dispatch.
- Tests (planned):
  - use existing IDs without creating new IDs;
  - use T-LAY-07b only for tmux naming/numbering parity;
  - extend exact existing behavior from selector/picker IDs where applicable:
    - T-GRM-06a selector-resolution behavior (`main`, `#<n>`, `<branch>`) extended from `close` to explicit `tmux` selectors;
    - T-GRM-06b unmatched-selector failure/no-mutation behavior extended from `close` to explicit `tmux` selectors;
    - T-DEL-05b picker-cancel error behavior extended from `create`/`close` to `tmux`;
    - T-DEL-05c explicit-selector-no-fzf behavior extended from `create`/`close` to `tmux`;
  - keep T-DEL-06c as shell-characterization baseline only in this slice (it still mixes `create --tmux`); do not claim full Rust pass for T-DEL-06c until deferred commands land;
  - assert standalone Rust tmux attach/switch/reuse behavior with Rust unit tests using recording fakes (`tmux`, `fzf`), never a real tmux server.
- Explicitly deferred to later #14 slices:
  - `new`/`create` `--tmux`/`--no-tmux`/prompt wiring (D2/D2a);
  - `close` tmux kill ordering and identity revalidation (D7/R-SAF-04).
