//! Help, compact-hint, and agent-guide text (R-GRM-09, R-GRM-08) copied
//! verbatim from the shell `wto`, with the program name and color applied at
//! render time. Only the Bats-pinned strings are a hard contract (D8); the
//! rest of the prose may change.

use super::Context;
use super::style::{BOLD, CYAN, DIM, GREEN, RED, YELLOW, style};

/// One row of the banner: a cyan segment, the literal text joining it to the
/// green segment (empty on every row but the first), and the green segment.
const BANNER_ROWS: [(&str, &str, &str); 6] = [
    ("██╗    ██╗████████╗", " ", "██████╗"),
    ("██║    ██║╚══██╔══╝", "", "██╔═══██╗"),
    ("██║ █╗ ██║   ██║   ", "", "██║   ██║"),
    ("██║███╗██║   ██║   ", "", "██║   ██║"),
    ("╚███╔███╔╝   ██║   ", "", "╚██████╔╝"),
    (" ╚══╝╚══╝    ╚═╝   ", "", " ╚═════╝"),
];

/// Renders the ASCII-art banner (shared by `--help`, the terminal `version`
/// banner, and the status table banner), with a leading blank line as the
/// shell emits.
pub(crate) fn banner(color: bool) -> String {
    let mut out = String::from("\n");
    for (cyan_part, joiner, green_part) in BANNER_ROWS {
        out.push_str(&style(color, CYAN, cyan_part));
        out.push_str(joiner);
        out.push_str(&style(color, GREEN, green_part));
        out.push('\n');
    }
    out
}

/// The crate's own package version (`CARGO_PKG_VERSION`), printed by
/// `version` and embedded in the `--help` banner line.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Builds the `--help` text of R-GRM-09: banner, `wto v<VERSION> - WorkTree
/// Organizer`, the usage list, the non-interactive options, the status icon
/// legend, and the structure section.
pub fn help_text(ctx: &Context) -> String {
    let color = ctx.color;
    let p = &ctx.program_name;
    format!(
        "{banner}\n\
         {title_wto} {title_version} - WorkTree Organizer\n\
         \n\
         {usage_header}:\n\
         \x20 {p} [status] [--format table|json]\n\
         \x20 {p} init [directory]\n\
         \x20 {p} clone [-y] <git-url> [directory]\n\
         \x20 {p} new [-y] <branch> [--from <branch>]\n\
         \x20 {p} create [-y] [--tmux|--no-tmux] [#<pr-number>|<branch>|main]\n\
         \x20 {p} tmux\n\
         \x20 {p} version\n\
         \x20 {p} close [#<pr-number>|<branch>|main] [-y] [-f]\n\
         \x20 {p} agent\n\
         \x20 {p} worktree status [--format table|json]\n\
         \x20 {p} worktree init [directory]\n\
         \x20 {p} worktree new <branch> [--from <branch>] [--tmux|--no-tmux]\n\
         \x20 {p} worktree create [#<pr-number>|<branch>|main] [--tmux|--no-tmux]\n\
         \x20 {p} worktree tmux\n\
         \x20 {p} worktree version\n\
         \x20 {p} worktree close [#<pr-number>|<branch>|main]\n\
         \x20 {p} worktree agent\n\
         \n\
         {options_header}:\n\
         \x20 -y, --yes       Answer yes to confirmations (use selectors/paths too)\n\
         \x20 -f, --force     Force risky close operations (implies --yes for close)\n\
         \x20 --tmux          Create a detached tmux session for new/create\n\
         \x20 --no-tmux       Do not create a tmux session for new/create\n\
         \x20 --from <branch> Start new from this origin branch (default: the default branch)\n\
         \n\
         {icons_header}:\n\
         \x20 {icon_clean}  Clean worktree\n\
         \x20 {icon_dirty}  Uncommitted changes\n\
         \x20 {icon_missing}  Worktree path is missing\n\
         \x20 {icon_ahead} Commits ahead of its remote\n\
         \x20 {icon_behind} Commits behind its remote\n\
         \n\
         {structure_header}:\n\
         \x20 <repo>/.bare\n\
         \x20 <repo>/<repo>-main\n\
         \x20 <repo>/pr/<pr-branch>\n\
         \x20 <repo>/<ctx>/<name>       for two-part branches\n\
         \x20 <repo>/br/<branch>        for other branches\n",
        banner = banner(color),
        title_wto = style(color, BOLD, "wto"),
        title_version = style(color, DIM, &format!("v{VERSION}")),
        usage_header = style(color, BOLD, "Usage"),
        options_header = style(color, BOLD, "Non-interactive options"),
        icons_header = style(color, BOLD, "Status table icons"),
        icon_clean = style(color, GREEN, "✓"),
        icon_dirty = style(color, YELLOW, "⚠"),
        icon_missing = style(color, RED, "✗"),
        icon_ahead = style(color, YELLOW, "↑N"),
        icon_behind = style(color, YELLOW, "↓N"),
        structure_header = style(color, BOLD, "Structure"),
        p = p,
    )
}

