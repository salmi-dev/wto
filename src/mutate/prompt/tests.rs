use super::*;
use std::io::Cursor;

// --- write_to: the production write path, exercised against in-memory
// buffers rather than the shared test process's own real stderr ----------

#[test]
fn write_to_writes_the_exact_bytes_given() {
    let mut buffer: Vec<u8> = Vec::new();
    write_to(&mut buffer, "hello there").expect("write must succeed");
    assert_eq!(buffer, b"hello there");
}

struct FailingWriter;

impl Write for FailingWriter {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "simulated"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn write_to_maps_a_genuine_write_failure_to_prompt_error_write() {
    let mut writer = FailingWriter;
    let error = write_to(&mut writer, "text").expect_err("the writer always fails");
    assert_eq!(error, PromptError::Write(io::ErrorKind::BrokenPipe));
}

// --- read_line_from: empty answer, end of input, and a genuine read
// failure, all without touching the shared test process's own stdin -----

#[test]
fn read_line_from_returns_the_trimmed_line() {
    let mut reader = Cursor::new(b"hello\n".to_vec());
    assert_eq!(read_line_from(&mut reader).unwrap(), "hello");
}

#[test]
fn read_line_from_trims_a_trailing_carriage_return_too() {
    let mut reader = Cursor::new(b"hello\r\n".to_vec());
    assert_eq!(read_line_from(&mut reader).unwrap(), "hello");
}

#[test]
fn read_line_from_returns_empty_for_a_blank_line() {
    let mut reader = Cursor::new(b"\n".to_vec());
    assert_eq!(read_line_from(&mut reader).unwrap(), "");
}

#[test]
fn read_line_from_returns_empty_at_true_end_of_input() {
    // An empty `Cursor` yields `Ok(0)` from `read_line` immediately,
    // matching the shell's `read -r answer || answer=` end-of-input
    // handling (R-TTY-04): not an error, an empty answer.
    let mut reader = Cursor::new(Vec::<u8>::new());
    assert_eq!(read_line_from(&mut reader).unwrap(), "");
}

struct FailingReader;

impl std::io::Read for FailingReader {
    fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("simulated"))
    }
}

#[test]
fn read_line_from_maps_a_genuine_read_failure_to_prompt_error_read() {
    let mut reader = std::io::BufReader::new(FailingReader);
    let error = read_line_from(&mut reader).expect_err("the reader always fails");
    assert_eq!(error, PromptError::Read(io::ErrorKind::Other));
}

// --- format_ask_text / format_confirm_text: exact prompt text, with and
// without color (R-TTY-03) -------------------------------------------------

#[test]
fn format_ask_text_includes_the_bracketed_default_and_colon_when_default_is_non_empty() {
    let text = format_ask_text(false, "Directory/basedir", "origin");
    assert_eq!(text, "Directory/basedir [origin]: ");
}

#[test]
fn format_ask_text_omits_the_bracket_when_default_is_empty() {
    let text = format_ask_text(false, "Directory/basedir", "");
    assert_eq!(text, "Directory/basedir: ");
}

#[test]
fn format_ask_text_has_ansi_escapes_when_color_is_enabled() {
    let text = format_ask_text(true, "Directory/basedir", "origin");
    assert!(text.contains('\u{1b}'), "text: {text:?}");
    assert!(text.contains("Directory/basedir"));
    assert!(text.contains("[origin]"));
}

#[test]
fn format_confirm_text_uses_y_n_default_for_default_yes() {
    assert_eq!(
        format_confirm_text(false, "Create main worktree now?", true),
        "Create main worktree now? [Y/n] "
    );
}

#[test]
fn format_confirm_text_uses_lowercase_n_default_for_default_no() {
    assert_eq!(
        format_confirm_text(false, "Create tmux session for this worktree?", false),
        "Create tmux session for this worktree? [y/N] "
    );
}

// --- interpret_confirm_answer: the full y/yes/n/no/empty/unrecognized
// matrix, case-insensitively ------------------------------------------------

#[test]
fn interpret_confirm_answer_accepts_y_and_yes_case_insensitively() {
    for answer in ["y", "Y", "yes", "YES", "Yes"] {
        assert!(interpret_confirm_answer(answer, false), "answer: {answer}");
    }
}

#[test]
fn interpret_confirm_answer_accepts_n_and_no_case_insensitively() {
    for answer in ["n", "N", "no", "NO", "No"] {
        assert!(!interpret_confirm_answer(answer, true), "answer: {answer}");
    }
}

#[test]
fn interpret_confirm_answer_applies_the_default_on_empty() {
    assert!(interpret_confirm_answer("", true));
    assert!(!interpret_confirm_answer("", false));
}

#[test]
fn interpret_confirm_answer_treats_unrecognized_text_as_no() {
    assert!(!interpret_confirm_answer("maybe", true));
}

// --- FakePrompter: transcript ordering and configured-answer playback ----

#[test]
fn fake_prompter_records_the_interleaved_transcript_in_call_order() {
    let mut fake = FakePrompter::new();
    fake.push_text_answer(Ok("custom-dir".to_string()));
    fake.push_confirm_answer(Ok(true));

    fake.write_stderr("info cloning url\n").unwrap();
    let answer = fake.ask_text(false, "Directory/basedir", "origin").unwrap();
    assert_eq!(answer, "custom-dir");
    fake.write_stderr("ok bare repository created\n").unwrap();
    let confirmed = fake
        .confirm(false, "Create main worktree now?", true)
        .unwrap();
    assert!(confirmed);

    assert_eq!(
        fake.events(),
        &[
            PrompterEvent::WriteStderr("info cloning url\n".to_string()),
            PrompterEvent::AskText("Directory/basedir".to_string(), "origin".to_string()),
            PrompterEvent::WriteStderr("ok bare repository created\n".to_string()),
            PrompterEvent::Confirm("Create main worktree now?".to_string(), true),
        ]
    );
}

#[test]
#[should_panic(expected = "no more configured ask_text answers")]
fn fake_prompter_panics_when_ask_text_answers_are_exhausted() {
    let mut fake = FakePrompter::new();
    let _ = fake.ask_text(false, "prompt", "default");
}

#[test]
fn fake_prompter_fail_next_write_fails_only_the_next_write_stderr_call() {
    let mut fake = FakePrompter::new();
    fake.fail_next_write(PromptError::Write(io::ErrorKind::BrokenPipe));

    let first = fake.write_stderr("one");
    assert_eq!(first, Err(PromptError::Write(io::ErrorKind::BrokenPipe)));

    let second = fake.write_stderr("two");
    assert_eq!(second, Ok(()));

    assert_eq!(
        fake.events(),
        &[
            PrompterEvent::WriteStderr("one".to_string()),
            PrompterEvent::WriteStderr("two".to_string()),
        ]
    );
}

// --- PromptError::Display: the "Failed to ..." phrasing used when a
// prompt I/O failure is reported on stderr ----------------------------------

#[test]
fn prompt_error_display_names_write_and_read_distinctly() {
    assert_eq!(
        PromptError::Write(io::ErrorKind::BrokenPipe).to_string(),
        "Failed to write prompt output (BrokenPipe)."
    );
    assert_eq!(
        PromptError::Read(io::ErrorKind::Other).to_string(),
        "Failed to read prompt answer (Other)."
    );
}
