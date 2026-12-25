# rust-parity-status-output Specification

## Purpose

TBD - created by archiving change rust-parity-contract. Update Purpose after archive.

## Requirements

### Requirement: R-JSN-01 JSON document shape
`status --format json` (and piped `status`) SHALL write exactly one JSON object on a single line followed by a newline, with the keys `baseDir` (string, absolute path of the managed repository directory) then `worktrees` (array, in `git worktree list` order, excluding the bare repository). With no worktrees, `worktrees` SHALL be `[]`.

Status: OWNER APPROVED (D8, approved as recommended: JSON is part of the hard contract).

Verification:
- T-JSN-01a · existing · "status is the default command and prints json when stdout is not a terminal"
- T-JSN-01b · existing · "T-JSN-01b status --format json output is one line with a trailing newline, in baseDir then worktrees key order"
- T-JSN-01c · existing · "T-JSN-01c status --format json excludes the bare repository from worktrees"

#### Scenario: Single-line JSON
- **WHEN** a managed repository has two worktrees and the user runs `wto status --format json`
- **THEN** stdout is one line containing `{"baseDir":"…","worktrees":[{…},{…}]}`

### Requirement: R-JSN-02 Worktree object keys and types
Each `worktrees[]` element SHALL contain exactly these keys, in this order: `current` (boolean), `name` (string), `branch` (string), `remoteBranch` (string), `pr` (string), `prState` (string), `prUrl` (string), `tmuxSession` (string), `state` (string), `ahead` (integer), `behind` (integer), `path` (string). No other keys SHALL appear.

Status: OWNER APPROVED (D8, approved as recommended). The key `tmuxSession` is the shell name and the Phase 1 baseline.

Verification:
- T-JSN-02a · existing · "T-JSN-02a every worktree object holds exactly the twelve documented keys, in order, with ahead/behind as numbers"
- T-JSN-02b · existing · "status is the default command and prints json when stdout is not a terminal" (name, branch, remoteBranch, state keys)
- T-JSN-02c · existing · "T-DEL-08b status reports the session name from a recording tmux stub and issues no session-creating or killing call"

#### Scenario: Key set
- **WHEN** the user runs `wto status --format json` in a fixture with one worktree
- **THEN** the worktree object has the twelve keys above and `ahead` and `behind` are JSON numbers

### Requirement: R-JSN-03 Value semantics
Values SHALL follow the shell baseline: `name` is the worktree path relative to `baseDir` (`.` for `baseDir` itself); `branch` is the checked-out branch or `(detached)`; `remoteBranch` is the upstream if set, else `origin/<pr-head>` or `origin/<branch>` when that remote ref exists, else the PR head or `-`; `pr` is `#<n>` or `-`; `prState` is the GitHub state, `unknown` when a PR number is known without a state, or `-`; `prUrl` is the URL or the empty string; the session field is the session name or `-`; `state` is `missing` (path absent), `dirty` (porcelain status non-empty), or `clean`; `ahead` and `behind` are commit counts versus `remoteBranch`, and `0` when `state` is `missing` or no remote branch is known; `current` is true when the process working directory is the worktree path or inside it.

Status: BASELINE.

Verification:
- T-JSN-03a · existing · "status is the default command and prints json when stdout is not a terminal" (clean, origin/main)
- T-JSN-03b · existing · "T-JSN-03b status JSON values for dirty, missing-path, detached, ahead, behind, and no-upstream worktrees" (dirty, missing-path, detached, ahead/behind, and no-upstream fixtures)
- T-JSN-03c · existing · "T-JSN-03c status without gh reports pr #<n> and prState unknown for a <repo>-PR<n> branch" (`pr` for a `<repo>-PR<n>` branch with `gh` unavailable is `#<n>` with `prState` `unknown`)
- T-JSN-03d · existing · "T-JSN-03d current is true only for the worktree containing a subdirectory two levels below its root"

#### Scenario: Missing worktree path
- **WHEN** a registered worktree directory has been deleted
- **THEN** its object has `"state":"missing"`, `"ahead":0`, and `"behind":0`

