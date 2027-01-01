use super::error::ProcessError;
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

/// Working-directory policy for a child process.
#[derive(Clone)]
pub enum WorkingDirectory {
    /// Run in the caller's current working directory.
    Inherit,
    /// Run in a specific directory.
    ///
    /// The runner validates that the path exists and is a directory before spawn.
    Dir(PathBuf),
}

/// Environment policy for the child process.
#[derive(Clone)]
pub enum Environment {
    /// Start from the caller environment, then apply explicit overrides.
    Inherit {
        /// Variables to set or overwrite in the child.
        set: Vec<(OsString, OsString)>,
        /// Variable names to remove from the child.
        unset: Vec<OsString>,
    },
    /// Start from an empty environment and set only the listed variables.
    ///
    /// Not yet constructed by production code; exercised directly by `process::tests`.
    #[cfg_attr(not(test), allow(dead_code))]
    Empty {
        /// Variables to define in the otherwise-empty child environment.
        set: Vec<(OsString, OsString)>,
    },
}

/// Standard-input policy for the child process.
#[derive(Clone)]
pub enum InputStream {
    /// Connect stdin to `/dev/null`.
    Null,
    /// Inherit stdin from the caller.
    ///
    /// Reserved for a future interactive command (for example #14's `tmux` attach); not
    /// constructed by this read-only status slice or its tests.
    #[allow(dead_code)]
    Inherit,
    /// Supply exact bytes via a dedicated writer thread.
    ///
    /// If the child closes stdin early, a `BrokenPipe` while writing these bytes is treated as
    /// benign and exit-status classification decides the outcome.
    ///
    /// Not yet constructed by production code; exercised directly by `process::tests`.
    #[cfg_attr(not(test), allow(dead_code))]
    Bytes(Vec<u8>),
}

/// Standard-output or standard-error policy for the child process.
#[derive(Clone)]
pub enum OutputStream {
    /// Capture bytes into memory.
    Capture,
    /// Inherit the stream from the caller.
    ///
    /// Used by `mutate::clone` and `mutate::main_worktree` (#14) for steps whose shell
    /// invocation leaves this stream connected to the real terminal (no shell redirection), so a
    /// successful child's own progress/diagnostic text stays visible instead of being captured
    /// and silently discarded.
    Inherit,
    /// Connect the stream to `/dev/null`.
    ///
    /// Used by `mutate::clone` (#14) for `remote set-head origin -a`, whose shell invocation
    /// explicitly redirects both streams to `/dev/null` (`>/dev/null 2>&1`).
    Null,
}

/// Fully-specified child-process invocation.
///
/// Working directory, environment, and stdio policy are always explicit; there are no implicit
/// defaults for those execution settings.
#[derive(Clone)]
pub struct ProcessInvocation {
    pub(super) tool: &'static str,
    pub(super) operation: &'static str,
    pub(super) program: OsString,
    pub(super) args: Vec<OsString>,
    pub(super) working_directory: WorkingDirectory,
    pub(super) environment: Environment,
    pub(super) stdin: InputStream,
    pub(super) stdout: OutputStream,
    pub(super) stderr: OutputStream,
    pub(super) negative_exit_codes: Vec<i32>,
    pub(super) cancel_exit_codes: Vec<i32>,
}

