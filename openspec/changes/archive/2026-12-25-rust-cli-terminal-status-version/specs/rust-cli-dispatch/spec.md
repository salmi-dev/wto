# Spec Delta

## REMOVED Requirements

### Requirement: Temporary errors for deferred behavior
**Reason**: `status` (every format and entry point) and `version` (every stdout mode) are now fully implemented by `rust-cli-status-json`'s table-rendering addition and the new `rust-cli-terminal-output` capability; the blanket "deferred behavior" requirement that covered them, alongside the still-deferred mutating commands, is replaced by a requirement scoped to only the mutating commands that remain deferred.
**Migration**: The "Default command" scenario (bare `wto` on a terminal) is now covered by `rust-cli-status-json`'s "Default follows the terminal" scenario. The "Deferred status table" scenario (`--format table`) is now covered by `rust-cli-status-json`'s "Table on request regardless of stdout" scenario. The "Terminal version" scenario is now covered by `rust-cli-terminal-output`'s "Terminal version banner and dependency list" scenario. The "Deferred command" scenario (mutating commands) continues under the new "Temporary errors for deferred mutating commands" requirement below.

## ADDED Requirements

### Requirement: Temporary errors for deferred mutating commands
Until implemented, a recognized mutating command SHALL fail with `error Not implemented yet: <command>` on stderr, empty stdout, and exit 1, without starting a process or changing files. This covers `init`, `clone`, `new`, `create`, `tmux`, `close`, and their `worktree` forms. `status` (every format and entry point) and `version` (every stdout mode) are fully implemented and are no longer deferred.

#### Scenario: Deferred command
- **WHEN** the user runs `wto new -y feat/x`
- **THEN** exit status is 1, stderr contains `error Not implemented yet: new`, no process is started, and no file changes
