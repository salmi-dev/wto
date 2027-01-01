# Spec Delta

## MODIFIED Requirements

### Requirement: Temporary errors for deferred mutating commands
Until implemented, a recognized mutating command SHALL fail with `error Not implemented yet: <command>` on stderr, empty stdout, and exit 1, without starting a process or changing files.

In this stage, only `close` and `worktree close` remain deferred. `status`, `version`, `init`, `clone`, `tmux`, `new`, and `create` are implemented (including `worktree` aliases).

#### Scenario: Deferred command
- **WHEN** the user runs `wto close -y feature/x`
- **THEN** exit status is 1, stderr contains `error Not implemented yet: close`, no process is started, and no file changes