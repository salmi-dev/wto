# rust-cli-dispatch Specification

## Purpose

Defines what the Rust `wto` binary does with a command line while parity is delivered in stages. Parity behavior comes from the `rust-parity-*` contract, referenced here by requirement ID.

## Requirements

### Requirement: Top-level help
The Rust binary SHALL print the help of R-GRM-09 on stdout and exit 0 when the first word after any leading automation flags is `-h` or `--help`. It SHALL ignore further arguments, as the shell does.

#### Scenario: Help
- **WHEN** the user runs `wto --help` with `WTO_COLOR=never`
- **THEN** exit status is 0, stderr is empty, and stdout contains the banner, `wto v<VERSION> - WorkTree Organizer`, the usage list, the non-interactive options, the status icon legend, and the structure section

### Requirement: Agent guide
The Rust binary SHALL print the agent usage guide of R-GRM-09 on stdout and exit 0 for `agent` without arguments. The guide SHALL contain every command line that the shell guide documents.

#### Scenario: Agent guide
- **WHEN** the user runs `wto agent`
- **THEN** exit status is 0, stderr is empty, and stdout contains `new --yes <branch> [--from <origin-branch>]`

### Requirement: Non-terminal version
For `version`, `-v`, and `--version` with stdout not a terminal, the Rust binary SHALL print only its own semver and a newline on stdout and exit 0 (R-TTY-02). It SHALL ignore further arguments, as the shell does.

#### Scenario: Piped version
- **WHEN** stdout is not a terminal and the user runs `wto version`, `wto -v`, or `wto --version`
- **THEN** stdout is the semver followed by a newline, stderr is empty, and exit status is 0

### Requirement: Worktree namespace for version and agent
`worktree version` and `worktree agent` SHALL produce the same stdout, stderr, and exit status as `version` and `agent`, including the argument error of `agent` (R-GRM-01).

#### Scenario: Namespaced commands
- **WHEN** the user runs `wto worktree version` or `wto worktree agent`
- **THEN** the result equals that of `wto version` or `wto agent`

### Requirement: Unknown command errors
An unknown command or `worktree` subcommand SHALL fail as R-GRM-08 requires: exit 1, empty stdout, and on stderr `error Unknown command: <word>` or `error Unknown worktree command: <word>` followed by the compact usage hint, without the full help.

#### Scenario: Unknown command
- **WHEN** the user runs `wto asdasd`
- **THEN** exit status is 1 and stderr contains `error Unknown command: asdasd` and `Run 'wto --help' for full usage.` but not `Structure:`

#### Scenario: Unknown worktree command
- **WHEN** the user runs `wto worktree nope`
- **THEN** exit status is 1 and stderr contains `error Unknown worktree command: nope` and the `Worktree:` hint line

### Requirement: Argument count errors
`init` with more than one argument SHALL fail with `error Usage: wto init [directory]`, and `agent` with any argument SHALL fail with `error agent does not accept arguments.`, each on stderr with exit 1 (R-GRM-07). The same SHALL hold under `worktree`.

#### Scenario: Too many init arguments
- **WHEN** the user runs `wto init a b` or `wto worktree init a b`
- **THEN** exit status is 1, stderr contains `error Usage: wto init [directory]`, and nothing is created

#### Scenario: Agent argument
- **WHEN** the user runs `wto agent x`
- **THEN** exit status is 1, stdout is empty, and stderr contains `error agent does not accept arguments.`

### Requirement: Leading automation flags
Before an implemented command, the Rust binary SHALL accept any number of `-y`, `--yes`, `-f`, `--force`, and a terminating `--`, with no effect on the result. This covers only the part of R-GRM-02 that the implemented commands can observe.

#### Scenario: Flags before a command
- **WHEN** the user runs `wto -y -f -- version` with stdout not a terminal
- **THEN** the result equals that of `wto version`

#### Scenario: Terminator ends flag parsing
- **WHEN** the user runs `wto -- -y`
- **THEN** exit status is 1 and stderr contains `error Unknown command: -y`

### Requirement: Temporary errors for deferred behavior
Until implemented, a recognized command SHALL fail with `error Not implemented yet: <command>` on stderr, empty stdout, and exit 1, without starting a process or changing files. This covers `init`, `clone`, `new`, `create`, `tmux`, `close`, their `worktree` forms, `version` on a terminal, and only the status table path (`rust-cli-status-json` implements status discovery and JSON), reported as `error Not implemented yet: status table`.

#### Scenario: Deferred command
- **WHEN** the user runs `wto new -y feat/x`
- **THEN** exit status is 1, stderr contains `error Not implemented yet: new`, no process is started, and no file changes

#### Scenario: Default command
- **WHEN** stdout is a terminal and the user runs `wto`, `wto status`, or `wto worktree`
- **THEN** exit status is 1 and stderr contains `error Not implemented yet: status table`

#### Scenario: Deferred status table
- **WHEN** the user runs `wto status --format table` or `wto worktree status --format table`, on any stdout
- **THEN** exit status is 1 and stderr contains `error Not implemented yet: status table`, stdout is empty, and no process is started

#### Scenario: Terminal version
- **WHEN** stdout is a terminal and the user runs `wto version`
- **THEN** exit status is 1 and stderr contains `error Not implemented yet: version in a terminal`

### Requirement: Color and exit status of the implemented output
Help and error output SHALL follow the color rules of R-TTY-03. Every failure SHALL exit 1, including a failed write to stdout or stderr; the binary SHALL NOT exit 2 or end in a panic (R-STR-02).

#### Scenario: Color disabled
- **WHEN** `NO_COLOR=1`, `WTO_COLOR=never`, or `TERM=dumb` applies and the user runs `wto --help` or `wto asdasd`
- **THEN** the output contains no ANSI escape sequence

#### Scenario: Color forced
- **WHEN** `WTO_COLOR=always` and the user runs `wto --help` with stdout piped
- **THEN** stdout contains ANSI escape sequences

#### Scenario: Closed output
- **WHEN** the reader of stdout has closed the pipe before `wto --help` writes
- **THEN** the binary exits 1 without a panic message
