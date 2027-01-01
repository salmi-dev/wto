# Spec Delta

## MODIFIED Requirements

### Requirement: R-STR-04 Missing dependency
A command with a missing required tool SHALL fail with `Missing dependency: <tool>. Run 'wto version' to check dependencies.` and exit 1. Required-by-path tools fail before mutation (`git`, `gh`, `fzf`). Optional `tmux` in `new`/`create` is checked at the requested session step (D11); if reached after successful git mutation, failure happens there and created git state remains (R-SAF-06).

Status: BASELINE + D11 clarification.

Verification:
- T-STR-04a · existing
- T-STR-04b · existing
- T-STR-04c · planned #14

#### Scenario: Missing fzf
- **WHEN** the user runs `wto close` with no selector and `fzf` is not installed
- **THEN** the command fails with `Missing dependency: fzf. Run 'wto version' to check dependencies.` and removes nothing