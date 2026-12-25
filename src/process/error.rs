use super::invocation::ProcessInvocation;
use std::error::Error;
use std::fmt;
use std::io;
use std::os::unix::process::ExitStatusExt;

/// Successful child outcome.
pub struct ProcessOutput {
    /// Child exit code (always `0` for this success type).
    pub code: i32,
    /// Captured stdout bytes (empty when stdout was not captured).
    pub stdout: Vec<u8>,
    /// Captured stderr bytes (empty when stderr was not captured).
    pub stderr: Vec<u8>,
}

impl ProcessOutput {
    /// Converts a successful run into a malformed-output error.
    ///
    /// This preserves the successful exit code and captured bytes while attaching a
    /// caller-defined static parse reason.
    ///
    /// Not yet called by production code (no caller has adopted output parsing in this
    /// slice); exercised directly by `process::tests`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn malformed(
        self,
        tool: &'static str,
        operation: &'static str,
        reason: &'static str,
    ) -> ProcessError {
        ProcessError::MalformedOutput {
            tool,
            operation,
            reason,
            code: self.code,
            output: CapturedOutput {
                stdout: self.stdout,
                stderr: self.stderr,
            },
        }
    }
}

impl fmt::Display for ProcessOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "exit {} (stdout {} bytes, stderr {} bytes)",
            self.code,
            self.stdout.len(),
            self.stderr.len()
        )
    }
}

impl fmt::Debug for ProcessOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProcessOutput")
            .field("code", &self.code)
            .field("stdout_bytes", &self.stdout.len())
            .field("stderr_bytes", &self.stderr.len())
            .finish()
    }
}

/// Captured child stream bytes retained on error paths.
pub struct CapturedOutput {
    /// Captured stdout bytes.
    pub stdout: Vec<u8>,
    /// Captured stderr bytes.
    pub stderr: Vec<u8>,
}

impl fmt::Debug for CapturedOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CapturedOutput")
            .field("stdout_bytes", &self.stdout.len())
            .field("stderr_bytes", &self.stderr.len())
            .finish()
    }
}

/// Typed runner failure model.
///
/// Every variant stores caller labels (`tool`, `operation`) plus sanitized metadata only.
/// Formatted output is intentionally redacted: no argv, environment values, working-directory
/// paths, raw `io::Error`, or panic payload text.
pub enum ProcessError {
    /// Invocation validation failed before spawn.
    InvalidInvocation {
        tool: &'static str,
        operation: &'static str,
        reason: &'static str,
    },
    /// Requested working directory does not exist or is not a directory.
    InvalidWorkingDirectory {
        tool: &'static str,
        operation: &'static str,
    },
    /// Program could not be found at spawn time.
    MissingExecutable {
        tool: &'static str,
        operation: &'static str,
    },
    /// Spawn failed for a reason other than not found.
    Start {
        tool: &'static str,
        operation: &'static str,
        kind: io::ErrorKind,
    },
    /// Post-spawn I/O handling failed.
    Io {
        tool: &'static str,
        operation: &'static str,
        reason: &'static str,
        kind: Option<io::ErrorKind>,
        child_code: Option<i32>,
        child_signal: Option<i32>,
        output: Option<CapturedOutput>,
    },
    /// Child exited with a configured expected-negative code.
    ExpectedNegative {
        tool: &'static str,
        operation: &'static str,
        code: i32,
        output: CapturedOutput,
    },
    /// Child exited with a configured cancellation code.
    Cancelled {
        tool: &'static str,
        operation: &'static str,
        code: i32,
        output: CapturedOutput,
    },
    /// Child exited nonzero with no special classification.
    NonZeroExit {
        tool: &'static str,
        operation: &'static str,
        code: i32,
        output: CapturedOutput,
    },
    /// Child terminated by signal.
    SignalTerminated {
        tool: &'static str,
        operation: &'static str,
        signal: i32,
        output: CapturedOutput,
    },
    /// Caller-provided parser/helper marked successful output as malformed.
    ///
    /// Not yet constructed by production code; exercised directly by `process::tests`.
    #[cfg_attr(not(test), allow(dead_code))]
    MalformedOutput {
        tool: &'static str,
        operation: &'static str,
        reason: &'static str,
        code: i32,
        output: CapturedOutput,
    },
}

