# Design

## Context

The crate is a binary-only scaffold (`src/main.rs` is `fn main() {}`, no dependencies, Rust 1.100.1, edition 2024, `cargo clippy ... -D warnings` in `Rust CI`). Linux x86_64 is the required platform (D9). Existing contracts the runner must serve without changing: R-DEL-01 (argv-only, literal values), R-DEL-02 (child stderr visible, wrapper reports `exit <N>`), R-DEL-05 (fzf cancel exit 130 maps to "No ... selected."), R-STR-01 (stdout carries data only), R-STR-02 (`Failed to <action> (exit <N>).`), R-STR-04 (missing tool reported before mutation), and T-DEL-02d (`ls-remote` exit 2 versus other failures). See `proposal.md` for motivation and the requirement text in `specs/process-runner` and `specs/process-error-model`.

## Goals / Non-Goals

**Goals:**
- One spawn point and one result type that #13/#14 use for all four tools.
- Errors that are safe to print by construction, not by caller discipline.
- Tests that need no real tool.

**Non-Goals:**
- Any user-facing message text, exit-code mapping to the process exit, or pre-mutation dependency checks (callers, #13/#14).
- A trait or mock layer for callers' own tests; a library/binary crate split; timeouts, kill, signal forwarding; async; new dependencies.
- Windows (excluded by D9). The runner may use Unix-only `std` extensions for signal detection.

## Decisions

### 1. A `process` module inside the binary crate, `std` only
Add a split module tree under `src/process/`: `mod.rs` (module docs + reexports), `invocation.rs` (policy types + validation), `error.rs` (typed outcomes), `runner.rs` (single spawn path), and unit tests in `tests.rs`; the two source-scan tests live in `src/main/tests.rs`, loaded by `src/main.rs` via `#[cfg(test)] #[path = "main/tests.rs"] mod tests;` (decision 7). No `Cargo.toml` change. Because nothing calls the module until #13, the binary would raise `dead_code` warnings that `-D warnings` rejects; the module is declared with a scoped `#[allow(dead_code)]` and a comment naming #13 as the point to remove it.
- Alternative: a `lib.rs` target. Rejected: it commits the crate layout that Phase 2 (#17) owns, and changes the build graph for no behavior gain.
- Alternative: crates such as `duct`, `thiserror`, `anyhow`. Rejected: `std` suffices and the issue allows no new dependency without need.

### 2. Invocation is a value with no implicit policy
An invocation type holds: tool name and operation label (both `&'static str`, caller-chosen, used only in errors), the program and arguments as `OsString`, and required explicit settings for working directory (`Inherit` | `Dir(path)`), environment (`Inherit{set, unset}` | `Empty{set}`), stdin (`Null` | `Inherit` | `Bytes`), stdout and stderr (`Capture` | `Inherit` | `Null`), plus `negative_exit_codes` and `cancel_exit_codes` (default empty). A constructor takes the identifying and policy fields so none can be forgotten; only the two code sets are optional builders. Its `Debug` prints the tool name and operation only.

Validation runs first and returns an invalid-invocation error (fixed static reason, no values) before any spawn, for: empty program; NUL in the program or any argument (otherwise `std` reports `InvalidInput`, which would be misfiled as a start failure); environment name empty, containing `=` or NUL, a name or value containing NUL, or a name repeated across the set and unset lists; a configured code outside 1 to 255 (stored as `i32`, so 0 and 256 are both rejected); a code in both sets; and a bare program name (no `/`) when the child's environment would have no `PATH` (`Empty` without a `PATH` entry in `set`, or `Inherit` that unsets `PATH`). The last rule settles lookup: `std`/`execvp` would otherwise fall back to a platform default search path when `PATH` is missing, which is invisible and differs from the "explicit policy" goal. For `Inherit`, the check also covers the caller's own `PATH`: if the invocation does not set `PATH` and the caller's process has none, a bare name is rejected too, since the child would inherit no `PATH`. Validation takes the caller's `PATH` as an input (the spawn function passes `std::env::var_os("PATH")`), so a unit test can pass `None` without modifying the process environment. Only the presence of `PATH` is checked, not its value.
- Alternative: defaults (inherit everything). Rejected: inherited stdout is how diagnostics reach JSON output, and the issue asks for explicit policy.

### 3. Single spawn: `Command` + piped stdin writer thread + `wait_with_output`
Production code has a single `Command` spawn, built and spawned inside `src/process/runner.rs` (tests may use `Command`). Args go through `Command::args` (no shell). `env_clear` plus `envs` implement `Empty`; `env`/`env_remove` implement `Inherit`. The runner never touches its own process environment (`set_var`/`remove_var`), so tests stay safe in parallel.

If stdin is `Bytes`, the runner takes `Child::stdin` out of the child (so `wait_with_output` does not close it first), writes the bytes from a writer thread, drops the pipe on completion, and joins the thread after a successful `wait_with_output`, before classification. `Child::wait_with_output` drains stdout and stderr meanwhile, so no stream can deadlock. Handling of stdin/writer outcomes:
- `BrokenPipe` is ignored: it means the child exited or closed stdin without reading all input, which is the child's decision, and the exit status classifies the run (decision 4). Without this, a child such as `git` rejecting its arguments early would turn a real exit code into a spurious I/O error.
- If taking `Child::stdin` unexpectedly returns `None` after spawn, the runner still calls `wait_with_output` and returns `Io`; when wait succeeds it attaches child status plus captured stdout/stderr to that `Io`, and when wait fails those child details are unavailable.
- Any other write error, a writer that panics (`JoinHandle::join` returns `Err`), or a failure to create the writer thread yields `ProcessError::Io` with a fixed reason; for these post-spawn paths, a successful `wait_with_output` result is attached (status plus captured bytes) instead of discarded. Thread-creation failure happens after the child has started, so the runner drops the child's stdin (the child sees end of input), still drains and waits for the child with `wait_with_output` so it is reaped and no pipe is left unread, and only then returns `Io` (it never returns early with a running child). The panic payload is dropped, never resumed or formatted, and never escapes the runner. This `Io` result takes precedence over exit classification, since the input the child saw is unknown.
- If `wait_with_output` itself fails, no child status/captured bytes are available. The runner returns `Io` with fixed reason and `ErrorKind` only, without joining the writer: the `JoinHandle` is dropped (detached), so the writer thread may outlive the runner. The runner does not claim that the writer ends when the pipe closes, because the writer could stay blocked; the runner has no timeout and does not kill the child or thread (decision 4). This is an accepted, exceptional limitation (see Risks).

Captured streams stay `Vec<u8>`. Before spawn, a `Dir` working directory is checked with `fs::metadata` to be a directory, because `std` reports a missing working directory as `NotFound`, which would be misread as a missing executable; the post-spawn `NotFound` is only then classified as missing-executable. That classification also covers a script whose `#!` interpreter is missing, where the OS reports not-found for an existing file; the runner cannot tell the two apart (documented in the spec, accepted).
- Alternative: poll-based reading or a reader thread per stream. Rejected as more code than `wait_with_output`.
- Alternative: `Command::output`. Rejected: it cannot feed stdin and forces stdin policy.

### 4. Result is `Result<ProcessOutput, ProcessError>`
`ProcessOutput` holds the exit status code (0), stdout bytes, stderr bytes. `ProcessError` is an enum: `InvalidInvocation { reason: &'static str }`, `InvalidWorkingDirectory`, `MissingExecutable`, `Start { kind: io::ErrorKind }`, `Io { reason: &'static str, kind: Option<io::ErrorKind>, child_code, child_signal, output }` (pipe, writer, or wait failure; child fields optional when wait fails), `ExpectedNegative { code }`, `Cancelled { code }`, `NonZeroExit { code }`, `SignalTerminated { signal }`, `MalformedOutput { reason: &'static str, code }`; variants that ran or partially ran a child carry captured bytes, exposed through `output()`. No variant stores an `io::Error`. Classification order after wait: no exit code (signal) → `SignalTerminated`; 0 → success; code in cancel set → `Cancelled`; code in negative set → `ExpectedNegative`; else `NonZeroExit`. Configuration overlap is rejected up front, so the order is not a hidden tie-break. Signal detection uses `std::os::unix::process::ExitStatusExt`, so the module is Unix-only, consistent with D9.
- Cancelled and expected-negative are error variants, not success variants, following the issue text ("typed failures"). Callers that treat them as normal answers (`ls-remote` exit 2 means "no such branch") match on the variant; this keeps `?` from silently treating them as success.
- `MalformedOutput` is produced by a small helper that maps a parser's `Err(reason)` over a successful output, preserving that successful status code and captured bytes; the runner itself never produces it. The parsers themselves (git/gh output) belong to #13/#14.
- **Owner decision (accepted): the runner only maps exit codes.** Cancellation and expected-negative are per-invocation exit-code sets; the runner never terminates, signals, times out, or otherwise manages the child, and a signal death is never inferred to be cancellation. The cancellation set is deliberately the caller's choice: the shell oracle (`wto` lines using `fzf ... || die "No ... selected."`) treats any nonzero `fzf` exit as "No ... selected.", so exit 1 (no match) as well as 130 can mean cancel, and #13 must choose its set (likely both) rather than assume 130 alone.

### 5. Safe by construction: hand-written `Display` and `Debug`
`ProcessError` and `ProcessOutput` implement `Display`/`Debug` manually (no derive that prints fields). Text is limited to the tool name, operation label, failure kind, code or signal number, a fixed static reason, and an `io::ErrorKind` name (a fixed enum, not OS text). `ProcessOutput`'s debug shows byte counts, not bytes. Because the error type holds no argv, env, cwd, or raw `io::Error` at all (only the output bytes, kept out of both formats), leaks cannot happen from a later `{:?}` or `format!`, and `Error::source()` returns nothing, so error-chain printers cannot reach OS text either. The caller reads status and bytes explicitly and decides what to show; forwarding captured stderr, if wanted, is a caller action to stderr only (R-DEL-02, R-STR-01). The wrapper line `Failed to <action> (exit <N>).` is composed by #13/#14 from the operation label and exit code, not by the runner.
- Alternative: redact by scrubbing known secrets from formatted strings. Rejected: unreliable; absence of the data is the only dependable guarantee.

### 6. Fake children are tracked executable fixtures
Add `test/fixtures/fake-child`, a POSIX `sh` script (first line `#!/bin/sh`, executable, shfmt/ShellCheck clean per `AGENTS.md` Rule 2; no Python), driven by its first argument as a mode. It may use only `sh` built-ins and `dd`, so the test binary can run under a `PATH` holding only `sh` and `dd` (decision 9): no `cat`, `printenv`, `env`, `sleep`, `head`, `yes`, or `seq`. Modes: exit with a given code; write given text to stdout/stderr; write raw bytes (`printf` `\0ddd` octal escapes); echo stdin (`dd 2>/dev/null`, status output suppressed so it never lands on stderr); print `pwd`; report named exported environment variables (from `export -p` lines); write more than the pipe capacity to both streams (`dd if=/dev/zero ... 2>/dev/null`); exit with a given code without reading stdin; and end itself with `kill -s KILL "$$"` (SIGKILL cannot be ignored or caught, unlike SIGINT, which a shell started with SIGINT ignored would skip). Tests locate it with the compile-time `env!("CARGO_MANIFEST_DIR")` (not the current directory), so the compiled test binary runs standalone. The missing executable, non-executable file, and missing directory cases use paths in a unique temp directory created with `std` and removed after the test. The not-found case names a program that cannot exist. PATH-lookup tests use `Inherit` with `PATH` set per invocation to the fixture directory, never `std::env::set_var`; because that `PATH` holds no `dd`, they use only a mode that calls `sh` built-ins (exit code or text output) and never a `dd`-based mode. No heredoc-generated scripts, in line with the `AGENTS.md` fixture rule.
- Alternative: a trait with a fake implementation. Rejected here: it would not test the real spawn, stream, and classification code that is the point of #12. Consumers may add their own seam in #17.

**Signal-number assumption.** Tests assert signal 9 for SIGKILL, the Linux value, valid on the required Linux x86_64 platform (D9). A port to another OS would revisit it.

**Test harness bounding.** The runner has no timeout, so tests that could hang on a regression (large output on both streams, large input, input never read) run the runner in a spawned thread and wait on a channel with `recv_timeout` (e.g. 30 s), failing the test instead of hanging; on timeout the stuck thread is simply left. Verification commands in `tasks.md` also run under `timeout`. This lives only in test code.

**Parallel-test hygiene.** Tests never call `std::env::set_var`/`remove_var` (unsafe in edition 2024 and racy across the parallel test threads). The inherited-with-override test reads the caller's value of `PATH` with `std::env::var_os` and compares it with what the child reports for an unmodified variable.

### 7. Source-scan guards live in `src/main/tests.rs`
Two source-scan tests live in `src/main/tests.rs`, loaded from `src/main.rs` with `#[cfg(test)] #[path = "main/tests.rs"] mod tests;`, not in `src/process/runner.rs` or `src/process/tests.rs`, so scanned files do not need to hold their own pattern literals.
Both tests resolve `src/` as `Path::new(env!("CARGO_MANIFEST_DIR")).join("src")`, never a relative path, so they do not depend on the working directory of the test run (decision 9 runs the binary from the repository root, but the result must not rely on it).
- single-spawn: read every Rust source file under `src/` except `src/process/runner.rs` and fail if it contains `Command::` (this also catches `process::Command::`).
- silence: read every file under `src/process/` and fail if it contains `print!`, `println!`, `eprint!`, or `eprintln!`.

`main.rs` itself is scanned by the first test, and `src/main/tests.rs` holds the search strings, so it builds each pattern at run time (for example `["Command", "::"].concat()`) so the literal never appears in `main.rs`. The second test scans only files under `src/process/`. Cheap, and it fixes the "only one spawn point" and "silent runner" requirements until Phase 2 adds a stronger CI check.
- Alternative: put the scans in `src/process/runner.rs` with obfuscated patterns. Rejected: then changes in `src/process/tests.rs` could accidentally introduce self-matching text and make the silence check fragile.

### 8. Documentation and test-comment convention
Public API surfaces stay Rustdoc-documented (`///`). Private nontrivial helpers use short purpose docs that explain constraints/why (for example PATH validation semantics, environment-validation boundaries, BrokenPipe handling, and stdio-policy mapping), while behavior-named tests remain the scenario documentation and do not get repetitive per-test comments. Test-only setup helpers use concise `//` purpose comments.

### 9. Restricted-`PATH` verification runs the compiled test binary
To prove the tests need no real tool, the test binary is compiled with the normal environment (`cargo test --locked --no-run --message-format=json`), and the test executable path is extracted from the JSON with POSIX shell only (`grep` for the `compiler-artifact` line with `"test":true`, `grep -o`/`sed` for the `"executable"` value; exactly one result expected, no Python, no JSON parser), then that binary is executed directly from the repository root with `PATH` set to a scratch directory containing symlinks to only `sh` and `dd`. Running `cargo` itself under the restricted `PATH` would fail for unrelated reasons (cargo/rustc need `cc` and other tools), so the restriction applies to the test run, not to the build.

## Risks / Trade-offs

- [Unbounded capture of a very large child output] → Acceptable for the git/gh/tmux/fzf outputs wto handles (`--limit 100`); bounding is a later concern and out of scope.
- [On a failed `wait_with_output` with a live writer, the writer thread is detached and may outlive the runner] → Accepted: `wait_with_output` failing is exceptional (an OS-level wait/read error), the runner has no timeout or kill by owner decision, and joining could block forever. The failure is reported as `Io`; no promise is made that the writer ends.
- [A descendant that inherits a captured pipe and outlives the child keeps `wait_with_output` blocked, with no timeout to rescue it] → Accepted: the runner is no-timeout by the owner decision. Callers capture streams only for tools that do not leave descendants (`git`, `gh`; `tmux` and `fzf` run with inherited or null streams, #13/#14 choose); documented in the spec.
- [Missing-executable also reports a script whose interpreter is missing] → Accepted and documented; the shell oracle's `command -v` check (R-STR-04) is the caller's pre-mutation check, not the runner's job.
- [`dead_code` allowance hides unused code] → Scoped to the module and removed when #13 consumes it; noted in tasks.
- [A caller prints captured stderr containing a credential] → The runner cannot prevent it; the spec only covers what the runner's own errors and formatting contain, and R-DEL-02 requires child stderr to pass through unchanged.
- [`git` itself placing credentials in its own diagnostics] → Out of scope; inherited stderr is the child's output, as in the shell oracle.
- [Exit code 130 from a non-fzf program, or `fzf` exit 1 meaning cancel] → Cancellation is configured per invocation, so only the fzf call sets it, and #13 picks the set deliberately (decision 4).
- [Unix-only signal API and Linux signal numbers] → Matches D9; revisit with any Windows follow-up (FU-WIN).
- [Temp-dir cleanup if a test panics] → Use unique per-test directories under the system temp dir; leftover files are harmless.
- [Hanging test on regression] → Harness bounding in decision 6.

## Migration Plan

Additive and unused by shipped behavior: no migration or rollback beyond reverting the commit. #13 adopts the module, removes the `dead_code` allowance, and maps the typed errors to the existing messages.
