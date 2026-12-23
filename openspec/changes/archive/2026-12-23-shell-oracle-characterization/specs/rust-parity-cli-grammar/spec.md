# Spec Delta

## MODIFIED Requirements

### Requirement: R-GRM-05 Create grammar
`create` SHALL accept `[-y] [--tmux|--no-tmux] [#<pr-number>|<branch>|main]`, with at most one session flag after the target; SHALL fail with `Unknown create option: <opt>` for other second arguments; SHALL fail with `Invalid PR selector: <target>` when the `#` selector is empty or non-numeric; and SHALL open the interactive picker when the target is omitted. A missing remote branch SHALL be reported as the failed fetch (`Failed to fetch branch '<b>' from origin (exit N).`). The session flags keep the shell spelling and are accepted by the grammar; their semantics are D2 (`-y` does not implicitly create a session) and D2a (explicit `--tmux` creates a detached session, also under `-y`; `--no-tmux` creates none; with neither flag the interactive prompt is retained with default no).

Status: BASELINE for grammar. Session semantics are D2 (`-y` alone creates no session) and D2a (OWNER CLARIFICATION: explicit `--tmux`/`--no-tmux` and the retained prompt), verified through R-DEL-07 as T-DEL-07b, T-DEL-07c, and T-DEL-07d (planned #14).

Verification:
- T-GRM-05a · existing · "missing remote branch reports the branch that failed to fetch"
- T-GRM-05b · existing · "T-GRM-05b create #abc and create # fail with Invalid PR selector and change nothing" (`create #abc` and `create #` fail with `Invalid PR selector`)
- T-GRM-05c · existing · "T-GRM-05c create x --bogus fails with Unknown create option and changes nothing" (`create x --bogus` fails with `Unknown create option`)
- T-GRM-05d · existing · "T-GRM-05d create main, create <branch>, and create #<n> on a fixture origin" (`create main`, `create <branch>`, `create #<n>` on a fixture origin)

#### Scenario: Bad PR selector
- **WHEN** the user runs `wto create '#abc'`
- **THEN** the command fails with exit 1 and `Invalid PR selector: #abc`, and no worktree is created

### Requirement: R-GRM-06 Worktree selector grammar
`close` and the session command SHALL accept an optional selector `main`, `#<n>`, or `<branch>` that resolves against the managed worktree list (`main` → `<repo>-main`; `#<n>` → worktree whose branch is `<repo>-PR<n>`; otherwise exact branch match). An unmatched selector SHALL fail with `No matching worktree for: <selector>` before any mutation. An omitted selector SHALL open the picker.

Status: BASELINE.

Verification:
- T-GRM-06a · existing · "T-GRM-06a close main, close #<n>, and close <branch> resolve to the correct paths" (`close main`, `close #<n>`, `close <branch>` resolve to the correct paths)
- T-GRM-06b · existing · "T-GRM-06b an unmatched close selector exits 1 and leaves worktrees and branches unchanged" (unmatched selector fails with exit 1 and leaves worktrees and branches unchanged)

#### Scenario: Unmatched selector
- **WHEN** the user runs `wto close no-such`
- **THEN** the command fails with exit 1 and `No matching worktree for: no-such`, and nothing is removed

### Requirement: R-GRM-07 init, clone, version, and agent grammar
`init [directory]` SHALL fail with `Usage: wto init [directory]` for more than one argument. `clone [-y] <git-url> [directory]` SHALL fail with `Missing git URL.` without a URL, SHALL prompt for the directory when omitted (default: URL basename without `.git`), and SHALL fail with `Path already exists: <path>` for an existing target. `agent` SHALL fail with `agent does not accept arguments.` when given arguments.

Status: BASELINE; `worktree clone` is OWNER APPROVED (D5, approved as recommended).

Verification:
- T-GRM-07a · existing · "init creates a bare repo and an unborn main worktree in wto layout"
- T-GRM-07b · existing · "init defaults to the current directory and refuses to replace an existing managed repo"
- T-GRM-07c · existing · "failed clone reports the failed wto operation and exit code"
- T-GRM-07d · existing · "T-GRM-07d clone with a missing URL, an existing target path, and the default directory prompt" (clone with missing URL, existing target path, and default directory prompt)
- T-GRM-07e · planned #13 · `init a b` usage error; `agent x` error

#### Scenario: Clone into existing path
- **WHEN** the user runs `wto clone <url> existing-dir` and `existing-dir` exists
- **THEN** the command fails with exit 1 and `Path already exists: existing-dir` before any clone
