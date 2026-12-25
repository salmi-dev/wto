//! Unit tests for the color policy of R-TTY-03 (`src/cli/style.rs`).

use super::*;

fn env<'a>(
    wto_color: Option<&'a str>,
    no_color: Option<&'a str>,
    term: Option<&'a str>,
) -> ColorEnv<'a> {
    ColorEnv {
        wto_color,
        no_color,
        term,
    }
}

#[test]
fn wto_color_always_enables_color_regardless_of_other_variables() {
    assert!(color_enabled(&env(Some("always"), Some("1"), Some("dumb"))));
    assert!(color_enabled(&env(Some("always"), None, None)));
}

#[test]
fn wto_color_never_disables_color_regardless_of_other_variables() {
    assert!(!color_enabled(&env(Some("never"), None, Some("xterm"))));
}

#[test]
fn auto_mode_enables_color_when_no_color_is_unset_and_term_is_not_dumb() {
    assert!(color_enabled(&env(None, None, Some("xterm"))));
    assert!(color_enabled(&env(Some("auto"), None, Some("xterm"))));
}

#[test]
fn auto_mode_disables_color_when_no_color_is_set_to_a_non_empty_value() {
    assert!(!color_enabled(&env(None, Some("1"), Some("xterm"))));
}

#[test]
fn auto_mode_ignores_an_empty_no_color_value() {
    assert!(color_enabled(&env(None, Some(""), Some("xterm"))));
}

#[test]
fn auto_mode_disables_color_when_term_is_dumb() {
    assert!(!color_enabled(&env(None, None, Some("dumb"))));
}

#[test]
fn auto_mode_treats_unset_term_as_dumb() {
    assert!(!color_enabled(&env(None, None, None)));
}

#[test]
fn style_wraps_text_only_when_color_is_enabled() {
    assert_eq!(style(true, RED, "error"), format!("{RED}error{RESET}"));
    assert_eq!(style(false, RED, "error"), "error");
}
