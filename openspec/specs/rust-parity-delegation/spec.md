# rust-parity-delegation Specification

## Purpose

TBD - created by archiving change rust-parity-contract. Update Purpose after archive.

## Requirements

### Requirement: R-DEL-01 External tools and argument safety
In Phase 1 the Rust CLI SHALL delegate to external `git`, `gh`, `fzf`, and `tmux` (R-DEL-06) as the shell oracle does, SHALL pass every user-supplied value (branch names, selectors, paths, URLs) to them as discrete arguments, and SHALL NOT interpret them through a shell. A value containing spaces, quotes, `$`, `;`, or backticks SHALL be treated literally.

Status: BASELINE behavior (shell uses quoted arguments); the argv-only runner is a design constraint recorded in PLAN §4 Phase 1.

Verification:
- T-DEL-01a · existing · "T-DEL-01a new and create handle a branch with spaces or a dollar sign literally and let git decide validity" (shell oracle: `create`/`new` with a branch containing spaces/`$` is handled literally (git decides validity))
- T-DEL-01b · planned #14 · Rust: same fixtures, a recording `git` stub shows each value as one argv element
- NG-03 · non-goal · replacing `git`/`gh` with Rust libraries (Phase 3)

#### Scenario: Literal metacharacters
- **WHEN** the user passes a branch name containing `$(touch pwn)`
- **THEN** no command substitution occurs and no file `pwn` is created

### Requirement: R-DEL-02 git delegation and pass-through
Repository operations SHALL be performed by `git` against the bare repository: `init --bare`, `config`, `fetch origin` with `+refs/heads/<b>:refs/remotes/origin/<b>` (or `refs/pull/<n>/head:refs/heads/<repo>-PR<n>`), `worktree add|remove`, `push -u origin`, `branch -D`, `update-ref -d`, `ls-remote --exit-code --heads`. Child stderr SHALL be visible to the user and the wrapper error SHALL include the child exit status.

Status: BASELINE.

Verification:
- T-DEL-02a · existing · "failed clone reports the failed wto operation and exit code"
- T-DEL-02b · existing · "missing remote branch reports the branch that failed to fetch"
- T-DEL-02c · planned #14 · recording `git` stub asserts the argv of each mutating step for `new`, `create`, `close`
- T-DEL-02d · existing · "new --from reports an unreachable origin as a verification failure, not a missing branch" (ls-remote exit 2 vs other)

#### Scenario: git failure is surfaced
- **WHEN** `git fetch` exits 128 with a message
- **THEN** that message appears on stderr and the wrapper reports `(exit 128).`

### Requirement: R-DEL-03 gh delegation
`gh` SHALL be used only for PR metadata and default-branch lookup: `pr list` (status: all states; picker: open) each with `--limit 100`, `pr view <n> --json headRefName`, and `repo view --json defaultBranchRef`. The repository SHALL be passed as `--repo <path>` when derivable from `remote.origin.url` after stripping a trailing `.git`: for `git@host:<path>` the text after the first `:`, for `<scheme>://host/<path>` the text after the host, and for any other value containing `/` the value itself, in each case only if the result contains `/`; otherwise `gh` runs without `--repo` (host is not passed). `create` SHALL require `gh` on `PATH`; `status` SHALL NOT.

Status: OWNER APPROVED (D10, approved as recommended: preserve the `gh` gating, host fallback, and `--limit 100`).

Verification:
- T-DEL-03a · existing · "T-DEL-03a status's gh pr list argv carries --repo scoping across remote URL forms, alongside --state all --limit 100"
- T-DEL-03b · existing · "T-DEL-03b create picker runs gh pr list with --state open --limit 100 and the chooser fields" (stub `gh` argv for `create` picker (`--state open --limit 100`))
- T-DEL-03c · existing · "T-DEL-03c the gh --repo value is derived from ssh, https, and path-like remote URLs and omitted for a single segment" (`--repo` value derived from `git@host:o/r.git`, `https://host/o/r.git`, and a path-like URL, and omitted for a single-segment value)
- T-DEL-03d · existing · "T-DEL-03d create without gh fails with Missing dependency: gh and changes nothing" (`create` without `gh` fails with `Missing dependency: gh…`)

