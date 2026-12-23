# Spec Delta

## MODIFIED Requirements

### Requirement: R-JSN-03 Value semantics
Values SHALL follow the shell baseline: `name` is the worktree path relative to `baseDir` (`.` for `baseDir` itself); `branch` is the checked-out branch or `(detached)`; `remoteBranch` is the upstream if set, else `origin/<pr-head>` or `origin/<branch>` when that remote ref exists, else the PR head or `-`; `pr` is `#<n>` or `-`; `prState` is the GitHub state, `unknown` when a PR number is known without a state, or `-`; `prUrl` is the URL or the empty string; the session field is the session name or `-`; `state` is `missing` (path absent), `dirty` (porcelain status non-empty), or `clean`; `ahead` and `behind` are commit counts versus `remoteBranch`, and `0` when `state` is `missing` or no remote branch is known; `current` is true when the process working directory is the worktree path or inside it.

Status: BASELINE.

Verification:
- T-JSN-03a · existing · "status is the default command and prints json when stdout is not a terminal" (clean, origin/main)
- T-JSN-03b · existing · "T-JSN-03b status JSON values for dirty, missing-path, detached, ahead, behind, and no-upstream worktrees" (dirty, missing-path, detached, ahead/behind, and no-upstream fixtures)
- T-JSN-03c · existing · "T-JSN-03c status without gh reports pr #<n> and prState unknown for a <repo>-PR<n> branch" (`pr` for a `<repo>-PR<n>` branch with `gh` unavailable is `#<n>` with `prState` `unknown`)
- T-JSN-03d · planned #13 · `current` true inside a nested subdirectory of exactly one worktree

#### Scenario: Missing worktree path
- **WHEN** a registered worktree directory has been deleted
- **THEN** its object has `"state":"missing"`, `"ahead":0`, and `"behind":0`

### Requirement: R-JSN-04 String escaping and validity
String values SHALL be valid JSON. The contract uses the canonical short forms: backslash, double quote, tab, carriage return, and newline SHALL be escaped as `\\`, `\"`, `\t`, `\r`, `\n`. Every other JSON control character, U+0000 through U+001F (including U+0008 and U+000C, which get no short form), SHALL be encoded as the six-character escape `\u00xx` with lowercase hex digits (for example U+0001 as `\u0001` and U+001F as `\u001f`). Parsing the output SHALL yield the original value. The shell oracle (`json_escape`) escapes only backslash, double quote, tab, and carriage return; it emits other representable control characters raw (invalid JSON), cannot reliably represent or preserve an embedded newline (its line-oriented awk pipeline drops or splits it, so newline serialization as `\n` diverges from the shell's line-record behavior), and has no NUL counterpart because shell strings and paths cannot contain NUL. The Rust output diverges (DIV-D8a).

Status: BASELINE for the shell's escaping of backslash, double quote, tab, and carriage return; OWNER CLARIFICATION (D8a: the contract's canonical short forms `\\`, `\"`, `\t`, `\r`, `\n`, with newline serialized as `\n` even though the shell's line-record pipeline cannot preserve it, and every other control character U+0000–U+001F encoded as `\u00xx`; approved in conversation, not recorded on #8; resolves OQ-JSON-1; D8 itself is unchanged).

Verification:
- T-JSN-04a · planned #13 · branch/path containing `"` and `\` yield parseable JSON with the original value
- T-JSN-04b · planned #13 · strings containing each remaining control value (U+0000–U+0008, U+000B, U+000C, U+000E–U+001F) serialize to valid JSON using lowercase `\u00xx` escapes, and parsing the output returns the original string (round trip)
- T-JSN-04c · existing · "T-JSN-04c D8a shell baseline: control characters are emitted raw, an embedded newline is lost, and NUL cannot occur" (shell oracle characterization of control strings (documentation test plan only, no Rust behavior): non-newline controls (U+0001–U+0008, U+000B, U+000C, U+000E–U+001F) are emitted raw, an embedded newline is lost or split by the line-oriented pipeline instead of being escaped as `\n`, and NUL cannot occur in a shell string or path)

#### Scenario: Quote in value
- **WHEN** a worktree path contains a double quote
- **THEN** the emitted JSON parses and the decoded `path` equals the real path

#### Scenario: Other control character in value
- **WHEN** a string value contains U+001B
- **THEN** the emitted JSON contains `\u001b` for it, parses, and the decoded value equals the original
