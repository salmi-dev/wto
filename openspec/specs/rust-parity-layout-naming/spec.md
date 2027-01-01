# rust-parity-layout-naming Specification

## Purpose

TBD - created by archiving change rust-parity-contract. Update Purpose after archive.

## Requirements

### Requirement: R-LAY-01 Base directory discovery
Commands other than `init`, `clone`, `version`, `agent`, and `--help` SHALL locate the managed base directory by walking up from the physical current directory to the first directory containing `.bare`, then, if none is found, by deriving it from `git rev-parse --git-common-dir` when that path ends in `/.bare` or contains `/.bare/`. Otherwise the command SHALL fail with exit 1 and `Run this inside a managed worktree or a directory containing .bare.`

Status: BASELINE.

Verification:
- T-LAY-01a · existing · "T-LAY-01a status reports the same baseDir from the base dir, a nested worktree subdirectory, and a symlinked path"
- T-LAY-01b · existing · "T-LAY-01b status outside any managed repository fails with the documented message and exit 1"
- T-LAY-01c · existing · "T-LAY-01c status finds the base dir via the git common-dir fallback from a worktree outside the base dir's own parent chain"

#### Scenario: Outside a managed repository
- **WHEN** the user runs `wto status` in an unrelated directory
- **THEN** the command fails with exit 1 and `Run this inside a managed worktree or a directory containing .bare.`

### Requirement: R-LAY-02 Directory layout and branch paths
A managed repository SHALL use `<repo>/.bare` for the bare repository, `<repo>/<repo>-main` for the main worktree, `<repo>/pr/<pr-head>` for PR worktrees, `<repo>/<ctx>/<name>` for branches with exactly two path parts (split at the first `/`), and `<repo>/br/<branch>` for branches with one part or three or more parts. `<repo>` is the base directory's basename.

Status: BASELINE.

Verification:
- T-LAY-02a · existing · "init creates a bare repo and an unborn main worktree in wto layout"
- T-LAY-02b · existing · "new without --from starts from the default branch and pushes it" (worktree at usual path)
- T-LAY-02c · existing · "T-LAY-02c branches map to paths: main, feat, feature/x, a/b/c, and a/b/c/d" (table of branches → paths: `main`, `feat`, `feature/x`, `a/b/c`, `a/b/c/d` mapped as above)
- T-LAY-02d · existing · "T-LAY-02d create <branch> places the worktree at the documented path" (`create <branch>` places the worktree at the documented path)

#### Scenario: Two-part branch
- **WHEN** the user runs `wto new feature/login` in a repository named `app`
- **THEN** the worktree path is `<base>/feature/login`

#### Scenario: Three-part branch
- **WHEN** the user runs `wto new a/b/c`
- **THEN** the worktree path is `<base>/br/a/b/c`

### Requirement: R-LAY-03 Path sanitization
For `br/` and `pr/` paths, a leading `./` SHALL be removed, repeated `/` collapsed, and leading and trailing `/` removed from the branch or PR head. Two-part branch paths SHALL NOT be sanitized.

Status: BASELINE.

Verification:
- T-LAY-03a · existing · "T-LAY-03a branches a//b//c, ./x, and a/b/c/ are invalid ref names: new and create fail and change nothing" (branches `a//b//c`, `./x`, and `a/b/c/` map to sanitized `br/…` paths (where git accepts the branch name); invalid ref names fail as in the shell)
- T-LAY-03b · existing · "T-LAY-03b PR head feat//x is stored under pr/feat/x, and ./x and a/b/c/ under pr/x and pr/a/b/c, with the sanitized path reported" (PR head `feat//x` is stored under `pr/feat/x`)

#### Scenario: Collapse slashes
- **WHEN** a PR head name is `feat//x`
- **THEN** the PR worktree path is `<base>/pr/feat/x`

### Requirement: R-LAY-04 PR worktree naming
`create #<n>` SHALL fetch `refs/pull/<n>/head` into the local branch `<repo>-PR<n>`, SHALL place the worktree at `pr/<headRefName>` where `headRefName` comes from `gh pr view <n> --json headRefName`, and SHALL use `PR<n>` as the head name when `gh` provides none. An existing target path SHALL fail with `Path already exists: <path>` before fetching.

Status: OWNER APPROVED (D10, approved as recommended: preserve the `refs/pull/<n>/head` fetch and `gh` gating).

