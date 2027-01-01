# rust-cli-create Specification

## Purpose

Defines Rust `wto` `create` behavior once implemented: grammar/target parsing, `git`/`gh`/`fzf` delegation, target mutation paths (`main`, branch, PR, picker), D2/D2a session behavior, D11 optional-tmux dependency timing, and stream/exit contracts.

## Requirements

### Requirement: create entry points and command equivalence
`create` and `worktree create` SHALL be equivalent entry points (R-GRM-01) and run the same behavior.

#### Scenario: Namespaced create
- **WHEN** the user runs `wto worktree create feature/x --no-tmux`
- **THEN** behavior equals `wto create feature/x --no-tmux`

### Requirement: create option grammar and target forms
`create` SHALL accept shell-compatible leading options `-y`/`--yes`, `-f`/`--force`, `--tmux`, `--no-tmux`, and `--`, and SHALL accept target forms `main`, `<branch>`, `#<n>`, or omitted target for picker flow (R-GRM-02, R-GRM-05).

#### Scenario: explicit branch target with detached session flag
- **WHEN** the user runs `wto create feature/x --tmux`
- **THEN** `feature/x` is treated as the create target and detached-session mode is selected

### Requirement: create selector and trailing-option behavior
`create` SHALL fail `Invalid PR selector: <target>` for `#` selectors that are empty or non-numeric. After an explicit target, an unsupported first post-target option SHALL fail `Unknown create option: <opt>`; once that position contains a recognized session flag, any later tokens SHALL be ignored, matching the shell oracle (R-GRM-05).

#### Scenario: invalid PR selector
- **WHEN** the user runs `wto create '#abc'`
- **THEN** exit 1 with `Invalid PR selector: #abc` and no mutation

#### Scenario: trailing tokens after a recognized session flag
- **WHEN** the user runs `wto create feature/x --tmux --bogus`
- **THEN** the branch is created, detached-session behavior is used, and `--bogus` is ignored

### Requirement: create requires git and gh for all target paths
`create` SHALL require both `git` and `gh` before target handling, including explicit targets (`main`, branch, and `#<n>`), matching shell behavior and R-DEL-03/R-STR-04.

#### Scenario: missing gh with explicit target
- **WHEN** `gh` is absent and the user runs `wto create main`
- **THEN** exit 1 with `Missing dependency: gh. Run 'wto version' to check dependencies.` and no mutation

### Requirement: omitted-target picker flow
When target is omitted, `create` SHALL run `git fetch origin --prune` before opening the picker, ignore that fetch failure, and build picker rows from remote branches plus open PR rows from `gh pr list --state open --limit 100` (R-DEL-03, R-DEL-04, D10).

#### Scenario: fetch failure does not block picker
- **WHEN** pre-picker `git fetch origin --prune` fails
- **THEN** picker flow still runs against remaining known refs/PR rows

### Requirement: picker cancellation handling
In omitted-target flow, `create` SHALL require `fzf`; a cancelled or non-zero picker SHALL fail with `No target selected.` and exit 1 without mutation (R-DEL-05, R-STR-02, R-STR-04).

#### Scenario: cancelled picker
- **WHEN** `fzf` exits non-zero while selecting a create target
- **THEN** exit 1 with `No target selected.` and no worktree/branch changes

### Requirement: create main reuses default-branch main-worktree helper
For target `main`, `create` SHALL reuse shared main-worktree creation behavior (`origin/HEAD` → `gh repo view` → `origin/main` → `origin/master` fallback order, existing-path refusal before fetch, and shell-equivalent step wording) from `mutate::main_worktree` (R-LAY-05, R-SAF-05).

#### Scenario: create main
- **WHEN** the user runs `wto create main`
- **THEN** the main worktree path is created using the shared default-branch detection chain

### Requirement: create branch target mutation path
For explicit branch target, `create` SHALL derive the target path by layout rules, refuse existing path before fetch, fetch `+refs/heads/<branch>:refs/remotes/origin/<branch>`, and then `worktree add` existing local branch or create from `origin/<branch>` (R-LAY-02, R-DEL-02, R-SAF-05).

