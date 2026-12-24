# Tasks

## 1. Dependency and dispatcher

- [x] 1.1 Check the candidate `clap` release's declared MSRV against `rust-toolchain.toml` (`1.100.1`); add it to `Cargo.toml` as a new, exactly pinned dependency (no caret/range), run `cargo build` to update `Cargo.lock`, then verify `cargo build --locked` and `cargo tree -p clap` use only that pinned version; run `cargo fmt --all -- --check` and `cargo clippy --locked --all-targets -- -D warnings` and verify both exit 0
- [x] 1.2 Add `src/cli/` with a `clap::Command` built from leading flags, the command word, and the `worktree` subcommand, dispatched via `try_get_matches_from` (never `get_matches`, which exits on its own); map every `clap::Error` to this contract's stderr text and exit 1 instead of clap's default help/version output and its exit-2 usage error, and add the R-TTY-03 color policy; verify with unit tests for each `WTO_COLOR`, `NO_COLOR`, and `TERM` case (including unset `TERM`) and for a clap parse error, asserting exit 1 and the contract wording, never clap's own text or exit 2
- [x] 1.3 Add leading-flag handling, unknown command and `worktree` subcommand errors with the compact hint, the `init a b` and `agent x` errors, and the deferred-command outcome; verify with unit tests covering every bare and `worktree` command word, `--`, an empty command word, and a non-UTF-8 argument, all without a panic and with exit 1
- [x] 1.4 Wire `src/main.rs` to the dispatcher with fallible writes; verify that `cargo run --locked -- asdasd` exits 1 and that piping `--help` into an already closed reader exits 1 without a panic message

## 2. Help, agent guide, and version

- [x] 2.1 Add the help and agent texts copied from the shell; verify that with `WTO_COLOR=never` the Rust `--help`, `agent`, and unknown-command output match the shell `wto` output, apart from the version number (`diff`)
- [x] 2.2 Add non-terminal `version`, `-v`, `--version`, the `worktree version` and `worktree agent` aliases, and the terminal deferred case; verify with unit tests for both values of the terminal flag and for alias equality
- [x] 2.3 Add Rustdoc for the new module and its public items; verify `RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc --locked --no-deps` exits 0

## 3. Parity tests

- [x] 3.1 Add `test/cli_dispatch.bats` with shell-compatible cases named with their IDs (T-GRM-01b for `version` and `agent`, T-GRM-07e, T-GRM-09c, T-TTY-03a–03c, T-STR-03b); verify it passes against the shell `wto` and passes `shfmt -ln bats` and `shellcheck -s bats` with no findings
- [x] 3.2 Build the binary and run, with `WTO_TEST_BIN="$PWD/target/debug/wto"` and `WTO_TEST_EXPECTED_VERSION=0.0.0`, `test/cli_dispatch.bats` and `test/wto.bats` filtered to the version, `--version`, help, unknown command, unknown worktree command, and agent guide tests; verify all selected tests pass and that six `wto.bats` tests were selected

## 4. Integration checks

- [x] 4.1 Run `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`; verify each exits 0 and that `Cargo.lock` only gained the pinned `clap` tree from task 1.1 (no further drift)
- [x] 4.2 Run `mise x -- bats test`, the two shell smoke commands, and the AGENTS.md no-Python check; verify all pass
- [x] 4.3 Run `openspec validate rust-cli-help-agent-version --strict`; update the Verification entries in `openspec/specs/rust-parity-cli-grammar/spec.md` and `openspec/specs/rust-parity-terminal-io/spec.md` from `planned #13` to `existing "<exact test name>"` for each test ID this change actually implements and passes (e.g. T-GRM-07e, T-GRM-09c, T-TTY-03a, T-TTY-03b, T-TTY-03c), leaving every other requirement's `Status:` line and prose, and any test ID only partially covered here (T-GRM-01b, T-TTY-02c, T-STR-02d, T-STR-03b), unchanged; regenerate the matrix in `openspec/specs/rust-parity-traceability/spec.md` to match (R-TRC-04); verify `git diff openspec/specs/` touches only those Verification lines and their matrix rows, and that `wto` did not change

## Workflow follow-up

- Later #13 changes replace the deferred `status` and terminal `version` arms and update the contract verification statuses and matrix.
- Archive this change after review.