impl ProcessInvocation {
    /// Builds an invocation with explicit execution policy.
    ///
    /// `tool` and `operation` are static labels used only in redacted error/reporting output.
    /// Bare program names (without `/`) are validated at run time against the configured child
    /// environment: PATH must be present there. Expected-negative and cancellation exit-code sets
    /// default to empty and can be set with the builder methods.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        tool: &'static str,
        operation: &'static str,
        program: impl Into<OsString>,
        args: Vec<OsString>,
        working_directory: WorkingDirectory,
        environment: Environment,
        stdin: InputStream,
        stdout: OutputStream,
        stderr: OutputStream,
    ) -> Self {
        Self {
            tool,
            operation,
            program: program.into(),
            args,
            working_directory,
            environment,
            stdin,
            stdout,
            stderr,
            negative_exit_codes: Vec::new(),
            cancel_exit_codes: Vec::new(),
        }
    }

    /// Configures nonzero exit codes that represent expected-negative outcomes.
    ///
    /// Values must be within `1..=255`; validation happens when [`super::run`] is called.
    ///
    /// Not yet called by production code (no caller classifies a negative exit code in this
    /// slice); exercised directly by `process::tests`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn with_negative_exit_codes(mut self, codes: Vec<i32>) -> Self {
        self.negative_exit_codes = codes;
        self
    }

    /// Configures nonzero exit codes that represent user cancellation.
    ///
    /// Values must be within `1..=255`; validation happens when [`super::run`] is called.
    ///
    /// Not yet called by production code (no caller classifies a cancellation exit code in
    /// this slice); exercised directly by `process::tests`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn with_cancel_exit_codes(mut self, codes: Vec<i32>) -> Self {
        self.cancel_exit_codes = codes;
        self
    }

    /// Returns the caller-supplied tool label used in formatted errors.
    ///
    /// Reserved for a future caller that needs to introspect an invocation's own labels (for
    /// example a logging helper); callers currently read the fields directly within this
    /// crate, and `ProcessError`'s own `Display`/`Debug` carry the labels for formatted output.
    #[allow(dead_code)]
    pub fn tool(&self) -> &'static str {
        self.tool
    }

    /// Returns the caller-supplied operation label used in formatted errors.
    ///
    /// See [`Self::tool`]: reserved for the same future use, currently unused.
    #[allow(dead_code)]
    pub fn operation(&self) -> &'static str {
        self.operation
    }
}

impl fmt::Display for ProcessInvocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.tool, self.operation)
    }
}

impl fmt::Debug for ProcessInvocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProcessInvocation")
            .field("tool", &self.tool)
            .field("operation", &self.operation)
            .finish()
    }
}

pub(super) const INVALID_EMPTY_PROGRAM: &str = "program is empty";
pub(super) const INVALID_PROGRAM_NUL: &str = "program contains NUL byte";
pub(super) const INVALID_ARGUMENT_NUL: &str = "argument contains NUL byte";
pub(super) const INVALID_ENV_NAME_EMPTY: &str = "environment name is empty";
pub(super) const INVALID_ENV_NAME_EQUALS: &str = "environment name contains =";
pub(super) const INVALID_ENV_NAME_NUL: &str = "environment name contains NUL byte";
pub(super) const INVALID_ENV_VALUE_NUL: &str = "environment value contains NUL byte";
pub(super) const INVALID_ENV_SET_UNSET_OVERLAP: &str =
    "environment name appears in both set and unset";
pub(super) const INVALID_NEGATIVE_CODE_RANGE: &str = "expected-negative exit code is out of range";
pub(super) const INVALID_CANCEL_CODE_RANGE: &str = "cancellation exit code is out of range";
pub(super) const INVALID_CODE_OVERLAP: &str =
    "exit code appears in both expected-negative and cancellation sets";
pub(super) const INVALID_BARE_PROGRAM_NO_PATH: &str =
    "bare program name requires PATH in child environment";

/// Rejects malformed or contradictory invocation inputs before spawn.
///
/// `caller_path` is the current process PATH and is only used to decide whether an inherited
/// child environment would still provide PATH for bare-program lookup.
pub(super) fn validate_invocation(
    invocation: &ProcessInvocation,
    caller_path: Option<&OsStr>,
) -> Result<(), ProcessError> {
    if invocation.program.is_empty() {
        return Err(ProcessError::invalid_invocation(
            invocation,
            INVALID_EMPTY_PROGRAM,
        ));
    }

    if has_nul(&invocation.program) {
        return Err(ProcessError::invalid_invocation(
            invocation,
            INVALID_PROGRAM_NUL,
        ));
    }

    for argument in &invocation.args {
        if has_nul(argument) {
            return Err(ProcessError::invalid_invocation(
                invocation,
                INVALID_ARGUMENT_NUL,
            ));
        }
    }

    validate_environment(invocation)?;
    validate_codes(invocation)?;

    if is_bare_program(&invocation.program) && !child_environment_has_path(invocation, caller_path)
    {
        return Err(ProcessError::invalid_invocation(
            invocation,
            INVALID_BARE_PROGRAM_NO_PATH,
        ));
    }

    Ok(())
}

