# Proposal

## Why

Every Phase 1 command (#13 read-only, #14 mutating) delegates to `git`, `gh`, `fzf`, and `tmux`. Without one shared, safe way to run them, each command would re-decide argument handling, stream wiring, and how to tell "tool missing", "expected negative answer" (`git ls-remote` exit 2), "failed", and "user cancelled" (`fzf` exit 130) apart, and could leak credentials or corrupt JSON stdout. Issue #12 settles this once, before #13 starts.

## What Changes

- Add one process runner that is the only place in the crate that spawns a child, using `std::process::Command` with an argument vector and never a shell.
- Make each invocation state its working directory, environment, and stdin/stdout/stderr policy; nothing is implicit.
- Add a typed result model: success with preserved exit status and output, plus distinct typed failures for a missing executable, a configured expected-negative exit code, a configured cancellation exit code, any other nonzero exit, signal termination, and malformed output (representable by a parser or helper that sits on the runner's output).
- Keep errors safe: returned and user-facing errors carry no argument or environment values, no raw child diagnostics, and no credentials. Runner diagnostics never reach stdout, so JSON stdout stays clean.
- Add fake-child unit tests that exercise the runner against a tracked POSIX `sh` fixture executable that needs only `sh` built-ins and `dd`, plus two source-scan tests in `src/main/tests.rs` (single spawn point across `src/`, silent runner across `src/process/`).
- Treat stdin write `BrokenPipe` as benign (the child's exit status decides), join the writer thread after a successful wait (if waiting itself fails the writer handle is detached and may outlive the runner; there is no timeout or kill), and reject malformed invocations (NUL, bad environment names, out-of-range codes, bare program with no `PATH`) before spawn.

Out of scope (stays with other issues): any `wto` command behavior or user-facing message text (#13, #14), pre-mutation dependency checks, `gh`/`git` URL or output parsing, timeouts, killing or signalling children, retries, signal handlers, async runtimes, and replacing external tools with libraries (Phase 3). Cancellation is only a per-invocation exit-code mapping; a child ended by a signal is never inferred to be a user cancellation. The cancellation set is chosen deliberately by #13 per tool (the shell oracle treats any nonzero `fzf` exit, not only 130, as "No ... selected."). No new dependency is added; `std` only.

## Capabilities

### New Capabilities

- `process-runner`: how external tools are spawned: argv-only single spawn point, explicit working-directory, environment, and stdio policy, byte-preserving output capture, and no runner-managed termination.
- `process-error-model`: the typed outcome of a run (success and the distinct failure kinds), exit-status and output preservation, and the redaction rules for returned and user-facing errors.

### Modified Capabilities

None. `rust-parity-delegation` (R-DEL-01, R-DEL-02, R-DEL-05) and `rust-parity-terminal-io` (R-STR-01, R-STR-02, R-STR-04) already state the user-visible behavior that the runner must make possible. This change adds no user-visible behavior and does not alter those requirements; the commands in #13/#14 map the typed outcomes to the existing messages. Both new capabilities sit outside the `rust-parity-*` traceability namespace, like `rust-crate-baseline`.

## Impact

- New Rust process module tree in the existing `wto` binary crate: `src/process/mod.rs` (module docs + reexports), `src/process/invocation.rs` (policy + validation), `src/process/error.rs` (typed outcomes), `src/process/runner.rs` (single spawn path), and unit tests in `src/process/tests.rs`; plus source-scan tests in `src/main/tests.rs` loaded from `src/main.rs` via `#[cfg(test)] #[path = "main/tests.rs"] mod tests;`, and a tracked executable fixture under `test/fixtures/`.
- `Cargo.toml` and `Cargo.lock` unchanged: no dependency added.
- No change to the shell `wto`, the Bats suite, workflows, or release. The existing `Rust CI` runs the new tests through `cargo test --locked`.
- Unblocks #13 (blocked-by #12). Depends on #11 (closed).
