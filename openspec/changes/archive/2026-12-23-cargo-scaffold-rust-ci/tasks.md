# Tasks

Rust is not installed by `mise.toml`; run Cargo locally as `mise x rust@1.100.1 -- cargo ...` without editing that file.

## 1. Crate and toolchain

- [x] 1.1 Add `rust-toolchain.toml` (channel 1.100.1, minimal profile, rustfmt and clippy); verify `mise x rust@1.100.1 -- rustc --version` at the root reports 1.100.1 and `cargo fmt --version` and `cargo clippy --version` run.
- [x] 1.2 Add `Cargo.toml` (name `wto`, version 0.0.0, edition 2024, `rust-version = "1.100.1"`, `publish = false`, no dependencies), `src/main.rs`, a generated `Cargo.lock`, and `/target/` in `.gitignore`; verify `cargo test --locked` passes, `git status` shows no `target/` entry, and `Cargo.lock` is not ignored.
- [x] 1.3 Verify the gates: `cargo fmt --all -- --check` and `cargo clippy --locked --all-targets -- -D warnings` exit 0; in a scratch clone, an unused variable makes Clippy fail and a changed package version makes `cargo test --locked` fail.

## 2. Rust CI workflow

- [x] 2.1 Add `.github/workflows/rust-ci.yml` with the name, triggers, permissions, and `rust` and `shell-oracle` jobs from `design.md`; verify `mise x actionlint -- actionlint .github/workflows/rust-ci.yml` passes and the file has no workflow name `CI` and no job name "Shell validation and Bats tests".
- [x] 2.2 Check the workflow's `run:` shell against `AGENTS.md` (extract it to a temporary script); verify `sh -n`, `shfmt -ln posix -ci -d`, `shellcheck -s sh`, the bashism denylist, and the no-Python check all pass.
- [x] 2.3 Update the README paragraph that says `next` has no automated CI to describe `Rust CI` and the Rust 1.100.1 requirement; verify with `git diff README.md`.

## 3. Integration checks

- [x] 3.1 Run the shell-oracle commands locally with the `mise.toml` versions (`sh -n wto`, `shellcheck wto`, both smoke commands, `bats test`) after a Cargo build; verify all pass.
- [x] 3.2 Verify scope: `git diff --exit-code "$(git merge-base HEAD origin/next)" -- .github/workflows/ci.yml .github/workflows/auto-release.yml mise.toml wto test` exits 0.

## Workflow follow-up

- After approval and archive, open the draft PR into `next` (`Refs #11`) and confirm both `Rust CI` jobs pass and no `CI` or `Auto Release` run appears.
- After merge, confirm the push-to-`next` run passes.
