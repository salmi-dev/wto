# rust-parity-safety Specification

## Purpose

TBD - created by archiving change rust-parity-contract. Update Purpose after archive.

## Requirements

### Requirement: R-SAF-01 close -y never abandons risky work (D1)
`close` SHALL treat a worktree as risky when it has uncommitted changes (non-empty `git status --porcelain`), has unpushed commits (`<upstream>..HEAD` non-empty), or has no upstream configured (unpushed commits cannot be ruled out). When a worktree is risky and `-f`/`--force` is not given, `close -y` (and `-y` before the subcommand) SHALL fail with a non-zero exit and an error naming the risk and the `-f` requirement, and SHALL NOT mutate anything: no session is stopped, no worktree is removed, and no branch is deleted. With `-f`, `close` SHALL proceed, passing force to worktree removal. On a clean, fully pushed worktree, `close -y` SHALL proceed. `-y` does not authorize abandoning risky work; the interactive explicit confirmation without `-y` or `-f` is retained as stated in R-SAF-02 (D1a), and `-f` remains the explicit force.

Status: OWNER APPROVED (D1, about `-y` only; the separate OWNER CLARIFICATION D1a retains the interactive confirmation, R-SAF-02). This is an intentional divergence from the shell oracle, which approves "Abandon this worktree anyway?" under `-y` (DIV-D1).

Verification:
- T-SAF-01a · existing · "T-SAF-01a D1 shell baseline: close -y, -y close, and close -f abandon dirty, unpushed, and no-upstream worktrees and delete the branch" (shell oracle characterization: `close -y` on dirty and unpushed fixtures removes the worktree (documents the divergence baseline))
- T-SAF-01b · planned #14 · Rust: `close -y` on a dirty worktree exits non-zero; worktree, branch, and session are untouched
- T-SAF-01c · planned #14 · Rust: `close -y` on unpushed commits exits non-zero; nothing is mutated
- T-SAF-01d · planned #14 · Rust: `close -y` on a branch with no upstream exits non-zero; nothing is mutated
- T-SAF-01e · planned #14 · Rust: `close -f` and `-y -f` on dirty and unpushed fixtures remove the worktree and delete the local branch
- T-SAF-01f · planned #14 · Rust: `close -y` on a clean pushed worktree succeeds
- T-SAF-01g · planned #14 · Rust: `-y close <selector>` (flag before subcommand) behaves identically to `close -y <selector>`

#### Scenario: Dirty worktree with -y only
- **GIVEN** a worktree with uncommitted changes
- **WHEN** the user runs `wto close -y feature/x`
- **THEN** the command exits non-zero with an error that `-f` is required
- **AND** the worktree directory, its branch, and any session are unchanged

#### Scenario: Forced abandon
- **GIVEN** the same worktree
- **WHEN** the user runs `wto close -f feature/x`
- **THEN** the worktree is removed and the local branch `feature/x` is deleted

### Requirement: R-SAF-02 Close summary and interactive confirmations
Before asking for confirmation, `close` SHALL print on stderr an `About to close` summary with the fields worktree (relative), branch, PR, last commit date, state (clean/dirty), unpushed status (`none detected` or the reason), session, and path. Without `-y`, `close` SHALL prompt `Close this worktree?` (default no), and a negative answer SHALL fail with `Close aborted.` and exit 1 without mutation. The shell oracle additionally prompts `Abandon this worktree anyway?` (default no) for risky worktrees without `-y` or `-f`, and a negative answer there also fails with `Close aborted.` and exit 1; that shell behavior is the characterization baseline (T-SAF-02a, T-SAF-02b). The Rust implementation SHALL retain that interactive risky-work confirmation unchanged (D1a, resolving OQ-SAF-1): without `-y` or `-f`, a risky close (as defined in R-SAF-01) prompts `Abandon this worktree anyway?` with default no after the `Close this worktree?` confirmation; `y`/`yes` allows the operation to proceed, and `n`/`no`, an empty answer, end of input, or any other answer aborts with `Close aborted.` and exit 1 without mutation. `-y` alone does not authorize abandoning risky work and still fails safely without mutation (R-SAF-01; D1), and `-f` is explicit force. D1 governs only the `-y` risky-close behavior (R-SAF-01); D1a governs the interactive prompt (T-SAF-02d).

