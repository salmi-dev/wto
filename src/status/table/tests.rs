use super::*;

fn sample(
    name: &str,
    branch: &str,
    remote: &str,
    state: &str,
    ahead: i64,
    behind: i64,
) -> WorktreeJson {
    WorktreeJson {
        current: false,
        name: name.to_string(),
        branch: branch.to_string(),
        remote_branch: remote.to_string(),
        pr: "-".to_string(),
        pr_state: "-".to_string(),
        pr_url: String::new(),
        tmux_session: "-".to_string(),
        state: state.to_string(),
        ahead,
        behind,
        path: format!("/base/{name}"),
    }
}

/// Counts box-drawing structural properties the way `test/wto.bats`'s
/// "status --format table prints a banner and box-drawing table" awk check
/// does: every `│`-line holds exactly 5 verticals (4 columns), every
/// `┌│├└`-line has the same rendered width (glyphs/box characters
/// normalized to one ASCII byte each, color escapes stripped), and the
/// separator/body line counts are returned for the caller to assert.
struct Shape {
    body_lines: usize,
    separator_lines: usize,
    uniform_width: bool,
    every_body_line_has_five_bars: bool,
}

fn strip_ansi(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            // Skip the CSI sequence up to and including its final byte 'm'.
            for c in chars.by_ref() {
                if c == 'm' {
                    break;
                }
            }
            continue;
        }
        out.push(ch);
    }
    out
}

fn normalize_box_chars(line: &str) -> String {
    line.chars()
        .map(|c| match c {
            '┌' | '┬' | '┐' | '├' | '┼' | '┤' | '└' | '┴' | '┘' => '+',
            '─' => '-',
            '│' => '|',
            '✓' | '↓' => 'v',
            '⚠' => '!',
            '✗' => 'x',
            '↑' => '^',
            other => other,
        })
        .collect()
}

fn analyze_shape(output: &str) -> Shape {
    let mut body_lines = 0;
    let mut separator_lines = 0;
    let mut width: Option<usize> = None;
    let mut uniform_width = true;
    let mut every_body_line_has_five_bars = true;

    for raw_line in output.lines() {
        let stripped = strip_ansi(raw_line);
        let first = match stripped.chars().next() {
            Some(c) => c,
            None => continue,
        };
        if !matches!(first, '┌' | '│' | '├' | '└') {
            continue;
        }
        if first == '│' {
            body_lines += 1;
            let bars = stripped.matches('│').count();
            if bars != 5 {
                every_body_line_has_five_bars = false;
            }
        }
        if first == '├' {
            separator_lines += 1;
        }
        let normalized = normalize_box_chars(&stripped);
        match width {
            None => width = Some(normalized.chars().count()),
            Some(w) if w != normalized.chars().count() => uniform_width = false,
            _ => {}
        }
    }

    Shape {
        body_lines,
        separator_lines,
        uniform_width,
        every_body_line_has_five_bars,
    }
}

// --- T-JSN-06a: banner, status line, header, and box-drawing shape ---

#[test]
fn table_prints_banner_status_line_and_header_row() {
    let worktrees = [
        sample("managed-main", "main", "origin/main", "clean", 0, 0),
        sample(
            "feature/status",
            "feature/status",
            "origin/feature/status",
            "clean",
            0,
            0,
        ),
    ];
    let output = render("/base", &worktrees, false);

    assert!(output.contains("██╗    ██╗████████╗ ██████╗"), "{output}");
    assert!(output.contains("status /base"), "{output}");
    assert!(output.contains("┌"), "{output}");
    assert!(output.contains("│ here │ worktree"), "{output}");
    assert!(output.contains("├"), "{output}");
    assert!(output.contains("└"), "{output}");
    assert!(output.contains("managed-main"), "{output}");
    assert!(output.contains("feature/status"), "{output}");
    assert!(output.contains("-> origin/main"), "{output}");
    assert!(output.contains("-> origin/feature/status"), "{output}");

    let shape = analyze_shape(&output);
    assert!(shape.every_body_line_has_five_bars, "{output}");
    assert!(shape.uniform_width, "{output}");
    assert_eq!(shape.body_lines, 5, "{output}");
    assert_eq!(shape.separator_lines, 2, "{output}");
}

// --- T-JSN-06b: dirty/ahead/behind badges inline, no separate columns ---

#[test]
fn table_shows_dirty_and_ahead_behind_badges_inline_in_the_worktree_column() {
    let worktrees = [sample(
        "feature/status",
        "feature/status",
        "origin/feature/status",
        "dirty",
        1,
        1,
    )];
    let output = render("/base", &worktrees, true);

    assert!(output.contains("\u{1b}[33m⚠\u{1b}[0m"), "{output}");
    assert!(output.contains("\u{1b}[33m↑1\u{1b}[0m"), "{output}");
    assert!(output.contains("\u{1b}[33m↓1\u{1b}[0m"), "{output}");
    assert!(!output.contains("│ state "), "{output}");
    assert!(!output.contains("│ ahead "), "{output}");
    assert!(!output.contains("│ behind "), "{output}");
}

// --- T-JSN-06c / T-TTY-03d: remote prefix and divergent branch coloring ---

#[test]
fn table_distinguishes_the_remote_prefix_and_divergent_local_branch_with_color() {
    let worktrees = [
        sample(
            "local/status",
            "local/status",
            "origin/feature/status",
            "clean",
            0,
            0,
        ),
        sample("missing/status", "missing/status", "-", "missing", 0, 0),
    ];
    let output = render("/base", &worktrees, true);

    assert!(output.contains("\u{1b}[32m✓\u{1b}[0m"), "{output}");
    assert!(output.contains("\u{1b}[31m✗\u{1b}[0m"), "{output}");
    assert!(output.contains("\u{1b}[34morigin/"), "{output}");
    assert!(
        output.contains("\u{1b}[36mfeature/status\u{1b}[0m"),
        "{output}"
    );
    assert!(output.contains("\u{1b}[33m+ local/status"), "{output}");
}

// --- Color independence (R-TTY-03/D4): table coloring follows the `color`
// parameter only, never any terminal check (the caller already resolved
// that) ---

#[test]
fn table_has_no_ansi_escape_when_color_is_disabled() {
    let worktrees = [sample("managed-main", "main", "origin/main", "clean", 0, 0)];
    let output = render("/base", &worktrees, false);
    assert!(!output.contains('\u{1b}'), "{output}");
}

#[test]
fn table_has_ansi_escapes_when_color_is_enabled() {
    let worktrees = [sample("managed-main", "main", "origin/main", "clean", 0, 0)];
    let output = render("/base", &worktrees, true);
    assert!(output.contains('\u{1b}'), "{output}");
}

// --- Empty worktrees: header and borders still render ---

#[test]
fn table_with_no_worktrees_still_renders_the_header_and_borders() {
    let output = render("/base", &[], false);
    assert!(output.contains("│ here │ worktree"), "{output}");
    let shape = analyze_shape(&output);
    assert_eq!(shape.body_lines, 1, "{output}");
    assert_eq!(shape.separator_lines, 1, "{output}");
}

// --- Current worktree marker ---

#[test]
fn current_worktree_shows_a_green_asterisk_in_the_here_column() {
    let mut worktree = sample("managed-main", "main", "origin/main", "clean", 0, 0);
    worktree.current = true;
    let output = render("/base", &[worktree], true);
    assert!(output.contains("\u{1b}[32m*\u{1b}[0m"), "{output}");
}
