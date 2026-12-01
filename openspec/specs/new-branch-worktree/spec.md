# new-branch-worktree Specification

## Purpose

Defines how `wto new` creates a new branch, its worktree, and its pushed upstream, including how the starting branch is chosen.

## Requirements

### Requirement: Default starting branch
When `--from` is not given, `wto new <branch>` SHALL create the new branch from the repository's detected default branch on `origin`.

#### Scenario: Omitted --from uses the default branch
- **GIVEN** a managed repository whose default branch is `main` and which also has an `origin` branch `next`
- **WHEN** the user runs `wto new feat/x`
- **THEN** the new local branch `feat/x` starts at the commit of `origin/main`
- **AND** the worktree is created at the usual path for `feat/x`

### Requirement: Explicit starting branch
`wto new <branch> --from <origin-branch>` SHALL fetch `<origin-branch>` from `origin` and create the new branch and worktree from it instead of the default branch.

#### Scenario: --from selects another origin branch
- **GIVEN** a managed repository whose default branch is `main` and which has an `origin` branch `next` with different commits
- **WHEN** the user runs `wto new feat/x --from next`
- **THEN** the new local branch `feat/x` starts at the commit of `origin/next`
- **AND** the worktree is created at the usual path for `feat/x`

#### Scenario: Option accepted before or after the branch name
- **WHEN** the user runs `wto new --from next feat/x` or `wto new feat/x --from=next`
- **THEN** the result is the same as `wto new feat/x --from next`

#### Scenario: Combined with tmux options
- **WHEN** the user runs `wto new feat/x --from next --no-tmux`
- **THEN** the branch starts from `origin/next` and no tmux session is created

### Requirement: Invalid starting branch is rejected early
`wto new` SHALL reject an unusable `--from` value with an error naming the value, before fetching, creating a worktree, or pushing anything.

#### Scenario: Source branch missing on origin
- **WHEN** the user runs `wto new feat/x --from does-not-exist` and `origin` has no such branch
- **THEN** the command fails with an error that names `does-not-exist` and states it was not found on origin
- **AND** no local branch, worktree, or remote branch is created

#### Scenario: Origin cannot be queried
- **WHEN** the user runs `wto new feat/x --from next` and `origin` cannot be queried (for example, it is unreachable or access is denied)
- **THEN** the command fails with an error stating the source branch could not be verified on origin, not that it was not found
- **AND** no local branch, worktree, or remote branch is created

#### Scenario: Missing or invalid --from value
- **WHEN** the user runs `wto new feat/x --from` with no value, or with a value that is not a valid branch name
- **THEN** the command fails with an error that names the problem and creates nothing

### Requirement: Push and upstream behavior preserved
`wto new` SHALL push the new branch to `origin` with upstream tracking regardless of which starting branch was used.

#### Scenario: New branch pushed after --from
- **WHEN** `wto new feat/x --from next` succeeds
- **THEN** `origin` has a branch `feat/x` at the commit of `origin/next`
- **AND** the local branch `feat/x` tracks `origin/feat/x`

### Requirement: Starting branch is documented
The `--help` output, the `wto agent` guide, and `README.md` SHALL document `--from <branch>` for `new` and state that the default branch is used when it is omitted.

#### Scenario: Help shows the option
- **WHEN** the user runs `wto --help`
- **THEN** the usage list shows `new [-y] <branch> [--from <branch>]`