Status: BASELINE for the summary, the `Close this worktree?` prompt, and the shell characterization; OWNER CLARIFICATION (D1a: the interactive risky-work confirmation is retained unchanged in Rust; approved in conversation, not recorded on #8; resolves OQ-SAF-1).

Verification:
- T-SAF-02a · existing · "T-SAF-02a close prints the About to close summary fields on stderr for clean, dirty, unpushed, no-upstream, PR, and session worktrees" (shell oracle: summary fields on stderr for clean, dirty, and unpushed fixtures)
- T-SAF-02b · existing · "T-SAF-02b a piped n at either close prompt aborts with Close aborted. and exit 1, removing nothing" (shell oracle: piped `n` at either prompt aborts with `Close aborted.` and exit 1, nothing removed)
- T-SAF-02c · planned #14 · Rust: summary fields and the `Close this worktree?` prompt match the shell transcript, and a negative answer aborts with no mutation
- T-SAF-02d · planned #14 · Rust under a pseudo-terminal on dirty, unpushed, and no-upstream fixtures, no `-y` and no `-f`: after `Close this worktree?` is answered `y`, the prompt `Abandon this worktree anyway?` is shown with default no; `y` and `yes` proceed with the close, while `n`, `no`, an empty answer, and end of input abort with `Close aborted.`, exit 1, and no mutation; with `-y` alone the close fails safely without a prompt or mutation (T-SAF-01b–01d), and with `-f` it proceeds as forced (T-SAF-01e)

#### Scenario: Abort at confirmation
- **WHEN** the user answers `n` at `Close this worktree?`
- **THEN** the command exits 1 with `Close aborted.` and nothing is removed

#### Scenario: Risky close confirmed interactively
- **GIVEN** a worktree with uncommitted changes and neither `-y` nor `-f`
- **WHEN** the user answers `y` at `Close this worktree?` and `y` at `Abandon this worktree anyway?`
- **THEN** the close proceeds

#### Scenario: Risky close declined interactively
- **GIVEN** the same worktree
- **WHEN** the user answers `y` at `Close this worktree?` and `n`, an empty answer, or end of input at `Abandon this worktree anyway?`
- **THEN** the command exits 1 with `Close aborted.` and nothing is removed

### Requirement: R-SAF-03 Risk is evaluated fresh
Close-risk evaluation (dirty, unpushed, no upstream, session lookup) SHALL be computed from current repository state at the moment of the decision to remove, SHALL NOT use cached results, and SHALL be re-evaluated after any prompt before removal.

Status: BASELINE (PLAN §10 destructive pre-flight rule).

Verification:
- T-SAF-03a · planned #14 · a change made to the worktree between the summary and the confirmation (using a hook or controlled stdin timing) is respected by the removal decision

#### Scenario: State changes during prompt
- **WHEN** a file is modified after the summary but before the answer
- **THEN** the removal decision treats the worktree as dirty

### Requirement: R-SAF-04 Close step order and branch deletion
After confirmation, `close` SHALL remove the worktree with `git worktree remove` (with force only for `-f` or accepted risk), then delete the local branch with `git branch -D` when a local branch exists and the worktree was not detached. A failed step SHALL be reported as `Failed to <action> (exit N).`. The `tmux` session kill SHALL keep the shell order (before removal) and SHALL revalidate the session identity before killing (D7).

Status: OWNER APPROVED (D7, approved as recommended: preserve the shell order — tmux session killed before removal — and revalidate session identity before killing; the integrations advisor's preference for killing after removal was not adopted).

Verification:
- T-SAF-04a · existing · "T-SAF-04a close removes the worktree and then runs branch -D, and a detached worktree deletes no branch" (shell oracle: removal then `branch -D`, detached worktree keeps no branch deletion)
- T-SAF-04b · existing · "T-SAF-04b close kills the tmux session of the worktree before the worktree is removed" (shell oracle: tmux stub records the kill-session call before worktree removal)
- T-SAF-04c · planned #14 · Rust tmux-kill ordering (before removal) and identity revalidation before the kill (D7)

#### Scenario: Branch deletion
- **WHEN** `wto close -f feature/x` succeeds
- **THEN** `refs/heads/feature/x` no longer exists in the bare repository

### Requirement: R-SAF-05 Validation before mutation
`new` SHALL reject an invalid branch name (`Invalid branch name: <b>`), an existing target path (`Path already exists: <path>`), an existing local branch (`Local branch already exists: <b>`), an existing remote branch (`Remote branch already exists: <b>`), and an invalid or unreachable `--from` source, all before fetching, creating a worktree, or pushing. `create` and `clone` SHALL reject an existing target path before fetching or cloning.

Status: BASELINE.

Verification:
- T-SAF-05a · existing · "new --from with a missing origin branch fails without creating anything"
- T-SAF-05b · existing · "new --from does not match a nested origin branch ending in the same name"
- T-SAF-05c · existing · "new --from reports an unreachable origin as a verification failure, not a missing branch"
- T-SAF-05d · existing · "new --from rejects a missing, empty, or invalid value without creating anything"
- T-SAF-05e · existing · "T-SAF-05e new refuses an invalid name, an existing path, an existing local branch, and an existing remote branch without mutation" (existing local branch, existing remote branch, existing path, invalid branch name each fail with exit 1 and no mutation)

#### Scenario: Existing remote branch
- **WHEN** `origin` already has `feat/x` and the user runs `wto new feat/x`
- **THEN** the command fails with `Remote branch already exists: feat/x` and creates nothing

### Requirement: R-SAF-06 Partial failure reporting
`new` SHALL push with `git push -u origin <branch>` after creating the branch and worktree; if the push fails, the local branch and worktree SHALL remain (no rollback), and the command SHALL exit 1 reporting the failed step (`Failed to push new branch '<b>' to origin (exit N).`). An interrupted or failed `clone` SHALL leave the partially created directory and report the failed step. The Rust CLI SHALL NOT add silent rollback, and SHALL report which steps completed and how to recover (D6).

Status: OWNER APPROVED (D6, approved as recommended: preserve current behavior with no silent atomicity; report completed steps and how to recover).

Verification:
- T-SAF-06a · existing · "T-SAF-06a a rejected push leaves the new local branch and worktree and exits 1" (shell oracle: push rejected (e.g. `pre-receive` hook) leaves local branch and worktree, exits 1)
- T-SAF-06b · existing · "T-SAF-06b a clone whose fetch fails after the bare clone leaves <dir>/.bare" (shell oracle: clone failing after the bare clone (fetch fails) leaves `<dir>/.bare`)
- T-SAF-06c · existing · "T-SAF-06b a clone whose fetch fails after the bare clone leaves <dir>/.bare" (shared with T-SAF-06b: that same test's exact on-disk `.bare`/refspec/no-main-worktree state and failed-step message already demonstrate, on the Rust candidate, both halves of this requirement — "same final filesystem and refs as the shell oracle, and stderr reports the completed steps")

#### Scenario: Rejected push
- **WHEN** `git push -u origin feat/x` is rejected
- **THEN** exit status is 1, `Failed to push new branch 'feat/x' to origin` is on stderr, and the local branch and worktree still exist

### Requirement: R-SAF-07 No hidden mutation in read-only commands
`status`, `version`, `agent`, and `--help` SHALL NOT create, modify, or delete worktrees, branches, remotes, sessions, or tracked files in the repository. Temporary files they use SHALL be removed.

Status: BASELINE.

Verification:
- T-SAF-07a · existing · "T-SAF-07a status, version, agent, and --help leave a fixture's worktree tree and refs unchanged"
- T-SAF-07b · existing · "T-SAF-07b a recording tmux stub sees only list-sessions during status, never a session-creating or killing call"

#### Scenario: Status is read-only
- **WHEN** the user runs `wto status`
- **THEN** the repository's worktrees and refs are identical before and after
