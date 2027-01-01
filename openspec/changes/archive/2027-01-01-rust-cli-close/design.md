# Design

## Context

`close` is the only deferred mutating command. The shell oracle is defined by `select_close_worktree`, `close_summary`, `cmd_close`, `has_uncommitted_changes`, `unpushed_status`, and `kill_tmux_for_path`. Existing Rust pieces provide managed-worktree enumeration (`mutate::session` / `status::worktree`), session path parsing/revalidation (`mutate::session`), prompt I/O (`mutate::prompt`), and step-failure rendering (`mutate::support`).

The signed contract intentionally diverges from the shell under D1: shell `-y` approves the risky prompt; Rust `-y` must refuse risky work unless `-f` is also present. D1a retains the interactive risky confirmation. D7 keeps shell order (kill tmux before worktree removal) but requires fresh session identity validation immediately before kill.

## Goals / Non-Goals

**Goals:**
- Implement close selection, summary, safety decisions, prompts, step order, and partial-failure reporting.
- Keep destructive queries and mutations explicit and testable through argv-only runner calls.
- Preserve D1, D1a, D6, and D7 exactly.

**Non-Goals:**
- No close behavior for other session tools or tmux internals beyond list/kill path identity.
- No automatic rollback of a removed worktree, killed session, or deleted branch.
- No changes to non-close commands or the shell oracle.

## Decisions

### 1) Split by responsibility

Use a small `src/mutate/close/` tree:
- `mod.rs`: dispatch-level close orchestration, flags, selector/picker, prompts, and outcome;
- `summary.rs`: summary/risk data (commit date, dirty state, upstream/unpushed, session name, PR number);
- `steps.rs`: tmux identity revalidation/kill, worktree removal, branch existence/deletion argv invocations.

This avoids putting destructive orchestration, read-only risk queries, and mutation step construction in one file.

### 2) Selection resolves before prompts

Explicit selectors reuse `session::select_worktree_path` for `main`, `#<n>`, and exact branch. Unmatched non-empty selectors fail with `No matching worktree for: <selector>` before session/risk queries or mutation. An explicitly empty selector is treated as omitted (shell `[ -n "$1" ]` parity). With omitted selector, a close-specific fzf row stream is built from managed worktrees and run with prompt `close> `; empty/nonzero selection fails `No worktree selected.`.

### 3) Summary and risk evaluation are separate

The summary is computed once and written immediately to stderr via `Prompter::write_stderr`. Risk is represented as explicit reasons (dirty, unpushed/no-upstream, or unknown-query uncertainty) and is queried fresh at decision points rather than copied from summary text. This matters because summary and confirmation are separated in time.

- `-y` with no `-f`: prompt is suppressed, then fresh risk is evaluated; any risk (including unknown query results) yields a safety error requiring `-f`, with zero mutations.
- no `-y`/`-f`: `Close this worktree?` runs; after a positive answer, fresh risk is evaluated; if risky, warn and prompt `Abandon this worktree anyway?`; positive answer permits removal. Re-evaluate again immediately before tmux kill/removal (R-SAF-03) so state created during the prompt is respected.
- `-f`: `Close this worktree?` and risky prompt are accepted by the explicit forced policy; `git worktree remove --force` is used. Current state still feeds the summary and fresh pre-mutation checks.

When a risk query fails (for example `status --porcelain` failure, failed `rev-list --count`, or malformed `rev-list` count), close fails closed: summary fields show `unknown` with reason text instead of `clean`/`none detected`, `-y` refuses before mutation, and interactive flow requires explicit risky authorization.

### 4) D1 failure text is explicit and safe

A `-y`-only safety refusal names each detected reason and tells the user `-f` is required. It occurs before any tmux kill, worktree remove, or branch delete. A clean pushed worktree proceeds with `-y`; a branch with no upstream is always risky and refused unless forced (R-SAF-01).

### 5) D7 session identity is revalidated before kill

`summary` may display an initial session name, but that is not used as authority. Immediately before mutation the close path lists tmux sessions again and collects every session whose canonical `session_path` equals the canonical target path. It then performs the final fresh risk query, and if authorized, kills each collected session in order. Absence or failure of tmux lookup is tolerated as `none` because tmux is optional, but each kill invocation failure is ignored with shell-compatible recovery behavior, matching the shell oracle.

### 6) Destructive step order and failure state are observable

After pre-mutation checks: revalidate session-path identities first (non-mutating), then run the final fresh risk query, then start mutation with no further child process between that risk query and the first destructive step; best-effort kill every revalidated matching tmux session (ignore nonzero kill status like shell `|| true`); run `git --git-dir=<bare> worktree remove [--force] <path>`; on success print `ok worktree removed from <path>`; then, only for a non-detached branch and only when the local ref still exists, run `git branch -D <branch>` and print success. If remove or branch-delete fails, stop and report the runner's child stderr plus `Failed to <action> (exit N).`; already completed steps are not rolled back.

### 7) All stream and environment state stays explicit

Every mutator receives its external programs and `extra_env` from `Context`; close itself does not read `TMUX` or other process environment. Prompt/progress/error bytes are emitted immediately through `Prompter`, with empty command-level `Outcome` stdout. Child streams inherit when the shell leaves them visible and are captured only where parsed.

## Risks / Trade-offs

- [Fresh risk query changes between the summary and mutation] → query at the specified decision points and immediately before mutation; use the latest result for authorization.
- [Risk query fails and would otherwise default to safe] → represent uncertainty explicitly as risky (`unknown` + reason), so `-y` fails closed and interactive flow requires explicit risky authorization.
- [tmux session disappears or moves during close] → re-list and canonical-path validate immediately before kill; never kill by cached name alone.
- [Kill succeeds but worktree removal fails] → leave the session killed and report the partial failure; no rollback, per D6.
- [Removal succeeds but branch deletion fails] → leave the worktree removed and report the branch deletion failure, preserving recoverable partial state.
- [PTY timing test could race uncontrolled Git writes] → use controlled prompt timing and tracked stubs/fixtures, with deterministic state transition after the prompt begins.

## Migration Plan

Not applicable. This implements an existing deferred command word. Rollback is reverting the close slice commit.