impl ProcessError {
    /// Returns captured child output when this error variant preserved it.
    ///
    /// This accessor is the supported way to inspect child bytes; formatted error text remains
    /// redacted. Used by `mutate::init` (#14) to surface a failing mutating step's captured
    /// stderr alongside its own `Failed to <action> (exit N).` message (R-DEL-02).
    pub fn output(&self) -> Option<&CapturedOutput> {
        match self {
            Self::ExpectedNegative { output, .. }
            | Self::Cancelled { output, .. }
            | Self::NonZeroExit { output, .. }
            | Self::SignalTerminated { output, .. }
            | Self::MalformedOutput { output, .. } => Some(output),
            Self::Io {
                output: Some(output),
                ..
            } => Some(output),
            Self::InvalidInvocation { .. }
            | Self::InvalidWorkingDirectory { .. }
            | Self::MissingExecutable { .. }
            | Self::Start { .. }
            | Self::Io { output: None, .. } => None,
        }
    }

    /// Returns the child's exit code when this error variant observed one directly: a plain
    /// nonzero exit, an expected-negative or cancelled classification, malformed output on an
    /// otherwise successful exit, or a post-spawn I/O failure that still captured a child status.
    /// Returns `None` when no child exit status exists (invalid invocation, invalid working
    /// directory, missing executable, spawn failure) or the child was terminated by a signal
    /// instead of exiting. Used by `mutate::init` (#14) to render `Failed to <action> (exit N).`
    /// from the invocation's real exit code rather than a fabricated placeholder (R-STR-02).
    pub fn exit_code(&self) -> Option<i32> {
        match self {
            Self::NonZeroExit { code, .. }
            | Self::ExpectedNegative { code, .. }
            | Self::Cancelled { code, .. }
            | Self::MalformedOutput { code, .. } => Some(*code),
            Self::Io { child_code, .. } => *child_code,
            Self::InvalidInvocation { .. }
            | Self::InvalidWorkingDirectory { .. }
            | Self::MissingExecutable { .. }
            | Self::Start { .. }
            | Self::SignalTerminated { .. } => None,
        }
    }

    /// Returns the terminating signal number when this error variant is `SignalTerminated` (a
    /// child ended by a Unix signal instead of exiting with a status). Returns `None` for every
    /// other variant, including one that carries an exit code via [`Self::exit_code`] — the two
    /// accessors are mutually exclusive. Used by `mutate::init` (#14) to compute the POSIX `$?`
    /// convention (`128 + signal`) a shell would observe for the same termination, so a
    /// signal-terminated step is still reported with a deterministic `(exit N).` number instead
    /// of a fabricated placeholder.
    pub fn signal(&self) -> Option<i32> {
        match self {
            Self::SignalTerminated { signal, .. } => Some(*signal),
            _ => None,
        }
    }

    /// Builds a redacted invalid-invocation failure from caller labels plus a fixed reason.
    pub(super) fn invalid_invocation(invocation: &ProcessInvocation, reason: &'static str) -> Self {
        Self::InvalidInvocation {
            tool: invocation.tool,
            operation: invocation.operation,
            reason,
        }
    }

    /// Marks a rejected working-directory policy before spawn.
    pub(super) fn invalid_working_directory(invocation: &ProcessInvocation) -> Self {
        Self::InvalidWorkingDirectory {
            tool: invocation.tool,
            operation: invocation.operation,
        }
    }

    /// Marks a spawn-time not-found failure for the requested executable.
    pub(super) fn missing_executable(invocation: &ProcessInvocation) -> Self {
        Self::MissingExecutable {
            tool: invocation.tool,
            operation: invocation.operation,
        }
    }

