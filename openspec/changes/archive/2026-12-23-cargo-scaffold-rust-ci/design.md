# Design

## Context

See `proposal.md` for motivation. Constraints:

- `ci.yml` on `next` ignores pull requests into `next` and runs on pushes to `main` only. `auto-release.yml` listens for a successful workflow named `CI`.
- `mise.toml` pins Bats, ShellCheck, shfmt, and pi, but no Rust. It must not change, and the separate `main` worktree has its own uncommitted edit of it.
- `AGENTS.md` applies to new workflows: no Python, and added `run:` shell must be POSIX, formatted, and lint-clean.
- The Bats harness tests the shell `wto` unless `WTO_TEST_BIN` is set.
- D9: Linux x86_64 mandatory; macOS only once native CI passes; Windows excluded.

## Goals / Non-Goals

**Goals:**

- The smallest crate that gives #12 a buildable, lintable, testable target.
- The same toolchain locally and in CI, from one repository file.

**Non-Goals:**

- Any CLI behavior, dependency, or module layout (#12, #13).
- Running Bats against the Rust binary (from #13, when there is behavior to compare).
- A separate MSRV job, a macOS or Windows job, build caching, release artifacts.
- CI automation of the wider repository shell policy (`shfmt`, no-Python scan, bashism denylist over the whole script inventory). The #9 change noted it as a follow-up to do "with #11", but it is not in this change's scope or in #11's stated acceptance; it stays manual.
- Branch protection for `next` (owner setting).

## Decisions

### Toolchain and MSRV: 1.100.1 for both

`rust-toolchain.toml` sets `channel = "1.100.1"`, `profile = "minimal"`, `components = ["rustfmt", "clippy"]`. `Cargo.toml` sets `rust-version = "1.100.1"` and `edition = "2024"`.

1.100.1 is the current stable release (checked 2026-12-22 against `static.rust-lang.org/dist/channel-rust-stable.toml`). The project has no earlier Rust support policy, and `wto` is to be shipped as a binary, so no consumer needs to compile it with an older compiler. Declaring the MSRV equal to the pin claims only what CI verifies. Upgrades are explicit commits that change both values.

Alternatives: a floating `stable` channel (new lints could break `next` without a commit); an older MSRV such as 1.85, the first edition-2024 release (unverified without a second CI job); adding Rust to `mise.toml` (that file must not change, and rustup reads the toolchain file natively).

### Crate at the repository root

`Cargo.toml` (package and binary `wto`, `publish = false`, no dependencies), `src/main.rs` with an empty `main`, `Cargo.lock`, and `/target/` in `.gitignore`. The version is `0.0.0`: the scaffold is not a release, and the release version source is decided by #23/#24. A root crate does not collide with the `wto` script, because builds go to `target/`.

Alternative: a subdirectory or workspace; nothing yet needs more than one package.

### One new workflow with two jobs

`.github/workflows/rust-ci.yml`, `name: Rust CI`, `on.pull_request.branches: [next]`, `on.push.branches: [next]`, `permissions: contents: read`, both jobs on `ubuntu-latest` (x86_64):

- `rust`: checkout; `rustup toolchain install` (installs what `rust-toolchain.toml` names, using the runner's rustup); `cargo fmt --all -- --check`; `cargo clippy --locked --all-targets -- -D warnings`; `cargo test --locked`.
- `shell-oracle`: checkout; `jdx/mise-action@v5` with `install_args: bats shellcheck`; `sh -n wto`; `shellcheck wto`; the two smoke commands; `bats test`.

Separate jobs report Rust and shell failures independently.

Alternatives: extending `ci.yml` (forbidden, and it feeds auto-release); a third-party Rust toolchain action (rustup already reads the pin); `apt-get` for Bats and ShellCheck as in `ci.yml` (versions would differ from the `mise.toml` pins that local validation uses). `install_args` avoids installing pi.

## Risks / Trade-offs

- [The runner's rustup is too old to install from the toolchain file without arguments] → the first PR run shows it; name the channel and components in the step.
- [`jdx/mise-action` is a third-party action] → read-only permissions; it is the maintainers' own action for reading `mise.toml`.
- [The Bats suite has only been run locally, not on a GitHub runner] → the pull request run is the check; fix environment assumptions before merge, not by skipping tests.
- [`next` has no ruleset, so a failing run does not block merging] → reviewers check the run; branch protection is left to the owner.
- [A crate that does nothing exits 0 as `wto`] → it is not published or installed.

## Migration Plan

Merge into `next`; the workflow is active from that pull request on. Rollback is reverting the merge commit; `main` is never affected.
