# Spec Delta

## MODIFIED Requirements

### Requirement: this slice does not wire new/create/close session behaviors
This historical requirement records that the standalone tmux slice did not implement `new`/`create` session-flag or prompt wiring, nor `close` kill ordering/revalidation. It SHALL NOT require those later command-specific behaviors to remain unimplemented after their own capability slices land; current behavior is owned by those command capabilities.

#### Scenario: new/create/close remain out of scope here
- **WHEN** a later command capability implements its own session-specific behavior
- **THEN** the standalone tmux capability continues to supply shared session primitives but no longer claims that command behavior is unchanged or deferred