#### Scenario: existing branch path
- **WHEN** target branch path already exists
- **THEN** exit 1 with `Path already exists: <path>` before any fetch

### Requirement: create PR target naming and path rules
For target `#<n>`, `create` SHALL resolve local branch `<repo>-PR<n>`, resolve PR head name via `gh pr view <n> --json headRefName` with fallback `PR<n>`, sanitize it for `pr/<head>`, refuse existing path before fetch, fetch `+refs/pull/<n>/head:refs/heads/<repo>-PR<n>`, and add the worktree on that local branch (R-LAY-03, R-LAY-04, R-DEL-02).

#### Scenario: gh head unavailable
- **WHEN** `gh pr view` returns no head name for `#7`
- **THEN** path `pr/PR7` is used and branch `<repo>-PR7` is fetched/used

### Requirement: successful create reports created path
After successful target mutation, `create` SHALL report success with the created worktree path on stderr using shell-equivalent wording and ordering (R-STR-01).

#### Scenario: success line
- **WHEN** `wto create feature/x --no-tmux` succeeds
- **THEN** stderr contains `ok worktree created at <path>` and stdout remains empty

### Requirement: D2 behavior for -y without explicit session flag
`create -y` (including leading `-y` before subcommand) SHALL not create a session when no explicit session flag is provided (R-DEL-07, D2).

#### Scenario: -y without session flag
- **WHEN** the user runs `wto -y create feature/x`
- **THEN** no tmux session create/attach/switch command is invoked

### Requirement: explicit --tmux and --no-tmux behavior for create
For `create`, explicit `--tmux` SHALL create/reuse a detached session with no attach/switch; explicit `--no-tmux` SHALL perform no session action (R-DEL-07, D2a).

#### Scenario: detached explicit session
- **WHEN** the user runs `wto create -y feature/x --tmux`
- **THEN** detached session creation/reuse runs and no attach/switch runs

### Requirement: no-flag interactive session prompt behavior
Without `-y` and without session flags, `create` SHALL prompt `Create tmux session for this worktree?` with default no; `y/yes` creates then attach/switches; empty/EOF/n/no/other decline session creation (R-DEL-07, R-TTY-04).

#### Scenario: prompt default no
- **WHEN** the user runs `wto create feature/x` and answers empty input
- **THEN** no session is created

### Requirement: optional tmux dependency timing and artifact retention
Session actions that require tmux SHALL check dependency at session point-of-use. If tmux is missing after successful git mutation, `create` SHALL fail with the standard missing dependency message and keep created git artifacts (R-STR-04, R-SAF-06, D11/D6).

#### Scenario: missing tmux after create mutation
- **WHEN** `wto create -y feature/x --tmux` has already created the worktree and `tmux` is absent
- **THEN** exit 1 with missing-tmux dependency text and keep created branch/worktree artifacts

### Requirement: create stream split and exit codes
`create` SHALL keep command-level stdout empty, send prompts/progress/results/errors to stderr, exit 0 on success, and exit 1 on every failure (R-STR-01, R-STR-02).

#### Scenario: stderr-only success
- **WHEN** `wto create -y feature/x --no-tmux` succeeds
- **THEN** stdout is empty, stderr has progress/result lines, and exit status is 0

### Requirement: explicit non-interactive create invocation needs no terminal
`create -y <target>` with required arguments supplied SHALL complete without picker/prompt reads and without requiring an interactive terminal (R-TTY-05, with D2 behavior from R-DEL-07).

#### Scenario: stdin closed
- **WHEN** automation runs `wto create -y feature/x --no-tmux` with stdin closed
- **THEN** the command completes without prompt reads

### Requirement: this slice leaves close deferred
This historical `create` capability requirement describes the scope of the `rust-cli-create` slice when it was applied: that slice did not implement `close`. It SHALL NOT require `close` to remain deferred after the later close capability implements it; current deferred status is owned by `rust-cli-dispatch`.

#### Scenario: unchanged deferred close
- **WHEN** the approved close capability implements `close` and `worktree close`
- **THEN** the `rust-cli-create` capability no longer claims that close remains deferred, and `rust-cli-dispatch` owns its current state
