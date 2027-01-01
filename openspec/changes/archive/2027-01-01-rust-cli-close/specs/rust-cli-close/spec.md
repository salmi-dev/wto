# rust-cli-close Specification

## Purpose

Defines Rust `wto` `close` behavior: selector/picker resolution, summary, fresh risk evaluation, D1/D1a authorization, D7 tmux identity/order, worktree and branch removal, partial-failure reporting, and stderr/exit behavior.

## ADDED Requirements

### Requirement: close entry points and selection
`close` and `worktree close` SHALL be equivalent. An explicit `main`, `#<n>`, or branch selector SHALL resolve one managed worktree before mutation; an unmatched non-empty selector SHALL fail with `No matching worktree for: <selector>`. Without a selector (including an explicitly empty selector argument), `close` SHALL require `fzf`, show the `close> ` picker, and fail with `No worktree selected.` on cancellation or empty selection.

#### Scenario: Explicit selector
- **WHEN** the user runs `wto close feature/x`
- **THEN** the exact managed branch `feature/x` is selected without invoking `fzf`

#### Scenario: Picker cancelled
- **WHEN** `fzf` exits non-zero for `wto close`
- **THEN** the command exits 1 with `No worktree selected.` and no mutation

#### Scenario: Empty selector uses picker flow
- **WHEN** `wto close -y ""` is invoked
- **THEN** it follows omitted-selector picker behavior instead of explicit-selector matching

### Requirement: close preconditions
`close` SHALL require `git`; `fzf` SHALL be required only for omitted-selector picker flow. A selected worktree path that does not exist SHALL fail with `Worktree path does not exist: <path>` before summary prompts or mutation.

#### Scenario: Missing path
- **WHEN** the selected worktree path is absent
- **THEN** the command exits 1 and no session, worktree, or branch is mutated

### Requirement: close summary
Before confirmation, `close` SHALL write to stderr an `About to close` summary with worktree, branch, PR, last commit, state, unpushed, tmux, and path fields. The tmux field SHALL be `none` when tmux is absent/fails/no match, and the worktree field SHALL be relative to the base directory. If a risk query cannot determine clean/pushed state, the summary SHALL report `unknown` with the corresponding reason instead of reporting `clean` or `none detected`.

#### Scenario: Dirty worktree summary
- **WHEN** a selected worktree has uncommitted changes and an associated session
- **THEN** stderr reports state `dirty` and the matching session name before the confirmation prompt

### Requirement: close -y safety under D1
`close -y` and leading `-y close` SHALL proceed on clean fully-pushed worktrees. On dirty, unpushed, or no-upstream worktrees, `-y` without `-f` SHALL fail before any prompt or mutation, name the risk, and require `-f`; the session, worktree, and branch SHALL remain unchanged.

#### Scenario: Dirty close -y refusal
- **WHEN** a dirty worktree is closed with `-y` and no `-f`
- **THEN** exit 1 with a `-f` requirement and no mutation

### Requirement: interactive close authorization under D1a
Without `-y` or `-f`, `close` SHALL prompt `Close this worktree?` with default no and abort with `Close aborted.` on negative/empty/EOF/other input. A risky worktree SHALL then prompt `Abandon this worktree anyway?` with default no; `y`/`yes` permits the forced removal path and all other answers abort without mutation.

#### Scenario: Interactive abandon rejected
- **WHEN** `Close this worktree?` is answered `y` and `Abandon this worktree anyway?` is answered `n`, empty, EOF, or other
- **THEN** exit 1 with `Close aborted.` and no mutation

### Requirement: close -f is the explicit force authorization
`-f`/`--force` (including before the command) SHALL imply the affirmative close policy and explicitly authorize risky removal. `git worktree remove` SHALL receive `--force` for any forced or interactively accepted-risk close; a normal clean close SHALL not receive `--force`.

#### Scenario: Forced close
- **WHEN** a dirty or unpushed worktree is closed with `-f`
- **THEN** its session/worktree/local branch are removed in D7 order and the removal argv includes `--force`

### Requirement: close risk is evaluated fresh
Risk SHALL be recomputed from current Git state after any prompt and immediately before mutation. A state change from clean to dirty/no-upstream/unpushed during confirmation SHALL be honored and never ignored because of summary-time state (R-SAF-03).

#### Scenario: Worktree becomes dirty during prompt
- **WHEN** the worktree becomes dirty after the summary and before `Close this worktree?` completes
- **THEN** the fresh decision treats the worktree as risky

### Requirement: close risk-query uncertainty is fail-closed
If close cannot query dirty/unpushed state (for example failed `status --porcelain`, failed `rev-list --count`, or malformed `rev-list` output), the result SHALL be treated as risky uncertainty: `-y` without `-f` SHALL refuse before mutation, interactive flows SHALL route through `Abandon this worktree anyway?`, and `-f` MAY proceed.

#### Scenario: Risk query is unknown under `-y`
- **WHEN** `close -y` cannot determine dirty or unpushed status from Git queries
- **THEN** it refuses before tmux kill/worktree remove/branch delete and requires `-f`

### Requirement: close runs a final pre-mutation gate
Immediately before mutation, `close` SHALL re-list tmux sessions and collect every session whose canonical `session_path` matches the target worktree. It SHALL then run a fresh final risk evaluation. If authorization still holds, mutation begins with no further child process call between that final risk evaluation and the first kill/remove step.

#### Scenario: Session moves away before kill
- **WHEN** the summarized session no longer has the target worktree path at mutation time
- **THEN** it is not in the revalidated session set, and worktree removal proceeds

### Requirement: close removes in D7 step order
After the final pre-mutation gate, `close` SHALL best-effort kill every revalidated matching session, then remove the worktree, then delete the local branch when one exists and the worktree was not detached. No kill SHALL use a summary-time cached session name without revalidation. A nonzero `tmux kill-session` SHALL be ignored and SHALL NOT prevent worktree removal.

#### Scenario: Multiple sessions match one worktree path
- **WHEN** more than one tmux session resolves to the same canonical worktree path
- **THEN** close attempts to kill each matching session before worktree removal

### Requirement: close partial failures are preserved
A failure at worktree removal or branch deletion SHALL stop remaining steps and SHALL report child diagnostics plus `Failed to <action> (exit N).`. Completed steps SHALL NOT be rolled back (D6).

#### Scenario: Kill fails but removal proceeds
- **WHEN** the revalidated `tmux kill-session` step exits nonzero
- **THEN** close continues to worktree removal instead of failing at the kill step

#### Scenario: Branch deletion fails after removal
- **WHEN** worktree removal succeeds and local branch deletion fails
- **THEN** the worktree remains removed, the branch remains, exit is 1, and the failed branch-delete step is reported
