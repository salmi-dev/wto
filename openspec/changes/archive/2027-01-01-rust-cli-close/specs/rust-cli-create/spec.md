# Spec Delta

## MODIFIED Requirements

### Requirement: this slice leaves close deferred
This historical `create` capability requirement describes the scope of the `rust-cli-create` slice when it was applied: that slice did not implement `close`. It SHALL NOT require `close` to remain deferred after the later close capability implements it; current deferred status is owned by `rust-cli-dispatch`.

#### Scenario: unchanged deferred close
- **WHEN** the approved close capability implements `close` and `worktree close`
- **THEN** the `rust-cli-create` capability no longer claims that close remains deferred, and `rust-cli-dispatch` owns its current state
