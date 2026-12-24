# process-error-model Specification

## Purpose

Defines the typed result of running an external tool: success and the distinct failure kinds (missing executable, expected-negative exit, cancellation exit, other nonzero exit, signal termination, malformed output), how exit status and output are preserved, and the rule that errors carry no argument, environment, credential, or raw child diagnostic text. It is outside the `rust-parity-*` traceability namespace.

## ADDED Requirements

### Requirement: Success preserves status and output
A run whose child exits with status 0 SHALL return a success that carries the exit status and the captured standard output and standard error as exact bytes (empty for a stream that was not captured).

#### Scenario: Successful capture
- **WHEN** a child writes `ok` to standard output and exits 0
- **THEN** the result is a success with exit status 0 and standard output `ok`

### Requirement: Missing executable is its own failure
When the program cannot be found, the run SHALL fail with a distinct missing-executable failure that identifies the tool only by the caller-supplied tool name. It SHALL be distinguishable from a nonzero exit, from other start failures such as permission denied, and from an unusable working directory.

#### Scenario: Tool not on PATH
- **WHEN** the program name resolves to no executable
- **THEN** the failure is missing-executable, no child ran, and no exit status exists

#### Scenario: Not executable
- **WHEN** the program exists but is not permitted to run
- **THEN** the failure is a start failure, not missing-executable

#### Scenario: Script whose interpreter is missing
- **WHEN** the program is an existing script whose `#!` interpreter does not exist
- **THEN** the operating system reports not-found and the run is classified missing-executable; the runner does not distinguish this from a missing program, and callers must not read missing-executable as proof the named file is absent

### Requirement: Expected-negative exit codes are configurable per invocation
An invocation MAY configure a set of nonzero exit codes that mean an expected negative answer. A child exiting with such a code SHALL produce a distinct expected-negative result carrying that code and the captured output, and no other code SHALL be treated that way.

#### Scenario: ls-remote reports no match
- **WHEN** an invocation configures exit code 2 as expected-negative and the child exits 2
- **THEN** the result is expected-negative with code 2, not a generic nonzero exit

#### Scenario: Same code elsewhere
- **WHEN** a different invocation configures no expected-negative codes and its child exits 2
- **THEN** the result is a generic nonzero-exit failure with status 2

### Requirement: Cancellation exit codes are configurable per invocation
An invocation MAY configure a set of exit codes that mean the user cancelled. A child exiting with such a code SHALL produce a distinct cancelled result; no code SHALL mean cancellation unless the invocation configures it.

#### Scenario: fzf cancelled
- **WHEN** an invocation configures exit code 130 as cancellation and the child exits 130
- **THEN** the result is cancelled

#### Scenario: Unconfigured 130
- **WHEN** an invocation configures no cancellation codes and its child exits 130
- **THEN** the result is a generic nonzero-exit failure with status 130

#### Scenario: Set chosen by the caller
- **WHEN** a caller needs more than one cancellation code for a tool (the shell oracle treats any nonzero `fzf` exit, including 1 and 130, as "No ... selected.")
- **THEN** it configures all of them, and the runner accepts any valid set and encodes no tool knowledge

### Requirement: Other nonzero exits keep their status
Any nonzero exit code that is neither expected-negative nor cancellation SHALL produce a nonzero-exit failure that carries the exact exit code and the captured output.

#### Scenario: git fails with 128
- **WHEN** a child exits 128 with a message on captured standard error
- **THEN** the failure carries exit code 128 and the caller can read that standard error from the failure

### Requirement: Signal termination is not cancellation
A child ended by a signal SHALL produce a distinct signal-terminated failure carrying the signal number and captured output. It SHALL NOT be reported as cancelled, expected-negative, or nonzero-exit, whatever the signal.

#### Scenario: Child killed by SIGKILL
- **WHEN** a child with cancellation code 137 configured ends itself with SIGKILL (a signal the child cannot ignore or handle)
- **THEN** the failure is signal-terminated with signal 9, not cancelled and not nonzero-exit; signal number 9 is the Linux value, which holds on the required platform (Linux x86_64, D9)

### Requirement: Malformed output is representable
The result model SHALL include a malformed-output failure that a parser or helper over a successful run's output can return. It SHALL preserve the successful status code and captured output bytes from that run, and it SHALL identify what was malformed only by a fixed, caller-defined static reason, never by the output text.

#### Scenario: Parser rejects output
- **WHEN** a helper parses a successful run's output and finds it invalid
- **THEN** it returns malformed-output with its fixed reason and the original success status and captured bytes unchanged

### Requirement: Post-spawn I/O failures preserve available child results
When a child has already been started and the runner returns an I/O failure, the failure SHALL include the captured standard output and standard error bytes and the observed child status when `wait_with_output` succeeded. If `wait_with_output` itself fails, child status and captured bytes MAY be unavailable.

#### Scenario: I/O failure after successful wait
- **WHEN** supplied-stdin handling fails after `wait_with_output` returned successfully
- **THEN** the I/O failure carries its fixed reason and error kind, and also the observed child status and captured bytes

#### Scenario: Wait fails before child result is available
- **WHEN** a post-spawn path reaches `wait_with_output` and that wait fails
- **THEN** the I/O failure carries only its fixed reason and error kind, and child status/output may be absent

### Requirement: Errors never embed sensitive or raw child data
The text and debug representation of every returned error SHALL contain only the caller-supplied tool name and operation label, the failure kind, the exit code or signal number, a fixed static reason, and for start and I/O failures the `std::io::ErrorKind` name. They SHALL NOT contain any argument value, any environment variable name or value, the working directory, captured output, or any child diagnostic. The status and captured output stay reachable to the caller only as data.

#### Scenario: Fixed reasons only
- **WHEN** an invalid-invocation, I/O, or malformed-output failure is formatted
- **THEN** it shows a fixed static reason, never a value taken from the invocation or the output

#### Scenario: No raw io::Error
- **WHEN** a start or I/O failure is returned
- **THEN** the error stores no raw `std::io::Error` and its `source()` is empty, because OS error text may carry paths or other values

#### Scenario: Caller-chosen labels
- **WHEN** a caller supplies the tool name, operation label, or malformed-output reason
- **THEN** each is a `&'static str` chosen at build time and must not hold secrets

#### Scenario: Credential in argument
- **WHEN** an invocation's argument is `https://user:s3cret@host/repo` and the child exits 128 with that URL on standard error
- **THEN** neither the error's text nor its debug form contains `s3cret`, the URL, or the child's message

#### Scenario: Environment secret
- **WHEN** an invocation sets `GH_TOKEN=abc123` and the run fails
- **THEN** neither the error's text nor its debug form contains `abc123` or `GH_TOKEN`

### Requirement: Failures keep stdout clean
Producing, formatting, or returning an error SHALL NOT write to standard output, so a command that prints JSON on standard output stays parseable when a child fails.

#### Scenario: Failure under JSON output
- **WHEN** a child fails while a caller is producing JSON on standard output
- **THEN** the runner and its errors add no bytes to standard output
