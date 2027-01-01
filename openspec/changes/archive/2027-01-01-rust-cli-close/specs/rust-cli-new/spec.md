# Spec Delta

## MODIFIED Requirements

### Requirement: this slice leaves create and close deferred
This historical `new` capability requirement describes the scope of the `rust-cli-new` slice when it was applied: that slice did not implement `create` or `close`. It SHALL NOT require those commands to remain deferred after their own later capability slices implement them; current deferred status is owned by `rust-cli-dispatch`.

#### Scenario: unchanged deferred peers
- **WHEN** a later approved capability implements `create` or `close`
- **THEN** the `rust-cli-new` capability no longer claims that peer remains deferred, and `rust-cli-dispatch` owns its current state
