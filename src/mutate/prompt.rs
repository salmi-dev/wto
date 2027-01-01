//! Interactive prompt/output port (#14): the three methods through which
//! every byte of `clone`'s (and later #14 slices') own stderr output
//! flows, in the exact order the command produces it (R-TTY-04). A
//! production implementation ([`StdPrompter`]) writes to real stderr and
//! reads one line from real stdin directly — not a child process, not a
//! second spawn point (`std::io::stdin()`/`stderr()` are not a
//! `Command`; every `git`/`gh`/`mkdir` invocation still goes through
//! [`crate::process::run`], the sole subprocess spawn point). Test code
//! uses `FakePrompter` instead (this module's own `#[cfg(test)]`-only
//! test double, so it is not an intra-doc link here), which records the
//! exact interleaved transcript and plays back a finite, configured
//! sequence of answers.
//!
//! [`StdPrompter`]'s own formatting/parsing logic (prompt-text
//! composition, one-line reads with empty-or-EOF-applies-default
//! semantics, and the `y`/`yes`/`n`/`no` match) is implemented as free
//! functions parameterized over a generic `Write`/`BufRead` rather than
//! hardcoded to `io::stdin()`/`io::stderr()`, so unit tests exercise the
//! exact production logic against in-memory buffers (`src/mutate/
//! prompt/tests.rs`) instead of redirecting the shared test process's own
//! real stdin — which `cargo test`'s default parallel execution makes
//! unsafe, since file descriptor 0 is a process-wide resource no two
//! concurrently running tests could redirect independently. Shared Bats
//! characterization (T-TTY-04a/04b) exercises the real thing end to end
//! with piped stdin, exactly as it does for the shell oracle today.

use std::io::{self, BufRead, Write};

use crate::cli::style::{self, BOLD, DIM};

/// A prompt/output I/O failure (#14): a genuine write or non-EOF read
/// failure, never constructed for end of input (R-TTY-04 defines end of
/// input as an empty answer, handled directly by [`Prompter::ask_text`]
/// and [`Prompter::confirm`] instead of erroring). Carries only an
/// [`io::ErrorKind`], matching the `process-error-model` contract's
/// redaction spirit, applied here to this non-child-process failure
/// surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptError {
    /// A write to stderr failed.
    Write(io::ErrorKind),
    /// A read from stdin failed for a reason other than end of input.
    Read(io::ErrorKind),
}

impl std::fmt::Display for PromptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PromptError::Write(kind) => write!(f, "Failed to write prompt output ({kind:?})."),
            PromptError::Read(kind) => write!(f, "Failed to read prompt answer ({kind:?})."),
        }
    }
}

/// The interactive prompt/output port (#14): every one of a command's own
/// stderr bytes — plain progress/result messages and prompts alike —
/// flows through this one trait, so they interleave in exactly the order
/// the command produces them (there is no second, separate output
/// channel that could drift out of order relative to the prompts).
pub trait Prompter {
    /// Writes `text` to stderr immediately, exactly as given (the caller
    /// supplies its own trailing newline where needed, matching
    /// [`crate::mutate::support::error_line`]/`success_text`'s own
    /// convention).
    fn write_stderr(&mut self, text: &str) -> Result<(), PromptError>;

    /// Writes a styled `<prompt> [<default>]: ` (or `<prompt>: ` when
    /// `default` is empty) to stderr and reads one line from stdin,
    /// trimmed of its line terminator; an empty answer or end of input
    /// returns `default` (R-TTY-04's `prompt_text` semantics). `color`
    /// controls ANSI styling (R-TTY-03).
    fn ask_text(&mut self, color: bool, prompt: &str, default: &str)
    -> Result<String, PromptError>;

    /// Writes a styled `<prompt> [Y/n] ` or `<prompt> [y/N] ` to stderr
    /// and reads one line from stdin; `y`/`yes` (case-insensitive) is
    /// `true`, `n`/`no` (case-insensitive) is `false`, an empty answer or
    /// end of input applies `default_yes`, and any other non-empty,
    /// unrecognized answer is `false` (R-TTY-04's `confirm` semantics).
    /// `color` controls ANSI styling (R-TTY-03).
    fn confirm(
        &mut self,
        color: bool,
        prompt: &str,
        default_yes: bool,
    ) -> Result<bool, PromptError>;
}

