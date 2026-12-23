# Spec Delta

## MODIFIED Requirements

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

### Requirement: R-STR-02 Exit codes
Every success path SHALL exit 0. Every failure path (usage errors, missing dependency, failed child step, cancelled selection or confirmation, safety refusal) SHALL exit 1. A failed child step SHALL be reported as `Failed to <action> (exit <N>).` on stderr, where `<N>` is the child's exit status.

Status: OWNER APPROVED (D3, approved as recommended: usage errors keep exit 1).

Verification:
- T-STR-02a · existing · "failed clone reports the failed wto operation and exit code"
- T-STR-02b · existing · "unknown command prints a clear error and compact hint"
- T-STR-02c · existing · "T-STR-02c a cancelled picker prints No worktree selected. and an aborted close prints Close aborted., both exit 1" (cancelled picker (`No worktree selected.`) and `Close aborted.` exit 1)
- T-STR-02d · planned #13 · no failure path exits with any value other than 1 (clap-style exit 2 is absent)

#### Scenario: Failed child
- **WHEN** `wto create no-such-branch` fails because the remote ref does not exist
- **THEN** the exit status is 1 and stderr contains `error Failed to fetch branch 'no-such-branch' from origin (exit 128).`

### Requirement: R-STR-04 Missing dependency
A command that needs an absent external tool SHALL fail before any mutation with `Missing dependency: <tool>. Run 'wto version' to check dependencies.` and exit 1. `git` is needed by `init`, `clone`, `new`, `create`, `close`; `gh` additionally by `create`; `fzf` by any picker; `tmux` by session commands only.

Status: BASELINE.

Verification:
- T-STR-04a · existing · "T-STR-04a a missing gh (create), fzf (picker), or git (init) reports the dependency, exits 1, and changes nothing" (run with a PATH lacking `gh` (create), `fzf` (picker), `git` (init) and assert message, exit 1, and no mutation)
- T-STR-04b · planned #13 · status with `gh` absent still succeeds with no PR data

#### Scenario: Missing fzf
- **WHEN** the user runs `wto close` with no selector and `fzf` is not installed
- **THEN** the command fails with `Missing dependency: fzf. Run 'wto version' to check dependencies.` and removes nothing
