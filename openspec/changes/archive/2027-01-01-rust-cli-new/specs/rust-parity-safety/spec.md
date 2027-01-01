# Spec Delta

## MODIFIED Requirements

### Requirement: R-SAF-06 Partial failure reporting
`new` push failure after branch/worktree creation SHALL keep local artifacts and report the failed step. An interrupted or failed `clone` SHALL keep partial state and report the failed step. For `new`/`create`, if a requested session step fails because `tmux` is missing after successful git mutation, report missing dependency at that step and keep created git artifacts (D11 + D6).

Status: OWNER APPROVED (D6, approved as recommended: preserve current behavior with no silent atomicity; report completed steps and how to recover), with OWNER CLARIFICATION (D11 for optional tmux failure timing in `new`/`create`).

Verification:
- T-SAF-06a · existing · rejected `new` push leaves local branch/worktree and exits 1
- T-SAF-06b · existing · failed `clone` fetch after bare clone keeps partial `.bare` state
- T-SAF-06c · existing · clone partial-state and failed-step reporting parity evidence
- T-STR-04c · planned #14 · `new -y <branch> --tmux` with tmux absent after git mutation reports missing dependency and keeps created artifacts (create extension planned later)

#### Scenario: Rejected push
- **WHEN** `git push -u origin feat/x` is rejected
- **THEN** exit status is 1, `Failed to push new branch 'feat/x' to origin` is on stderr, and the local branch and worktree still exist