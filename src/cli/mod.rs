//! Dispatches a `wto` command line while parity is delivered in stages
//! (issue #13). Behavior is defined by the `rust-cli-dispatch` capability and
//! the `rust-parity-*` contract it references.
//!
//! `dispatch` is the command router and `Outcome` boundary: it receives the
//! arguments and a [`Context`] (program name, color policy, whether stdout
//! is a terminal) and returns one [`Outcome`] (stdout text, stderr text,
//! exit status). It is not itself side-effect-free: the command handlers it
//! calls perform process I/O through the sole runner
//! ([`crate::process::run`]) — `status`'s discovery and enrichment calls,
//! `init`'s `mkdir`/`git` steps, `clone`/`new`/`create` steps plus their
//! injected prompt/output port for stdin/stderr (R-TTY-04), and `tmux`'s
//! git/tmux/fzf delegation steps. `main` remains the only
//! place that reads the real process environment and writes the final
//! `Outcome`'s stdout/stderr to the real streams, and the process runner
//! remains the sole subprocess spawn point: the prompt/output port `clone`
//! uses is stdin/stderr I/O, not a second spawn point.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use clap::{Arg, ArgAction, ArgMatches, Command as ClapCmd};

pub mod style;
pub mod text;

mod status;

/// Explicit context the dispatcher needs instead of reading the environment
/// itself: the program name to show in usage text (the basename of
/// `argv[0]`, falling back to `wto`), whether ANSI color is enabled
/// (R-TTY-03), whether stdout is a terminal (R-TTY-02), whether tmux is
/// already active (`TMUX` non-empty in `main`), the process's current
/// working directory (R-LAY-01 discovery's starting point and `status`'s
/// `current`-worktree marker), and the external `git`/`gh`/`tmux`/`mkdir`
/// programs the command handlers invoke through [`crate::process::run`]
/// (`status`'s discovery/enrichment, `init`'s `mkdir`/`git` steps, and
/// `clone`/`new`/`create` steps).
pub struct Context {
    /// Program name shown in usage, hint, and agent-guide text.
    pub program_name: String,
    /// Whether ANSI color is enabled, from [`style::color_enabled`].
    pub color: bool,
    /// Whether stdout is a terminal; selects the terminal `version` banner
    /// instead of the bare semver (R-TTY-02), and the status table instead
    /// of JSON when no `--format` is given (R-TTY-01).
    pub stdout_is_terminal: bool,
    /// Whether tmux is already active for this process (`TMUX` is set and
    /// non-empty), injected once by `main` and threaded into tmux command
    /// flow so mutate modules never read process environment variables
    /// directly.
    pub tmux_is_active: bool,
    /// The process's current working directory, used as the starting point
    /// for base-directory discovery (R-LAY-01) and to mark the `current`
    /// worktree (R-JSN-03).
    pub cwd: PathBuf,
    /// The `git`/`gh`/`tmux`/`mkdir` programs the command handlers run
    /// through the process runner; production uses
    /// [`crate::status::Programs::system`], tests inject the tracked
    /// fake-child fixture.
    pub programs: crate::status::Programs,
}

#[cfg(test)]
impl Context {
    /// Builds a `Context` for dispatcher/text unit tests: `cwd` is `/` (not
    /// a managed repository, so discovery fails fast and deterministically)
    /// and the `git`/`gh`/`tmux` programs are guaranteed-absent names
    /// ([`crate::status::Programs::missing_for_tests`]), so no test in this
    /// module depends on a real `git`/`gh`/`tmux`.
    pub fn for_tests(program_name: &str, color: bool, stdout_is_terminal: bool) -> Self {
        Context {
            program_name: program_name.to_string(),
            color,
            stdout_is_terminal,
            tmux_is_active: false,
            cwd: PathBuf::from("/"),
            programs: crate::status::Programs::missing_for_tests(),
        }
    }
}

/// The result of dispatching one command line: text for each stream and an
/// exit status that is always 0 or 1 (R-STR-02; this binary never exits 2).
pub struct Outcome {
    /// Text to write to stdout, unchanged.
    pub stdout: String,
    /// Text to write to stderr, unchanged.
    pub stderr: String,
    /// Process exit status: 0 on success, 1 on any failure.
    pub exit_code: i32,
}

impl Outcome {
    fn ok(stdout: String) -> Self {
        Outcome {
            stdout,
            stderr: String::new(),
            exit_code: 0,
        }
    }