/// Writes `text` to `writer`, mapping any failure to [`PromptError::Write`].
fn write_to(writer: &mut impl Write, text: &str) -> Result<(), PromptError> {
    writer
        .write_all(text.as_bytes())
        .map_err(|error| PromptError::Write(error.kind()))
}

/// Reads one line from `reader`, mapping a non-EOF failure to
/// [`PromptError::Read`]. End of input (`Ok(0)`, nothing at all was read)
/// is not an error: it returns an empty string, R-TTY-04's defined "empty
/// answer" case, identically to a line holding only its terminator.
fn read_line_from(reader: &mut impl BufRead) -> Result<String, PromptError> {
    let mut line = String::new();
    let read = reader
        .read_line(&mut line)
        .map_err(|error| PromptError::Read(error.kind()))?;
    if read == 0 {
        return Ok(String::new());
    }
    Ok(line.trim_end_matches(['\n', '\r']).to_string())
}

/// Composes [`Prompter::ask_text`]'s prompt text: the shell `prompt_text`
/// helper's exact shape (`wto:243-254`) — `<prompt> [<default>]: ` when
/// `default` is non-empty, `<prompt>: ` otherwise.
fn format_ask_text(color: bool, prompt: &str, default: &str) -> String {
    if default.is_empty() {
        format!("{}: ", style::style(color, BOLD, prompt))
    } else {
        format!(
            "{} {}: ",
            style::style(color, BOLD, prompt),
            style::style(color, DIM, &format!("[{default}]"))
        )
    }
}

/// Composes [`Prompter::confirm`]'s prompt text: the shell `confirm`
/// helper's exact shape (`wto:214-240`) — `<prompt> [Y/n] ` when
/// `default_yes`, `<prompt> [y/N] ` otherwise.
fn format_confirm_text(color: bool, prompt: &str, default_yes: bool) -> String {
    let suffix = if default_yes { "[Y/n]" } else { "[y/N]" };
    format!(
        "{} {} ",
        style::style(color, BOLD, prompt),
        style::style(color, DIM, suffix)
    )
}

/// Interprets a raw `confirm` answer per R-TTY-04/the shell `confirm`
/// helper's `case` match: `y`/`yes` (case-insensitive) is `true`, `n`/`no`
/// (case-insensitive) is `false`, empty applies `default_yes`, and any
/// other non-empty text is `false` (the shell's `*) return 1` catch-all).
fn interpret_confirm_answer(answer: &str, default_yes: bool) -> bool {
    match answer.to_ascii_lowercase().as_str() {
        "y" | "yes" => true,
        "n" | "no" => false,
        "" => default_yes,
        _ => false,
    }
}

/// Production [`Prompter`]: writes to real stderr, reads one line at a
/// time from real stdin, holding its lock for the instance's lifetime
/// (there is only ever one `StdPrompter` per process invocation).
pub struct StdPrompter {
    stdin: io::StdinLock<'static>,
}

impl StdPrompter {
    /// Builds a `StdPrompter` over the real process stdin/stderr.
    pub fn new() -> Self {
        StdPrompter {
            stdin: io::stdin().lock(),
        }
    }
}

impl Default for StdPrompter {
    fn default() -> Self {
        Self::new()
    }
}

impl Prompter for StdPrompter {
    fn write_stderr(&mut self, text: &str) -> Result<(), PromptError> {
        write_to(&mut io::stderr(), text)
    }

    fn ask_text(
        &mut self,
        color: bool,
        prompt: &str,
        default: &str,
    ) -> Result<String, PromptError> {
        write_to(&mut io::stderr(), &format_ask_text(color, prompt, default))?;
        let answer = read_line_from(&mut self.stdin)?;
        Ok(if answer.is_empty() {
            default.to_string()
        } else {
            answer
        })
    }