/// Validates environment names/values and forbids set/unset overlap for one invocation.
fn validate_environment(invocation: &ProcessInvocation) -> Result<(), ProcessError> {
    match &invocation.environment {
        Environment::Inherit { set, unset } => {
            for (name, value) in set {
                validate_env_name(invocation, name)?;
                if has_nul(value) {
                    return Err(ProcessError::invalid_invocation(
                        invocation,
                        INVALID_ENV_VALUE_NUL,
                    ));
                }
            }

            for name in unset {
                validate_env_name(invocation, name)?;
            }

            let set_names: HashSet<&OsStr> = set.iter().map(|(name, _)| name.as_os_str()).collect();
            if unset
                .iter()
                .any(|name| set_names.contains(name.as_os_str()))
            {
                return Err(ProcessError::invalid_invocation(
                    invocation,
                    INVALID_ENV_SET_UNSET_OVERLAP,
                ));
            }
        }
        Environment::Empty { set } => {
            for (name, value) in set {
                validate_env_name(invocation, name)?;
                if has_nul(value) {
                    return Err(ProcessError::invalid_invocation(
                        invocation,
                        INVALID_ENV_VALUE_NUL,
                    ));
                }
            }
        }
    }

    Ok(())
}

/// Enforces the environment-name rules accepted by child-process spawning.
fn validate_env_name(invocation: &ProcessInvocation, name: &OsStr) -> Result<(), ProcessError> {
    if name.is_empty() {
        return Err(ProcessError::invalid_invocation(
            invocation,
            INVALID_ENV_NAME_EMPTY,
        ));
    }
    if has_nul(name) {
        return Err(ProcessError::invalid_invocation(
            invocation,
            INVALID_ENV_NAME_NUL,
        ));
    }
    if name.as_bytes().contains(&b'=') {
        return Err(ProcessError::invalid_invocation(
            invocation,
            INVALID_ENV_NAME_EQUALS,
        ));
    }

    Ok(())
}

/// Ensures configured classification exit codes are in range and mutually exclusive.
fn validate_codes(invocation: &ProcessInvocation) -> Result<(), ProcessError> {
    for code in &invocation.negative_exit_codes {
        if !is_supported_exit_code(*code) {
            return Err(ProcessError::invalid_invocation(
                invocation,
                INVALID_NEGATIVE_CODE_RANGE,
            ));
        }
    }

    for code in &invocation.cancel_exit_codes {
        if !is_supported_exit_code(*code) {
            return Err(ProcessError::invalid_invocation(
                invocation,
                INVALID_CANCEL_CODE_RANGE,
            ));
        }
    }

    let negative_codes: HashSet<i32> = invocation.negative_exit_codes.iter().copied().collect();
    if invocation
        .cancel_exit_codes
        .iter()
        .any(|code| negative_codes.contains(code))
    {
        return Err(ProcessError::invalid_invocation(
            invocation,
            INVALID_CODE_OVERLAP,
        ));
    }

    Ok(())
}

/// Restricts classification codes to the conventional nonzero shell exit-code range.
fn is_supported_exit_code(code: i32) -> bool {
    (1..=255).contains(&code)
}

/// Rejects embedded NUL because argv/env values are passed as C-string boundaries.
fn has_nul(value: &OsStr) -> bool {
    value.as_bytes().contains(&0)
}

/// Returns whether program lookup depends on PATH instead of an explicit slash-containing path.
fn is_bare_program(program: &OsStr) -> bool {
    !program.as_bytes().contains(&b'/')
}

/// Resolves whether PATH will exist in the child after applying this environment policy.
fn child_environment_has_path(invocation: &ProcessInvocation, caller_path: Option<&OsStr>) -> bool {
    match &invocation.environment {
        Environment::Empty { set } => set_has_path(set),
        Environment::Inherit { set, unset } => {
            if set_has_path(set) {
                true
            } else if unset_has_path(unset) {
                false
            } else {
                caller_path.is_some()
            }
        }
    }
}

/// Checks whether explicit environment settings define PATH for the child.
fn set_has_path(set: &[(OsString, OsString)]) -> bool {
    set.iter().any(|(name, _)| name == OsStr::new("PATH"))
}

/// Checks whether inherited environment removes PATH for the child.
fn unset_has_path(unset: &[OsString]) -> bool {
    unset.iter().any(|name| name == OsStr::new("PATH"))
}
