//! Unit tests for the help, hint, and agent-guide text (`src/cli/text.rs`).

use super::*;
use crate::cli::Context;

fn ctx(color: bool) -> Context {
    Context {
        program_name: "wto".to_string(),
        color,
        stdout_is_terminal: false,
    }
}

#[test]
fn help_text_contains_the_bats_pinned_strings() {
    let text = help_text(&ctx(false));
    assert!(text.contains("██╗    ██╗████████╗ ██████╗"));
    assert!(text.contains(&format!("wto v{VERSION} - WorkTree Organizer")));
    assert!(text.contains("wto [status] [--format table|json]"));
    assert!(text.contains("wto init [directory]"));
    assert!(text.contains("wto new [-y] <branch> [--from <branch>]"));
    assert!(text.contains("wto worktree version"));
    assert!(text.contains("Status table icons"));
    assert!(text.contains("✓  Clean worktree"));
    assert!(text.contains("⚠  Uncommitted changes"));
    assert!(text.contains("✗  Worktree path is missing"));
    assert!(text.contains("↑N Commits ahead"));
    assert!(text.contains("↓N Commits behind"));
    assert!(text.contains("Structure"));
}

#[test]
fn help_text_uses_the_given_program_name() {
    let text = help_text(&Context {
        program_name: "custom-wto".to_string(),
        color: false,
        stdout_is_terminal: false,
    });
    assert!(text.contains("custom-wto init [directory]"));
}

#[test]
fn help_text_has_no_ansi_escapes_when_color_is_disabled() {
    assert!(!help_text(&ctx(false)).contains('\u{1b}'));
}

#[test]
fn help_text_has_ansi_escapes_when_color_is_enabled() {
    assert!(help_text(&ctx(true)).contains('\u{1b}'));
}

#[test]
fn usage_hint_contains_the_bats_pinned_strings_and_not_the_full_structure() {
    let hint = usage_hint(&ctx(false));
    assert!(hint.contains("Usage: wto <command> [options]"));
    assert!(
        hint.contains("Commands: status, init, clone, new, create, tmux, version, close, agent")
    );
    assert!(
        hint.contains("Worktree: wto worktree <status|init|new|create|tmux|version|close|agent>")
    );
    assert!(hint.contains("Run 'wto --help' for full usage."));
    assert!(!hint.contains("Structure:"));
}

#[test]
fn agent_guide_documents_new_from() {
    let guide = agent_guide(&ctx(false));
    assert!(guide.contains("new --yes <branch> [--from <origin-branch>]"));
}

#[test]
fn agent_guide_has_no_ansi_escapes_even_when_color_is_enabled() {
    // The shell `cmd_agent` applies no styling; this slice matches it.
    assert!(!agent_guide(&ctx(true)).contains('\u{1b}'));
}
