# rust-cli-status-json Specification

## Purpose

Defines the Rust `wto` binary's `status` behavior once base-directory discovery and JSON output are implemented: which entry points produce the JSON document, and how discovery, `gh` PR enrichment, and `tmux` session lookup behave. Behavior is defined by the existing `rust-parity-*` requirements, referenced here by requirement ID, the same way `rust-cli-dispatch` references them for the dispatcher.

## Requirements

### Requirement: Base directory discovery
`status` (every entry point: bare `wto`, `wto status`, `wto worktree`, `worktree status`, any `--format`) SHALL locate the managed base directory per R-LAY-01 before anything else. Discovery's own `git rev-parse --git-common-dir` fallback query MAY run; when discovery fails outside any managed repository, the command SHALL fail with exit 1 and `Run this inside a managed worktree or a directory containing .bare.`, and SHALL run no worktree enumeration, `gh`, or `tmux` query afterward.

#### Scenario: Discovery succeeds from multiple locations
- **WHEN** `status` runs from the base directory itself, from a nested subdirectory of a worktree, or through a symlinked path to either
- **THEN** every invocation reports the same `baseDir`

#### Scenario: Discovery outside a managed repository
- **WHEN** the user runs `wto status` in an unrelated directory
- **THEN** the command fails with exit 1 and `Run this inside a managed worktree or a directory containing .bare.`; discovery's own git query may have run, but no worktree enumeration, `gh`, or `tmux` query runs afterward

### Requirement: JSON status entry points
`status --format json`, bare/default `status` (`wto`, `wto status`, `wto worktree`, `worktree status`) when stdout is not a terminal, and `--format json` given explicitly regardless of whether stdout is a terminal, SHALL each produce the single-line JSON document of R-JSN-01: `baseDir` then `worktrees`, in that key order, `worktrees` being `[]` with no worktrees and otherwise in `git worktree list` order excluding the bare repository.

#### Scenario: Every JSON entry point agrees
- **WHEN** a managed repository with two worktrees is queried through `wto status --format json`, through `wto` with stdout piped, and through `wto worktree status --format json`
- **THEN** each produces the identical single-line JSON document

### Requirement: Worktree object keys, types, and the nested-current scenario
Each `worktrees[]` element SHALL contain exactly the twelve keys of R-JSN-02, in the documented order and types, with values following R-JSN-03. In particular, `current` SHALL be `true` only for the one worktree object whose path is the process working directory or an ancestor of it, including when the working directory is a subdirectory nested below the worktree root.

#### Scenario: Current from a nested subdirectory
- **WHEN** the user runs `wto status --format json` from a subdirectory two levels below one worktree's root
- **THEN** exactly that worktree's object has `"current":true` and every other worktree's object has `"current":false`

### Requirement: String escaping and validity
String values in the JSON document SHALL be valid JSON per R-JSN-04: the canonical short escapes `\\`, `\"`, `\t`, `\r`, `\n` for backslash, double quote, tab, carriage return, and newline, and the six-character lowercase `\u00xx` escape for every other control character U+0000 through U+001F. Parsing the output SHALL yield the original value.

#### Scenario: Quote and backslash in a value
- **WHEN** a worktree path or branch name contains a double quote or a backslash
- **THEN** the emitted JSON parses and the decoded value equals the original

#### Scenario: Every remaining control character
- **WHEN** a string value contains a control character other than backslash, double quote, tab, carriage return, or newline
- **THEN** the emitted JSON contains the lowercase `\u00xx` escape for it, parses, and the decoded value equals the original

### Requirement: Read-only gh PR enrichment
`status` (every entry point above) SHALL look up PRs via `gh pr list --state all --limit 100`, scoped per the already-signed R-DEL-03 `--repo` derivation when derivable, matching a worktree by local branch or `pr/` head name, per R-JSN-05. Absence or failure of `gh` SHALL NOT fail `status`; `pr`, `prState`, and `prUrl` SHALL fall back per R-JSN-03.

#### Scenario: Matching PR populates fields
- **WHEN** a stub `gh pr list` reports one PR matching a worktree's branch
- **THEN** that worktree's `pr`, `prState`, and `prUrl` are populated and no other worktree's PR fields change

#### Scenario: gh absent or failing
- **WHEN** `gh` is not on `PATH`, or `gh pr list` exits non-zero
- **THEN** `status` still exits 0 and every PR field uses the R-JSN-03 fallback

