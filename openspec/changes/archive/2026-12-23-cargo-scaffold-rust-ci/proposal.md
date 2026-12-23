# Proposal

## Why

`next` has no Rust crate and no automated CI: the legacy shell workflow skips it. Issue #11 must land both before Rust implementation starts at #12, so that `next` is gated for Rust and shell-oracle regressions.

## What Changes

- Add a minimal root Cargo crate (binary `wto`, no dependencies, no CLI behavior, not publishable) with a committed `Cargo.lock`.
- Pin the toolchain and MSRV to the same stable release, **Rust 1.100.1** (rationale in `design.md`).
- Add a separate workflow, `Rust CI` (`.github/workflows/rust-ci.yml`), for pull requests into `next` and pushes to `next`:
  - Rust checks: format check, Clippy with `-D warnings`, `cargo test --locked`.
  - Shell-oracle checks against the shell `wto`: `sh -n`, ShellCheck, help/version smoke commands, and the Bats suite.
- Ignore Cargo build output in `.gitignore`, and update the README sentence that says `next` has no automated CI.
- Platforms (D9): Linux x86_64 is required and is the only platform checked. macOS is not claimed as supported until native macOS CI passes; this change adds no macOS job. Windows is excluded.

Unchanged: `.github/workflows/ci.yml`, `.github/workflows/auto-release.yml`, `mise.toml`, the shell `wto`, and its tests.

## Capabilities

### New Capabilities

- `rust-crate-baseline`: the Rust crate's reproducible build inputs (toolchain pin, MSRV, lockfile, quality commands).
- `next-branch-ci`: the automated checks that gate `next`, their triggers, supported platforms, and isolation from the release path.

### Modified Capabilities

None.

## Impact

- New: `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `src/main.rs`, `.github/workflows/rust-ci.yml`.
- Edited: `.gitignore`, `README.md`.
- Developers need Rust 1.100.1 to build the crate; `wto` users are unaffected (no release or install change).
- Unblocks #12. Out of scope: process runner and parity commands (#12 onward), release versioning and artifacts (#23, #24), and any change on `main`.