/// Builds `status --help`/`worktree status --help` text (R-GRM-03): a
/// static usage line for `--format table|json` and a short description, no
/// repository access, no `git`/`gh`/`tmux` process.
pub fn status_help_text(ctx: &Context) -> String {
    let color = ctx.color;
    let p = &ctx.program_name;
    format!(
        "{usage_header}: {p} status [--format table|json]\n\
         \n\
         Show managed worktrees with branch, remote, PR, tmux, and repository status.\n\
         When stdout is not a terminal, JSON is used by default.\n",
        usage_header = style(color, BOLD, "Usage"),
        p = p,
    )
}

/// The dependency names `version` lists on a terminal (R-TTY-02), each
/// marked `required` (`git`, `gh`, `fzf`) or `optional` (`tmux`).
const DEPENDENCIES: [(&str, &str); 4] = [
    ("git", "required"),
    ("gh", "required"),
    ("fzf", "required"),
    ("tmux", "optional"),
];

/// Builds the terminal-only `version` text (R-TTY-02, the
/// `rust-cli-terminal-output` capability): the banner, `wto v<VERSION>`
/// (this crate's own `CARGO_PKG_VERSION`, independent of the shell `wto`'s
/// `VERSION=` value), and a dependency list naming `git`, `gh`, and `fzf`
/// as required and `tmux` as optional. Color follows R-TTY-03/D4 only
/// (never whether stdout is a terminal, which `version_outcome` has already
/// decided by the time this is called).
pub fn terminal_version_text(ctx: &Context) -> String {
    let color = ctx.color;
    let mut out = banner(color);
    out.push('\n');
    out.push_str(&format!(
        "{wto} v{VERSION}\n",
        wto = style(color, BOLD, "wto"),
    ));
    out.push_str(&format!("{}\n", style(color, BOLD, "dependencies")));
    for (name, requirement) in DEPENDENCIES {
        out.push_str(&format!("  {} {requirement}\n", style(color, CYAN, name),));
    }
    out
}

/// Builds the compact usage hint of R-GRM-08 (unknown command / unknown
/// `worktree` subcommand): the usage line, the command list, the `worktree`
/// pointer, the `agent` pointer, and the `--help` pointer, without the full
/// help structure.
pub fn usage_hint(ctx: &Context) -> String {
    let color = ctx.color;
    let p = &ctx.program_name;
    format!(
        "{usage_header}: {p} <command> [options]\n\
         \n\
         {commands_header}: status, init, clone, new, create, tmux, version, close, agent\n\
         {worktree_header}: {p} worktree <status|init|new|create|tmux|version|close|agent>\n\
         \n\
         Use '{p} agent' for agent-oriented, non-interactive usage.\n\
         \n\
         Run '{p} --help' for full usage.\n",
        usage_header = style(color, BOLD, "Usage"),
        commands_header = style(color, BOLD, "Commands"),
        worktree_header = style(color, BOLD, "Worktree"),
        p = p,
    )
}

/// Builds the agent usage guide of R-GRM-09 (`agent`): every documented
/// command line the shell guide documents, plain text with no color (as the
/// shell `cmd_agent` applies none).
pub fn agent_guide(ctx: &Context) -> String {
    let p = &ctx.program_name;
    format!(
        "{p} agent usage\n\
         \n\
         Run commands with explicit arguments so they do not need a terminal:\n\
         \x20 {p} status --format json\n\
         \x20 {p} init <directory>\n\
         \x20 {p} clone --yes <git-url> <directory>\n\
         \x20 {p} new --yes <branch> [--from <origin-branch>]\n\
         \x20 {p} create --yes <branch|#PR|main> --tmux\n\
         \x20 {p} close --yes <branch|#PR|main>\n\
         \n\
         Notes:\n\
         \x20 - Close displays a summary before removing the selected worktree.\n\
         \x20 - Use --yes (-y) to accept the close summary confirmation.\n\
         \x20 - Use --force (-f) with close to abandon dirty or unpushed work\n\
         \x20   (it also implies --yes).\n\
         \x20 - Use --tmux when creating a worktree to create a detached tmux session\n\
         \x20   without attaching the calling agent; use --no-tmux to disable it.\n\
         \x20 - Use --from <origin-branch> with new to start the new branch from that\n\
         \x20   origin branch; without it, new starts from the repository default branch.\n\
         \x20 - Always provide a clone directory, branch, or target; omitted values may\n\
         \x20   start a prompt or fzf selector and therefore read standard input.\n\
         \x20 - tmux is interactive; do not run 'tmux' in automation unless a terminal\n\
         \x20   session is intended.\n\
         \x20 - Commands can be prefixed with -y or -f as well, for example:\n\
         \x20     {p} -y create feature/login\n",
        p = p,
    )
}

#[cfg(test)]
#[path = "text/tests.rs"]
mod tests;
