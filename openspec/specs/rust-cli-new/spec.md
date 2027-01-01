# rust-cli-new Specification

## Purpose

Defines Rust `wto` `new` behavior once implemented: grammar/flag handling, branch/source validation, default-source resolution, git delegation order, D6 partial-failure semantics, D2/D2a session behavior, D11 optional-tmux dependency timing, and stream/exit contracts.

## Requirements

### Requirement: new entry points and command equivalence
`new` and `worktree new` SHALL be equivalent entry points (R-GRM-01) and run the same behavior.

#### Scenario: Namespaced command
- **WHEN** the user runs `wto worktree new feature/x --no-tmux`
- **THEN** behavior equals `wto new feature/x --no-tmux`

### Requirement: new option grammar and flag positions
`new` SHALL accept `-y`/`--yes`, `-f`/`--force`, `--tmux`, `--no-tmux`, `--from <branch>`, and `--from=<branch>` in shell-compatible positions (R-GRM-02, R-GRM-04), including `--` termination.

#### Scenario: --from assignment form
- **WHEN** the user runs `wto new feature/x --from=main`
- **THEN** `main` is used as the source branch candidate

### Requirement: new rejects missing or invalid --from argument
`new` SHALL fail `--from requires a branch name.` when `--from` has no value or an empty value, and SHALL reject unknown trailing options as `Unknown new option: <opt>` (R-GRM-04).

#### Scenario: Missing value
- **WHEN** the user runs `wto new feature/x --from`
- **THEN** the command exits 1 with `--from requires a branch name.`

### Requirement: omitted branch prompts on stderr
When branch argument is omitted, `new` SHALL prompt for `New branch` on stderr and read one stdin line through the shared prompt semantics (R-GRM-04, R-TTY-04).

#### Scenario: Prompted branch
- **WHEN** the user runs `wto new --no-tmux` with no branch argument
- **THEN** branch text is read from stdin and used as the target branch

### Requirement: pre-mutation branch and path safety checks
Before fetch/worktree/push, `new` SHALL reject: empty branch (`Branch name is required.`), invalid branch name, existing target path, existing local branch, and existing remote branch (R-SAF-05).

#### Scenario: Existing remote branch
- **WHEN** the user runs `wto new feature/x` and `origin` already has `feature/x`
- **THEN** exit 1 with `Remote branch already exists: feature/x`, with no mutation

### Requirement: source-branch validation and default-source fallback
If `--from` is provided, `new` SHALL validate the source branch format and verify remote existence; not-found and verify-failed errors keep shell wording. If omitted, `new` SHALL resolve source branch via the R-LAY-05 default-branch chain reused from shared main-worktree logic.

#### Scenario: Source branch not found
- **WHEN** the user runs `wto new feature/x --from no-such`
- **THEN** exit 1 with `Source branch not found on origin: no-such`

### Requirement: new git mutation order
`new` SHALL delegate through argv-only invocations in this order (R-DEL-01, R-DEL-02): fetch source branch refspec from origin, create new branch worktree from `origin/<source>`, then push `-u origin <branch>`.

#### Scenario: Successful sequence
- **WHEN** `wto new feature/x --from main --no-tmux` succeeds
- **THEN** fetch, worktree-add, and push occur in that order

### Requirement: new partial-failure reporting preserves created artifacts
If push fails after successful fetch/worktree creation, `new` SHALL exit 1 with failed-step reporting and SHALL not roll back created local branch/worktree (R-SAF-06, D6). If a requested session step later fails because `tmux` is missing, `new` SHALL also keep already-created branch/worktree (D11 + D6).

#### Scenario: Rejected push
- **WHEN** `git push -u origin feature/x` is rejected
- **THEN** exit 1 and created local branch/worktree remain present

#### Scenario: Missing tmux after git mutation
- **WHEN** `wto new -y feature/x --tmux` has already completed fetch/worktree/push and `tmux` is absent
- **THEN** exit 1 with the standard missing-tmux dependency message and keep created local branch/worktree

### Requirement: D2 behavior for -y without explicit session flag
`new -y` (including leading `-y` before subcommand) SHALL not create a session when no explicit session flag is provided (R-DEL-07, D2).

#### Scenario: -y without flag
- **WHEN** the user runs `wto -y new feature/x`
- **THEN** no tmux session-creating/attach/switch command is invoked

### Requirement: explicit --tmux and --no-tmux behavior
For `new`, explicit `--tmux` SHALL create/reuse a detached session with no attach/switch; explicit `--no-tmux` SHALL perform no session action (R-DEL-07, D2a).

#### Scenario: Detached explicit session
- **WHEN** the user runs `wto new -y feature/x --tmux`
- **THEN** a detached session is created/reused and no attach/switch runs

### Requirement: no-flag interactive session prompt behavior
Without `-y` and without session flags, `new` SHALL prompt `Create tmux session for this worktree?` with default no; `y/yes` creates then attach/switches; empty/EOF/n/no/other decline session creation (R-DEL-07, R-TTY-04).

#### Scenario: Prompt default no
- **WHEN** the user runs `wto new feature/x` and answers empty input
- **THEN** no session is created

### Requirement: new dependency handling for git and optional tmux
`new` SHALL require `git` and fail before mutation with the standard missing-dependency message when absent. Session actions that require tmux SHALL fail with the standard missing-tmux dependency message at the session step when tmux is absent (R-STR-04, D11).

#### Scenario: Missing git
- **WHEN** `git` is not on `PATH` and user runs `wto new feature/x --no-tmux`
- **THEN** exit 1 with `Missing dependency: git. Run 'wto version' to check dependencies.`

### Requirement: new stream split and exit codes
`new` SHALL keep command-level stdout empty, send prompts/progress/results/errors to stderr, exit 0 on success, and exit 1 on every failure (R-STR-01, R-STR-02).

#### Scenario: stderr-only success
- **WHEN** `wto new -y feature/x --no-tmux` succeeds
- **THEN** stdout is empty, stderr includes `ok` result lines, and exit status is 0

### Requirement: explicit non-interactive new invocation needs no terminal
`new -y <branch>` with required arguments supplied SHALL complete without prompting for branch or session choice and without requiring an interactive terminal (R-TTY-05, with D2 behavior from R-DEL-07).

#### Scenario: stdin closed
- **WHEN** automation runs `wto new -y feature/x --no-tmux` with stdin closed
- **THEN** command completes without prompt reads

### Requirement: this slice leaves create and close deferred
This historical `new` capability requirement describes the scope of the `rust-cli-new` slice when it was applied: that slice did not implement `create` or `close`. It SHALL NOT require those commands to remain deferred after their own later capability slices implement them; current deferred status is owned by `rust-cli-dispatch`.

#### Scenario: unchanged deferred peers
- **WHEN** a later approved capability implements `create` or `close`
- **THEN** the `rust-cli-new` capability no longer claims that peer remains deferred, and `rust-cli-dispatch` owns its current state
