# rust-parity-terminal-io Specification

## Purpose

TBD - created by archiving change rust-parity-contract. Update Purpose after archive.

## Requirements

### Requirement: R-TTY-01 Status format default follows stdout
When `--format` is not given, `status` SHALL print the table if stdout is a terminal and JSON if stdout is not a terminal.

Status: BASELINE.

Verification:
- T-TTY-01a · existing · "status is the default command and prints json when stdout is not a terminal"
- T-TTY-01b · existing · "T-TTY-01b under a pseudo-terminal, bare status and bare wto print the banner and box-drawing table"
- T-TTY-01c · existing · "T-TTY-01c explicit --format overrides the terminal/pipe default in both directions"

#### Scenario: Piped status
- **WHEN** stdout is a pipe and the user runs `wto`
- **THEN** stdout is the JSON document described by `rust-parity-status-output`

### Requirement: R-TTY-02 Version output follows stdout
`version`, `-v`, and `--version` SHALL print only the bare semver plus newline when stdout is not a terminal, and, when stdout is a terminal, SHALL print the banner, `wto v<VERSION>`, and a dependency list (git, gh, fzf required; tmux optional).

Status: BASELINE.

Verification:
- T-TTY-02a · existing · "version prints only semver when stdout is not a terminal"
- T-TTY-02b · existing · "--version prints only semver when stdout is not a terminal"
- T-TTY-02c · existing · "T-TTY-02c under a pseudo-terminal, version prints the banner and dependency lines for git, gh, and fzf, with tmux optional"

#### Scenario: Piped version
- **WHEN** stdout is not a terminal and the user runs `wto version`
- **THEN** stdout equals the semver followed by a newline and nothing else

### Requirement: R-TTY-03 Color control
Color SHALL be controlled by `WTO_COLOR`: `always` enables ANSI color, `never` disables it, and any other value (including unset) SHALL enable it unless `NO_COLOR` is set non-empty or `TERM` is `dumb` (an unset `TERM` counts as `dumb`). In this mode the check SHALL NOT consult whether the output is a terminal.

