# Spec Delta

## MODIFIED Requirements

### Requirement: R-JSN-04 String escaping and validity
String values SHALL be valid JSON. The contract uses the canonical short forms: backslash, double quote, tab, carriage return, and newline SHALL be escaped as `\\`, `\"`, `\t`, `\r`, `\n`. Every other JSON control character, U+0000 through U+001F (including U+0008 and U+000C, which get no short form), SHALL be encoded as the six-character escape `\u00xx` with lowercase hex digits (for example U+0001 as `\u0001` and U+001F as `\u001f`). Parsing the output SHALL yield the original value. The shell oracle (`json_escape`) escapes only backslash, double quote, tab, and carriage return; it emits other representable control characters raw (invalid JSON), cannot reliably represent or preserve an embedded newline (its line-oriented awk pipeline drops or splits it, so newline serialization as `\n` diverges from the shell's line-record behavior), and has no NUL counterpart because shell strings and paths cannot contain NUL. The Rust output diverges (DIV-D8a).

Status: BASELINE for the shell's escaping of backslash, double quote, tab, and carriage return; OWNER CLARIFICATION (D8a: the contract's canonical short forms `\\`, `\"`, `\t`, `\r`, `\n`, with newline serialized as `\n` even though the shell's line-record pipeline cannot preserve it, and every other control character U+0000–U+001F encoded as `\u00xx`; approved in conversation, not recorded on #8; resolves OQ-JSON-1; D8 itself is unchanged).

Verification:
- T-JSN-04a · existing · "T-JSN-04a a worktree path containing a double quote or a backslash round-trips through status --format json"
- T-JSN-04b · existing · "T-JSN-04b the Rust candidate's status --format json escapes every remaining D8a control character as lowercase u00xx, including a NUL in the PR URL, and skips entirely for the shell oracle"
- T-JSN-04c · existing · "T-JSN-04c D8a shell baseline: control characters are emitted raw, an embedded newline is lost, and NUL cannot occur" (shell oracle characterization of control strings (documentation test plan only, no Rust behavior): non-newline controls (U+0001–U+0008, U+000B, U+000C, U+000E–U+001F) are emitted raw, an embedded newline is lost or split by the line-oriented pipeline instead of being escaped as `\n`, and NUL cannot occur in a shell string or path)

#### Scenario: Quote in value
- **WHEN** a worktree path contains a double quote
- **THEN** the emitted JSON parses and the decoded `path` equals the real path

#### Scenario: Other control character in value
- **WHEN** a string value contains U+001B
- **THEN** the emitted JSON contains `\u001b` for it, parses, and the decoded value equals the original
