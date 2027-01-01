# rust-parity-cli-grammar Specification

## Purpose

TBD - created by archiving change rust-parity-contract. Update Purpose after archive.

## Requirements

### Requirement: R-GRM-01 Command set and worktree namespace
The Rust CLI SHALL accept the commands `status` (default when no command is given), `init`, `clone`, `new`, `create`, `version` (also `-v`, `--version`), `close`, `agent`, `-h`/`--help`, and and the `tmux` session command (R-DEL-06), and SHALL accept the `worktree` namespace in front of `status`, `init`, `new`, `create`, `tmux`, `version`, `close`, `agent`, with identical behavior to the bare command. `worktree` with no subcommand SHALL behave as `status`.

Status: BASELINE; additions (`worktree clone`) are OWNER APPROVED (D5, approved as recommended: strict superset of the shell grammar).

Verification:
- T-GRM-01a · existing · "help includes banner, version, and commands"
- T-GRM-01b · existing · "T-GRM-01b worktree status, init, version, and agent equal their bare commands"
- T-GRM-01c · planned #14 · `worktree new|create|close` equals `new|create|close` on fixture copies
- T-GRM-01d · existing · "T-GRM-01d bare worktree and worktree --format json behave as status"

#### Scenario: Default command is status
- **WHEN** the user runs `wto` with no arguments inside a managed repository
- **THEN** the result is the same as `wto status`

#### Scenario: Worktree namespace is an alias
- **WHEN** the user runs `wto worktree version`
- **THEN** the output and exit code equal those of `wto version`

### Requirement: R-GRM-02 Automation flag positions
`-y`/`--yes` and `-f`/`--force` SHALL be accepted before the subcommand and as leading options after `clone`, `create`, `new`, and `close`; `--` SHALL end option parsing at either position. Before the subcommand, `-f` SHALL also imply `-y`; after `clone`, `create`, or `new`, `-f` SHALL be accepted and SHALL have no further effect; after `close`, `-f` SHALL imply `-y`.

Status: OWNER APPROVED (D5, approved as recommended: strict superset — every valid shell invocation still works).

Verification:
- T-GRM-02a · existing · "T-GRM-02a -y status is accepted and status -y fails with Unknown status option: -y"
- T-GRM-02b · planned #14 · `-y create x`, `create -y x`, `create x -y`(rejected as shell does) behave as shell
- T-GRM-02c · planned #14 · `-f` after `new` accepted and ignored
- T-GRM-02d · planned #14 · `--` terminates option parsing for `new -- -weird-branch`

#### Scenario: Flag before subcommand
- **WHEN** the user runs `wto -y close feature/x`
- **THEN** the result is the same as `wto close -y feature/x`

### Requirement: R-GRM-03 Status grammar
`status` (and bare `wto`, and `wto --format …`) SHALL accept `--format table|json`, `--format=<value>`, and `-h`/`--help`. A missing `--format` value SHALL fail with `Missing value for --format.`; an unknown value SHALL fail with `Invalid format: <value>. Expected table or json.`; an unknown option SHALL fail with `Unknown status option: <opt>`. `--format` placed before the command name SHALL select `status` implicitly.

Status: BASELINE.

Verification:
- T-GRM-03a · existing · "--format can force default status output without naming status"
- T-GRM-03b · existing · "status --format table prints a banner and box-drawing table"
- T-GRM-03c · existing · "T-GRM-03c status format validation: missing value, invalid value, and unknown option"
- T-GRM-03d · existing · "T-GRM-03d status --help and worktree status --help print usage and exit 0"

#### Scenario: Invalid format
- **WHEN** the user runs `wto status --format yaml`
- **THEN** the command fails with exit 1 and stderr contains `Invalid format: yaml. Expected table or json.`