    /// Marks a spawn failure other than executable-not-found, preserving only ErrorKind.
    pub(super) fn start(invocation: &ProcessInvocation, kind: io::ErrorKind) -> Self {
        Self::Start {
            tool: invocation.tool,
            operation: invocation.operation,
            kind,
        }
    }

    /// Builds a post-spawn I/O failure when no child status/output is available.
    pub(super) fn io(
        invocation: &ProcessInvocation,
        reason: &'static str,
        kind: Option<io::ErrorKind>,
    ) -> Self {
        Self::Io {
            tool: invocation.tool,
            operation: invocation.operation,
            reason,
            kind,
            child_code: None,
            child_signal: None,
            output: None,
        }
    }

    /// Builds a post-spawn I/O failure while preserving observed child status and bytes.
    pub(super) fn io_with_output(
        invocation: &ProcessInvocation,
        reason: &'static str,
        kind: Option<io::ErrorKind>,
        output: std::process::Output,
    ) -> Self {
        let child_code = output.status.code();
        let child_signal = output.status.signal();
        Self::Io {
            tool: invocation.tool,
            operation: invocation.operation,
            reason,
            kind,
            child_code,
            child_signal,
            output: Some(CapturedOutput {
                stdout: output.stdout,
                stderr: output.stderr,
            }),
        }
    }

    /// Classifies a configured expected-negative child exit.
    pub(super) fn expected_negative(
        invocation: &ProcessInvocation,
        code: i32,
        output: CapturedOutput,
    ) -> Self {
        Self::ExpectedNegative {
            tool: invocation.tool,
            operation: invocation.operation,
            code,
            output,
        }
    }

    /// Classifies a configured cancellation child exit.
    pub(super) fn cancelled(
        invocation: &ProcessInvocation,
        code: i32,
        output: CapturedOutput,
    ) -> Self {
        Self::Cancelled {
            tool: invocation.tool,
            operation: invocation.operation,
            code,
            output,
        }
    }

    /// Classifies an unconfigured nonzero child exit.
    pub(super) fn non_zero_exit(
        invocation: &ProcessInvocation,
        code: i32,
        output: CapturedOutput,
    ) -> Self {
        Self::NonZeroExit {
            tool: invocation.tool,
            operation: invocation.operation,
            code,
            output,
        }
    }

    /// Classifies a child terminated by Unix signal.
    pub(super) fn signal_terminated(
        invocation: &ProcessInvocation,
        signal: i32,
        output: CapturedOutput,
    ) -> Self {
        Self::SignalTerminated {
            tool: invocation.tool,
            operation: invocation.operation,
            signal,
            output,
        }
    }

    /// Reports an impossible/unknown child status while retaining captured stream bytes.
    pub(super) fn unknown_status(invocation: &ProcessInvocation, output: CapturedOutput) -> Self {
        Self::Io {
            tool: invocation.tool,
            operation: invocation.operation,
            reason: "missing child exit status",
            kind: None,
            child_code: None,
            child_signal: None,
            output: Some(output),
        }
    }

    /// Returns the caller-supplied tool label from any error variant.
    fn tool(&self) -> &'static str {
        match self {
            Self::InvalidInvocation { tool, .. }
            | Self::InvalidWorkingDirectory { tool, .. }
            | Self::MissingExecutable { tool, .. }
            | Self::Start { tool, .. }
            | Self::Io { tool, .. }
            | Self::ExpectedNegative { tool, .. }
            | Self::Cancelled { tool, .. }
            | Self::NonZeroExit { tool, .. }
            | Self::SignalTerminated { tool, .. }
            | Self::MalformedOutput { tool, .. } => tool,
        }
    }

    /// Returns the caller-supplied operation label from any error variant.
    fn operation(&self) -> &'static str {
        match self {
            Self::InvalidInvocation { operation, .. }
            | Self::InvalidWorkingDirectory { operation, .. }
            | Self::MissingExecutable { operation, .. }
            | Self::Start { operation, .. }
            | Self::Io { operation, .. }
            | Self::ExpectedNegative { operation, .. }
            | Self::Cancelled { operation, .. }
            | Self::NonZeroExit { operation, .. }
            | Self::SignalTerminated { operation, .. }
            | Self::MalformedOutput { operation, .. } => operation,
        }
    }
}

