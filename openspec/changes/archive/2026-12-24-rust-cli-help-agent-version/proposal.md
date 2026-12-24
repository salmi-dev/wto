# Proposal

## Why

The Rust binary has an empty `main`, so it cannot run any part of the `wto` command line. Issue #13 (read-only parity) needs a small first slice that needs no repository, external tool, or terminal, so that dispatch, output streams, color, and exit codes are settled before status and discovery are built on them.

## What Changes

- The Rust binary gains top-level help (`-h`, `--help`), the agent guide (`agent`), and non-terminal version output (`version`, `-v`, `--version`).
- `worktree version` and `worktree agent` behave exactly as the bare commands.
- Unknown commands and unknown `worktree` subcommands print the error plus the compact usage hint.
- `init a b` and `agent x` fail with the contract usage errors. Every failure exits 1.
- Leading `-y`/`--yes`, `-f`/`--force`, and `--` are accepted and have no effect on the implemented commands.
- Recognized commands that are not implemented yet fail with an explicit "not implemented yet" error and start no process. This is temporary and applies to the unreleased Rust binary only.
- Color control (`WTO_COLOR`, `NO_COLOR`, `TERM`) applies to the output added here.

Out of scope, left for later #13 changes: `status` (including the default command), base directory discovery, the status table and JSON, `gh` and `tmux` enrichment, and terminal (PTY) behavior of `status` and `version`. All mutating commands stay with #14.

No behavior change to the signed `rust-parity-*` requirements: their `Status:` prose stays unchanged, while task 4.3 updates Verification statuses and the traceability matrix for test IDs this slice fully implements, as required by R-TRC-04. The shell `wto`, CI, and releases are not modified. T-GRM-02a is **not** completed by this change, because `status -y` needs the status grammar.

## Capabilities

### New Capabilities

- `rust-cli-dispatch`: what the Rust binary does with a command line while parity is delivered in stages: which commands work, how the others fail, and the exit and stream rules. Behavior is defined by the existing `rust-parity-*` requirements, which this capability references by ID.

### Modified Capabilities

None.

## Impact

- Code: `src/main.rs` and a new `src/cli/` module; `src/process/` is unchanged and unused by this slice.
- Tests: Rust unit tests for the dispatcher and a new `test/cli_dispatch.bats` that runs against both the shell and the Rust binary.
- Dependencies: adds `clap` to `Cargo.toml` as a new, exactly pinned dependency (required by D3/#13 to configure exit 1 and the exact error text instead of clap's defaults); `Cargo.lock` gains its resolved tree.
- Users: none. The shell `wto` remains the released tool.

## Traceability

| Contract requirement | Test IDs addressed by this change |
|---|---|
| R-GRM-01 | T-GRM-01b (only the `version` and `agent` part) |
| R-GRM-02 | none completed (leading flags accepted before implemented commands only) |
| R-GRM-07 | T-GRM-07e |
| R-GRM-08 | T-GRM-08a, T-GRM-08b |
| R-GRM-09 | T-GRM-09a, T-GRM-09b, T-GRM-09c |
| R-TTY-02 | T-TTY-02a, T-TTY-02b (T-TTY-02c deferred: terminal `version` stays an explicit "not implemented yet" error here, not the banner/dependency-list output; no parity is claimed for T-TTY-02c) |
| R-TTY-03 | T-TTY-03a, T-TTY-03b, T-TTY-03c, each only for the help/agent/version/error output added here (not the status table of T-TTY-03d) |
| R-STR-01, R-STR-02, R-STR-03 | T-STR-03a; T-STR-02d and T-STR-03b only for the paths added here |
