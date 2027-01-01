# Design

## Context

`src/cli/mod.rs` currently routes `tmux` and `worktree tmux` to the shared deferred path (`error Not implemented yet: tmux`). The shell oracle behavior is defined by `cmd_tmux` and helpers (`wto:1005-1078`, `wto:1202-1370`, `wto:1714-1737`):

- selector resolution reuses worktree selector grammar (`main`, `#<n>`, `<branch>`);
- omitted selector uses a dedicated tmux picker (`tmux> `) over session/worktree rows;
- session association is path-based via `tmux list-sessions -F '#S\t#{session_path}'` and canonical-path comparison;
- session naming/numbering follows R-LAY-07 (`100+` main class, `200+` non-main);
- new sessions are created detached with `tmux new-session -d -s ... -c ...`, then attached/switched;
- `TMUX` controls `attach-session` vs `switch-client`.

The Rust tree already has pieces to reuse:

- `status::tmux` has read-only list+path-match logic for `list-sessions` and canonicalized path identity.
- `mutate::support` and `mutate::prompt` already define shared step/error/stream conventions for mutating commands.

This slice keeps scope to standalone `tmux` command parity plus reusable session primitives. It intentionally does not wire session flags/prompts in `new`/`create` (D2/D2a) and does not implement `close` kill ordering/revalidation (D7).

## Goals / Non-Goals

**Goals**

- Implement `tmux` and `worktree tmux` command behavior end-to-end.
- Introduce reusable session primitives in Rust so later `new`/`create`/`close` slices call one implementation.
- Keep process-environment reads centralized in `main`/`Context` (no direct env reads in command modules).
- Preserve shell-observable selector, picker, naming, path-identity, dependency, stream, and exit semantics.

**Non-Goals**

- No session prompt/flag behavior for `new`/`create` in this slice.
- No tmux session kill on `close` in this slice.
- No change to shell `wto`, signed `rust-parity-*` requirement prose, `PLAN.md`, or `todo.txt`.
- No new test IDs; reuse existing IDs only.

## Decisions

### 1) Add a dedicated `mutate::tmux` command module and reusable `mutate::session` primitives

- `mutate::tmux` owns command-level flow (`selector` path vs picker path, dependency checks, user-facing errors, final attach/switch using an injected `tmux_is_active` boolean).
- `mutate::session` owns reusable tmux mechanics used now by `tmux` and later by `new`/`create`/`close`:
  - list sessions and parse `#S\t#{session_path}` rows;
  - canonical path identity matching;
  - class/label derivation (`Main`, `PR#<n>`, branch, detached basename);
  - next-number selection per class (`100+` / `200+`);
  - detached creation invocation;
  - attach-or-switch invocation.

This keeps `cli` as thin dispatch and avoids embedding session logic in command handlers that later slices would duplicate.

### 2) Selector path and picker path are separate, shell-aligned flows

- **Explicit selector path**: resolve selector to one managed worktree path first (R-GRM-06), then start/reuse tmux session for that path.
- **No selector path**: run the tmux picker (`tmux> `) using `fzf`; rows include:
  - managed sessions under the same base directory;
  - managed worktrees without those already represented by a session row.

Selection kind drives action:

- `session` row → attach/switch directly to selected session.
- `worktree` row → start/reuse session for selected worktree path.
- unknown row kind → `Invalid tmux target.` (defensive shell parity).

### 3) Reuse session only when path identity matches

When starting for a worktree path, the implementation must:

- resolve target path canonical form with shell-equivalent fallback;
- compare against canonicalized `session_path` entries;
- reuse only a session whose validated path identity matches.

If no match exists, create a detached session at exactly that worktree path and then attach/switch.

### 4) Naming/numbering follows R-LAY-07 exactly

The naming primitive computes:

- class 1 for main worktree, class 2 otherwise;
- `num` from existing sessions in that class (`start=100` for class 1, `start=200` for class 2, else max+1);
- label from branch/path rules.

Session string format remains `<num>| <repo> | <label>`.

### 5) Dependency and stream behavior remains contract-driven

- `tmux` command paths that require tmux use the shared dependency failure text from R-STR-04.
- Picker cancellation errors use shell text (`No tmux target selected.`).
- Success/failure exit codes follow R-STR-02.
- Output stream split follows R-STR-01 (messages to stderr, stdout empty).
- Child-process stream policies mirror shell redirections exactly:
  - list/picker parsing invocations capture stdout;
  - probes the shell silences (`tmux list-sessions ... 2>/dev/null`, `tmux has-session ... 2>/dev/null`) suppress stderr (and probe stdout when shell ignores it);
  - child stderr remains inherited where shell leaves it visible (`new-session`, `attach-session`, `switch-client`, and other run-step style calls).

### 6) Environment reads stay centralized in `main`/`Context`

- `main::context_from_env` reads `TMUX` once and stores `tmux_is_active` on `cli::Context`.
- `dispatch`/`dispatch_worktree` thread `ctx.tmux_is_active` into the tmux mutate path.
- `mutate` command modules do not call `std::env::var_os`; they use explicit inputs from `Context`.

## Risks / Trade-offs

- Existing shell characterization `T-DEL-06c` mixes standalone `tmux` attach/switch with `create --tmux`, which remains deferred. This slice must not claim full Rust-candidate pass for `T-DEL-06c`; Rust evidence for standalone tmux behavior comes from unit tests with recording fakes, while `T-DEL-06c` stays shell characterization baseline until `create` lands.
- Session row parsing and number extraction are string-sensitive; incorrect class parsing could silently shift numbering. Unit tests should pin class extraction edge cases and malformed names.
- Picker rows combine two data sources (`tmux` and managed worktrees); deduping by canonical path must be explicit to avoid duplicate targets.

## Migration Plan

Not applicable. This is a new, previously deferred command path. Rollback is reverting the tmux slice commit.
