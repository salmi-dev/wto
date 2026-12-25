# rust-cli-terminal-output Specification

## Purpose

Defines the Rust `wto` binary's terminal (TTY-only) `version` output: the banner, the crate's own package version, and the dependency list distinguishing required tools (`git`, `gh`, `fzf`) from the optional `tmux`. Behavior is defined by the existing `rust-parity-*` requirements, referenced here by requirement ID, the same way `rust-cli-status-json` references them for `status`.

## Requirements

### Requirement: Terminal version output
`version`, `-v`, and `--version` (and their `worktree` forms), when stdout is a terminal, SHALL print the banner, `wto v<VERSION>` (the crate's own package version, independent of the shell `wto`'s `VERSION=` value), and a dependency list naming `git`, `gh`, and `fzf` as required and `tmux` as optional, per R-TTY-02. Color SHALL follow R-TTY-03: the color decision depends only on `WTO_COLOR`/`NO_COLOR`/`TERM`, never on whether stdout is a terminal.

#### Scenario: Terminal version banner and dependency list
- **WHEN** stdout is a pseudo-terminal and the user runs `wto version`, `wto -v`, or `wto --version`
- **THEN** stdout contains the banner, `wto v<VERSION>`, and a line naming each of `git`, `gh`, `fzf` as required and `tmux` as optional, and exit status is 0

#### Scenario: Color is independent of terminal detection
- **WHEN** stdout is a pseudo-terminal, `WTO_COLOR=never` is set, and the user runs `wto version`
- **THEN** stdout contains no ANSI escape sequence, and the same invocation with `WTO_COLOR=always` on piped (non-terminal) stdout contains ANSI escape sequences
