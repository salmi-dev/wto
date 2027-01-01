# rust-cli-tmux Specification

## Purpose

Defines the Rust `wto` binary's standalone `tmux` command behavior once implemented: selector and picker flows, path-identity session reuse, naming/numbering, detached session creation, attach/switch behavior, and stream/exit contracts. It also defines reusable session primitives that later `new`/`create`/`close` slices will consume, while keeping process-environment reads in `main`/`Context`.

## Requirements

### Requirement: tmux command entry points and selector grammar
`tmux` and `worktree tmux` SHALL be equivalent entry points (R-GRM-01). They SHALL accept an optional selector `main`, `#<n>`, or `<branch>` (R-GRM-06). With an explicit selector, the command SHALL resolve that selector against managed worktrees before any session mutation. An unmatched selector SHALL fail with `No matching worktree for: <selector>`.

#### Scenario: Explicit selector resolves main
- **WHEN** the user runs `wto tmux main`
- **THEN** the command targets the managed main worktree path

#### Scenario: Unmatched selector fails
- **WHEN** the user runs `wto tmux no-such`
- **THEN** the command exits 1 with `No matching worktree for: no-such` and performs no session mutation

### Requirement: omitted selector uses the tmux picker path
Without a selector, `tmux` SHALL use interactive picker flow with `fzf` prompt `tmux> ` over session/worktree rows (R-DEL-05). A cancelled picker (non-zero `fzf`) SHALL fail with `No tmux target selected.` and exit 1.

#### Scenario: Picker cancellation
- **WHEN** `fzf` exits non-zero during `wto tmux`
- **THEN** the command exits 1 with `No tmux target selected.`

### Requirement: explicit selector path never invokes fzf
When a selector is provided, `tmux` SHALL not invoke the picker (R-DEL-05 explicit-selector rule).

#### Scenario: Explicit branch selector
- **WHEN** the user runs `wto tmux feature/x`
- **THEN** no `fzf` invocation occurs

### Requirement: tmux dependency handling
Session creation/attach/switch paths SHALL require `tmux`; when absent, the command SHALL fail with `Missing dependency: tmux. Run 'wto version' to check dependencies.` and exit 1 (R-STR-04).

#### Scenario: Missing tmux
- **WHEN** `tmux` is not on `PATH` and the user runs `wto tmux main`
- **THEN** the command exits 1 with the missing-dependency message

### Requirement: session lookup uses validated path identity
Session reuse SHALL match by worktree path identity, using canonical-path comparison with shell-equivalent fallback. The command SHALL reuse an existing session only when its `session_path` identity matches the target worktree path.

#### Scenario: Existing session for path is reused
- **WHEN** a listed tmux session has `session_path` matching the target worktree path
- **THEN** the command reuses that session and does not create a new one

### Requirement: session naming and numbering matches R-LAY-07
When creating a new session, the name SHALL be `<num>| <repo> | <label>` with class-based numbering:
- main worktree class starts at 100;
- non-main class starts at 200;
- each new number is one above the highest existing number in its class.

Labels SHALL be `Main`, `PR#<n>`, branch name, or detached path basename, matching R-LAY-07 baseline.

#### Scenario: Non-main numbering increments from existing class
- **WHEN** non-main sessions `200| ...` and `201| ...` already exist
- **THEN** a new non-main session is named with number `202`

### Requirement: new sessions are created detached at worktree path
When no reusable session exists, the command SHALL create one with detached invocation `tmux new-session -d -s <name> -c <worktree-path>`.

#### Scenario: New session creation
- **WHEN** no existing session matches the target worktree path
- **THEN** `tmux new-session -d -s <name> -c <worktree-path>` is invoked

### Requirement: attach vs switch behavior follows tmux activity context
After selecting or creating a session, the command SHALL choose attach/switch from an explicit `tmux_is_active` input on CLI context, where `main` derives that boolean from `TMUX` once per process:
- run `tmux attach-session -t <name>` when `tmux_is_active` is false;
- run `tmux switch-client -t <name>` when `tmux_is_active` is true.

#### Scenario: Active tmux context switches client
- **WHEN** `tmux_is_active` is true and a target session is resolved
- **THEN** the command invokes `tmux switch-client -t <name>`

### Requirement: tmux command modules do not read process env directly
Standalone tmux command logic SHALL receive tmux-activity state as explicit input from CLI context and SHALL NOT call `std::env::var_os` directly.

#### Scenario: tmux activity is injected from context
- **WHEN** standalone tmux command flow decides attach vs switch
- **THEN** it uses the context-provided boolean and performs no direct environment lookup

### Requirement: picker kind routing and defensive invalid-kind error
The tmux picker rows SHALL encode `session` and `worktree` kinds:
- `session` selection SHALL attach/switch to that session;
- `worktree` selection SHALL start/reuse session for that path.

Any unknown kind SHALL fail `Invalid tmux target.` with exit 1.

#### Scenario: Unknown picker kind
- **WHEN** a picker row decodes to an unrecognized kind
- **THEN** the command exits 1 with `Invalid tmux target.`

### Requirement: tmux command stream split and exit codes
`tmux` SHALL keep command-level prompts/progress/results/errors on stderr, keep command-level stdout empty, exit 0 on success, and exit 1 on failure (R-STR-01, R-STR-02).

#### Scenario: Successful attach path
- **WHEN** `wto tmux main` succeeds
- **THEN** command-level stdout is empty and exit status is 0

### Requirement: tmux child-process streams mirror shell redirections
tmux child invocations SHALL mirror shell redirections:
- parse paths capture stdout (`tmux list-sessions`, `fzf` selection output);
- shell-silent probes suppress stderr (and suppress stdout when shell ignores it);
- `new-session`, `attach-session`, and `switch-client` keep child stderr inherited where shell leaves it visible.

#### Scenario: Shell-silent list probe suppresses stderr
- **WHEN** tmux session discovery runs via `list-sessions` for parser input
- **THEN** stdout is captured and stderr is suppressed

### Requirement: this slice does not wire new/create/close session behaviors
This historical requirement records that the standalone tmux slice did not implement `new`/`create` session-flag or prompt wiring, nor `close` kill ordering/revalidation. It SHALL NOT require those later command-specific behaviors to remain unimplemented after their own capability slices land; current behavior is owned by those command capabilities.

#### Scenario: new/create/close remain out of scope here
- **WHEN** a later command capability implements its own session-specific behavior
- **THEN** the standalone tmux capability continues to supply shared session primitives but no longer claims that command behavior is unchanged or deferred