    fn err(stderr: String) -> Self {
        Outcome {
            stdout: String::new(),
            stderr,
            exit_code: 1,
        }
    }
}

/// The recognized leaf command words, shared by the top level and the
/// `worktree` namespace (R-GRM-01).
const LEAF_COMMANDS: [&str; 9] = [
    "status", "init", "clone", "new", "create", "tmux", "version", "close", "agent",
];

/// Builds a leaf subcommand (one of [`LEAF_COMMANDS`]) that accepts any
/// number of trailing arguments, including ones that look like flags, as an
/// opaque catch-all this module inspects by hand: a count for `init` and
/// `agent` (R-GRM-07), ignored otherwise, matching the shell's tolerance of
/// extra arguments on a command it does not yet implement.
///
/// clap's own `-h`/`--help` and `-V`/`--version` flags, and its
/// autogenerated `help` subcommand, are disabled here too (not only
/// inherited from the root's global settings): a leaf command must never
/// short-circuit into clap's generated help or version text or its own
/// exit codes. `agent --help`/`agent -h` fail with the same "agent does
/// not accept arguments" error as any other argument (R-GRM-07), and
/// `version --help`/`version --version`/`version -V` are extra arguments
/// that `version` ignores like any other (R-TTY-02), both via the opaque
/// catch-all, never via clap's own handling.
fn leaf_subcommand(name: &'static str) -> ClapCmd {
    ClapCmd::new(name)
        .disable_help_flag(true)
        .disable_version_flag(true)
        .disable_help_subcommand(true)
        .arg(catch_all_arg())
}

/// The opaque trailing-argument catch-all used by every leaf subcommand.
fn catch_all_arg() -> Arg {
    Arg::new("args")
        .action(ArgAction::Append)
        .allow_hyphen_values(true)
        .trailing_var_arg(true)
        .value_parser(clap::value_parser!(OsString))
        .num_args(0..)
}

/// `--format` or `--format=<value>` (R-GRM-03): declared so clap recognizes
/// and consumes it (and its optional value) as a top-level flag instead of
/// an unknown argument or external subcommand; its value is never read; its
/// mere presence, with no following command word, is what selects the
/// default `status` outcome (the same outcome as no arguments at all).
fn format_arg() -> Arg {
    Arg::new("format")
        .long("format")
        .action(ArgAction::Set)
        .num_args(0..=1)
        .value_parser(clap::value_parser!(String))
}

/// A `SetTrue` flag with both a short and a long form, used for `-y`/`--yes`,
/// `-f`/`--force`, `-h`/`--help`, and `-v`/`--version`.
fn flag_arg(id: &'static str, short: char, long: &'static str) -> Arg {
    Arg::new(id)
        .short(short)
        .long(long)
        .action(ArgAction::SetTrue)
}

/// Builds the `worktree` subcommand (R-GRM-01): the same leaf commands as
/// the top level, its own `--format` (declared again because clap does not
/// share an unrelated subcommand's arguments), and an external subcommand
/// catch-all for an unrecognized `worktree` subcommand word.
fn worktree_command() -> ClapCmd {
    let mut cmd = ClapCmd::new("worktree")
        .disable_help_flag(true)
        .disable_help_subcommand(true)
        .allow_external_subcommands(true)
        .arg(format_arg());
    for name in LEAF_COMMANDS {
        cmd = cmd.subcommand(leaf_subcommand(name));
    }
    cmd
}

/// Builds the clap command that represents the actual grammar this slice
/// implements: leading automation flags (`-y`, `--yes`, `-f`, `--force`,
/// repeatable, in any order before the command word) and a terminating
/// `--`; the top-level help/version flags; `--format`; every recognized
/// command word and the `worktree` namespace as clap subcommands; and an
/// external subcommand that catches any other word (R-GRM-08), including
/// one that is not valid UTF-8, without this module ever hand-matching a
/// catch-all positional itself. clap's own `--help`/`--version` flags, its
/// autogenerated `help` subcommand, and exit-2 usage errors are disabled:
/// [`dispatch`] never calls `get_matches`, only `try_get_matches_from`, and
/// renders every `clap::Error` itself (D3).
fn build_command() -> ClapCmd {
    let mut cmd = ClapCmd::new("wto")
        .disable_help_flag(true)
        .disable_version_flag(true)
        .disable_help_subcommand(true)
        .allow_external_subcommands(true)
        .arg(flag_arg("yes", 'y', "yes"))
        .arg(flag_arg("force", 'f', "force"))
        .arg(flag_arg("help", 'h', "help"))
        .arg(flag_arg("version_flag", 'v', "version"))
        .arg(format_arg())
        .subcommand(worktree_command());
    for name in LEAF_COMMANDS {
        cmd = cmd.subcommand(leaf_subcommand(name));
    }
    cmd
}

