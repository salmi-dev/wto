//! Status table renderer (R-JSN-06): the banner, a `status <baseDir>` line,
//! and a box-drawing table with `here`/`worktree`/`PR`/`tmux` columns,
//! badges inline in the `worktree` column. Consumes the typed
//! `(base_dir, &[json::WorktreeJson])` pair [`crate::status::gather_worktrees`]
//! already produces for the JSON pipeline -- the same in-memory records, not
//! the rendered JSON string (design.md's "Table renderer consumes the same
//! typed data" decision). Column widths are free (D8); only the Bats-pinned
//! strings (the banner, the `status <baseDir>` line, `│ here │ worktree`,
//! and the legend glyphs/colors) are a hard contract, matching the shell
//! `status_table_compact` oracle.

use crate::cli::style::{BLUE, BOLD, CYAN, DIM, GREEN, MAGENTA, RED, YELLOW, style};
use crate::cli::text::banner;

use super::json::WorktreeJson;

/// One line of the `worktree` column: the plain text and which color rule
/// applies to it (mirrors the shell oracle's three kinds of column-2 line).
enum WorktreeLine {
    /// The name-and-badge line (always present, always first): name in
    /// cyan, the state glyph in its state color, `↑N`/`↓N` in yellow.
    Name {
        name: String,
        glyph: &'static str,
        glyph_color: &'static str,
        ahead: i64,
        behind: i64,
    },
    /// The `-> <remoteBranch>` line (always present, always second): a
    /// `origin/` prefix is split out in blue/cyan; anything else renders
    /// solid blue.
    Remote(String),
    /// The `+ <branch>` divergence line (present only when the local
    /// branch differs from the stripped remote branch): solid yellow.
    Divergent(String),
}

impl WorktreeLine {
    /// The line's plain text (no color codes), used for column-width
    /// measurement and as the literal content of non-`Name` lines.
    fn plain(&self) -> String {
        match self {
            WorktreeLine::Name {
                name,
                glyph,
                ahead,
                behind,
                ..
            } => {
                let mut text = format!("{name} {glyph}");
                if *ahead > 0 {
                    text.push_str(&format!(" ↑{ahead}"));
                }
                if *behind > 0 {
                    text.push_str(&format!(" ↓{behind}"));
                }
                text
            }
            WorktreeLine::Remote(text) | WorktreeLine::Divergent(text) => text.clone(),
        }
    }

    /// Renders the line's colored content, with a one-space margin on each
    /// side and left-padded with plain spaces (no color) to `width` columns
    /// (measured on the plain text) — the same cell shape every column
    /// uses (` {content}{pad} `, matching the shell's ` %s%-*s%s ` cell
    /// format).
    fn render(&self, color: bool, width: usize) -> String {
        let plain = self.plain();
        let pad = " ".repeat(width.saturating_sub(plain.chars().count()));
        let content = match self {
            WorktreeLine::Name {
                name,
                glyph,
                glyph_color,
                ahead,
                behind,
                ..
            } => {
                let mut out = format!(
                    "{} {}",
                    style(color, CYAN, name),
                    style(color, glyph_color, glyph)
                );
                if *ahead > 0 {
                    out.push_str(&format!(" {}", style(color, YELLOW, &format!("↑{ahead}"))));
                }
                if *behind > 0 {
                    out.push_str(&format!(" {}", style(color, YELLOW, &format!("↓{behind}"))));
                }
                out
            }
            WorktreeLine::Remote(text) => {
                if let Some(suffix) = text.strip_prefix("-> origin/") {
                    format!(
                        "{}{}{}",
                        style(color, DIM, "-> "),
                        style(color, BLUE, "origin/"),
                        style(color, CYAN, suffix),
                    )
                } else {
                    style(color, BLUE, text)
                }
            }
            WorktreeLine::Divergent(text) => style(color, YELLOW, text),
        };
        format!(" {content}{pad} ")
    }
}

/// One table row (one worktree entry): the `here` marker, the `worktree`
/// column's lines (2 or 3, depending on branch divergence), and the `PR`/
/// `tmux` column values.
struct Row {
    here: bool,
    lines: Vec<WorktreeLine>,
    pr: String,
    tmux: String,
}

/// Picks the state glyph and its color for R-JSN-06's legend: `✓` clean,
/// `⚠` dirty, `✗` anything else (missing or unrecognized).
fn state_glyph(state: &str) -> (&'static str, &'static str) {
    match state {
        "clean" => ("✓", GREEN),
        "dirty" => ("⚠", YELLOW),
        _ => ("✗", RED),
    }
}

