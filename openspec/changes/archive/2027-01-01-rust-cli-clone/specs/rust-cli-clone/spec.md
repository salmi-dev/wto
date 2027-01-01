# rust-cli-clone Specification

## Purpose

Defines the Rust `wto` binary's `clone` behavior once implemented: flag/URL/target resolution, the directory prompt, pre-mutation safety checks, the exact bare-clone-and-cleanup `git` sequence, the main-worktree confirmation and default-branch detection, partial-failure reporting, and the stream/exit-code contract. Behavior is defined by the existing `rust-parity-*` requirements, referenced here by requirement ID, the same way `rust-cli-init` already does for `init`.

## ADDED Requirements

### Requirement: clone argument and flag resolution
`clone [-y] <git-url> [directory]` (bare and `worktree clone`, per R-GRM-01/D5) SHALL accept `-y`/`--yes`/`-f`/`--force`/`--` both before the subcommand and as its own leading options, matching R-GRM-02. A leading `-f`/`--force` before the subcommand SHALL also imply `-y`; `clone`'s own leading `-f`/`--force` SHALL be accepted and SHALL have no further effect (it SHALL NOT imply `-y` at that position).

#### Scenario: Leading -f before the subcommand implies -y
- **WHEN** the user runs `wto -f clone <url> <dir>` with `<dir>` and `<url>` both valid
- **THEN** the command behaves as `wto -y clone <url> <dir>` (no prompt, proceeds non-interactively)

#### Scenario: clone's own -f has no further effect
- **WHEN** the user runs `wto clone -f <url>` with no directory argument and no `-y`
- **THEN** the directory prompt still appears (unlike the previous scenario), because this position's `-f` does not imply `-y`

### Requirement: clone missing dependency
`clone` SHALL fail before any mutation with `Missing dependency: git. Run 'wto version' to check dependencies.` when `git` is not available (R-STR-04). `gh` is NOT a hard dependency for `clone`; its absence or failure during the optional main-worktree step's default-branch detection SHALL be tolerated, not reported as a missing dependency.

#### Scenario: git missing
- **WHEN** `git` is not on `PATH` and the user runs `wto clone <url>`
- **THEN** the command fails with `Missing dependency: git. Run 'wto version' to check dependencies.` and creates nothing

### Requirement: clone requires a URL
`clone` SHALL fail with `Missing git URL.` when no URL argument is given, before any mutation.

#### Scenario: No URL given
- **WHEN** the user runs `wto clone` (or `wto clone -y`) with no URL
- **THEN** the command fails with exit 1 and `Missing git URL.`, and creates nothing

### Requirement: clone target directory resolution and prompt
When the directory argument is omitted, `clone` SHALL prompt on stderr with `Directory/basedir [<default>]: ` (R-TTY-04), where `<default>` is the URL's basename with one trailing `.git` suffix stripped, and read one line from stdin, applying the default on an empty answer or end of input. The prompt SHALL be skipped only when a directory argument is given; `-y` alone, with no directory argument, SHALL NOT skip this prompt (the shell's directory prompt never consults `ASSUME_YES`).

#### Scenario: Omitted directory prompts with the URL-derived default
- **WHEN** the user runs `wto clone https://example.test/o/app.git` with no directory and answers with an empty line
- **THEN** the resolved directory is `app`

#### Scenario: Explicit directory skips the prompt
- **WHEN** the user runs `wto clone -y <url> <dir>` with stdin closed
- **THEN** the command completes without reading stdin or opening a prompt, because the directory argument is already supplied (R-TTY-05, T-TTY-05a)

#### Scenario: -y alone does not skip the prompt
- **WHEN** the user runs `wto clone -y <url>` with no directory argument
- **THEN** the directory prompt still appears and still reads one line from stdin, exactly as without `-y`

### Requirement: clone refuses an unusable resolved directory
When the resolved directory (after the prompt and its default) is still empty, `clone` SHALL fail with `Directory is required.` before any mutation.

