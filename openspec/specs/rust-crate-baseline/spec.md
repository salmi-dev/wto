# rust-crate-baseline Specification

## Purpose

Defines the reproducible build inputs and quality gates of the Rust crate that will replace the shell `wto`. It is outside the `rust-parity-*` traceability namespace and defines no CLI behavior.

## Requirements

### Requirement: Pinned stable toolchain equals the MSRV
The repository SHALL pin one exact stable Rust release, including the formatter and linter components, and the crate SHALL declare that same release as its minimum supported Rust version (MSRV). The initial release is 1.100.1.

#### Scenario: Toolchain selected from the repository
- **WHEN** a Cargo command is run at the repository root through rustup without a toolchain override
- **THEN** it uses Rust 1.100.1 with the formatter and linter available

#### Scenario: Pin and MSRV stay together
- **WHEN** the toolchain pin and the crate's declared MSRV are compared
- **THEN** both name 1.100.1

### Requirement: Locked dependency resolution
The repository SHALL contain a `Cargo.lock` that matches the crate manifest, and verification builds and tests SHALL fail instead of rewriting it.

#### Scenario: Lockfile matches
- **WHEN** `cargo test --locked` runs on a clean checkout
- **THEN** it succeeds and leaves `Cargo.lock` unchanged

#### Scenario: Stale lockfile
- **WHEN** the manifest requires a resolution that `Cargo.lock` does not record
- **THEN** the locked command fails

### Requirement: Crate passes its quality gates
The crate SHALL pass the format check, Clippy over all targets with warnings denied, and the locked test run with the pinned toolchain.

#### Scenario: Clean crate
- **WHEN** the three checks run on the repository
- **THEN** each exits 0

#### Scenario: Lint warning
- **WHEN** the crate source raises a compiler or Clippy warning
- **THEN** the Clippy check exits non-zero

### Requirement: Scaffold leaves the shell tool in place
Adding the crate SHALL NOT change the shell `wto`, what is released, or how `wto` is installed, and the crate SHALL NOT be publishable to a package registry.

#### Scenario: Shell path unaffected
- **WHEN** the shell smoke commands and Bats suite run after the crate is added, with no binary override
- **THEN** they exercise the shell `wto` and pass
