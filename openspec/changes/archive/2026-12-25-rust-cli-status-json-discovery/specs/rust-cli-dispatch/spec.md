# Spec Delta

## MODIFIED Requirements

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
