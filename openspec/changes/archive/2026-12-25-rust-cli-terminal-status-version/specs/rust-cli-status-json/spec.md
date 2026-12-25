# Spec Delta

## ADDED Requirements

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