#### Scenario: gh argv carries repo scoping and state/limit
- **WHEN** `remote.origin.url` is an SSH form (`git@host:o/r.git`), an HTTPS form (`https://host/o/r.git`), a path-like value, and a single-segment value with no derivable repository
- **THEN** each `gh pr list` invocation includes `--state all --limit 100`, plus `--repo <derived-path>` for the three derivable forms (per R-DEL-03's rule) and no `--repo` flag for the single-segment form

### Requirement: Read-only tmux session lookup
`status` SHALL report, for each worktree, whether a `tmux` session is associated with its path, per R-DEL-08, leaving the field `-` when `tmux` is absent or reports nothing, and SHALL NOT create, kill, or otherwise mutate any `tmux` session while doing so.

#### Scenario: tmux absent
- **WHEN** `tmux` is not on `PATH`
- **THEN** `wto status --format json` exits 0 and every session field is `-`

#### Scenario: tmux reports a session
- **WHEN** a stub `tmux` reports a session for one worktree's path
- **THEN** that worktree's session field holds the session name and no `tmux` command that creates or kills a session is run

### Requirement: Status is read-only
`status`, through every entry point above, SHALL NOT create, modify, or delete any worktree, branch, remote, session, or tracked file, per R-SAF-07, now that it performs real discovery and repository reads instead of only the deferred outcome.

#### Scenario: Repository is unchanged
- **WHEN** the user runs `wto status --format json` against a fixture repository
- **THEN** the fixture's worktrees and refs are identical before and after, and stderr is empty on a healthy fixture (R-STR-01)

### Requirement: status missing dependency tolerance
`status` SHALL NOT require `gh` or `tmux` to be present (R-STR-04); their absence SHALL be handled by the fallbacks above, not by a `Missing dependency` failure.

#### Scenario: gh absent, status still succeeds
- **WHEN** `gh` is not on `PATH` and the user runs `wto status --format json`
- **THEN** the command exits 0 with no PR data, and no `Missing dependency: gh` error is printed

### Requirement: Status format validation
`status` SHALL validate `--format` per R-GRM-03: a missing value fails with `Missing value for --format.`; an unrecognized value fails with `Invalid format: <value>. Expected table or json.`; an unrecognized option fails with `Unknown status option: <opt>`; each on stderr with exit 1 and no mutation.

#### Scenario: Invalid format value
- **WHEN** the user runs `wto status --format yaml`
- **THEN** the command fails with exit 1 and stderr contains `Invalid format: yaml. Expected table or json.`, and nothing is read or changed beyond the failed argument parse

### Requirement: status --help
`status --help` (and `worktree status --help`) SHALL print, on stdout with exit 0, a usage line for the accepted `--format table|json` option and the `-h`/`--help` flag (R-GRM-03). It SHALL NOT render an actual status table and SHALL start no `git`, `gh`, or `tmux` process.

#### Scenario: status help text and exit
- **WHEN** the user runs `wto status --help` or `wto worktree status --help`
- **THEN** exit status is 0, stdout contains a usage line mentioning `--format table|json`, and no `git`, `gh`, or `tmux` process is started

### Requirement: Status table entry points
`status --format table` (every entry point) and bare/default `status` when stdout is a terminal SHALL each produce the banner and box-drawing table of R-JSN-06.

#### Scenario: Table on request regardless of stdout
- **WHEN** the user runs `wto status --format table` with stdout piped to a file
- **THEN** stdout contains the banner and the box-drawing table, not the JSON document

#### Scenario: Default follows the terminal
- **WHEN** stdout is a pseudo-terminal and the user runs `wto`, `wto status`, or `wto worktree`, with no `--format`
- **THEN** stdout contains the box-drawing table; the identical invocation with stdout piped instead produces the JSON document

### Requirement: Explicit format overrides the terminal default
Explicit `--format` SHALL override the terminal/pipe default of R-TTY-01 in both directions.

#### Scenario: Explicit format overrides the terminal default
- **WHEN** stdout is a pseudo-terminal and the user runs `wto status --format json`, or stdout is piped and the user runs `wto status --format table`
- **THEN** the explicit format is produced in both cases, not the terminal-driven default

### Requirement: Table rendering shares typed status data with the JSON pipeline
The table renderer SHALL consume the same in-memory worktree records that this capability's JSON assembly already produces, rather than parsing the rendered JSON document back into data.

#### Scenario: One discovery and enumeration pass, consistent values
- **WHEN** `wto status --format table` runs against a fixture with worktrees that would also be reported by `wto status --format json`
- **THEN** exactly one `git worktree list`, one `gh pr list` (when reached), and one `tmux` session query are issued, and every value shown in the table (branch, remote branch, state, ahead/behind counts) matches the value the JSON document would report for the identical fixture