impl fmt::Display for ProcessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: ", self.tool(), self.operation())?;
        match self {
            Self::InvalidInvocation { reason, .. } => write!(f, "invalid invocation ({reason})"),
            Self::InvalidWorkingDirectory { .. } => write!(f, "invalid working directory"),
            Self::MissingExecutable { .. } => write!(f, "missing executable"),
            Self::Start { kind, .. } => write!(f, "failed to start ({kind:?})"),
            Self::Io { reason, kind, .. } => {
                if let Some(kind) = kind {
                    write!(f, "i/o failure ({reason}, {kind:?})")
                } else {
                    write!(f, "i/o failure ({reason})")
                }
            }
            Self::ExpectedNegative { code, .. } => write!(f, "expected-negative exit ({code})"),
            Self::Cancelled { code, .. } => write!(f, "cancelled ({code})"),
            Self::NonZeroExit { code, .. } => write!(f, "nonzero exit ({code})"),
            Self::SignalTerminated { signal, .. } => write!(f, "signal terminated ({signal})"),
            Self::MalformedOutput { reason, .. } => write!(f, "malformed output ({reason})"),
        }
    }
}

impl fmt::Debug for ProcessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("ProcessError");
        debug
            .field("tool", &self.tool())
            .field("operation", &self.operation());

        match self {
            Self::InvalidInvocation { reason, .. } => {
                debug
                    .field("kind", &"InvalidInvocation")
                    .field("reason", reason);
            }
            Self::InvalidWorkingDirectory { .. } => {
                debug.field("kind", &"InvalidWorkingDirectory");
            }
            Self::MissingExecutable { .. } => {
                debug.field("kind", &"MissingExecutable");
            }
            Self::Start { kind, .. } => {
                debug.field("kind", &"Start").field("error_kind", kind);
            }
            Self::Io {
                reason,
                kind,
                child_code,
                child_signal,
                output,
                ..
            } => {
                debug
                    .field("kind", &"Io")
                    .field("reason", reason)
                    .field("error_kind", kind)
                    .field("child_code", child_code)
                    .field("child_signal", child_signal)
                    .field(
                        "stdout_bytes",
                        &output.as_ref().map(|captured| captured.stdout.len()),
                    )
                    .field(
                        "stderr_bytes",
                        &output.as_ref().map(|captured| captured.stderr.len()),
                    );
            }
            Self::ExpectedNegative { code, output, .. } => {
                debug
                    .field("kind", &"ExpectedNegative")
                    .field("code", code)
                    .field("stdout_bytes", &output.stdout.len())
                    .field("stderr_bytes", &output.stderr.len());
            }
            Self::Cancelled { code, output, .. } => {
                debug
                    .field("kind", &"Cancelled")
                    .field("code", code)
                    .field("stdout_bytes", &output.stdout.len())
                    .field("stderr_bytes", &output.stderr.len());
            }
            Self::NonZeroExit { code, output, .. } => {
                debug
                    .field("kind", &"NonZeroExit")
                    .field("code", code)
                    .field("stdout_bytes", &output.stdout.len())
                    .field("stderr_bytes", &output.stderr.len());
            }
            Self::SignalTerminated { signal, output, .. } => {
                debug
                    .field("kind", &"SignalTerminated")
                    .field("signal", signal)
                    .field("stdout_bytes", &output.stdout.len())
                    .field("stderr_bytes", &output.stderr.len());
            }
            Self::MalformedOutput {
                reason,
                code,
                output,
                ..
            } => {
                debug
                    .field("kind", &"MalformedOutput")
                    .field("reason", reason)
                    .field("code", code)
                    .field("stdout_bytes", &output.stdout.len())
                    .field("stderr_bytes", &output.stderr.len());
            }
        }

        debug.finish()
    }
}

impl Error for ProcessError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        None
    }
}
