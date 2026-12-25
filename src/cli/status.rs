//! Status grammar and outcome adapter (R-GRM-03): resolves `status` and
//! `worktree status` command lines (plus the bare/default form when no
//! command word follows) into an [`Outcome`], bridging the clap-parsed
//! command line to the `rust-cli-status-json` capability implemented by
//! [`crate::status`].
//!
//! This module is the CLI-facing grammar and format-resolution layer only
//! (argument parsing, `--format`/`--help` handling, terminal-mode
//! resolution); it is distinct from [`crate::status`], which holds the
//! `status` business logic (discovery call, worktree enumeration, `gh`/
//! `tmux` enrichment, JSON assembly) this module's [`status_json_outcome`]
//! delegates to.

use std::ffi::OsString;

use clap::ArgMatches;

use super::{Context, Outcome, error_line, text};

/// Reads the top-level or `worktree` `ArgMatches`' own `--format` (declared
/// by `format_arg` on both, in `src/cli/mod.rs`) for the bare/default
/// command (R-GRM-03): present with no value is a missing-value error;
/// present with an empty value (`--format=`) likewise; otherwise the
/// format resolution of [`resolve_status_format`] applies, with `None`
/// when `--format` was not given at all.
pub(super) fn resolve_bare_format(matches: &ArgMatches, ctx: &Context) -> Outcome {
    if !matches.contains_id("format") {
        return resolve_status_format(None, ctx);
    }
    match matches.get_one::<String>("format") {
        Some(value) if !value.is_empty() => resolve_status_format(Some(value.clone()), ctx),
        _ => Outcome::err(error_line(ctx, "Missing value for --format.")),
    }
}

/// `status [--format table|json]` / `worktree status [--format table|json]`
/// (R-GRM-03): hand-parses the leaf subcommand's opaque catch-all
/// arguments (the same pattern `init_outcome`/`agent_outcome` use, in
/// `src/cli/mod.rs`), since `status` is declared as a leaf subcommand
/// rather than with its own clap arguments. `-h`/`--help` (in any
/// position) short-circuits to the static usage text with no repository
/// access; `--format`/`--format=` set the requested format; any other
/// token is an unknown-option error.
pub(super) fn status_outcome(args: Vec<OsString>, ctx: &Context) -> Outcome {
    let mut format: Option<String> = None;
    let mut iter = args.into_iter();

    while let Some(arg) = iter.next() {
        let arg_str = arg.to_string_lossy().into_owned();
        if arg_str == "-h" || arg_str == "--help" {
            return Outcome::ok(text::status_help_text(ctx));
        }
        if arg_str == "--format" {
            match iter.next() {
                Some(value) if !value.is_empty() => {
                    format = Some(value.to_string_lossy().into_owned());
                }
                _ => return Outcome::err(error_line(ctx, "Missing value for --format.")),
            }
            continue;
        }
        if let Some(value) = arg_str.strip_prefix("--format=") {
            if value.is_empty() {
                return Outcome::err(error_line(ctx, "Missing value for --format."));
            }
            format = Some(value.to_string());
            continue;
        }
        return Outcome::err(error_line(
            ctx,
            &format!("Unknown status option: {arg_str}"),
        ));
    }

    resolve_status_format(format, ctx)
}

/// Resolves the requested `status` format (R-GRM-03, and design.md's
/// "Format, terminal-mode, and `table` always renders" decision): explicit
/// `json` renders the JSON document regardless of terminal state; explicit
/// `table` always renders the box-drawing table (R-JSN-06), regardless of
/// terminal state; `None` (no `--format` given) renders the table when
/// stdout is a terminal (R-TTY-01) and JSON otherwise; any other value is a
/// validation error.
fn resolve_status_format(format: Option<String>, ctx: &Context) -> Outcome {
    match format.as_deref() {
        Some("json") => status_json_outcome(ctx),
        Some("table") => status_table_outcome(ctx),
        Some(other) => Outcome::err(error_line(
            ctx,
            &format!("Invalid format: {other}. Expected table or json."),
        )),
        None if ctx.stdout_is_terminal => status_table_outcome(ctx),
        None => status_json_outcome(ctx),
    }
}

/// Runs the `status` JSON pipeline (the `rust-cli-status-json` capability):
/// base-directory discovery (R-LAY-01) first, failing with the documented
/// message and no further process when discovery fails, otherwise the
/// complete JSON document (R-JSN-01) via
/// [`crate::status::assemble_status_json`].
fn status_json_outcome(ctx: &Context) -> Outcome {
    match crate::layout::discovery::discover_base_dir(&ctx.cwd, &ctx.programs.git) {
        Ok(base_dir) => {
            let document = crate::status::assemble_status_json(&base_dir, &ctx.cwd, &ctx.programs);
            Outcome::ok(document)
        }
        Err(_) => Outcome::err(error_line(
            ctx,
            crate::layout::discovery::NOT_MANAGED_MESSAGE,
        )),
    }
}

/// Runs the `status` table pipeline (R-JSN-06, the `rust-cli-status-json`
/// capability's table-rendering addition): the same base-directory
/// discovery (R-LAY-01) and worktree gathering
/// ([`crate::status::gather_worktrees`]) as [`status_json_outcome`], then
/// [`crate::status::table::render`] on the typed data — never the rendered
/// JSON string.
fn status_table_outcome(ctx: &Context) -> Outcome {
    match crate::layout::discovery::discover_base_dir(&ctx.cwd, &ctx.programs.git) {
        Ok(base_dir) => {
            let (base_dir_str, worktrees) =
                crate::status::gather_worktrees(&base_dir, &ctx.cwd, &ctx.programs);
            let table = crate::status::table::render(&base_dir_str, &worktrees, ctx.color);
            Outcome::ok(table)
        }
        Err(_) => Outcome::err(error_line(
            ctx,
            crate::layout::discovery::NOT_MANAGED_MESSAGE,
        )),
    }
}
