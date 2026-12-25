//! Unit tests for the help, hint, and agent-guide text (`src/cli/text.rs`).

use super::*;
use crate::cli::Context;

fn ctx(color: bool) -> Context {
    Context::for_tests("wto", color, false)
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
    let text = help_text(&Context::for_tests("custom-wto", false, false));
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

// --- Terminal `version` text (R-TTY-02, `rust-cli-terminal-output`) -------

#[test]
fn terminal_version_text_contains_the_banner_version_and_dependency_list() {
    let text = terminal_version_text(&ctx(false));
    assert!(text.contains("██╗    ██╗████████╗ ██████╗"));
    assert!(text.contains(&format!("wto v{VERSION}")));
    assert!(text.contains("git"));
    assert!(text.contains("gh"));
    assert!(text.contains("fzf"));
    assert!(text.contains("tmux"));
}

#[test]
fn terminal_version_text_marks_git_gh_fzf_required_and_tmux_optional() {
    let text = terminal_version_text(&ctx(false));
    let git_line = text
        .lines()
        .find(|line| line.contains("git "))
        .expect("git line");
    let gh_line = text
        .lines()
        .find(|line| line.contains("gh "))
        .expect("gh line");
    let fzf_line = text
        .lines()
        .find(|line| line.contains("fzf"))
        .expect("fzf line");
    let tmux_line = text
        .lines()
        .find(|line| line.contains("tmux"))
        .expect("tmux line");
    assert!(git_line.contains("required"), "{git_line}");
    assert!(gh_line.contains("required"), "{gh_line}");
    assert!(fzf_line.contains("required"), "{fzf_line}");
    assert!(tmux_line.contains("optional"), "{tmux_line}");
}

#[test]
fn terminal_version_text_has_no_ansi_escapes_when_color_is_disabled() {
    assert!(!terminal_version_text(&ctx(false)).contains('\u{1b}'));
}

#[test]
fn terminal_version_text_has_ansi_escapes_when_color_is_enabled() {
    assert!(terminal_version_text(&ctx(true)).contains('\u{1b}'));
}