#### Scenario: Empty resolved directory
- **WHEN** the directory prompt's default is itself empty (for example a URL whose basename is empty) and the user supplies no override
- **THEN** the command fails with exit 1 and `Directory is required.`, and creates nothing

### Requirement: clone refuses an existing target path
Before creating the target directory or starting any `git` process, `clone` SHALL fail with `Path already exists: <path>` if the resolved target path already exists (R-SAF-05).

#### Scenario: Existing target
- **WHEN** the user runs `wto clone <url> existing-dir` and `existing-dir` exists
- **THEN** the command fails with exit 1 and `Path already exists: existing-dir`, and no `git` process is started

### Requirement: clone creates a missing target directory
`clone` SHALL create the resolved target directory with the same discrete, argv-only `mkdir -p <target>` invocation `init` uses (R-DEL-01, R-DEL-02), reporting `Failed to create target directory '<target>' (exit N).` on failure using that invocation's real child exit code, before any `git` invocation.

#### Scenario: Target directory cannot be created
- **WHEN** the `mkdir -p <target>` invocation exits nonzero
- **THEN** the command fails with exit 1 and `Failed to create target directory '<target>' (exit N).`, and no `git` process is started

### Requirement: clone bare-clone sequence
On a target that passes the existing-path check, `clone` SHALL run, as discrete argv invocations through the shared process runner (R-DEL-01, R-DEL-02), in order: `git clone --bare <url> <base>/.bare`; `git --git-dir=<base>/.bare config remote.origin.fetch +refs/heads/*:refs/remotes/origin/*`; `git --git-dir=<base>/.bare fetch origin --prune` (R-LAY-06).

#### Scenario: Successful bare clone sets the fetch refspec
- **WHEN** `wto clone <url> <dir>` runs past the bare-clone and fetch steps
- **THEN** `<dir>/.bare` exists with `remote.origin.fetch` set to `+refs/heads/*:refs/remotes/origin/*`

### Requirement: clone local-ref cleanup
After a successful fetch, `clone` SHALL enumerate local heads with `git --git-dir=<base>/.bare for-each-ref --format=%(refname) refs/heads`, delete each enumerated head with its own `update-ref -d <ref>` step, and run `remote set-head origin -a` with both streams and its exit code discarded entirely (R-LAY-06).

#### Scenario: Successful clone leaves no local heads
- **WHEN** `wto clone <url> <dir>` succeeds against an origin with local branches
- **THEN** `<dir>/.bare` has no local `refs/heads/*` entries, and `refs/remotes/origin/HEAD` is set where the origin provides one

### Requirement: clone's ref-enumeration step uses a flat failure message with no exit-code suffix
A failure of the `for-each-ref` step (unlike every other `clone` step) SHALL be reported as the fixed text `Failed to list local bare refs.`, with no `(exit N)` suffix and no step-specific wording.

#### Scenario: for-each-ref fails
- **WHEN** the `for-each-ref` invocation fails
- **THEN** the command exits 1 and stderr contains exactly `Failed to list local bare refs.`, never a trailing `(exit` suffix