/// Builds one [`Row`] from a [`WorktreeJson`] entry, matching the shell
/// `status_table_compact` awk filter value-for-value.
fn build_row(entry: &WorktreeJson) -> Row {
    let (glyph, glyph_color) = state_glyph(&entry.state);
    let remote_stripped = entry
        .remote_branch
        .strip_prefix("origin/")
        .unwrap_or(&entry.remote_branch);

    let mut lines = vec![
        WorktreeLine::Name {
            name: entry.name.clone(),
            glyph,
            glyph_color,
            ahead: entry.ahead,
            behind: entry.behind,
        },
        WorktreeLine::Remote(format!("-> {}", entry.remote_branch)),
    ];
    if !entry.branch.is_empty() && entry.branch != remote_stripped {
        lines.push(WorktreeLine::Divergent(format!("+ {}", entry.branch)));
    }

    Row {
        here: entry.current,
        lines,
        pr: entry.pr.clone(),
        tmux: entry.tmux_session.clone(),
    }
}

/// Renders a border line (`┌─┬─┐`, `├─┼─┤`, or `└─┴─┘`) for the four column
/// widths.
fn border(left: &str, middle: &str, right: &str, widths: [usize; 4]) -> String {
    let mut out = String::from(left);
    for (index, width) in widths.into_iter().enumerate() {
        out.push_str(&"─".repeat(width + 2));
        out.push_str(if index == 3 { right } else { middle });
    }
    out.push('\n');
    out
}

/// Renders one generic cell (`here`, `PR`, or `tmux`): a space, the colored,
/// left-padded text, a space.
fn generic_cell(color: bool, code: &str, text: &str, width: usize) -> String {
    let pad = " ".repeat(width.saturating_sub(text.chars().count()));
    format!(" {}{} ", style(color, code, text), pad)
}

/// Renders the box-drawing table (the `here`/`worktree`/`PR`/`tmux` columns
/// of R-JSN-06) for `worktrees`, already-gathered by
/// [`crate::status::gather_worktrees`].
fn render_rows(worktrees: &[WorktreeJson], color: bool) -> String {
    let rows: Vec<Row> = worktrees.iter().map(build_row).collect();

    let mut col1_width = "here".chars().count();
    let mut col2_width = "worktree".chars().count();
    let mut col3_width = "PR".chars().count();
    let mut col4_width = "tmux".chars().count();
    for row in &rows {
        col1_width = col1_width.max(if row.here { 1 } else { 0 });
        col3_width = col3_width.max(row.pr.chars().count());
        col4_width = col4_width.max(row.tmux.chars().count());
        for line in &row.lines {
            col2_width = col2_width.max(line.plain().chars().count());
        }
    }
    let widths = [col1_width, col2_width, col3_width, col4_width];

    let mut out = String::new();
    out.push_str(&border("┌", "┬", "┐", widths));
    out.push('│');
    out.push_str(&generic_cell(color, BOLD, "here", col1_width));
    out.push('│');
    out.push_str(&generic_cell(color, BOLD, "worktree", col2_width));
    out.push('│');
    out.push_str(&generic_cell(color, BOLD, "PR", col3_width));
    out.push('│');
    out.push_str(&generic_cell(color, BOLD, "tmux", col4_width));
    out.push_str("│\n");
    out.push_str(&border("├", "┼", "┤", widths));

    for (index, row) in rows.iter().enumerate() {
        for (line_index, line) in row.lines.iter().enumerate() {
            let here_text = if line_index == 0 {
                if row.here { "*" } else { "" }
            } else {
                ""
            };
            let here_color = if here_text == "*" { GREEN } else { DIM };
            let pr_text = if line_index == 0 { row.pr.as_str() } else { "" };
            let pr_color = if pr_text == "-" { DIM } else { MAGENTA };
            let tmux_text = if line_index == 0 {
                row.tmux.as_str()
            } else {
                ""
            };
            let tmux_color = if tmux_text == "-" { DIM } else { GREEN };

            out.push('│');
            out.push_str(&generic_cell(color, here_color, here_text, col1_width));
            out.push('│');
            out.push_str(&line.render(color, col2_width));
            out.push('│');
            out.push_str(&generic_cell(color, pr_color, pr_text, col3_width));
            out.push('│');
            out.push_str(&generic_cell(color, tmux_color, tmux_text, col4_width));
            out.push_str("│\n");
        }
        if index + 1 < rows.len() {
            out.push_str(&border("├", "┼", "┤", widths));
        }
    }
    out.push_str(&border("└", "┴", "┘", widths));
    out
}

/// Renders the complete `status --format table` output (R-JSN-06): the
/// banner, a blank line, the `status <baseDir>` line, a blank line, and the
/// box-drawing table.
pub fn render(base_dir: &str, worktrees: &[WorktreeJson], color: bool) -> String {
    let mut out = banner(color);
    out.push('\n');
    out.push_str(&format!(
        "{} {}\n\n",
        style(color, BOLD, "status"),
        style(color, DIM, base_dir)
    ));
    out.push_str(&render_rows(worktrees, color));
    out
}

#[cfg(test)]
#[path = "table/tests.rs"]
mod tests;
