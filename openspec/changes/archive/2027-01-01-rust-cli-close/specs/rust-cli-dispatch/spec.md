# Spec Delta

## MODIFIED Requirements

### Requirement: Temporary errors for deferred mutating commands
All recognized mutating commands are implemented in this stage: `init`, `clone`, `new`, `create`, `tmux`, and `close` (including their supported `worktree` forms). No recognized mutating command SHALL return the temporary `Not implemented yet` outcome.

#### Scenario: Deferred command
- **WHEN** the user runs `wto close` outside a managed repository
- **THEN** the command enters close behavior and fails with the managed-repository requirement, not `Not implemented yet: close`