### Requirement: clone partial-failure reporting
A failed step in the bare-clone-and-cleanup sequence, in target-directory creation, or in the optional main-worktree step SHALL stop the remaining steps and SHALL NOT roll back any step that already completed, including a success message already printed for an earlier step (D6, R-SAF-06, matching `init`'s own step-failure exit-code/signal/classification conventions for every step except the one named above).

#### Scenario: Fetch fails after a successful bare clone
- **WHEN** `git fetch origin --prune` fails after `git clone --bare` already succeeded
- **THEN** the command exits 1 reporting the failed step, and `<dir>/.bare` with its configured fetch refspec still exists on disk, with no main worktree created

### Requirement: clone main-worktree confirmation
On success, `clone` SHALL print `ok bare repository created at <base>/.bare` then prompt `Create main worktree now?` with default yes (R-TTY-04). Under `-y`, the confirmation SHALL be treated as yes and SHALL print no prompt text at all, matching the shell's `ASSUME_YES` short-circuit. End of input, like an empty answer, SHALL apply the default (yes) rather than decline (R-TTY-04).

#### Scenario: Declined confirmation
- **WHEN** the user answers `n`, `no`, or any other non-empty, unrecognized text at the confirmation
- **THEN** the bare repository is created and no main worktree is created, and the command still exits 0

#### Scenario: Empty answer or end of input applies the default and creates the main worktree
- **WHEN** the user answers with an empty line, or stdin reaches end of input, at the confirmation
- **THEN** the main worktree is created exactly as if the user had answered `y`, confirmed by the shell oracle's T-TTY-04a `eof` fixture (`</dev/null`)

#### Scenario: -y skips the prompt and creates the main worktree
- **WHEN** the user runs `wto clone -y <url> <dir>`
- **THEN** the main worktree is created and no prompt text is printed

### Requirement: clone main-worktree default-branch detection
When the main-worktree confirmation is accepted, `clone` SHALL determine the default branch in order: `refs/remotes/origin/HEAD`; `gh repo view --json defaultBranchRef` (scoped by the same `--repo` derivation `status` uses, tolerating `gh`'s absence or failure by falling through); `refs/remotes/origin/main`; `refs/remotes/origin/master`; otherwise fail with `Could not determine default branch.` (R-LAY-05).

#### Scenario: No default branch determinable
- **WHEN** `origin/HEAD`, `gh`, `origin/main`, and `origin/master` all fail to yield a branch
- **THEN** the command exits 1 reporting `Could not determine default branch.`, with the bare repository already created and left in place

### Requirement: clone main-worktree creation
`clone`'s main-worktree step SHALL fail with `Path already exists: <path>` if the main-worktree path already exists, before fetching; otherwise it SHALL fetch the detected default branch with a one-off refspec and create the worktree, attaching an existing local branch of the same name when one exists, or creating one from the fetched `origin/<branch>` ref otherwise (R-LAY-02, R-LAY-05).

#### Scenario: Main worktree created from the default branch
- **WHEN** the main-worktree confirmation is accepted and the default branch is `main`
- **THEN** `<base>/<repo>-main` exists as a worktree on a local branch `main` tracking `origin/main`

### Requirement: clone prompt I/O failure semantics
A genuine failure writing a prompt or a plain progress/result message to stderr, or reading a line from stdin (distinct from end of input, which is a defined "empty answer" per R-TTY-04, not a failure), SHALL stop the command immediately, SHALL be reported on stderr, and SHALL exit 1 without panicking (R-STR-02). Nothing already completed (the target directory, a partially-cloned `.bare`) SHALL be rolled back (D6).

#### Scenario: A prompt write or read fails
- **WHEN** writing a prompt or a plain message to stderr, or reading an answer from stdin, fails for a reason other than end of input
- **THEN** the command exits 1, reports the failure on stderr, and does not panic or roll back any step already completed

### Requirement: clone stream split and exit codes
`clone` SHALL write every prompt, progress, and result message to stderr only, through the same injected output port (so plain messages and prompts never interleave out of order), with stdout empty throughout (R-STR-01), and SHALL exit 0 on success and 1 on any failure, never 2, and never panic (R-STR-02).

#### Scenario: Successful clone with the main worktree declined writes only to stderr
- **WHEN** `wto clone <url> <dir>` succeeds and the main-worktree confirmation is declined
- **THEN** stdout is empty and stderr contains the bare-repository success message and the confirmation prompt, in that order

### Requirement: clone passes a successful step's own diagnostics through unchanged
A step whose shell invocation leaves a stream unredirected SHALL leave that stream connected to the real terminal rather than captured into memory and discarded on success, so the step's own child-process diagnostics pass through to stderr unchanged on success, not only on failure (R-STR-01).

#### Scenario: A successful step's own child diagnostics stay visible
- **WHEN** `git clone --bare` succeeds and writes its own progress text to stderr
- **THEN** that text appears on stderr exactly as the shell oracle shows it, not only this module's own `ok`/`error` messages