#### Scenario: HTTPS origin
- **WHEN** `remote.origin.url` is `https://github.com/o/r.git`
- **THEN** `gh` is invoked with `--repo o/r`

### Requirement: R-DEL-04 Fetch before the create picker
Before showing the `create` picker (no target given), the CLI SHALL run `git fetch origin --prune`, ignoring failure, then list `refs/remotes/origin` by commit date together with open-PR heads (`--limit 100`) not already present as branches.

Status: OWNER APPROVED (D10, approved as recommended: preserve fetch-before-picker).

Verification:
- T-DEL-04a · existing · "T-DEL-04a the create picker lists origin branches fetched first and open pull requests, in the fzf input" (picker candidate list is built from a fixture origin and stub `gh`, with the fetch preceding the list (shell oracle with `fzf` stub capturing stdin))
- T-DEL-04b · existing · "T-DEL-04b a failing fetch does not abort the create picker" (fetch failure does not abort the picker)

#### Scenario: Unreachable origin
- **WHEN** `git fetch origin --prune` fails before the picker
- **THEN** the picker still opens with the locally known remote refs

### Requirement: R-DEL-05 fzf pickers
Interactive selection SHALL use `fzf` with prompts `worktree> `, `close> `, `create> `, and the `tmux` session picker; cancelling a picker SHALL fail with `No worktree selected.`, `No target selected.`, or `No tmux target selected.` and exit 1 without mutation. A picker SHALL NOT be opened when an explicit selector is given.

Status: BASELINE.

Verification:
- T-DEL-05a · existing · "T-DEL-05a an fzf row selects the target that create and close act on" (`fzf` stub returns a row: `close` and `create` act on the selected target)
- T-DEL-05b · existing · "T-DEL-05b an fzf exit 130 makes create and close exit 1 with an error and no mutation" (`fzf` stub exits 130: exit 1, error text, no mutation)
- T-DEL-05c · existing · "T-DEL-05c an explicit selector never runs fzf" (explicit selector: the `fzf` stub is never executed)
- NG-06 · non-goal · TUI replacement of `fzf` (Phase 4)

#### Scenario: Cancelled picker
- **WHEN** `fzf` exits non-zero in `wto close`
- **THEN** the command exits 1 with `No worktree selected.` and removes nothing

### Requirement: R-DEL-06 Phase 1 retains tmux as the session tool
In Phase 1 the Rust CLI SHALL use `tmux` as its session integration, exactly as the shell oracle does: the `tmux` command, the `--tmux`/`--no-tmux` flags, the `tmuxSession` JSON field, session naming (R-LAY-07), association of a session with a worktree by session path, and the session kill on `close` (D7). Phase 1 SHALL NOT add, specify, or test any other session tool. Rex support is a post-cutover follow-up feature (FU-REX in R-DEC-06; NG-10); Rex was only a work-session tooling choice, not a `wto` requirement.

Status: BASELINE (tmux retained in Phase 1). D2 (R-DEL-07) and D7 (R-SAF-04) qualify specific behavior.

Verification:
- T-DEL-06b · planned #9 · harness provides a recording `tmux` stub, so session behavior is asserted against the stub and never against a real tmux server
- T-DEL-06c · existing · "T-DEL-06c tmux attaches to or switches to an existing session, stays detached with --tmux, and needs tmux" (shell oracle tmux behavior characterized with a `tmux` stub (baseline for Rust Phase 1 parity and for DIV-D2))
- NG-10 · non-goal · Rex support (post-cutover follow-up; not Phase 1)

#### Scenario: Another session tool proposed in Phase 1
- **WHEN** a Phase 1 task proposes adding Rex session behavior
- **THEN** it is rejected as NG-10 and recorded as the post-cutover follow-up FU-REX

