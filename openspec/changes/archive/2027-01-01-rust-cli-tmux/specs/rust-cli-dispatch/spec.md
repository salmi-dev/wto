# Spec Delta

## MODIFIED Requirements

### Requirement: Temporary errors for deferred mutating commands
Until implemented, a recognized mutating command SHALL fail with `error Not implemented yet: <command>` on stderr, empty stdout, and exit 1, without starting a process or changing files. This covers `new`, `create`, `close`, and their `worktree` forms. `status` (every format and entry point), `version` (every stdout mode), `init` (bare and `worktree`), `clone` (bare and `worktree`), and `tmux` (bare and `worktree`) are fully implemented and are no longer deferred.

#### Scenario: Deferred command
- **WHEN** the user runs `wto new -y feat/x`
- **THEN** exit status is 1, stderr contains `error Not implemented yet: new`, no process is started, and no file changes
