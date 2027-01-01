# Design

## Context

`create` is still deferred in `src/cli/mod.rs`. Shell behavior is defined by `cmd_create`, `select_create_target`, `create_main_worktree`, `create_pr_worktree`, `create_branch_worktree`, `default_branch`, and `gh_repo` in `wto`.

Shared Rust building blocks already exist and should be reused:

- `mutate::main_worktree` (`default_branch`, `create_main_worktree`),
- `mutate::session` (path-based lookup, naming, detached create, attach/switch),
- `mutate::prompt` (stderr prompt/write ordering),
- `mutate::support` (step execution, dependency checks, error formatting).

This slice is bounded to `create`; `close` remains deferred.

## Goals / Non-Goals

**Goals**

- Implement `create` + `worktree create` parity behavior end-to-end.
- Preserve shell dependency gating (`git` + `gh` always required for `create`).
- Preserve D10 picker flow (`fetch --prune` before `fzf` + open PR list via `gh`).
- Preserve D2/D2a session semantics and D11 point-of-use optional tmux checks.
- Reuse shared modules; do not duplicate default-branch/session logic.

**Non-Goals**

- No `close` implementation.
- No edits to shell `wto`, signed specs, PLAN/todo, or tracker artifacts in this proposal.
- No new subprocess spawn path outside `src/process/runner.rs` contracts.

## Decisions

### 1) Add a focused `mutate::create` module tree

Create a dedicated `src/mutate/create/` module tree responsible for:

- `mod.rs`: command-local parsing/orchestration, session-mode follow-up, and stderr/exit handling,
- `picker.rs`: omitted-target picker flow (`fetch --prune`, open-PR listing, chooser-row shaping/sorting, `fzf` selection),
- `targets.rs`: branch/PR target mutations, path helpers, and target-specific invocation builders.

`cli` remains a dispatcher.

### 2) Preserve shell-compatible grammar boundaries

`create` parsing mirrors shell behavior:

- leading options may include `-y`, `-f`, `--tmux`, `--no-tmux`, `--`;
- an explicit target consumes only the immediately following session-option position;
- an unknown first post-target argument fails `Unknown create option: <opt>`;
- any later tokens are ignored after that recognized optional session flag, matching the shell oracle;
- invalid PR selector (`#` or non-digit suffix) fails before mutation.

### 3) Keep `gh` as a hard dependency for all create paths

`create` checks `git` and `gh` before target handling. This is preserved for explicit targets too (not picker-only), matching shell behavior and R-DEL-03.

### 4) Omitted-target picker keeps D10 ordering

For no target:

1. run `git fetch origin --prune` and ignore failure,
2. gather remote branch rows plus open PR rows (`gh pr list --state open --limit 100 ...`),
   then sort choices with shell-equivalent full-row `sort -r` semantics
   (`sort_key`, target value, display/head, PR, date; all descending),
3. run `fzf` with prompt `create> `,
4. treat non-zero/empty selection as `No target selected.`.

### 5) Reuse main-worktree helper for `create main`

`create main` delegates to `mutate::main_worktree::create_main_worktree` to preserve R-LAY-05 fallback order and existing stream/failure conventions.

### 6) Branch and PR target orchestration keep shell ordering

- Branch target:
  - derive path via shared layout helper,
  - preflight path non-existence,
  - fetch `+refs/heads/<branch>:refs/remotes/origin/<branch>`,
  - worktree-add existing local branch or create from `origin/<branch>`.
- PR target:
  - validate numeric PR selector,
  - compute local branch `<repo>-PR<n>`,
  - resolve head via `gh pr view` (fallback `PR<n>`),
  - sanitize PR path segment,
  - preflight path non-existence before fetch,
  - fetch `+refs/pull/<n>/head:refs/heads/<repo>-PR<n>`,
  - worktree-add that local branch.

### 7) Session behavior uses explicit three-mode resolution

Session intent remains:

- `Detached` for `--tmux`,
- `None` for `--no-tmux` or implicit `-y` without flag,
- `Prompt` when no session flag and no `-y`.

Prompt mode asks `Create tmux session for this worktree?` with default no through shared prompter.

### 8) D11 optional tmux dependency checks occur at session step

`tmux` is checked when session action is actually requested. If git mutation succeeded and tmux is absent, command fails with standard missing dependency message and keeps created artifacts (D6 no rollback).

### 9) Stream and exit behavior stays contract-driven

- command-level stdout stays empty,
- prompts/progress/results/errors are stderr-only,
- child stderr visibility follows shared step-failure conventions,
- success exits 0; failures exit 1.

## Risks / Trade-offs

- `create` intersects many existing mixed IDs; proposal/apply must avoid over-claiming completion before `close` lands.
- Picker and PR flows touch many external-call argument details; tests must pin argv ordering and scope.
- Session logic now spans `tmux` + `new` + `create`; this slice must reuse shared helpers to avoid drift.

## Migration Plan

Not applicable. This is a staged parity implementation for a currently deferred command.