/// Renders an `error <message>` line (R-STR-03) with only the `error` label
/// colored, matching the shell `die()` helper.
fn error_line(ctx: &Context, message: &str) -> String {
    format!(
        "{} {message}\n",
        style::style(ctx.color, style::RED, "error")
    )
}

/// Dispatches `args` (the process argument vector without `argv[0]`) under
/// `ctx` and returns the outcome. Never panics and never exits on its own.
pub fn dispatch(args: &[OsString], ctx: &Context) -> Outcome {
    let mut argv = Vec::with_capacity(args.len() + 1);
    argv.push(OsString::from("wto"));
    argv.extend(args.iter().cloned());

    let matches = match build_command().try_get_matches_from(argv) {
        Ok(matches) => matches,
        Err(_) => return invalid_arguments(ctx),
    };

    if matches.get_flag("help") {
        return Outcome::ok(text::help_text(ctx));
    }
    if matches.get_flag("version_flag") {
        return version_outcome(ctx);
    }

    dispatch_subcommand(matches.subcommand(), &matches, ctx)
}

/// Dispatches the top-level command word, already tokenized by clap into
/// `matches.subcommand()`: `None` when no word followed the leading flags
/// (and `--format`, if present, is this module's sole reason that word can
/// be absent while still selecting a command), `Some((name, sub_matches))`
/// for a recognized word or the `worktree` namespace, and `Some((word,
/// _))` for any other word, which clap's external-subcommand catch-all
/// hands back verbatim (R-GRM-08). `matches` is the top-level `ArgMatches`,
/// read for its own `--format` when `subcommand` is `None`, and for its
/// leading `-y`/`-f` flags ([`leading_assume_yes`]) by commands whose own
/// grammar combines them with their own leading flags (`clone`, R-GRM-02).
fn dispatch_subcommand(
    subcommand: Option<(&str, &ArgMatches)>,
    matches: &ArgMatches,
    ctx: &Context,
) -> Outcome {
    match subcommand {
        None => status::resolve_bare_format(matches, ctx),
        Some(("status", sub_matches)) => status::status_outcome(catch_all(sub_matches), ctx),
        Some(("init", sub_matches)) => init_outcome(catch_all(sub_matches), ctx),
        Some(("clone", sub_matches)) => {
            clone_outcome(catch_all(sub_matches), leading_assume_yes(matches), ctx)
        }
        Some(("new", sub_matches)) => {
            new_outcome(catch_all(sub_matches), leading_assume_yes(matches), ctx)
        }
        Some(("create", sub_matches)) => {
            create_outcome(catch_all(sub_matches), leading_assume_yes(matches), ctx)
        }
        Some(("tmux", sub_matches)) => tmux_outcome(catch_all(sub_matches), ctx),
        Some(("version", _)) => version_outcome(ctx),
        Some(("close", sub_matches)) => close_outcome(
            catch_all(sub_matches),
            leading_assume_yes(matches),
            matches.get_flag("force"),
            ctx,
        ),
        Some(("agent", sub_matches)) => agent_outcome(catch_all(sub_matches), ctx),
        Some(("worktree", sub_matches)) => dispatch_worktree(matches, sub_matches, ctx),
        Some((word, _)) => unknown_command(word, ctx),
    }
}