### Requirement: R-GRM-04 New grammar
`new` SHALL accept `[-y] <branch> [--from <origin-branch>|--from=<origin-branch>] [--tmux|--no-tmux]` with options before or after the branch name, SHALL prompt for the branch when omitted (stdin), SHALL fail with `Unknown new option: <opt>` for other trailing options, and SHALL fail with `--from requires a branch name.` for a missing or empty `--from` value. `--from` semantics SHALL satisfy the existing `new-branch-worktree` capability. The explicit session flags keep the shell spelling `--tmux`/`--no-tmux` in Phase 1 (spelling only: they are accepted by the grammar). D2 (R-DEL-07) governs that `-y` does not implicitly create a session, and the owner-approved clarification D2a governs the flags: `--tmux` explicitly creates a detached session (also under `-y`), `--no-tmux` suppresses session creation, and with neither flag the interactive prompt is retained with default no.

Status: BASELINE for grammar. Session semantics are D2 (`-y` alone creates no session) and D2a (OWNER CLARIFICATION: explicit `--tmux`/`--no-tmux` and the retained prompt), verified through R-DEL-07 as T-DEL-07b, T-DEL-07c, and T-DEL-07d (planned #14).

Verification:
- T-GRM-04a · existing · "new without --from starts from the default branch and pushes it"
- T-GRM-04b · existing · "new --from starts from the selected origin branch and pushes it"
- T-GRM-04c · existing · "new accepts --from=<branch> and --from before the branch name"
- T-GRM-04d · existing · "worktree new accepts --from"
- T-GRM-04e · existing · "new --from rejects a missing, empty, or invalid value without creating anything"
- T-GRM-04f · existing · "new still rejects unknown trailing options"
- T-GRM-04g · existing · "T-GRM-04g omitted new branch prompts on stderr and reads stdin on the Rust candidate"

#### Scenario: Unknown trailing option
- **WHEN** the user runs `wto new feat/x --bogus`
- **THEN** the command fails with exit 1 and stderr contains `Unknown new option: --bogus`

### Requirement: R-GRM-05 Create grammar
`create` SHALL accept `[-y] [--tmux|--no-tmux] [#<pr-number>|<branch>|main]`, with at most one session flag after the target; SHALL fail with `Unknown create option: <opt>` for other second arguments; SHALL fail with `Invalid PR selector: <target>` when the `#` selector is empty or non-numeric; and SHALL open the interactive picker when the target is omitted. A missing remote branch SHALL be reported as the failed fetch (`Failed to fetch branch '<b>' from origin (exit N).`). The session flags keep the shell spelling and are accepted by the grammar; their semantics are D2 (`-y` does not implicitly create a session) and D2a (explicit `--tmux` creates a detached session, also under `-y`; `--no-tmux` creates none; with neither flag the interactive prompt is retained with default no).

Status: BASELINE for grammar. Session semantics are D2 (`-y` alone creates no session) and D2a (OWNER CLARIFICATION: explicit `--tmux`/`--no-tmux` and the retained prompt), verified through R-DEL-07 as T-DEL-07b, T-DEL-07c, and T-DEL-07d (planned #14).

Verification:
- T-GRM-05a · existing · "missing remote branch reports the branch that failed to fetch"
- T-GRM-05b · existing · "T-GRM-05b create #abc and create # fail with Invalid PR selector and change nothing" (`create #abc` and `create #` fail with `Invalid PR selector`)
- T-GRM-05c · existing · "T-GRM-05c create x --bogus fails with Unknown create option and changes nothing" (`create x --bogus` fails with `Unknown create option`)
- T-GRM-05d · existing · "T-GRM-05d create main, create <branch>, and create #<n> on a fixture origin" (`create main`, `create <branch>`, `create #<n>` on a fixture origin)

#### Scenario: Bad PR selector
- **WHEN** the user runs `wto create '#abc'`
- **THEN** the command fails with exit 1 and `Invalid PR selector: #abc`, and no worktree is created

### Requirement: R-GRM-06 Worktree selector grammar
`close` and the session command SHALL accept an optional selector `main`, `#<n>`, or `<branch>` that resolves against the managed worktree list (`main` → `<repo>-main`; `#<n>` → worktree whose branch is `<repo>-PR<n>`; otherwise exact branch match). An unmatched selector SHALL fail with `No matching worktree for: <selector>` before any mutation. An omitted selector SHALL open the picker.

Status: BASELINE.

Verification:
- T-GRM-06a · existing · "T-GRM-06a close main, close #<n>, and close <branch> resolve to the correct paths" (`close main`, `close #<n>`, `close <branch>` resolve to the correct paths)
- T-GRM-06b · existing · "T-GRM-06b an unmatched close selector exits 1 and leaves worktrees and branches unchanged" (unmatched selector fails with exit 1 and leaves worktrees and branches unchanged)

#### Scenario: Unmatched selector
- **WHEN** the user runs `wto close no-such`
- **THEN** the command fails with exit 1 and `No matching worktree for: no-such`, and nothing is removed

### Requirement: R-GRM-07 init, clone, version, and agent grammar
`init [directory]` SHALL fail with `Usage: wto init [directory]` for more than one argument. `clone [-y] <git-url> [directory]` SHALL fail with `Missing git URL.` without a URL, SHALL prompt for the directory when omitted (default: URL basename without `.git`), and SHALL fail with `Path already exists: <path>` for an existing target. `agent` SHALL fail with `agent does not accept arguments.` when given arguments.

Status: BASELINE; `worktree clone` is OWNER APPROVED (D5, approved as recommended).

Verification:
- T-GRM-07a · existing · "init creates a bare repo and an unborn main worktree in wto layout"
- T-GRM-07b · existing · "init defaults to the current directory and refuses to replace an existing managed repo"
- T-GRM-07c · existing · "failed clone reports the failed wto operation and exit code"
- T-GRM-07d · existing · "T-GRM-07d clone with a missing URL, an existing target path, and the default directory prompt" (clone with missing URL, existing target path, and default directory prompt)
- T-GRM-07e · existing · "T-GRM-07e init a b and agent x fail with the contract usage errors"

#### Scenario: Clone into existing path
- **WHEN** the user runs `wto clone <url> existing-dir` and `existing-dir` exists
- **THEN** the command fails with exit 1 and `Path already exists: existing-dir` before any clone

### Requirement: R-GRM-08 Unknown command errors
An unknown command SHALL fail with exit 1, print `error Unknown command: <word>` followed by the compact usage hint (command list, worktree list, `agent` pointer, `--help` pointer) on stderr, and SHALL NOT print the full help structure. An unknown `worktree` subcommand SHALL behave likewise with `Unknown worktree command: <word>`.

Status: OWNER APPROVED (D3, approved as recommended: keep exit 1; configure the argument parser so it does not use clap's default exit 2).

Verification:
- T-GRM-08a · existing · "unknown command prints a clear error and compact hint"
- T-GRM-08b · existing · "unknown worktree command prints a clear error and compact hint"

#### Scenario: Unknown command
- **WHEN** the user runs `wto asdasd`
- **THEN** exit status is 1 and stderr contains `error Unknown command: asdasd` and `Run 'wto --help' for full usage.`

### Requirement: R-GRM-09 Help and agent text
`--help` SHALL print, on stdout with exit 0, the banner, `wto v<VERSION> - WorkTree Organizer`, the usage list, the non-interactive options, the status icon legend, and the structure section. `agent` SHALL print the agent usage guide on stdout with exit 0 including the documented `new --yes <branch> [--from <origin-branch>]` line.

Status: OWNER APPROVED (D8, approved as recommended: the Bats-pinned strings are a hard contract and the rest of the prose is free to change).

Verification:
- T-GRM-09a · existing · "help includes banner, version, and commands"
- T-GRM-09b · existing · "agent guide documents new --from"
- T-GRM-09c · existing · "T-GRM-09c agent guide documents every command line and exits 0"

#### Scenario: Agent guide
- **WHEN** the user runs `wto agent`
- **THEN** stdout contains `new --yes <branch> [--from <origin-branch>]` and exit status is 0
