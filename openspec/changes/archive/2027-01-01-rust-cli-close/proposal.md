# Proposal

## Why

Issue #14's final deferred command is `close`. It is destructive and must complete the signed-off safety and session-order contracts: D1/D1a close-risk authorization, D6 partial failure, D7 tmux identity/order, selector/picker parity, and fresh risk evaluation before mutation.

## What Changes

- Implement `close [main|#<n>|<branch>]` and `worktree close` with identical selector/picker behavior, including treating an explicitly empty selector as omitted/picker flow (shell `[ -n "$1" ]` parity).
- Require `git` before mutation; require `fzf` only when no selector is supplied; tolerate absent/failing `tmux` lookups.
- Print the shell-equivalent `About to close` summary on stderr with relative worktree, branch, PR, commit date, clean/dirty state, unpushed reason, tmux session, and path.
- Implement D1/D1a explicitly: `-y` does not authorize dirty, unpushed, or no-upstream work; Rust refuses with a `-f` requirement and no mutation. `-f` is the only forced path. Without `-y`/`-f`, retain `Close this worktree?` and the risky `Abandon this worktree anyway?` prompt, both defaulting to no.
- Re-evaluate dirty/unpushed/no-upstream risk after every prompt and immediately before mutation, rather than relying on summary-time state.
- Fail closed on risk-query uncertainty: if dirty/unpushed state cannot be determined (failed/malformed Git query), report `unknown` with reason, treat it as risky, refuse `-y` without `-f` before mutation, and require explicit risky authorization in interactive flow.
- Implement D7 ordering: re-list and revalidate session identity first (collect every session whose canonical path matches), then run a fresh final risk query, then begin mutation with no further child process call between that risk query and the first kill/remove step; kill all matching sessions before worktree removal, then remove the worktree and delete its local branch when applicable.
- Preserve partial state and report remove/branch-delete failures with child diagnostics; keep tmux kill best-effort (nonzero ignored) and do not add rollback if kill/remove/branch deletion partially succeeds.
- Leave no mutating commands deferred after this slice.

## Capabilities

### New Capabilities

- `rust-cli-close`: safe worktree close selection, summary, fresh risk evaluation, D1/D1a confirmation policy, D7 tmux session ordering, worktree removal, branch deletion, and D6 failure reporting.

### Modified Capabilities

- `rust-cli-dispatch`: remove `close` from the deferred-command requirement; all mutating command words are implemented.

## Impact

- Code (planned): focused `src/mutate/close/` modules for command orchestration, summary/risk queries, and destructive steps; reuse shared prompt, session-path, layout, and process-step helpers.
- Tests (planned): fake-child unit tests for argv/order/failure paths, including status/rev-list uncertainty fail-closed checks under `-y`; disposable Git/Bats fixtures and recording tmux/fzf stubs for filesystem, refs, session ordering, and mutation snapshots; PTY coverage for T-SAF-02d using the existing `script` override.
- Traceability (planned): update only the close #14 IDs actually proven: T-GRM-01c/06a/06b, T-SAF-01b–01g, T-SAF-02c/02d, T-SAF-03a, T-SAF-04c, T-TTY-04c, T-TTY-05a, and T-DEL-02c. T-DEL-05/other shared IDs stay truthful.
- Dependencies: none added.
