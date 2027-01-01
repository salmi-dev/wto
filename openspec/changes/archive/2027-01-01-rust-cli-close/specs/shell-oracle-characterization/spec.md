# Spec Delta

## MODIFIED Requirements

### Requirement: tmux and TTY coverage follows owner decision Option A
At the time issue #10 was applied, tmux session naming, creation, attach/switch, and kill were characterized through the recording `tmux` stub, and PTY-only IDs were assigned to later parity work. The later rewrite slices SHALL be allowed to transition those IDs to `existing` after their exact owner-assigned tests pass; the characterization rule SHALL NOT freeze their status permanently.

#### Scenario: PTY-only IDs untouched
- **WHEN** a later rewrite slice implements and verifies one of the formerly planned #13/#14 IDs
- **THEN** its status and exact test name may transition to `existing`, while the original #10 ownership boundary remains historical record

#### Scenario: No real tmux
- **WHEN** a characterization test of session naming or attach runs
- **THEN** the shim `tmux` is the stub, its calls are recorded, and `$TMUX_TMPDIR` contains no `tmux-*` socket directory afterwards