Status: OWNER APPROVED (D4, approved as recommended: keep shell behavior in Phase 1, i.e. `auto` is not TTY-aware; the compatibility advisor's TTY-aware preference was not adopted).

Verification:
- T-TTY-03a · existing · "T-TTY-03a WTO_COLOR=always emits ANSI escapes on piped output"
- T-TTY-03b · existing · "T-TTY-03b WTO_COLOR=never, NO_COLOR, and TERM=dumb emit no ANSI escapes"
- T-TTY-03c · existing · "T-TTY-03c default auto color with TERM=xterm emits ANSI escapes on piped stderr"
- T-TTY-03d · existing · "status table distinguishes the remote prefix and divergent local branch with color"

#### Scenario: Disable color
- **WHEN** the user runs `NO_COLOR=1 wto asdasd`
- **THEN** stderr contains `error Unknown command: asdasd` with no ANSI escape sequences

### Requirement: R-TTY-04 Prompts and standard input
Confirmations and text prompts SHALL write the prompt to stderr and read one line from stdin. End of input SHALL be treated as an empty answer. Confirmations SHALL accept `y`/`yes`/`n`/`no` case-insensitively, apply the default on an empty answer (`close` confirmations default to no; the main-worktree prompt after `clone` defaults to yes), and treat any other answer as no. `-y` answers every prompt yes, except (a) the `close` risk confirmation, which D1 narrows (R-SAF-01; without `-y` or `-f` the interactive prompt `Abandon this worktree anyway?` is retained, D1a, R-SAF-02), and (b) the choice to create a tmux session for `new`/`create`, which D2 and D2a govern (R-DEL-07): `-y` never answers the session prompt yes and never creates a session by itself; an explicit `--tmux` creates a detached session that is not attached (also with `-y`), `--no-tmux` creates none, and without `-y` and without a session flag the prompt `Create … session for this worktree?` is retained with default no, where answering `y` creates the session and then attaches or switches to it as in the shell (T-DEL-07d).

Status: BASELINE, with `-y` qualified by D1/D1a (`close`, R-SAF-01, R-SAF-02; T-SAF-02d) and D2/D2a (`new`/`create` session creation, R-DEL-07; T-DEL-07b–07d).

Verification:
- T-TTY-04a · existing · "T-TTY-04a clone without -y: a piped n skips the main worktree and an empty answer creates it" (`clone` without `-y`: piped `n` skips the main worktree, empty answer creates it)
- T-TTY-04b · existing · "T-TTY-04b prompt text appears on stderr and not on stdout" (prompt text appears on stderr and not on stdout)
- T-TTY-04c · planned #14 · `close` with stdin closed (`</dev/null`) aborts with `Close aborted.` and exit 1

#### Scenario: EOF at a confirmation
- **WHEN** a confirmation with default no is reached and stdin is closed
- **THEN** the answer is no and the command fails with exit 1 without mutation

### Requirement: R-TTY-05 Explicit non-interactive invocations never need a terminal
Commands given all required arguments and `-y` (for example `new -y <branch>`, `create -y <target>`, `close -y <selector>`, `clone -y <url> <dir>`, `status --format json`) SHALL complete without a terminal, without reading stdin for choices, and without opening a picker.

Status: BASELINE.

Verification:
- T-TTY-05a · planned #14 · each listed command runs with stdin closed and no pseudo-terminal, and finishes without prompting
- NG-06 · non-goal · raw-mode/TUI behavior (Phase 4)

#### Scenario: Agent invocation
- **WHEN** an automation runs `wto new -y feat/x` with stdin closed and no terminal
- **THEN** the command does not prompt and does not open a picker

### Requirement: R-STR-01 Stream split
Primary data (status table and JSON, version, help, agent guide) SHALL be written to stdout. Progress and result messages (`info`, `ok`, `warn`, `error`), prompts, and the `close` summary SHALL be written to stderr. Child-process diagnostics SHALL pass through to stderr unchanged.

Status: OWNER APPROVED (D8, approved as recommended: the stream split is part of the hard contract).

Verification:
- T-STR-01a · existing · "T-STR-01a status --format json leaves stderr empty on a healthy fixture"
- T-STR-01b · planned #14 · `new -y --no-tmux` writes `ok …` lines to stderr and nothing to stdout
- T-STR-01c · existing · "failed clone reports the failed wto operation and exit code" (git stderr plus wto error both visible)

#### Scenario: Result messages
- **WHEN** `wto new -y feat/x` succeeds
- **THEN** stdout is empty and stderr contains `ok branch pushed to origin: feat/x`

### Requirement: R-STR-02 Exit codes
Every success path SHALL exit 0. Every failure path (usage errors, missing dependency, failed child step, cancelled selection or confirmation, safety refusal) SHALL exit 1. A failed child step SHALL be reported as `Failed to <action> (exit <N>).` on stderr, where `<N>` is the child's exit status.

Status: OWNER APPROVED (D3, approved as recommended: usage errors keep exit 1).

Verification:
- T-STR-02a · existing · "failed clone reports the failed wto operation and exit code"
- T-STR-02b · existing · "unknown command prints a clear error and compact hint"
- T-STR-02c · existing · "T-STR-02c a cancelled picker prints No worktree selected. and an aborted close prints Close aborted., both exit 1" (cancelled picker (`No worktree selected.`) and `Close aborted.` exit 1)
- T-STR-02d · existing · "T-STR-02d read-only and grammar failures exit 1, never 2" (scoped to the already-implemented read-only grammar/status failure surface; not a claim about the still-deferred mutating commands)

#### Scenario: Failed child
- **WHEN** `wto create no-such-branch` fails because the remote ref does not exist
- **THEN** the exit status is 1 and stderr contains `error Failed to fetch branch 'no-such-branch' from origin (exit 128).`

### Requirement: R-STR-03 Error line format
Errors SHALL be written on stderr as `error <message>` (the word `error` colored red only when color is enabled) with no stack trace or debug output.

Status: BASELINE.

Verification:
- T-STR-03a · existing · "unknown command prints a clear error and compact hint"
- T-STR-03b · existing · "T-STR-03b read-only status and usage error lines start with error under WTO_COLOR=never"

#### Scenario: Plain error
- **WHEN** a command fails with `WTO_COLOR=never`
- **THEN** the first stderr line that reports the failure starts with `error `

### Requirement: R-STR-04 Missing dependency
A command that needs an absent external tool SHALL fail before any mutation with `Missing dependency: <tool>. Run 'wto version' to check dependencies.` and exit 1. `git` is needed by `init`, `clone`, `new`, `create`, `close`; `gh` additionally by `create`; `fzf` by any picker; `tmux` by session commands only.

Status: BASELINE.

Verification:
- T-STR-04a · existing · "T-STR-04a a missing gh (create), fzf (picker), or git (init) reports the dependency, exits 1, and changes nothing" (run with a PATH lacking `gh` (create), `fzf` (picker), `git` (init) and assert message, exit 1, and no mutation)
- T-STR-04b · existing · "T-STR-04b status succeeds with gh absent from PATH, with no PR data"

#### Scenario: Missing fzf
- **WHEN** the user runs `wto close` with no selector and `fzf` is not installed
- **THEN** the command fails with `Missing dependency: fzf. Run 'wto version' to check dependencies.` and removes nothing