### Requirement: R-DEL-07 new/create session creation: -y does not create one implicitly (D2); explicit requests (D2a)
`new -y` and `create -y` (also `-y` before the subcommand) SHALL NOT implicitly create a session. That is the whole owner directive (D2); it is not widened here. The owner-approved clarification D2a (conversation approval, not recorded on #8) keeps the current tmux flags and prompt: `--tmux` SHALL explicitly create a detached tmux session, including under `-y` (`-y --tmux`), because the explicit flag authorizes it; `--no-tmux` SHALL create no session; when neither flag is given and `-y` is absent the interactive prompt `Create … session for this worktree?` SHALL be retained with default no (an empty answer, end of input, or `n` creates no session), and answering `y`/`yes` SHALL create the session and then attach to it (`tmux attach-session`) or, when already inside tmux (`$TMUX` set), switch the client to it (`tmux switch-client`), preserving the shell behavior; explicit `--tmux` stays detached and never attaches or switches; and `-y` alone SHALL never create a session.

Status: OWNER DIRECTIVE (D2: `-y` does not implicitly create a session) with OWNER CLARIFICATION (D2a: explicit `--tmux`/`--no-tmux` and the retained interactive prompt; approved in conversation, not recorded on #8; resolves OQ-SES-1). Intentional divergence from the shell oracle, which creates and attaches a tmux session under `-y` without `--tmux`/`--no-tmux` (DIV-D2).

Verification:
- T-DEL-07a · existing · "T-DEL-07a D2 shell baseline: new -y and create -y without a session flag create a session and attach or switch" (shell oracle with `tmux` stub: `new -y` and `create -y` without a flag attach (documents the divergence baseline))
- T-DEL-07b · planned #14 · Rust with a recording `tmux` stub: `new -y`, `-y new`, `create -y <target>` run no session-creating, attach, or switch `tmux` command
- T-DEL-07c · planned #14 · Rust with a recording `tmux` stub: explicit `--tmux` creates a detached session and runs no attach or switch command, including with `-y` (`new -y <branch> --tmux`, `create -y <target> --tmux`), while `--no-tmux` creates none, with or without `-y` (contrast: `-y` alone creates none, T-DEL-07b)
- T-DEL-07d · planned #14 · Rust under a pseudo-terminal with a recording `tmux` stub, no session flag and no `-y`: the prompt `Create … session for this worktree?` is shown with default no (empty answer, end of input, or `n` creates no session) and answering `y` creates the session and then attaches (`tmux attach-session`), or switches (`tmux switch-client`) when `TMUX` is set in the environment, as the shell does

#### Scenario: -y without a session flag
- **WHEN** the user runs `wto new -y feat/x`
- **THEN** the branch and worktree are created and no session is created (the recording `tmux` stub sees no session-creating command)

#### Scenario: -y with an explicit --tmux
- **WHEN** the user runs `wto new -y feat/x --tmux`
- **THEN** the branch and worktree are created and a detached session is created (no attach or switch) because the explicit flag authorizes it

#### Scenario: --no-tmux
- **WHEN** the user runs `wto new feat/x --no-tmux`
- **THEN** the branch and worktree are created and no session is created and no prompt asks about one

#### Scenario: Interactive prompt without flags
- **WHEN** the user runs `wto new feat/x` without `-y` and without a session flag, in a terminal
- **THEN** the prompt `Create … session for this worktree?` is shown with default no; an empty answer creates no session, and `y` creates the session and then attaches to it (or switches the tmux client when already inside tmux)

### Requirement: R-DEL-08 Session read-only lookups
`status` SHALL report, for each worktree, whether a `tmux` session is associated with its path, and SHALL leave the field `-` when `tmux` is absent or reports nothing. Absence or failure of `tmux` SHALL NOT fail `status`.

Status: BASELINE.

Verification:
- T-DEL-08a · existing · "T-DEL-08a status exits 0 and every tmuxSession field is - when tmux is absent"
- T-DEL-08b · existing · "T-DEL-08b status reports the session name from a recording tmux stub and issues no session-creating or killing call"

#### Scenario: Tool absent
- **WHEN** `tmux` is not on `PATH`
- **THEN** `wto status --format json` exits 0 and every session field is `-`
