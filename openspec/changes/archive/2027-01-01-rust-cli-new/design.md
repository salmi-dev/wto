# Design

## Context

`new` is still routed to the deferred path in `src/cli/mod.rs`. Shell behavior for this slice is defined by `cmd_new` and `create_new_branch_worktree` in `wto`, plus session helpers already mirrored by Rust `mutate::session` and `mutate::tmux`.

This slice starts from already-implemented shared pieces:

- `mutate::support` for step execution/error formatting and dependency probing,
- `mutate::main_worktree::default_branch` for R-LAY-05 fallback chain,
- `mutate::prompt` for prompt/confirm I/O and write-order safety,
- `mutate::session` for tmux session lookup/naming/detached creation/attach-switch.

The slice is intentionally bounded to `new` only; `create` and `close` remain deferred.

## Goals / Non-Goals

**Goals**

- Implement `new` + `worktree new` parity behavior end-to-end.
- Preserve pre-mutation safety checks and exact mutation order.
- Reuse shared Rust modules instead of re-implementing default-branch or tmux-session logic.
- Implement D2/D2a session behavior for `new` without changing `create` semantics yet.
- Capture owner-approved D11 in parity spec deltas before apply.

**Non-Goals**

- No implementation work for `create` or `close`.
- No changes to shell `wto`, issue trackers, or `todo.txt`.
- No new executable/runtime-script fixtures in Rust tests.

## Decisions

### 1) Add a dedicated `mutate::new` command module

Introduce `src/mutate/new.rs` as the command owner for:

- argument/flag parsing specific to `new`,
- branch/source resolution and validation,
- git step orchestration,
- session-mode resolution and optional session actions,
- stderr-only user messages and failures.

`cli` remains a dispatcher; subprocess spawning remains through `src/process/runner.rs` only.

### 2) Parse flags in shell-compatible positions

`new` flow combines:

- already-parsed leading assume-yes from top-level (`-y` or leading `-f`), and
- command-local parsing (`-y`, `-f`, `--tmux`, `--no-tmux`, `--from`, `--from=`, `--`).

Options after branch remain supported for the same flags; unknown trailing options fail `Unknown new option: <opt>`.

### 3) Keep preflight ordering before mutation

Before any mutating git step:

1. resolve/provide branch (argument or prompt),
2. reject empty branch,
3. validate branch name (`git check-ref-format --branch`),
4. reject existing target path,
5. reject existing local branch,
6. reject existing remote branch,
7. resolve source branch (`--from` or default branch),
8. if `--from` set: validate source branch format and verify remote existence with shell-matching not-found vs verify-failed split.

No fetch/worktree/push occurs before this validation block.

### 4) Reuse shared default-branch detection

When `--from` is omitted, `new` calls `mutate::main_worktree::default_branch` (origin/HEAD -> gh repo view -> origin/main -> origin/master). This avoids a second implementation and keeps parity with clone/main-worktree behavior.

### 5) Mutation sequence and D6 failure model

`new` executes exactly:

1. fetch source branch from origin with explicit refspec,
2. create new branch worktree from fetched `origin/<source>`,
3. push `-u origin <branch>` from the created worktree.

Failures stop the sequence and report `Failed to <action> (exit N).` with captured child stderr ordering preserved. No rollback is introduced; rejected push keeps created branch/worktree.

### 6) Session behavior uses explicit mode resolution (D2/D2a)

Represent session intent as three modes:

- `Detached` (`--tmux`),
- `None` (`--no-tmux` or implicit with `-y` and no flag),
- `Prompt` (no flag and no `-y`).

Behavior:

- `-y` without explicit session flag never creates a session.
- `--tmux` creates/reuses session detached and does not attach/switch.
- `--no-tmux` performs no session action.
- prompt mode asks `Create tmux session for this worktree?` with default no;
  - `y/yes` creates/reuses session and then attach/switches,
  - empty/EOF/n/no/other decline.

Attach vs switch uses injected `ctx.tmux_is_active`; mutate modules perform no direct env lookup.

### 7) Optional tmux dependency is checked at point of use (D11)

For `new`/`create`, `tmux` is optional and tied to requested session actions, so dependency checking for `tmux` happens when the command reaches the session step. This keeps shell behavior and does not create a new divergence:

- missing `git` still fails before mutation,
- if `tmux` is required for a requested session action and missing, fail with the standard missing-dependency message,
- if that failure happens after successful git mutation in `new`, created branch/worktree are retained (D6 no rollback).

### 8) Stream and dependency behavior remain contract-driven

- Missing `git` and conditional missing `tmux` use existing dependency error text.
- Command messages/prompts/errors are on stderr; command stdout remains empty.
- Exit status is 0 on success, 1 on any failure.
- Child-process stream policies mirror shell invocation intent (capture when parsed; inherit where shell leaves diagnostics visible; suppress where shell explicitly redirects away).

### 9) Test mapping is slice-bounded

This slice maps/extends only existing IDs plus one new assigned #14 ID for the newly clarified dependency timing:

- new ID: `T-STR-04c` (`new -y <branch> --tmux`, tmux absent after git mutation, retained artifacts),
- mixed IDs that cover additional commands stay planned until all required command portions land (for example `T-DEL-02c`, `T-TTY-05a`, and `T-GRM-02b`/`T-GRM-02d` where applicable).

## Risks / Trade-offs

- Some IDs span `new` + `create` + `close`; this slice must avoid over-claiming completion by marking shared IDs `existing` too early.
- Session logic for `new` now depends on shared `session` primitives before `create`/`close` reuse them; unit coverage must pin ordering and no-attach/no-switch guarantees for detached mode.
- Prompt/write failures are a distinct failure surface from child-process failures; tests need explicit coverage for no-panic exit-1 behavior.
- D11 applies to `create` too, but this slice only implements `new`; create-side evidence stays planned under #14.

## Migration Plan

Not applicable. This is a new deferred command path becoming implemented. Rollback is reverting the `new` slice commit.