/// Dispatches a `worktree <sub>` command word, mirroring
/// [`dispatch_subcommand`] for the namespace of R-GRM-01. `root_matches`
/// is the top-level `ArgMatches` (read only for its leading `-y`/`-f`
/// flags, which apply identically whether or not a `worktree` prefix
/// precedes the command word); `matches` is the `worktree` subcommand's
/// own `ArgMatches`, read for its own `--format` when no further word
/// follows (bare `wto worktree`).
fn dispatch_worktree(root_matches: &ArgMatches, matches: &ArgMatches, ctx: &Context) -> Outcome {
    match matches.subcommand() {
        None => status::resolve_bare_format(matches, ctx),
        Some(("status", sub_matches)) => status::status_outcome(catch_all(sub_matches), ctx),
        Some(("init", sub_matches)) => init_outcome(catch_all(sub_matches), ctx),
        Some(("clone", sub_matches)) => clone_outcome(
            catch_all(sub_matches),
            leading_assume_yes(root_matches),
            ctx,
        ),
        Some(("new", sub_matches)) => new_outcome(
            catch_all(sub_matches),
            leading_assume_yes(root_matches),
            ctx,
        ),
        Some(("create", sub_matches)) => create_outcome(
            catch_all(sub_matches),
            leading_assume_yes(root_matches),
            ctx,
        ),
        Some(("tmux", sub_matches)) => tmux_outcome(catch_all(sub_matches), ctx),
        Some(("version", _)) => version_outcome(ctx),
        Some(("close", sub_matches)) => close_outcome(
            catch_all(sub_matches),
            leading_assume_yes(root_matches),
            root_matches.get_flag("force"),
            ctx,
        ),
        Some(("agent", sub_matches)) => agent_outcome(catch_all(sub_matches), ctx),
        Some((word, _)) => unknown_worktree_command(word, ctx),
    }
}

/// Computes whether a leading `-y`/`--yes` or `-f`/`--force` before the
/// subcommand authorizes non-interactive behavior (R-GRM-02: a leading
/// `-f`/`--force` also implies `-y` at this position, unlike `clone`'s
/// own trailing `-f`, which does not, R-GRM-02's second sentence).
fn leading_assume_yes(matches: &ArgMatches) -> bool {
    matches.get_flag("yes") || matches.get_flag("force")
}

/// Reads the opaque trailing-argument catch-all of a leaf subcommand's
/// matches (the `args` arg of [`catch_all_arg`]).
fn catch_all(matches: &ArgMatches) -> Vec<OsString> {
    matches
        .get_many::<OsString>("args")
        .map(|values| values.cloned().collect())
        .unwrap_or_default()
}

/// `init [directory]` (R-GRM-07): more than one argument is a usage error
/// that runs before any mutation; otherwise target resolution,
/// pre-mutation safety checks, the `git` invocation sequence, and
/// partial-failure reporting are delegated to [`crate::mutate::init::run`]
/// (the `rust-cli-init` capability).
fn init_outcome(args: Vec<OsString>, ctx: &Context) -> Outcome {
    if args.len() > 1 {
        return Outcome::err(error_line(
            ctx,
            &format!("Usage: {} init [directory]", ctx.program_name),
        ));
    }

    crate::mutate::init::run(
        args.first().map(OsString::as_os_str),
        ctx.color,
        &ctx.programs.git,
        &ctx.programs.mkdir,
        &ctx.programs.extra_env,
    )
}

/// `clone [-y] <git-url> [directory]` (R-GRM-01/D5, R-GRM-02): delegates
/// to [`crate::mutate::clone::run`] (the `rust-cli-clone` capability).
/// `leading_assume_yes` carries the already-parsed leading `-y`/`-f`
/// flags from whichever position preceded the command word
/// ([`leading_assume_yes`]); `clone`'s own leading flags (parsed from
/// `args` itself, where its own `-f` has no such effect) are combined
/// with it inside `mutate::clone::run`. A fresh
/// [`crate::mutate::prompt::StdPrompter`] is built per call, since a
/// `clone` invocation needs at most one (there is only ever one `wto`
/// command per process).
fn clone_outcome(args: Vec<OsString>, leading_assume_yes: bool, ctx: &Context) -> Outcome {
    let mut prompter = crate::mutate::prompt::StdPrompter::new();
    crate::mutate::clone::run(
        args,
        leading_assume_yes,
        ctx.color,
        &ctx.programs.git,
        &ctx.programs.gh,
        &ctx.programs.mkdir,
        &ctx.programs.extra_env,
        &mut prompter,
    )
}

/// `new [-y] <branch> [--from <branch>] [--tmux|--no-tmux]` / `worktree
/// new [...]` (R-GRM-04 + D2/D2a): delegates to [`crate::mutate::new::run`]
/// (the `rust-cli-new` capability). `leading_assume_yes` carries the already-
/// parsed top-level `-y`/`-f` flags from whichever position preceded the
/// command word ([`leading_assume_yes`]); command-local parsing remains in
/// `mutate::new::run`.
fn new_outcome(args: Vec<OsString>, leading_assume_yes: bool, ctx: &Context) -> Outcome {
    let mut prompter = crate::mutate::prompt::StdPrompter::new();
    crate::mutate::new::run(
        args,
        leading_assume_yes,
        ctx.color,
        ctx.tmux_is_active,
        &ctx.cwd,
        &ctx.programs.git,
        &ctx.programs.gh,
        &ctx.programs.tmux,
        &ctx.programs.extra_env,
        &mut prompter,
    )
}