### Requirement: R-JSN-04 String escaping and validity
String values SHALL be valid JSON. The contract uses the canonical short forms: backslash, double quote, tab, carriage return, and newline SHALL be escaped as `\\`, `\"`, `\t`, `\r`, `\n`. Every other JSON control character, U+0000 through U+001F (including U+0008 and U+000C, which get no short form), SHALL be encoded as the six-character escape `\u00xx` with lowercase hex digits (for example U+0001 as `\u0001` and U+001F as `\u001f`). Parsing the output SHALL yield the original value. The shell oracle (`json_escape`) escapes only backslash, double quote, tab, and carriage return; it emits other representable control characters raw (invalid JSON), cannot reliably represent or preserve an embedded newline (its line-oriented awk pipeline drops or splits it, so newline serialization as `\n` diverges from the shell's line-record behavior), and has no NUL counterpart because shell strings and paths cannot contain NUL. The Rust output diverges (DIV-D8a).

Status: BASELINE for the shell's escaping of backslash, double quote, tab, and carriage return; OWNER CLARIFICATION (D8a: the contract's canonical short forms `\\`, `\"`, `\t`, `\r`, `\n`, with newline serialized as `\n` even though the shell's line-record pipeline cannot preserve it, and every other control character U+0000–U+001F encoded as `\u00xx`; approved in conversation, not recorded on #8; resolves OQ-JSON-1; D8 itself is unchanged).

Verification:
- T-JSN-04a · existing · "T-JSN-04a a worktree path containing a double quote or a backslash round-trips through status --format json"
- T-JSN-04b · planned #13 · strings containing each remaining control value (U+0000–U+0008, U+000B, U+000C, U+000E–U+001F) serialize to valid JSON using lowercase `\u00xx` escapes, and parsing the output returns the original string (round trip)
- T-JSN-04c · existing · "T-JSN-04c D8a shell baseline: control characters are emitted raw, an embedded newline is lost, and NUL cannot occur" (shell oracle characterization of control strings (documentation test plan only, no Rust behavior): non-newline controls (U+0001–U+0008, U+000B, U+000C, U+000E–U+001F) are emitted raw, an embedded newline is lost or split by the line-oriented pipeline instead of being escaped as `\n`, and NUL cannot occur in a shell string or path)

#### Scenario: Quote in value
- **WHEN** a worktree path contains a double quote
- **THEN** the emitted JSON parses and the decoded `path` equals the real path

#### Scenario: Other control character in value
- **WHEN** a string value contains U+001B
- **THEN** the emitted JSON contains `\u001b` for it, parses, and the decoded value equals the original

### Requirement: R-JSN-05 PR enrichment
`status` SHALL look up PRs through `gh pr list --state all --limit 100`, scoped to the repository derived from `remote.origin.url` when derivable, and SHALL match a worktree by local branch or `pr/` head name. A `gh` failure or absence SHALL NOT fail `status`; PR fields SHALL fall back as in R-JSN-03.

Status: OWNER APPROVED (D10, approved as recommended: preserve `gh` gating, host fallback, and `--limit 100`).

Verification:
- T-JSN-05a · existing · "T-JSN-05a a matching gh PR record populates pr, prState, and prUrl for only the matching worktree"
- T-JSN-05b · existing · "T-JSN-05b status still exits 0 with pr/prState/prUrl fallbacks when gh pr list fails"
- T-JSN-05c · existing · "T-JSN-05c status's gh pr list argv contains --state all --limit 100"

#### Scenario: gh failure
- **WHEN** `gh pr list` exits non-zero
- **THEN** `wto status --format json` still exits 0 and `pr` is `-` for branches without a `<repo>-PR<n>` name

### Requirement: R-JSN-06 Table output
`status --format table` SHALL write on stdout the banner, a `status <baseDir>` line, and a box-drawing table with a `here` column and a `worktree` column, showing per-row badges inline in the worktree column and the legend glyphs `✓` clean, `⚠` uncommitted changes, `✗` path missing, `↑N` ahead, `↓N` behind. Colors apply per R-TTY-03.

Status: OWNER APPROVED (D8, approved as recommended: Bats-pinned strings are hard, exact column widths are free).

Verification:
- T-JSN-06a · existing · "status --format table prints a banner and box-drawing table"
- T-JSN-06b · existing · "status table shows dirty and ahead badges inline in the worktree column"
- T-JSN-06c · existing · "status table distinguishes the remote prefix and divergent local branch with color"

#### Scenario: Table header
- **WHEN** the user runs `wto status --format table`
- **THEN** stdout contains `│ here │ worktree`
