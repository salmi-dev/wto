# process-runner Specification

## Purpose

Defines how the Rust crate runs external tools (`git`, `gh`, `fzf`, `tmux`): one argv-only spawn point with explicit working-directory, environment, and stream policy and byte-exact output capture. It is outside the `rust-parity-*` traceability namespace and defines no CLI behavior; the typed outcomes are in `process-error-model`.

## ADDED Requirements

### Requirement: Single argv-only spawn point
The crate SHALL start every external process through one runner. The runner SHALL pass the program and each argument as discrete values and SHALL NOT invoke a shell or interpret any value.

#### Scenario: Metacharacters stay literal
- **WHEN** an argument is `a b;$(touch pwn)` followed by `"q"` and a backtick
- **THEN** the child receives exactly those arguments, each as one argument, and no file `pwn` is created

#### Scenario: No other spawn path
- **WHEN** the crate Rust source under `src/` is searched for process-spawning calls with `src/process/runner.rs` exempted as the production runner entry point
- **THEN** none is found outside `src/process/runner.rs`

#### Scenario: Program lookup
- **WHEN** the program is a bare name without a path separator
- **THEN** it is looked up on the `PATH` of the environment the child receives, and an invocation whose own configuration leaves that environment without `PATH` (an empty environment that does not set `PATH`, or an inherited environment that removes `PATH`, or an inherited environment when the caller's own `PATH` is absent and the invocation does not set it) is rejected as invalid before spawn rather than falling back to a platform default search path

### Requirement: Explicit working directory
Each invocation SHALL state its working directory as either the caller's current directory or a given path. A given directory that does not exist or is not a directory SHALL fail the invocation without spawning the program.

#### Scenario: Given directory
- **WHEN** an invocation names an existing directory
- **THEN** the child runs with that directory as its current directory and the caller's current directory is unchanged

#### Scenario: Missing directory
- **WHEN** an invocation names a directory that does not exist
- **THEN** the run fails as an unusable working directory, never as a missing executable, and the program is not started

### Requirement: Explicit environment policy
Each invocation SHALL state its environment: inherit the caller's environment, or start empty, in either case with an explicit list of variables to set and, when inheriting, to remove. No variable SHALL be added, changed, or removed unless the invocation states it.

#### Scenario: Inherited with override
- **WHEN** an invocation inherits the environment, sets `FOO=1`, and removes `BAR`
- **THEN** the child sees `FOO=1`, does not see `BAR`, and sees every other caller variable unchanged; the caller's own environment is not modified

#### Scenario: Empty environment
- **WHEN** an invocation starts from an empty environment and sets only `FOO=1`
- **THEN** the child sees `FOO=1` and does not see `PATH` or `HOME` (the shell used by the fake child may add its own non-exported variables, so only named variables are asserted)

#### Scenario: Malformed environment entry
- **WHEN** an environment variable name is empty or contains `=` or a NUL byte, a name or value contains NUL, or the same name appears twice in the set and remove lists
- **THEN** the run fails as an invalid invocation and the program is not started

### Requirement: Explicit stream policy
Each invocation SHALL state its standard input (none, inherited, or supplied bytes), standard output (captured, inherited, or discarded), and standard error (captured, inherited, or discarded). The runner SHALL never redirect a child's standard error into standard output.

#### Scenario: Supplied input
- **WHEN** an invocation supplies the bytes `abc` as standard input and captures standard output
- **THEN** the child reads `abc` and then end of input

#### Scenario: Child exits without reading supplied input
- **WHEN** an invocation supplies input larger than the pipe buffer and the child exits without reading it
- **THEN** a write failure with `BrokenPipe` is ignored, the run is classified by the child's exit status alone (success for 0, the matching failure otherwise), and the run does not hang

#### Scenario: Interactive handoff
- **WHEN** an invocation inherits all three streams
- **THEN** the child uses the caller's own streams and the runner captures nothing

#### Scenario: Streams stay separate
- **WHEN** a child writes to standard output and to standard error and both are captured
- **THEN** each stream's bytes are held separately and neither contains the other's bytes

### Requirement: Byte-exact capture without blocking
Captured standard output and standard error SHALL be preserved as the exact bytes the child wrote, with no text decoding or trimming. The runner SHALL read both streams while it waits, so that a child that fills one stream, or a supplied input larger than the pipe buffer, does not block the run.

#### Scenario: Non-UTF-8 output
- **WHEN** a child writes the bytes `ff fe 0a` to standard output
- **THEN** the captured standard output is exactly those three bytes

#### Scenario: Large output on both streams
- **WHEN** a child writes more than the pipe capacity to standard output and to standard error
- **THEN** the run completes and both streams are captured in full

### Requirement: Supplied input is written without blocking the run
Supplied standard input SHALL be written by a separate writer, joined after a successful wait for the child. A `BrokenPipe` write error SHALL be ignored, and other writer failures SHALL yield an I/O failure with a fixed reason. If waiting itself fails, the writer MAY outlive the runner.

#### Scenario: Other write failure
- **WHEN** writing supplied input fails with an error other than `BrokenPipe`
- **THEN** the run fails as an I/O failure with a fixed reason, preserving the available child status and captured bytes, after the child has been waited for and the writer joined

#### Scenario: Writer panics
- **WHEN** the writer panics
- **THEN** the panic does not propagate out of the runner and the run fails as an I/O failure with a fixed reason

#### Scenario: Writer cannot be created
- **WHEN** the writer thread cannot be created after the child has started
- **THEN** the runner drops the child's standard input, still reads both streams and waits for the child to finish, and only then fails as an I/O failure with a fixed reason while preserving any available child status/output; the child is never left running unwaited

#### Scenario: Child stdin pipe is unexpectedly unavailable
- **WHEN** supplied input was requested but taking the child's stdin pipe returns none after spawn
- **THEN** the runner still waits for the child and returns an I/O failure with fixed reason, preserving child status/output when available

#### Scenario: Wait fails while the writer exists
- **WHEN** waiting for the child fails while a stdin writer exists
- **THEN** the run fails as an I/O failure with a fixed reason and no child status or bytes, the writer is not joined (its handle is detached), and the writer may outlive the runner; the runner imposes no timeout and does not kill the child or thread, so it does not promise that the writer ends; this exceptional limitation is accepted

### Requirement: Runner is silent
The runner SHALL NOT write its own messages, diagnostics, or captured child bytes to the caller's standard output or standard error. Whatever is shown to the user is the caller's decision; a child's inherited standard output is the child's own output.

#### Scenario: Silent runner
- **WHEN** an invocation with captured streams succeeds or fails
- **THEN** the caller's standard output and standard error receive nothing from the runner, and source scans over all files under `src/process/` find no terminal-write macros (`print!`, `println!`, `eprint!`, `eprintln!`)

### Requirement: No runner-managed termination
The runner SHALL wait for the child to finish on its own, mapping its exit code only. It SHALL NOT impose a timeout, kill or signal the child, forward signals, retry, or install signal handlers. Because it reads the child's pipes until they close, a descendant that inherits a captured pipe and outlives the child keeps the run waiting; the runner does not guard against this, and callers must not capture streams of tools that leave such descendants.

#### Scenario: Long-running child
- **WHEN** a child runs for longer than any fixed interval
- **THEN** the runner keeps waiting and does not terminate it

### Requirement: Invalid invocations rejected before spawn
An invocation SHALL be rejected without spawning when its configuration is contradictory or malformed: an empty program, a NUL byte in the program or an argument, a malformed environment entry, an exit code outside 1 to 255 in either code set, a code in both sets, or a bare program name with no `PATH` in the child's environment (including an inherited environment whose caller has no `PATH` and which does not set one).

#### Scenario: Overlapping codes
- **WHEN** an invocation configures exit code 2 as both expected-negative and cancellation
- **THEN** the run fails as an invalid invocation and the program is not started

#### Scenario: Out-of-range code
- **WHEN** an invocation configures exit code 0 or 256 as expected-negative
- **THEN** the run fails as an invalid invocation and the program is not started

#### Scenario: NUL in argument
- **WHEN** an argument contains a NUL byte
- **THEN** the run fails as an invalid invocation, not as a start failure, and the program is not started

#### Scenario: Bare name with no PATH to inherit
- **WHEN** an invocation inherits the environment, does not set `PATH`, and the caller's own environment has no `PATH`, and the program is a bare name
- **THEN** the run fails as an invalid invocation and the program is not started

### Requirement: Verified with fake children
The runner's behavior SHALL be covered by automated tests that run it against a tracked fake-child executable, not against real `git`, `gh`, `fzf`, or `tmux`, and not through a shell script generated at test time. The fake child SHALL use only POSIX `sh` built-ins and `dd`.

#### Scenario: Tests need no real tool
- **WHEN** the compiled test binary runs with a `PATH` holding only `sh` and `dd`, on a machine that may lack `git`, `gh`, `fzf`, or `tmux`
- **THEN** the runner tests pass

#### Scenario: Hang-prone tests are bounded
- **WHEN** a test could hang on a regression (large output, large input, input never read)
- **THEN** the test harness bounds it so it fails instead of hanging; this bound is test-only and not a runner timeout

#### Scenario: Parallel-safe tests
- **WHEN** tests run in parallel
- **THEN** none modifies the test process's own environment
