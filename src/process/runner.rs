use super::error::ProcessError;
use super::invocation::{
    Environment, InputStream, OutputStream, ProcessInvocation, WorkingDirectory,
    validate_invocation,
};
use super::{CapturedOutput, ProcessOutput};
use std::fs;
use std::io::{self, Write};
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};
use std::thread;

const IO_REASON_WAIT_FAILED: &str = "failed to wait for child process";
const IO_REASON_STDIN_PIPE: &str = "failed to acquire child stdin pipe";
const IO_REASON_STDIN_PIPE_WAIT: &str =
    "failed to wait for child process after stdin pipe acquisition failure";
const IO_REASON_STDIN_WRITER_SPAWN: &str = "failed to create stdin writer thread";
const IO_REASON_STDIN_WRITER_PANIC: &str = "stdin writer thread panicked";
const IO_REASON_STDIN_WRITE: &str = "failed to write supplied stdin";
const IO_REASON_STDIN_WRITER_SPAWN_WAIT: &str =
    "failed to wait for child process after stdin writer thread failure";

/// Executes one invocation and returns typed success/failure.
///
/// Behavior highlights:
/// - validates malformed/contradictory invocation input before spawn;
/// - uses a single argv-based spawn path (no shell);
/// - preserves captured child bytes exactly;
/// - classifies nonzero exits with per-invocation cancellation/expected-negative sets.
///
/// Wait-error limitation: if `wait_with_output` fails while a stdin-writer thread exists, the
/// writer handle is detached and may outlive this function; no timeout or process termination is
/// attempted.
pub fn run(invocation: &ProcessInvocation) -> Result<ProcessOutput, ProcessError> {
    validate_invocation(invocation, std::env::var_os("PATH").as_deref())?;

    if let WorkingDirectory::Dir(path) = &invocation.working_directory {
        match fs::metadata(path) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) | Err(_) => return Err(ProcessError::invalid_working_directory(invocation)),
        }
    }

    let mut command = Command::new(&invocation.program);
    command.args(&invocation.args);

    if let WorkingDirectory::Dir(path) = &invocation.working_directory {
        command.current_dir(path);
    }

    apply_environment(&mut command, &invocation.environment);
    apply_stdin(&mut command, &invocation.stdin);
    apply_stdout(&mut command, &invocation.stdout);
    apply_stderr(&mut command, &invocation.stderr);

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return Err(ProcessError::missing_executable(invocation));
        }
        Err(err) => return Err(ProcessError::start(invocation, err.kind())),
    };

    let writer = match &invocation.stdin {
        InputStream::Bytes(bytes) => {
            let stdin = match child.stdin.take() {
                Some(stdin) => stdin,
                None => match child.wait_with_output() {
                    Ok(output) => {
                        return Err(ProcessError::io_with_output(
                            invocation,
                            IO_REASON_STDIN_PIPE,
                            None,
                            output,
                        ));
                    }
                    Err(wait_err) => {
                        return Err(ProcessError::io(
                            invocation,
                            IO_REASON_STDIN_PIPE_WAIT,
                            Some(wait_err.kind()),
                        ));
                    }
                },
            };

            let to_write = bytes.clone();
            match thread::Builder::new()
                .name("process-stdin-writer".to_owned())
                .spawn(move || write_supplied_stdin(stdin, to_write))
            {
                Ok(handle) => Some(handle),
                Err(err) => match child.wait_with_output() {
                    Ok(output) => {
                        return Err(ProcessError::io_with_output(
                            invocation,
                            IO_REASON_STDIN_WRITER_SPAWN,
                            Some(err.kind()),
                            output,
                        ));
                    }
                    Err(wait_err) => {
                        return Err(ProcessError::io(
                            invocation,
                            IO_REASON_STDIN_WRITER_SPAWN_WAIT,
                            Some(wait_err.kind()),
                        ));
                    }
                },
            }
        }
        InputStream::Null | InputStream::Inherit => None,
    };

    let output = match child.wait_with_output() {
        Ok(output) => output,
        Err(err) => {
            // `wait_with_output` failed before yielding a child status or captured bytes.
            // A live stdin writer handle (if any) is dropped without join to avoid a second
            // potentially-blocking wait path with no child status available.
            return Err(ProcessError::io(
                invocation,
                IO_REASON_WAIT_FAILED,
                Some(err.kind()),
            ));
        }
    };

    if let Some(handle) = writer {
        match handle.join() {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                if err.kind() != io::ErrorKind::BrokenPipe {
                    return Err(ProcessError::io_with_output(
                        invocation,
                        IO_REASON_STDIN_WRITE,
                        Some(err.kind()),
                        output,
                    ));
                }
            }
            Err(_) => {
                return Err(ProcessError::io_with_output(
                    invocation,
                    IO_REASON_STDIN_WRITER_PANIC,
                    None,
                    output,
                ));
            }
        }
    }

    if let Some(signal) = output.status.signal() {
        return Err(ProcessError::signal_terminated(
            invocation,
            signal,
            CapturedOutput {
                stdout: output.stdout,
                stderr: output.stderr,
            },
        ));
    }

    let Some(code) = output.status.code() else {
        return Err(ProcessError::unknown_status(
            invocation,
            CapturedOutput {
                stdout: output.stdout,
                stderr: output.stderr,
            },
        ));
    };

    if code == 0 {
        return Ok(ProcessOutput {
            code,
            stdout: output.stdout,
            stderr: output.stderr,
        });
    }

    let captured = CapturedOutput {
        stdout: output.stdout,
        stderr: output.stderr,
    };

    if invocation.cancel_exit_codes.contains(&code) {
        return Err(ProcessError::cancelled(invocation, code, captured));
    }

    if invocation.negative_exit_codes.contains(&code) {
        return Err(ProcessError::expected_negative(invocation, code, captured));
    }

    Err(ProcessError::non_zero_exit(invocation, code, captured))
}