/// `create [-y] [--tmux|--no-tmux] [#<n>|<branch>|main]` / `worktree create
/// [...]` (R-GRM-05 + D2/D2a + D11): delegates to
/// [`crate::mutate::create::run`] (the `rust-cli-create` capability).
fn create_outcome(args: Vec<OsString>, leading_assume_yes: bool, ctx: &Context) -> Outcome {
    let mut prompter = crate::mutate::prompt::StdPrompter::new();
    crate::mutate::create::run(
        args,
        leading_assume_yes,
        ctx.color,
        ctx.tmux_is_active,
        &ctx.cwd,
        &ctx.programs.git,
        &ctx.programs.gh,
        &ctx.programs.tmux,
        OsStr::new("fzf"),
        &ctx.programs.extra_env,
        &mut prompter,
    )
}

/// `tmux [main|#<n>|<branch>]` / `worktree tmux [...]`: selector and
/// picker session behavior from `mutate::tmux`.
fn tmux_outcome(args: Vec<OsString>, ctx: &Context) -> Outcome {
    let mut prompter = crate::mutate::prompt::StdPrompter::new();
    crate::mutate::tmux::run(
        args,
        ctx.color,
        ctx.tmux_is_active,
        &ctx.cwd,
        &ctx.programs.git,
        &ctx.programs.tmux,
        OsStr::new("fzf"),
        &ctx.programs.extra_env,
        &mut prompter,
    )
}

/// `close [main|#<n>|<branch>]` / `worktree close [...]` (D1/D1a/D6/D7):
/// delegates to the final mutating command implementation.
fn close_outcome(
    args: Vec<OsString>,
    leading_yes: bool,
    leading_force: bool,
    ctx: &Context,
) -> Outcome {
    let mut prompter = crate::mutate::prompt::StdPrompter::new();
    crate::mutate::close::run(
        args,
        leading_yes,
        leading_force,
        ctx.color,
        &ctx.cwd,
        &ctx.programs.git,
        &ctx.programs.tmux,
        OsStr::new("fzf"),
        &ctx.programs.extra_env,
        &mut prompter,
    )
}

/// `agent` (R-GRM-07, R-GRM-09): any argument is a usage error; otherwise
/// the agent guide is printed and the command succeeds (this command is
/// fully implemented, never deferred).
fn agent_outcome(args: Vec<OsString>, ctx: &Context) -> Outcome {
    if args.is_empty() {
        Outcome::ok(text::agent_guide(ctx))
    } else {
        Outcome::err(error_line(ctx, "agent does not accept arguments."))
    }
}

/// `version`/`-v`/`--version` (R-TTY-02): the bare semver when stdout is
/// not a terminal; the banner, package version, and dependency list
/// ([`text::terminal_version_text`]) when stdout is a terminal.
fn version_outcome(ctx: &Context) -> Outcome {
    if ctx.stdout_is_terminal {
        Outcome::ok(text::terminal_version_text(ctx))
    } else {
        Outcome::ok(format!("{}\n", text::VERSION))
    }
}

/// R-GRM-08: an unrecognized top-level command word.
fn unknown_command(word: &str, ctx: &Context) -> Outcome {
    let message = format!(
        "Unknown command: {}",
        style::style(ctx.color, style::BOLD, word)
    );
    Outcome::err(format!(
        "{}{}",
        error_line(ctx, &message),
        text::usage_hint(ctx)
    ))
}

/// R-GRM-08: an unrecognized `worktree` subcommand.
fn unknown_worktree_command(word: &str, ctx: &Context) -> Outcome {
    let message = format!(
        "Unknown worktree command: {}",
        style::style(ctx.color, style::BOLD, word)
    );
    Outcome::err(format!(
        "{}{}",
        error_line(ctx, &message),
        text::usage_hint(ctx)
    ))
}

/// A clap parse error (for example a malformed `--yes=<value>`, or a
/// top-level word that is not valid UTF-8, which clap itself rejects
/// before this module ever sees it): this contract's own generic wording
/// and exit 1, never clap's own text or its default exit 2 (D3).
fn invalid_arguments(ctx: &Context) -> Outcome {
    Outcome::err(format!(
        "{}{}",
        error_line(ctx, "Invalid arguments."),
        text::usage_hint(ctx)
    ))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
