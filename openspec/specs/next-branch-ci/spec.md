# next-branch-ci Specification

## Purpose

Defines the automated checks that gate the `next` rewrite branch for both the Rust crate and the shell oracle, without affecting the `main` release path. It is outside the `rust-parity-*` traceability namespace.

## Requirements

### Requirement: CI runs for next
A dedicated workflow SHALL run for every pull request whose base is `next` and for every push to `next`, without path filtering. It SHALL NOT be triggered by pushes to other branches or by pull requests with another base.

#### Scenario: Pull request into next
- **WHEN** a pull request with base `next` is opened or updated
- **THEN** the workflow runs both the Rust checks and the shell-oracle checks

#### Scenario: Push to next
- **WHEN** a commit is pushed or merged to `next`
- **THEN** the workflow runs both the Rust checks and the shell-oracle checks

### Requirement: Rust checks gate the workflow
The workflow SHALL run the format check, Clippy over all targets with warnings denied, and `cargo test --locked`, using the repository's pinned toolchain, and SHALL fail when any of them fails.

#### Scenario: A Rust check fails
- **WHEN** the source is unformatted, raises a warning, has a failing test, or does not match the lockfile
- **THEN** the workflow run fails

### Requirement: Shell oracle checks gate the workflow
The workflow SHALL check the shell `wto` with `sh -n`, ShellCheck, the `--help` and `version` smoke commands, and the Bats suite, using the Bats and ShellCheck versions pinned in `mise.toml`, and SHALL fail when any of them fails.

#### Scenario: Shell regression on next
- **WHEN** a change breaks the syntax, lint, smoke commands, or a Bats test of the shell `wto`
- **THEN** the workflow run fails

### Requirement: CI is isolated from the release path
The workflow SHALL NOT be named `CI`, SHALL NOT use the job name "Shell validation and Bats tests", and SHALL have read-only repository access. The legacy CI and auto-release workflows SHALL remain unchanged.

#### Scenario: Successful run on next
- **WHEN** the workflow succeeds on a push to `next`
- **THEN** no auto-release run is started and nothing is committed, tagged, or published

### Requirement: Platform coverage
The workflow SHALL require success on Linux x86_64. macOS SHALL NOT be declared supported until native macOS CI passes. Windows SHALL NOT be built or tested.

#### Scenario: Required platform
- **WHEN** the workflow runs
- **THEN** its Rust and shell-oracle checks execute on Linux x86_64, and no Windows or macOS job runs