    fn confirm(
        &mut self,
        color: bool,
        prompt: &str,
        default_yes: bool,
    ) -> Result<bool, PromptError> {
        write_to(
            &mut io::stderr(),
            &format_confirm_text(color, prompt, default_yes),
        )?;
        let answer = read_line_from(&mut self.stdin)?;
        Ok(interpret_confirm_answer(&answer, default_yes))
    }
}

/// One recorded [`FakePrompter`] call, in the order it occurred.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrompterEvent {
    /// A [`Prompter::write_stderr`] call's exact text.
    WriteStderr(String),
    /// A [`Prompter::ask_text`] call's `(prompt, default)` pair.
    AskText(String, String),
    /// A [`Prompter::confirm`] call's `(prompt, default_yes)` pair.
    Confirm(String, bool),
}

/// Test double for [`Prompter`] (#14): records every call in the single
/// order they occur and plays back a finite, pre-configured sequence of
/// answers, so unit tests assert the exact interleaved transcript without
/// a real terminal or PTY. `ask_text`/`confirm` panic if called with no
/// more configured answers (a test forgot to configure one); `write_stderr`
/// defaults to `Ok(())` unless a failure was explicitly queued with
/// [`FakePrompter::fail_next_write`], so most tests need not configure it
/// at all.
#[cfg(test)]
pub struct FakePrompter {
    events: Vec<PrompterEvent>,
    text_answers: std::collections::VecDeque<Result<String, PromptError>>,
    confirm_answers: std::collections::VecDeque<Result<bool, PromptError>>,
    write_failures: std::collections::VecDeque<PromptError>,
}

#[cfg(test)]
impl FakePrompter {
    /// Builds an empty `FakePrompter`: no recorded events, no configured
    /// answers.
    pub fn new() -> Self {
        FakePrompter {
            events: Vec::new(),
            text_answers: std::collections::VecDeque::new(),
            confirm_answers: std::collections::VecDeque::new(),
            write_failures: std::collections::VecDeque::new(),
        }
    }

    /// Queues `answer` as the result of the next [`Prompter::ask_text`]
    /// call.
    pub fn push_text_answer(&mut self, answer: Result<String, PromptError>) {
        self.text_answers.push_back(answer);
    }

    /// Queues `answer` as the result of the next [`Prompter::confirm`]
    /// call.
    pub fn push_confirm_answer(&mut self, answer: Result<bool, PromptError>) {
        self.confirm_answers.push_back(answer);
    }

    /// Makes the next [`Prompter::write_stderr`] call fail with `error`
    /// (still recording the attempted text first); every other call
    /// succeeds.
    pub fn fail_next_write(&mut self, error: PromptError) {
        self.write_failures.push_back(error);
    }

    /// Returns every recorded call, in the order it occurred.
    pub fn events(&self) -> &[PrompterEvent] {
        &self.events
    }
}

#[cfg(test)]
impl Default for FakePrompter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
impl Prompter for FakePrompter {
    fn write_stderr(&mut self, text: &str) -> Result<(), PromptError> {
        self.events
            .push(PrompterEvent::WriteStderr(text.to_string()));
        match self.write_failures.pop_front() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn ask_text(
        &mut self,
        _color: bool,
        prompt: &str,
        default: &str,
    ) -> Result<String, PromptError> {
        self.events.push(PrompterEvent::AskText(
            prompt.to_string(),
            default.to_string(),
        ));
        self.text_answers
            .pop_front()
            .unwrap_or_else(|| panic!("FakePrompter: no more configured ask_text answers"))
    }

    fn confirm(
        &mut self,
        _color: bool,
        prompt: &str,
        default_yes: bool,
    ) -> Result<bool, PromptError> {
        self.events
            .push(PrompterEvent::Confirm(prompt.to_string(), default_yes));
        self.confirm_answers
            .pop_front()
            .unwrap_or_else(|| panic!("FakePrompter: no more configured confirm answers"))
    }
}

#[cfg(test)]
#[path = "prompt/tests.rs"]
mod tests;
