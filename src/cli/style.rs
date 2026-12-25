//! Color policy (R-TTY-03) and the ANSI styling helper shared by the help,
//! hint, and error text this slice renders.
//!
//! Color is controlled by `WTO_COLOR`, `NO_COLOR`, and `TERM`, mirroring the
//! shell `wto` top-of-file color block exactly: `always` forces color on,
//! `never` forces it off, and any other value (including unset) enables color
//! unless `NO_COLOR` is set to a non-empty value or `TERM` is `dumb` (an unset
//! `TERM` counts as `dumb`). Whether stdout is a terminal is never consulted
//! here (D4): that check belongs to the `version`/`status` default-format
//! requirement, not to color.

/// The subset of the process environment the color policy reads. Each field
/// is `None` when the variable is unset, matching `std::env::var` semantics
/// without requiring a real process environment, so the policy is testable
/// with synthetic values.
pub struct ColorEnv<'a> {
    /// `WTO_COLOR`: `always`, `never`, or any other value (including unset).
    pub wto_color: Option<&'a str>,
    /// `NO_COLOR`: color is disabled when this is set to a non-empty value.
    pub no_color: Option<&'a str>,
    /// `TERM`: color is disabled in `auto` mode when this is `dumb` or unset.
    pub term: Option<&'a str>,
}

/// Decides whether ANSI color is enabled for the given environment snapshot,
/// following the `WTO_COLOR`/`NO_COLOR`/`TERM` rule of R-TTY-03.
pub fn color_enabled(env: &ColorEnv<'_>) -> bool {
    match env.wto_color {
        Some("always") => true,
        Some("never") => false,
        _ => {
            let no_color_set = env.no_color.is_some_and(|value| !value.is_empty());
            if no_color_set {
                return false;
            }
            env.term.unwrap_or("dumb") != "dumb"
        }
    }
}

/// Reads `WTO_COLOR`, `NO_COLOR`, and `TERM` from the real process
/// environment and applies [`color_enabled`]. Kept separate from the pure
/// check so unit tests never depend on process-global state.
pub fn color_enabled_from_process_env() -> bool {
    let wto_color = std::env::var("WTO_COLOR").ok();
    let no_color = std::env::var("NO_COLOR").ok();
    let term = std::env::var("TERM").ok();
    color_enabled(&ColorEnv {
        wto_color: wto_color.as_deref(),
        no_color: no_color.as_deref(),
        term: term.as_deref(),
    })
}

/// ANSI SGR reset sequence.
pub const RESET: &str = "\u{1b}[0m";
/// ANSI SGR bold sequence.
pub const BOLD: &str = "\u{1b}[1m";
/// ANSI SGR dim sequence.
pub const DIM: &str = "\u{1b}[2m";
/// ANSI SGR red foreground sequence.
pub const RED: &str = "\u{1b}[31m";
/// ANSI SGR green foreground sequence.
pub const GREEN: &str = "\u{1b}[32m";
/// ANSI SGR yellow foreground sequence.
pub const YELLOW: &str = "\u{1b}[33m";
/// ANSI SGR blue foreground sequence.
pub const BLUE: &str = "\u{1b}[34m";
/// ANSI SGR cyan foreground sequence.
pub const CYAN: &str = "\u{1b}[36m";
/// ANSI SGR magenta foreground sequence.
pub const MAGENTA: &str = "\u{1b}[35m";

/// Wraps `text` in the given ANSI sequence followed by [`RESET`] when `color`
/// is enabled, and returns `text` unchanged otherwise. Mirrors the shell
/// `style()` helper.
pub fn style(color: bool, code: &str, text: &str) -> String {
    if color {
        format!("{code}{text}{RESET}")
    } else {
        text.to_string()
    }
}

#[cfg(test)]
#[path = "style/tests.rs"]
mod tests;
