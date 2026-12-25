# Design

## Context

See proposal.md - Why/What Changes. Today `src/cli/mod.rs::init_outcome` only validates argument count (`args.len() > 1` → the usage error) and otherwise calls the shared `deferred(ctx, "init")` helper; no process is spawned and nothing is created. The shell oracle's `cmd_init` (`wto:1395-1416`) is the behavioral baseline this change implements in Rust:

1. `need_cmd git` (missing-dependency check, before any mutation).
2. Usage check: more than one argument dies with `Usage: $PROGRAM init [directory]` (already implemented in Rust).
3. `target=${1:-.}`; if `target` does not exist as a directory, `mkdir -p "$target"` (a `run_step`, so its own failure is reported the same way as a `git` step failure).
4. `base_dir=$(abs_dir "$target")` — resolve to an absolute, symlink-resolved path (`cd "$target" && pwd -P`); failure here is a shell `return 1` from a subshell, which the caller does not currently special-case beyond `die`-free propagation — in practice `abs_dir` only fails if `cd` fails, which cannot happen for a path that was just created or already existed as a directory, except races; this slice follows the shell's existing behavior and does not add new handling.
5. `bare=$base_dir/.bare`, `path=$base_dir/<repo>-main` where `<repo>` is `base_dir`'s basename.
6. Refuse to replace: `[ ! -e "$bare" ]` else `Bare repository already exists: $bare`; `[ ! -e "$path" ]` else `Main worktree path already exists: $path` — both checked, and both failures reported, before any `git` invocation.
7. Three `git` steps, each wrapped in `run_step` (die with `Failed to <action> (exit N).` on failure, no rollback of earlier steps):
   - `git init --bare --initial-branch=main "$bare"`
   - `git --git-dir="$bare" config remote.origin.fetch '+refs/heads/*:refs/remotes/origin/*'`
   - `git --git-dir="$bare" worktree add --orphan -b main "$path"`
8. Two `ok` lines to stderr on success: `wto repository initialized at <base_dir>` and `main worktree created at <path>`.

Constraints carried over from prior slices (unchanged, re-affirmed here): `main.rs` stays thin; every external process call goes through `src/process/runner.rs::run` (`src/main/tests.rs` already enforces repo-wide that no other `Command::new` exists); the binary never exits 2 or panics on a closed pipe; color follows R-TTY-03; stdout/stderr split follows R-STR-01.

`src/layout/discovery.rs` is explicitly not reused here: R-LAY-01 discovery assumes an existing managed repository and `init` is the command that creates one. `init` derives its own `base_dir`/`bare`/`path` from the target argument, independent of discovery.

## Goals / Non-Goals

**Goals:**
- Implement `init [directory]` (bare and `worktree init`) end to end: target resolution, target-directory creation, pre-mutation existing-path refusal, the three-step `git` sequence, partial-failure reporting, and the two success messages.
- Establish the mutation module shape (a focused `init`-only module under a new `src/mutate/` tree) that later #14 slices (`clone`, `new`, `create`, `tmux`, `close`) can follow without redesign: parsing stays in `cli`, filesystem/git side effects live in `mutate`, and every `git` call is one `ProcessInvocation` run through the existing runner.
- Keep the existing `init a b` / `worktree init a b` usage-error behavior (T-GRM-07e) unchanged; this change only replaces what happens when the argument count is valid.

**Non-Goals:**
- Any other mutating command (`clone`, `new`, `create`, `tmux`, `close`): all stay exactly as deferred as they are today.
- Changing discovery (R-LAY-01) or anything `status` already implements.
- Changing the signed `rust-parity-*` requirement prose; this change only narrows `rust-cli-dispatch`'s already-implemented-elsewhere deferral requirement and adds a new capability that cites existing requirement IDs, mirroring the `rust-cli-status-json` precedent.

## Decisions

### A new `src/mutate/` module tree, starting with `init`
A dedicated module (`src/mutate/mod.rs`, `src/mutate/init.rs`) keeps `src/cli/mod.rs` a thin dispatcher (consistent with how `status` work was split out of `cli` into `src/status/`) and gives later #14 slices (`clone`, `new`, `create`, `close`) an obvious, already-reviewed home instead of accumulating unrelated mutation logic inside `cli`. `init` does not depend on `status` or `layout::discovery`, so it is its own leaf module rather than a child of either.

Alternative considered: put `init` directly in `src/cli/mod.rs` next to `init_outcome`. Rejected: it would make the already-large dispatcher file own filesystem/process mutation logic, and later slices would either keep growing that file or require a disruptive split mid-#14, which AGENTS.md's "avoid expanding existing large modules without considering a scoped split" guidance argues against doing preemptively.