/// Maps invocation environment policy onto `Command` without mutating caller process state.
fn apply_environment(command: &mut Command, environment: &Environment) {
    match environment {
        Environment::Inherit { set, unset } => {
            command.envs(set.iter().map(|(name, value)| (name, value)));
            for name in unset {
                command.env_remove(name);
            }
        }
        Environment::Empty { set } => {
            command.env_clear();
            command.envs(set.iter().map(|(name, value)| (name, value)));
        }
    }
}

/// Maps stdin policy to `Command` stdio wiring.
fn apply_stdin(command: &mut Command, input: &InputStream) {
    match input {
        InputStream::Null => {
            command.stdin(Stdio::null());
        }
        InputStream::Inherit => {
            command.stdin(Stdio::inherit());
        }
        InputStream::Bytes(_) => {
            command.stdin(Stdio::piped());
        }
    }
}

/// Maps stdout policy to `Command` stdio wiring.
fn apply_stdout(command: &mut Command, output: &OutputStream) {
    match output {
        OutputStream::Capture => {
            command.stdout(Stdio::piped());
        }
        OutputStream::Inherit => {
            command.stdout(Stdio::inherit());
        }
        OutputStream::Null => {
            command.stdout(Stdio::null());
        }
    }
}

/// Maps stderr policy to `Command` stdio wiring.
fn apply_stderr(command: &mut Command, output: &OutputStream) {
    match output {
        OutputStream::Capture => {
            command.stderr(Stdio::piped());
        }
        OutputStream::Inherit => {
            command.stderr(Stdio::inherit());
        }
        OutputStream::Null => {
            command.stderr(Stdio::null());
        }
    }
}

/// Writes the full supplied stdin payload, treating child-side early close as benign.
///
/// A `BrokenPipe` means the child closed stdin first; exit-status classification decides outcome.
fn write_supplied_stdin(mut stdin: std::process::ChildStdin, bytes: Vec<u8>) -> io::Result<()> {
    let mut offset = 0;
    while offset < bytes.len() {
        match stdin.write(&bytes[offset..]) {
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "write to child stdin returned 0 bytes",
                ));
            }
            Ok(written) => {
                offset += written;
            }
            Err(err) if err.kind() == io::ErrorKind::BrokenPipe => {
                return Ok(());
            }
            Err(err) => {
                return Err(err);
            }
        }
    }

    Ok(())
}