Verification:
- T-LAY-04a · existing · "T-LAY-04a create #<n> fetches refs/pull/<n>/head into <repo>-PR<n> at pr/<head> using gh pr view" (stub `gh` and fixture origin with `refs/pull/<n>/head`: branch `<repo>-PR<n>` and path `pr/<head>`)
- T-LAY-04b · existing · "T-LAY-04b create #<n> with gh failing uses the head name PR<n>" (stub `gh` failing: path `pr/PR<n>`)
- T-LAY-04c · existing · "T-LAY-04c create #<n> with an existing path fails before any fetch" (pre-existing path fails before any fetch)

#### Scenario: Head name unavailable
- **WHEN** `gh pr view 7` returns no head name
- **THEN** the worktree is created at `<base>/pr/PR7` on branch `<repo>-PR7`

### Requirement: R-LAY-05 Main worktree and default-branch detection
`create main` (and the `clone` main-worktree step) SHALL create `<repo>/<repo>-main` on a local branch named like the default branch, from `origin/<default>` when no local branch exists. The default branch SHALL be determined by, in order: `refs/remotes/origin/HEAD`; `gh repo view --json defaultBranchRef`; `refs/remotes/origin/main`; `refs/remotes/origin/master`; otherwise failure with `Could not determine default branch.`

Status: BASELINE.

Verification:
- T-LAY-05a · existing · "new without --from starts from the default branch and pushes it"
- T-LAY-05b · existing · "T-LAY-05b the default branch comes from origin/HEAD, then gh, then origin/main, then origin/master, else the command fails" (each fallback step with stubs (origin/HEAD absent, `gh` stub, only `origin/master`, none))
- T-LAY-05c · existing · "T-LAY-05c create main on a fixture origin creates <repo>-main on the default branch from origin" (`create main` on a fixture origin)

#### Scenario: No default branch
- **WHEN** `origin/HEAD`, `gh`, `origin/main`, and `origin/master` all fail
- **THEN** the command fails with exit 1 and `Could not determine default branch.`

### Requirement: R-LAY-06 init and clone layout effects
`init [dir]` SHALL create a bare repository at `<dir>/.bare` with initial branch `main`, set `remote.origin.fetch` to `+refs/heads/*:refs/remotes/origin/*`, and add an orphan `main` worktree; it SHALL refuse to replace an existing `.bare` or main worktree path. `clone` SHALL bare-clone into `<dir>/.bare`, set the same fetch refspec, run `fetch origin --prune`, delete all local heads in the bare repository, and run `remote set-head origin -a` ignoring failure.

Status: BASELINE (`clone` head deletion is characterized in #10; changes need the decisions register).

Verification:
- T-LAY-06a · existing · "init creates a bare repo and an unborn main worktree in wto layout"
- T-LAY-06b · existing · "init defaults to the current directory and refuses to replace an existing managed repo"
- T-LAY-06c · existing · "T-LAY-06c after clone refs/heads is empty, the fetch refspec is set, and origin/HEAD is set" (after `clone`, `refs/heads/*` is empty, fetch refspec is set, `origin/HEAD` is set where available)

#### Scenario: Refuse to replace
- **WHEN** `wto init` runs where `.bare` already exists
- **THEN** it fails with exit 1 and `Bare repository already exists`

### Requirement: R-LAY-07 Session naming baseline (tmux)
The shell oracle names tmux sessions `<num>| <repo> | <label>` where `<num>` is 100+ for the main worktree and 200+ otherwise (one above the highest existing number in its class, or 100/200 when none) and `<label>` is `Main`, `PR#<n>`, the branch name, or the path basename. This baseline SHALL be recorded and characterized against the shell, and the Rust CLI SHALL use the same naming and numbering for the `tmux` sessions it creates in Phase 1.

Status: BASELINE (tmux is retained in Phase 1).

Verification:
- T-LAY-07a · existing · "T-LAY-07a tmux session names and numbering: Main from 100, PR, branch, and detached from 200, each one above the highest in its class" (shell oracle with a `tmux` stub: session names for main, PR, branch, and detached worktrees; numbering increments)
- T-LAY-07b · existing · "T-LAY-07b tmux session names and numbering match the shell baseline on the Rust candidate" (Rust candidate with the same `tmux` stub fixture: main/PR/branch/detached naming plus classed numbering parity)

#### Scenario: Shell baseline
- **WHEN** the shell oracle starts a session for `feature/x` in `app` with existing sessions numbered 200 and 201
- **THEN** the session is named `202| app | feature/x`