### Mirror the shell's exact step order, messages, and no-rollback policy
The three `git` steps run in the shell's exact order (`init --bare`, `config`, `worktree add --orphan`), each as one `ProcessInvocation` through `src/process/runner.rs::run`, with a static per-step action label used only in the `Failed to <action> (exit N).` message (R-DEL-02, R-STR-02). A failed step stops the sequence immediately; nothing already created (the target directory, a half-initialized `.bare`) is removed, matching R-SAF-06's "no silent atomicity" principle (that requirement is phrased around `new`/`clone`, but the same owner-approved principle — report completed steps, do not fabricate rollback — is the only coherent reading for `init`'s own step sequence, and it is what the shell already does).

Alternative considered: treat a failed `git init --bare` as fully cleaning up the directory it just created. Rejected: diverges from the shell oracle (which performs no cleanup) and from the owner-approved D6 preference for explicit, non-silent partial-failure reporting over invented atomicity.

### Pre-mutation existing-path refusal before any `git` call; target-directory creation is also a runner invocation
Both the `.bare` and main-worktree-path existence checks (`Bare repository already exists: <path>`, `Main worktree path already exists: <path>`) run after target-directory creation (the shell creates the target directory with `mkdir -p` before deriving `base_dir`, since `abs_dir` needs the directory to exist to `cd` into it) but strictly before the first `git` invocation (R-SAF-05's "before fetching/creating/pushing" principle, applied to `init`'s own mutation). Target-directory creation is implemented as a discrete `mkdir -p <target>` `ProcessInvocation`, run through `src/process/runner.rs::run` exactly like the three `git` steps (same argv-only, no-shell-string discipline; R-DEL-01, R-DEL-02); it is not `std::fs::create_dir_all`. Its stdout/stderr are captured by the runner the same way a `git` step's are, and on failure its real child exit code and captured stderr are surfaced to the user, reported as `Failed to create target directory '<target>' (exit N).` (R-STR-02), with no fabricated or placeholder exit status. This removes the earlier open question about an `std::io::Error`-based pseudo-exit-code convention: `mkdir`'s own process exit code is always available because it is a real child process, not a library call.

Alternative considered: `std::fs::create_dir_all` (no child process). Rejected: its failure is a `std::io::Error` with no process exit code, which would force inventing a pseudo-exit-status to fit the `Failed to <action> (exit N).` wording shared with the `git` steps — exactly the open question the original design deferred. Running `mkdir -p` as a real child process through the existing runner gives a genuine child exit code for free, keeps every step (`mkdir`, then the three `git` invocations) uniform (one `ProcessInvocation` each, one shared failure-reporting path), and still does not add a second spawn point: `mkdir` becomes one more argv-only invocation through the same `src/process/runner.rs::run` entry point the `git` steps already use.

### A failed step's exit code, signal, or neither
The process runner's `ProcessError` does not always carry a numeric exit code: `ProcessError::exit_code()` is `None` for a child terminated by a Unix signal (`ProcessError::SignalTerminated`, which instead has a new `ProcessError::signal()` accessor) and for every failure before a child ever ran or exited at all (`InvalidInvocation`, `InvalidWorkingDirectory`, `MissingExecutable`, `Start`, an `Io` failure with no observed child status). `mutate::init`'s per-step failure rendering branches on this explicitly rather than falling back to a placeholder string: a real exit code renders `Failed to <action> (exit N).` as before; a signal renders the same shape with `N = 128 + <signal>`, the number a POSIX shell's own `$?` would show for the identical termination, so the sentence stays numerically meaningful and deterministic instead of inventing a value; every other case (no exit code and no signal — for example `mkdir_program` or `git_program` vanishing between this module's own `command_available` probe and the actual spawn, a true-but-rare TOCTOU race, since R-STR-04 tracks `git` as a dependency but not `mkdir`) renders `Failed to <action>: <classification>.`, where `<classification>` is `ProcessError`'s own `Display` text — already guaranteed by the `process-error-model` contract to carry only caller-supplied static labels and the failure kind, never argv, environment, working-directory, or captured-output text.

Alternative considered: keep a fixed placeholder (e.g. the literal word `unknown`) in the `(exit N).` slot for every code-less failure. Rejected on review: it reads as a real exit status to a user grepping logs, is indistinguishable from an actual exit code of a weird value, and was flagged as inconsistent with this capability's own "using that step's real child exit code" wording — the two cases above (a derivable POSIX-equivalent number for a signal, a distinct non-numeric sentence for everything else) are each more precise than a shared placeholder.

### Base-directory resolution without a real `git`/shell subprocess
`abs_dir` (`cd "$1" && pwd -P`) is reproduced with `std::fs::canonicalize`, which resolves symlinks and `.`/`..` components the same way `pwd -P` does, without spawning any process — consistent with the same canonicalization approach `src/layout/discovery.rs` already uses for its own starting path.

Alternative considered: shell out to `pwd` or reuse a `git`-based canonicalization. Rejected: `std::fs::canonicalize` is simpler, dependency-free, and already the project's established pattern (discovery does the same thing).

## Risks / Trade-offs

- [`src/mutate/` as a brand-new top-level module could be read as prejudging #14's later architecture for `clone`/`new`/`create`/`close`] → scoped narrowly to `init` only in this change; later #14 proposals are free to restructure (for example splitting into `src/mutate/init.rs`, `src/mutate/branch.rs`, `src/mutate/close.rs` as needed) without this change claiming more than the one module it adds.
- [Divergence risk: forgetting a step, wrong flag, or wrong order versus the shell's three `git` invocations] → a recording fake-child test suite asserts the exact argv of each of the three invocations, in order, matching `wto:1410-1412` byte-for-byte (program, `--git-dir`, flags, paths); a fourth recorded invocation (`mkdir -p <target>`) is asserted only when the target directory did not already exist, matching `wto:1400-1402`.
- [Existing-path refusal racing with a concurrent `init` of the same path] → out of scope; the shell has the same TOCTOU window and no test characterizes it; this change matches the shell's behavior, not a stronger guarantee.

## Migration Plan

Not applicable: this is new, previously-deferred behavior behind an existing command word; no data migration, no rollback beyond reverting the commit. The shell `wto` is unaffected.
