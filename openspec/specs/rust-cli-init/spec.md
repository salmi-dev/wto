# rust-cli-init Specification

## Purpose

Defines the Rust `wto` binary's `init` behavior once implemented: target resolution, pre-mutation safety checks, the exact `git` invocation sequence, and the stream/exit-code contract. Behavior is defined by the existing `rust-parity-*` requirements, referenced here by requirement ID, the same way `rust-cli-dispatch` and `rust-cli-status-json` already reference them.

## Requirements

### Requirement: init argument resolution
`init [directory]` (bare and `worktree init`, per R-GRM-01) SHALL accept zero or one argument; more than one argument SHALL fail with `Usage: wto init [directory]` (R-GRM-07, already implemented, unchanged by this capability). With zero arguments the target is the current directory; with one argument the target is that path.

#### Scenario: Default target is the current directory
- **WHEN** the user runs `wto init` with no arguments
- **THEN** the managed repository is created rooted at the current directory

### Requirement: init creates a missing target directory
When the resolved target directory does not exist, `init` SHALL create it (recursively) with a discrete, argv-only `mkdir -p <target>` invocation run through the shared process runner (R-DEL-01, R-DEL-02) — not a standard-library filesystem call — before resolution continues. A failure creating it SHALL be reported as `Failed to create target directory '<target>' (exit N).` on stderr using that invocation's real child exit code and SHALL leave no other mutation (R-STR-02).

#### Scenario: Explicit target is created if missing
- **WHEN** the user runs `wto init some/new/dir` and `some/new/dir` does not exist
- **THEN** a `mkdir -p some/new/dir` invocation runs through the process runner, the directory is created, and the managed repository is rooted there

#### Scenario: Target directory cannot be created
- **WHEN** the `mkdir -p <target>` invocation exits nonzero
- **THEN** the command fails with exit 1 and `Failed to create target directory '<target>' (exit N).`, where `N` is that invocation's real exit code, and no `.bare` or main-worktree path is created

### Requirement: init refuses to replace an existing managed repository
Before any `git` invocation, `init` SHALL fail with `Bare repository already exists: <path>` if the resolved target's `.bare` path already exists, and SHALL fail with `Main worktree path already exists: <path>` if the resolved main-worktree path (`<repo>-main`) already exists, per R-LAY-06 and R-SAF-05's before-mutation principle. Neither check SHALL start any `git` process.

#### Scenario: Existing bare repository
- **WHEN** `wto init` runs where `.bare` already exists under the resolved target
- **THEN** it fails with exit 1 and `Bare repository already exists: <path>`, and no `git` process is started

#### Scenario: Existing main worktree path
- **WHEN** the resolved target's `.bare` does not exist but its `<repo>-main` path does
- **THEN** it fails with exit 1 and `Main worktree path already exists: <path>`, and no `git` process is started

### Requirement: init git invocation sequence
On a target that passes the existing-path checks, `init` SHALL run exactly three `git` steps, in order, each as a discrete argv invocation through the shared process runner (R-DEL-01, R-DEL-02): `git init --bare --initial-branch=main <bare>`; `git --git-dir=<bare> config remote.origin.fetch +refs/heads/*:refs/remotes/origin/*`; `git --git-dir=<bare> worktree add --orphan -b main <path>`, where `<bare>` is `<target>/.bare` and `<path>` is `<target>/<repo>-main` (R-LAY-02, R-LAY-06).

#### Scenario: Full init sequence on a fresh target
- **WHEN** `wto init` succeeds on a target with no pre-existing `.bare` or main worktree path
- **THEN** a bare repository exists at `<target>/.bare` with initial branch `main`, `remote.origin.fetch` is `+refs/heads/*:refs/remotes/origin/*`, and an orphan `main` worktree exists at `<target>/<repo>-main`

### Requirement: init missing dependency
`init` SHALL fail before any mutation with `Missing dependency: git. Run 'wto version' to check dependencies.` when `git` is not available (R-STR-04).

#### Scenario: git missing
- **WHEN** `git` is not on `PATH` and the user runs `wto init`
- **THEN** the command fails with `Missing dependency: git. Run 'wto version' to check dependencies.` and creates nothing

### Requirement: init partial-failure reporting
A failed `git` step, or the target-directory-creation step, SHALL be reported on stderr (R-STR-02), SHALL stop the remaining steps, and SHALL NOT roll back any step that already completed. Every such step's stdout and stderr are captured by the runner, and a failing step's captured stderr SHALL be surfaced to the user alongside its `Failed to <action> ...` message (R-DEL-02).

#### Scenario: A later step fails, an earlier one is not undone
- **WHEN** `git init --bare` succeeds but the subsequent `config` or `worktree add --orphan` step fails
- **THEN** the command exits 1 reporting the failed step, and the bare repository created by the earlier step still exists on disk

### Requirement: init step failure uses a real exit code when one exists
A step that exited with a nonzero status SHALL be reported as `Failed to <action> (exit N).` using that step's real child exit code.

#### Scenario: A nonzero git exit is reported verbatim
- **WHEN** a step's process exits with a nonzero status
- **THEN** the command exits 1 and stderr contains `Failed to <action> (exit N).` with the step's real exit code as `N`

### Requirement: init step failure derives a POSIX exit number for a signalled step
A step terminated by a Unix signal instead of exiting SHALL be reported as `Failed to <action> (exit N).`, with `N` computed as `128 + <signal>` — the POSIX convention a shell's own `$?` would show for the same termination.

#### Scenario: A step is terminated by a signal
- **WHEN** a step's process is terminated by signal 9 (SIGKILL) instead of exiting
- **THEN** the command exits 1 and stderr contains `Failed to <action> (exit 137).`

### Requirement: init step failure falls back to the runner's classification with no exit code or signal
A step for which the process runner observed neither an exit code nor a signal (for example an unresolvable executable) SHALL be reported as `Failed to <action>: <classification>.`, where `<classification>` is the process runner's own redacted failure text, never a fabricated `(exit N).` number.

#### Scenario: A step's executable cannot be resolved
- **WHEN** a step's configured executable (for example `mkdir`) cannot be found or started, despite this module's upfront `git` dependency check
- **THEN** the command exits 1 and stderr names the failed action and the runner's redacted classification, never the placeholder `(exit unknown)`

### Requirement: init stream split and exit codes
`init` SHALL write progress and result messages to stderr only, with stdout empty on both success and failure (R-STR-01), and SHALL exit 0 on success and 1 on any failure, never 2, and never panic (R-STR-02).

#### Scenario: Successful init writes only to stderr
- **WHEN** `wto init` succeeds
- **THEN** stdout is empty and stderr contains the initialized-repository and main-worktree success messages
