//! `wto` is a command-line tool for managing Git worktrees and related operations.
//! The binary entry point wires feature modules; reusable process APIs live in `process`.

use std::ffi::OsString;
use std::io::{IsTerminal, Write};
use std::path::Path;

mod cli;
mod layout;
mod mutate;
mod process;
mod status;

/// Builds the dispatch [`cli::Context`] from the real process environment:
/// the program name is the basename of `argv[0]` (falling back to `wto`),
/// color follows [`cli::style::color_enabled_from_process_env`], the
/// terminal flag follows stdout, `tmux_is_active` follows whether `TMUX`
/// is set and non-empty, `cwd` is the real current directory (falling back
/// to `.` if it cannot be read), and the `git`/`gh`/`tmux` programs are the
/// real executables ([`status::Programs::system`]).
fn context_from_env(argv0: Option<&OsString>) -> cli::Context {
    let program_name = argv0
        .map(Path::new)
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "wto".to_string());

    cli::Context {
        program_name,
        color: cli::style::color_enabled_from_process_env(),
        stdout_is_terminal: std::io::stdout().is_terminal(),
        tmux_is_active: std::env::var_os("TMUX").is_some_and(|value| !value.is_empty()),
        cwd: std::env::current_dir().unwrap_or_else(|_| Path::new(".").to_path_buf()),
        programs: status::Programs::system(),
    }
}

fn main() {
    let mut argv = std::env::args_os();
    let argv0 = argv.next();
    let args: Vec<OsString> = argv.collect();
    let ctx = context_from_env(argv0.as_ref());

    let outcome = cli::dispatch(&args, &ctx);

    // `write_all` (never `print!`/`println!`, which panic on a closed pipe)
    // so a broken stdout or stderr pipe exits 1 instead of a panic (R-STR-02).
    let stdout_ok = std::io::stdout()
        .write_all(outcome.stdout.as_bytes())
        .is_ok();
    let stderr_ok = std::io::stderr()
        .write_all(outcome.stderr.as_bytes())
        .is_ok();

    let exit_code = if stdout_ok && stderr_ok {
        outcome.exit_code
    } else {
        1
    };
    std::process::exit(exit_code);
}

#[cfg(test)]
#[path = "main/tests.rs"]
mod tests;
