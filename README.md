# WorkTree Organizer

[![CI](https://github.com/salmi-dev/wto/actions/workflows/ci.yml/badge.svg)](https://github.com/salmi-dev/wto/actions/workflows/ci.yml)
[![Auto Release](https://github.com/salmi-dev/wto/actions/workflows/auto-release.yml/badge.svg)](https://github.com/salmi-dev/wto/actions/workflows/auto-release.yml)
[![Latest Release](https://img.shields.io/github/v/release/salmi-dev/wto?label=release)](https://github.com/salmi-dev/wto/releases/latest)
![POSIX sh](https://img.shields.io/badge/POSIX-sh-4EAA25)

`wto` is a POSIX `sh` script for managing GitHub repositories cloned as a bare
repository with sibling worktrees.

## Dependency Choice

The first version is intentionally shell-based:

- `git` owns cloning, fetching, worktree creation, and branch removal.
- `gh` is used only for GitHub PR metadata and PR listing.
- `fzf` is used for interactive selection.
- POSIX `read` handles yes/no prompts, so no extra prompt dependency is needed.
- `tmux` is optional and required only for `wto tmux` or when accepting the
  tmux prompt after worktree creation.

A Deno/TypeScript rewrite can make sense later if this grows into a richer CLI
with config files, structured tests, completions, previews, or a TUI. The
`hunk` package is not a good direct dependency for this script: it is a
Bun/Node-oriented terminal diff viewer/TUI stack, while this tool is mostly
Git/GitHub/tmux orchestration.

## Layout

For a repository directory named `my-repo`:

```text
my-repo/
  .bare/
  my-repo-main
  pr/<pr-branch-name>
  <ctx>/<name>
  br/<name>
```

Rules:

- Main worktree path: `<basedir>/<basedir>-main`
- PR local branch: `<basedir>-PR<NUM>`
- PR worktree path: `<basedir>/pr/<headRefName>`
- Two-part branch path, such as `feat/login`: `<basedir>/feat/login`
- Other branch path: `<basedir>/br/<branch>`

## Usage

```sh
./wto [status] [--format table|json]
./wto init [directory]
./wto clone <git-url> [directory]
./wto new <branch-name> [--from <origin-branch>]
./wto create [#123|branch-name|main]
./wto tmux
./wto version
./wto close [#123|branch-name|main]
./wto agent
```

The `worktree` namespace is also supported:

```sh
./wto worktree status [--format table|json]
./wto worktree init [directory]
./wto worktree new <branch-name>
./wto worktree create [#123|branch-name|main]
./wto worktree tmux
./wto worktree version
./wto worktree close [#123|branch-name|main]
```

`init` creates the managed layout in the current directory (or the supplied
folder): an empty bare repository at `.bare` and an unborn `main` worktree at
`<folder>/<folder-name>-main`. Add a remote with Git when ready to publish.

The help screen includes a compact ASCII banner:

```sh
./wto --help
```

Run `create`, `tmux`, and `close` from anywhere inside the managed repository
root, the `.bare` repository, or one of its worktrees.

Run `status`, or just `wto` with no subcommand, to list managed worktrees. In a
terminal, the default output is a colored box-drawing table with the `wto`
banner. When stdout is piped or redirected, the default output is JSON. Use
`--format table` or `--format json` to force either format. The compact table
shows the worktree path, remote, and (when different) local branch vertically
in one column. A colored glyph indicates worktree state (green `✓` clean,
yellow `⚠` dirty, red `✗` missing); yellow `↑`/`↓` badges show nonzero
ahead/behind counts.
PR and tmux remain separate columns; colors distinguish remote and divergent
branch data.

Run `new` to create a local branch from the repository's default branch, push it
to `origin` with upstream tracking, and create a worktree using the same path
layout as `create`. Use `--from <origin-branch>` (for example,
`wto new feat/awesome-feature --from next`) to start from a different branch on
`origin`; without it, the default branch is used. `new` fails before creating
anything if the `--from` branch does not exist on `origin`.

When `create` is run without a target, `fzf` shows candidates ordered by newest
commit date first. Rows include the target, associated open PR number when
known, and date. Open PRs whose head branch is not present under `origin/*` are
still listed, using the PR update date because no local branch commit exists
yet.

When `tmux` is run without a target, `fzf` shows existing tmux sessions for this
managed repository first, followed by worktrees that do not already have a
session. Selecting a session switches or attaches to it directly. Selecting a
worktree creates a session only when one does not already exist for that
worktree path.

For automation, run `wto agent` for a compact usage guide. Supply targets and
paths explicitly to avoid prompts and fzf, and use `-y`/`--yes` to accept
confirmations. `close` prints the selected worktree summary before removing
it; use `-f`/`--force` to abandon dirty or unpushed work, for example:

```sh
wto --yes create feature/login --tmux
wto --yes new feature/login --tmux
wto --yes clone <git-url> <directory>
wto --yes close feature/login
wto --force close feature/login  # also bypasses risky-close confirmation
```

The same commands are available below the `worktree` namespace. Add
`--tmux` to `new` or `create` to create a detached session without attaching
the calling agent; use `--no-tmux` to suppress session creation. Plain `tmux`
remains interactive and should not be used by non-interactive agents.

## Version

`wto` follows SemVer and starts at `0.1.0`. The script carries its version in
the `VERSION` variable.

```sh
./wto version
./wto --version
```

In a terminal, the command prints the `wto` banner and version, then checks
dependency availability and versions for `git`, `gh`, `fzf`, and optional
`tmux`. When stdout is piped or redirected, it prints only the version number.

## Development and AI Workflows

The development tools are pinned in `mise.toml`. Install them with:

```sh
mise install
```

This provides the OpenSpec CLI, Pi, Bats, ShellCheck, and shfmt at the versions
configured for the repository. Run the shell syntax check, ShellCheck, and Bats
tests locally with:

```sh
sh -n wto
shellcheck wto
bats test
```

The Bats suite includes PTY-based output tests. If the `script` utility is not
on `PATH`, set `WTO_PTY_SCRIPT` to an absolute path for a compatible `script`
executable before running `bats test`.

OpenSpec keeps active changes under `openspec/changes/`, shared specifications
under `openspec/specs/`, and completed changes under
`openspec/changes/archive/`. Useful commands include:

```sh
openspec list
openspec validate --all
```

Pi users can invoke the project prompts as `/opsx-new`, `/opsx-continue`,
`/opsx-apply`, `/opsx-verify`, `/opsx-sync`, `/opsx-archive`,
`/opsx-bulk-archive`, `/opsx-propose`, `/opsx-ff`, `/opsx-explore`, and
`/opsx-onboard`. Their detailed skill instructions live in `.pi/skills/`.

GitHub Copilot has corresponding prompt and skill files in `.github/prompts/`
and `.github/skills/`, plus an `@OpenSpec` custom agent in
`.github/agents/`. The Copilot setup workflow installs OpenSpec CLI in the
agent environment.

## Rust Rewrite Development

The rewrite plan of record is [`PLAN.md`](PLAN.md), and [`todo.txt`](todo.txt)
is standard todo.txt format compatible with [Tuxedo](https://github.com/webstonehq/tuxedo).
Work is tracked in [Project #3: wto Rust rewrite](https://github.com/orgs/salmi-dev/projects/3).
All Project #3 issues (#8–#26) use `next` as the PR base. `main` remains the
current shell implementation until the single Phase 6 cutover merge (#26).

Safety decision D1 is owner-approved and recorded on issue #8: `close -y` alone
fails without mutation when work is dirty or unpushed; `-y` does not authorize
abandoning it and explicit `-f` is the force. D3–D10 were approved as recommended and are recorded on #8; D2 is an owner directive (`new`/`create -y` does not implicitly create a session). The owner-approved D2a clarification, recorded in the #8 sign-off, states: `--tmux` explicitly creates a detached
session (also with `-y`), `--no-tmux` creates none, without either flag (and no
`-y`) the interactive prompt is kept (default no) and answering `y` creates the
session and then attaches or switches to it, as the shell does, and `-y` alone
never creates a session.
The owner-approved D1a clarification, recorded in the #8 sign-off and separate from D1, states: the interactive risky-close prompt is
retained unchanged. Without `-y` or `-f`, a risky close prompts `Abandon this
worktree anyway?` (default no); `y`/`yes` allows the operation and
`n`/`no`/empty/EOF aborts. OQ-SAF-1 is resolved by D1a.
The owner-approved D8a clarification, recorded in the #8 sign-off and separate from D8, states: JSON string values keep the short escapes `\\`,
`\"`, `\t`, `\r`, `\n`, and every other control character U+0000–U+001F is
encoded as lowercase `\u00xx`, giving valid JSON that parses back to the
original value. The contract uses those canonical short forms; the shell
oracle escapes only backslash, quote, tab, and CR, emits other representable
controls raw, cannot reliably preserve an embedded newline (line-oriented awk
pipeline; newline serialization diverges from shell line-record behavior), and
has no NUL counterpart (T-JSN-04c, existing in #10, characterizes this; T-JSN-04b, now an existing candidate-only Bats test, verifies the Rust round trip). OQ-JSON-1 is resolved by D8a, so no open questions remain. The full parity contract and D1–D10 approvals are recorded on #8, which closed after PR #27. The binary-agnostic harness (#9, PR #28), shell-oracle characterization (#10, PR #30), Cargo/Rust CI (#11, PR #29), process runner (#12, PR #31), and read-only Rust parity (#13, PR #32) are implemented. PR #32 passed 144 Rust unit tests, 83 candidate-focused Bats tests, 150 shell-suite tests, and both Rust CI jobs. Project #13 is Done/Delivered; issue #13 closed on 2026-12-25. PR #33 completed mutating parity for #14: all six commands, 311 Rust unit tests, 183 shell/Rust-candidate Bats tests, and both Rust CI jobs passed. Issue #14 closed as completed on 2027-01-01 after PR #33; Project #14 is Done/Delivered. PR #34 merged two reproducible but partial baseline runs; methodology/results are in [`openspec/changes/archive/2027-01-01-shell-rust-performance-baseline/`](openspec/changes/archive/2027-01-01-shell-rust-performance-baseline/). The owner accepted the partial #15 baseline; issue #15 is closed and Project #15 is Done/Delivered. Caveats remain documented: `strace` was unavailable for child metrics, no PTY helper was available for `first-tui-frame`, and `picker-create` is a stub-backed proxy. Parent timing uses wall-clock GNU `date +%s%N`, not a monotonic clock. No tuning or budgets were introduced; #16 is Ready for Phase 1 sign-off, and #22 remains the later budget/optimization gate. The #10 Option A PTY follow-ups T-DEL-07d/T-SAF-02d are covered by #14.

Rust CI runs on pull requests into `next` and pushes to `next`. On Linux
x86_64 it checks Rust formatting, runs Clippy with warnings denied, and runs
`cargo test --locked`. It also checks the shell `wto` with `sh -n`, ShellCheck,
the help and version smoke tests, and Bats. Building the crate requires Rust
1.100.1, pinned in `rust-toolchain.toml`. The legacy shell CI still excludes
PRs into `next`, and Auto Release remains main-only; do not dispatch it to
release `next`.

## CI/CD

The legacy shell CI runs on pushes to `main` and pull requests except those
whose base is `next`:

- `sh -n wto`
- `shellcheck wto`
- `bats test`
- smoke checks for `./wto --help` and `./wto version`

Run the same test suite locally with:

```sh
bats test
```

After CI succeeds on a push to `main`, the auto-release workflow bumps the patch
version in `wto`, commits the bump, pushes the release commit, and creates a
GitHub release with `gh`. The release step creates the Git tag with the release,
so tags are only added after release creation succeeds.

The auto-release workflow can also be run manually from GitHub Actions. Choose
the SemVer part to bump: `major`, `minor`, or `patch`. The manual default is
`minor`.

There is no tag-triggered release workflow. Use the Auto Release workflow for
both automatic and manual releases.

## Output Styling

`wto` uses color to improve scanability:

- `info`, `ok`, `warn`, and `error` prefixes identify message severity.
- Prompts highlight the question and dim the default choice.
- The `create` picker highlights target, PR, and date columns.
- The help and version banner color `WT` as WorkTree and `O` as Organizer when
  enabled.
- The version dependency report uses colored status glyphs and dependency names
  when enabled.

Color follows the `NO_COLOR` convention by default. Use:

```sh
NO_COLOR=1 ./wto create
WTO_COLOR=never ./wto create
WTO_COLOR=always ./wto create
```

## Tmux Naming

Sessions are named:

```text
<num>| <basedir> | <worktree_name>
```

Numbers start at `100` for main worktrees and `200` for branch or PR worktrees.
The next session uses the largest existing number in that class plus one.

Examples:

```text
100| my-repo | Main
200| my-repo | feature/login
201| my-repo | PR#42
```

## Close Behavior

`wto close`:

1. Shows an `fzf` picker with worktree, PR, last-commit date, and state columns
   unless a selector is provided.
2. Summarizes the selected worktree's branch, PR, commit date, state, unpushed
   status, tmux session, and path, then asks for confirmation.
3. Checks for uncommitted changes.
4. Checks whether the branch is ahead of its upstream.
5. Warns when no upstream is configured and asks before abandoning risky work.
6. Kills tmux sessions whose initial path matches the worktree.
7. Removes the worktree.
8. Deletes the local branch.
