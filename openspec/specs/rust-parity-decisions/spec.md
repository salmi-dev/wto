# rust-parity-decisions Specification

## Purpose

TBD - created by archiving change rust-parity-contract. Update Purpose after archive.

## Requirements

### Requirement: R-DEC-01 Decisions register
The contract SHALL carry the following register, using exactly these statuses. A status SHALL change only by an owner decision, never by implementation or by inference. D1 was approved by the owner on issue #8; it is about `-y` safety only. D2 is an owner directive. The owner approved D3–D10 "as recommended" in the working conversation; that approval has not been recorded on the issue #8 tracker (R-DEC-05). The owner also approved, in the working conversation, the recommendation for OQ-SES-1, recorded as the separate clarification D2a, the recommendation for OQ-SAF-1, recorded as the separate clarification D1a, and the recommendation for OQ-JSON-1, recorded as the separate clarification D8a; none of these approvals is recorded on #8, D1, D2, and D8 themselves are unchanged, and D1a, D2a, and D8a are not part of D1, D2, or D8.

| ID | Decision | Approved behavior | Status | Governs |
|---|---|---|---|---|
| D1 | `close -y` on dirty/unpushed work | `-y` accepts the summary only and does not authorize abandoning risky work: `-y` alone fails non-zero with no mutation, and `-f` is the explicit force. D1 does not change the interactive confirmation without `-y` or `-f`, which is retained by the separate clarification D1a. Documented intentional divergence. | **OWNER APPROVED** | R-SAF-01, R-SAF-02 |
| D1a | Clarification of D1: the interactive risky-close confirmation | Retain the interactive confirmation unchanged. Without `-y` or `-f`, a risky close (dirty, unpushed, or no upstream) prompts `Abandon this worktree anyway?` with default no; `y`/`yes` allows the operation to proceed; `n`/`no`, an empty answer, or end of input aborts with `Close aborted.` and exit 1 without mutation. `-y` alone still fails safely on risky work without mutation (D1), and `-f` is explicit force. Resolves OQ-SAF-1. | **OWNER CLARIFICATION** (approved by the owner in the working conversation; not recorded on #8; D1 itself is unchanged and is about `-y` only) | R-SAF-01, R-SAF-02 |
| D2 | `new`/`create -y` without a session flag | Owner directive, exactly: `-y` does not implicitly create a session. D2 is only this exact directive; the explicit-request and prompt semantics are the separate clarification D2a. | **OWNER DIRECTIVE** (recorded in this contract only; not recorded on #8; formal sign-off with the full contract) | R-DEL-07 |
| D2a | Clarification of D2: explicit session flags and the interactive session prompt | Keep the current tmux flags and prompt. `--tmux` explicitly creates a detached tmux session; `--no-tmux` suppresses session creation; when neither flag is given, retain the interactive prompt `Create … session for this worktree?` with default no; answering `y` creates the session and then attaches to it (or switches the tmux client when already inside tmux), preserving the shell behavior. `-y` alone never creates a session; explicit `--tmux` (also with `-y`) creates a detached session without attaching because the explicit flag authorizes it. Resolves OQ-SES-1. | **OWNER CLARIFICATION** (approved by the owner in the working conversation; not recorded on #8; D2 remains the exact directive above) | R-DEL-07, R-GRM-04, R-GRM-05, R-TTY-04 |
| D3 | Usage-error exit code | Keep 1 (configure clap; do not use its default 2). | **OWNER APPROVED** (as recommended) | R-GRM-08, R-STR-02 |
| D4 | `WTO_COLOR=auto` TTY awareness | Keep shell behavior in Phase 1 (not TTY-aware). Dissent (compatibility prefers TTY-aware) was not adopted. | **OWNER APPROVED** (as recommended) | R-TTY-03 |
| D5 | Flag positions, `worktree clone`, per-subcommand `--help` | Strict superset: every valid shell invocation still works. | **OWNER APPROVED** (as recommended) | R-GRM-01, R-GRM-02, R-GRM-07 |
| D6 | Partial failure (rejected push, interrupted clone/close) | Preserve current behavior with no silent atomicity; report completed steps and how to recover. | **OWNER APPROVED** (as recommended) | R-SAF-06 |
| D7 | `close` tmux-kill ordering | Preserve, and revalidate session identity before killing. Dissent (integrations prefers killing after removal) was not adopted. | **OWNER APPROVED** (as recommended) | R-SAF-04 |
| D8 | Text fidelity | Hard contract: JSON, exit codes, stream split, layout, Bats-pinned strings. | **OWNER APPROVED** (as recommended) | R-GRM-09, R-STR-01, R-JSN-01, R-JSN-02, R-JSN-06 |
| D8a | Clarification of D8: JSON control-character escaping | Use the canonical short JSON escapes `\\`, `\"`, `\t`, `\r`, `\n`. Encode every other JSON control character, U+0000 through U+001F, as the escape `\u00xx` with lowercase hex digits (for example U+0001 as `\u0001` and U+001B as `\u001b`). The output is valid JSON and parsing it yields the original value. The shell oracle (`json_escape`) escapes only backslash, double quote, tab, and carriage return; it emits other representable control characters raw (invalid JSON), cannot reliably represent or preserve an embedded newline (its line-oriented awk pipeline drops or splits it, so newline serialization as `\n` diverges from the shell's line-record behavior), and has no NUL counterpart because shell strings and paths cannot contain NUL. Resolves OQ-JSON-1. | **OWNER CLARIFICATION** (approved by the owner in the working conversation; not recorded on #8; D8 itself is unchanged) | R-JSN-04 |
| D9 | Platforms | Linux x86_64 mandatory; macOS only once native CI passes; Windows excluded from Phase 1 and a follow-up after cutover (FU-WIN, R-DEC-06, NG-11). | **OWNER APPROVED** (as recommended) | R-DEC-06 (Windows follow-up); #11, #24 |
| D10 | fetch-before-picker, `gh` gating/host fallback, `--limit 100` | Preserve all three in Phase 1. | **OWNER APPROVED** (as recommended) | R-JSN-05, R-LAY-04, R-DEL-03, R-DEL-04 |

Status: OWNER APPROVED for D1 and D3–D10 (D3–D10 approved as recommended); D2 is an OWNER DIRECTIVE (exact wording only); D2a is an OWNER CLARIFICATION of D2, D1a is an OWNER CLARIFICATION of D1, and D8a is an OWNER CLARIFICATION of D8, all approved in the working conversation (not recorded on #8). No open questions remain (R-DEC-04): OQ-JSON-1 is RESOLVED by D8a, OQ-SAF-1 is RESOLVED by D1a, and OQ-SES-1 is RESOLVED by D2a.

Verification:
- T-DEC-01a · planned #8 · review check: the register table lists D1–D10 and the D1a, D2a, and D8a clarifications; D1 and D3–D10 carry `OWNER APPROVED`, D2 carries `OWNER DIRECTIVE`, and D1a, D2a, and D8a carry `OWNER CLARIFICATION` (never `OWNER APPROVED`)
- T-DEC-01b · planned #8 · review check: every `OWNER APPROVED (Dn` label in the specs names a decision whose register status is `OWNER APPROVED`, and no requirement status is labelled provisional

#### Scenario: Approved decision carries its approved behavior
- **WHEN** the owner has approved D3 as recommended
- **THEN** the register shows D3 as OWNER APPROVED with the approved behavior, and requirements that rely on it say `OWNER APPROVED (D3, …)`

### Requirement: R-DEC-02 Open questions block only the behavior that depends on them
Owner-approved decisions D1 and D3–D10, the D2 directive, and the D1a, D2a, and D8a clarifications are not implementation blockers; #13 and #14 SHALL implement them as stated in the register. No open question remains (R-DEC-04), so no open-question blocker remains on any test or behavior. A question added to the open-question register in the future SHALL block only the behavior that depends on it, and no answer to an open question SHALL be assumed. D9 no longer blocks #11 or #24 (Linux x86_64 mandatory; macOS targets only after native CI passes; Windows excluded from Phase 1). This requirement does not remove the other issue dependencies, which are separate from open-question blockers: #13 also depends on #9 and #12, and #14 also depends on #10 and #13. Nor does it change the tracker state on #8 and #14 (blocked; R-DEC-05), or remove the need for the formal #8 tracker recording of D2–D10, D1a, D2a, and D8a and for full contract sign-off.

Status: PROCESS CONSTRAINT.

Verification:
- T-DEC-02a · planned #8 · review check: no PR for #13/#14 merges a behavior labelled OPEN or blocked on an `OQ-*` question without a recorded owner decision (reviewer checklist item in the tasks)

#### Scenario: Approved JSON control-character clarification
- **WHEN** a #13 task implements the escaping of control characters other than `\\ \" \t \r \n`
- **THEN** it encodes them as `\u00xx` as stated in D8a and does not wait for any further decision

#### Scenario: Approved interactive risky-close clarification
- **WHEN** a #14 task implements the `Abandon this worktree anyway?` prompt without `-y` or `-f`
- **THEN** it retains the prompt with default no as stated in D1a and does not wait for any further decision

#### Scenario: Approved clarification
- **WHEN** a #14 task implements what `new -y --tmux` does
- **THEN** it creates a detached session as stated in D2a and does not wait for any further decision

#### Scenario: Approved decision
- **WHEN** a #13 task implements the exit code for usage errors
- **THEN** it uses exit 1 as approved in D3 and does not wait for any further decision

### Requirement: R-DEC-03 Divergence register
Every intentional difference between the Rust CLI and the shell oracle SHALL be listed with the shell behavior, the Rust behavior, the approving decision, and the covering tests. The harness SHALL treat listed divergences as expected and any other difference as a failure.

| ID | Shell oracle behavior | Rust behavior | Authority | Tests |
|---|---|---|---|---|
| DIV-D1 | `close -y` approves "Abandon this worktree anyway?" and force-removes dirty/unpushed work | `close -y` fails non-zero with no mutation; `-f` required | D1 OWNER APPROVED | T-SAF-01a, T-SAF-01b–01g |
| DIV-D2 | `new`/`create -y` without a flag creates and attaches a tmux session | No session is created implicitly: `-y` alone creates none. Explicit `--tmux` (also with `-y`) creates a detached session, `--no-tmux` creates none, and with neither flag the interactive prompt is retained with default no, where answering `y` creates the session and then attaches or switches to it as in the shell (D2a) | D2 OWNER DIRECTIVE; D2a OWNER CLARIFICATION | T-DEL-07a, T-DEL-07b, T-DEL-07c, T-DEL-07d |
| DIV-D8a | `status --json` escapes only `\\ \" \t \r`; other representable control characters are emitted raw (invalid JSON); an embedded newline is not reliably representable or preserved (the line-oriented awk pipeline drops or splits it, so `\n` is never emitted); NUL has no shell string or path counterpart | Newline is encoded `\n` and every other control character U+0000–U+001F is encoded as `\u00xx` (lowercase hex); the output is valid JSON and parses back to the original value | D8a OWNER CLARIFICATION | T-JSN-04b, T-JSN-04c |

Status: BASELINE rule; D3–D10 were approved as recommended and add no divergence from the shell oracle. A row is added only if the owner approves a non-baseline option (D1, D2/D2a, and the D8a clarification of JSON control-character escaping each add one).

Verification:
- T-DEC-03a · planned #9 · harness config lists exactly the divergence IDs above and fails on unlisted differences

#### Scenario: Unlisted difference
- **WHEN** a differential run finds a stdout difference not covered by a divergence row
- **THEN** the run fails

### Requirement: R-DEC-04 Open decision questions
Any question listed as open here SHALL remain open until the owner makes a decision; formally recording that decision on #8 is a separate step (R-DEC-05). No answer SHALL be assumed in code, tests, or docs. No question is open now: the open-question table is empty.

| ID | Question | Evidence needed |
|---|---|---|
| — | No open questions remain | — |

The following questions are RESOLVED and are kept only for traceability:

| ID | Question | Resolution |
|---|---|---|
| OQ-SAF-1 | Whether the interactive (no `-y`) confirmation for risky close is retained unchanged under D1 | RESOLVED by D1a: the owner approved the recommendation in the working conversation (not recorded on #8). Retain the interactive risky-close prompt unchanged: without `-y` or `-f`, a risky close prompts `Abandon this worktree anyway?` (default no); `y`/`yes` allows the operation, and `n`/`no`, an empty answer, or end of input aborts with `Close aborted.` and exit 1 without mutation. D1 stays about `-y`: `-y` alone still fails safely on risky work without mutation, and `-f` is explicit force. See R-SAF-02 (T-SAF-02d). |
| OQ-SES-1 | Residual scope of D2 beyond its exact directive (`-y` does not implicitly create a session): what an explicit session request (`--tmux`) does in the Rust CLI, and whether the interactive no-`-y` prompt `Create … session for this worktree?` is retained | RESOLVED by D2a: the owner approved the recommendation in the working conversation (not recorded on #8). Keep the current tmux flags and prompt: `--tmux` explicitly creates a detached session, `--no-tmux` creates none, and with neither flag the prompt is retained with default no and answering `y` creates the session and then attaches to it (switches the client when already inside tmux), preserving the shell behavior; `-y` alone never creates a session and `-y --tmux` creates a detached session without attaching. See R-DEL-07 (T-DEL-07c, T-DEL-07d). |
| OQ-JSON-1 | JSON escaping of control characters other than `\\ \" \t \r \n` | RESOLVED by D8a: the owner approved the recommendation in the working conversation (not recorded on #8). Preserve the short escapes `\\`, `\"`, `\t`, `\r`, `\n`; encode every other JSON control character, U+0000 through U+001F, as `\u00xx` (lowercase hex digits). The output is valid JSON and parsing it preserves the value. D8 itself is unchanged. See R-JSN-04 (T-JSN-04b; the shell characterization is T-JSN-04c). |

Status: NO OPEN QUESTIONS: OQ-JSON-1 is RESOLVED by D8a, OQ-SAF-1 is RESOLVED by D1a, and OQ-SES-1 is RESOLVED by D2a (owner conversation approvals, not recorded on #8).

Verification:
- T-DEC-04a · planned #8 · review check: every `OQ-*` ID referenced by a requirement appears in this register (all in the resolved table) and the open-question table is empty

#### Scenario: No open question blocks a test
- **WHEN** a requirement depends on how control characters other than `\\ \" \t \r \n` are escaped in JSON
- **THEN** it follows D8a (`\u00xx`) and #13 asserts it as T-JSN-04b with no further decision

### Requirement: R-DEC-05 Sign-off
The contract SHALL be considered complete only when the owner has signed off on D1–D10 and the full requirement set on issue #8, including the D2 directive. Sign-off SHALL be recorded as an owner action, not inferred from review approval, from this document, or from recommendations. D1 is already recorded on issue #8. The owner's approval of D3–D10 "as recommended" was given in the working conversation and D2 is a directive; this SHALL be distinguished from formal recording of D2–D10 on the issue #8 tracker, which has not been made. This change SHALL NOT edit or comment on issue #8. The owner's approvals of the OQ-SES-1 recommendation (D2a), the OQ-SAF-1 recommendation (D1a), and the OQ-JSON-1 recommendation (D8a) were also given in the working conversation and are likewise not recorded on #8. No open question remains, but the formal #8 tracker recording of D2–D10, D1a, D2a, and D8a and the full contract sign-off remain open.

Status: OPEN (D1 recorded on #8; D3–D10 approved in conversation, D2 a directive, and D1a, D2a, and D8a clarifications approved in conversation, with formal #8 tracker recording of D2–D10, D1a, D2a, and D8a not made; no open questions remain; full contract sign-off outstanding).

Verification:
- T-DEC-05a · planned #8 · owner sign-off comment on issue #8 (recorded by the owner)
- NG-08 · non-goal · tracker edits by implementation agents

#### Scenario: Review approval is not sign-off
- **WHEN** a reviewer approves the PR containing this contract
- **THEN** the formal #8 tracker recording and the full-contract sign-off remain the owner's actions

#### Scenario: Conversation approval is not tracker recording
- **WHEN** the owner has approved D3–D10 in conversation and nothing is yet posted on #8
- **THEN** the register shows D3–D10 as OWNER APPROVED and the tracker recording stays an open owner action

### Requirement: R-DEC-06 Post-cutover follow-up register
The following features are owner-directed follow-ups to be considered only after the Phase 6 cutover (#26). They are not Phase 1 requirements, no Phase 1 behavior, test, or implementation SHALL assert them, and they are not resolved or designed by this contract. A follow-up SHALL be turned into a requirement only by a later owner-approved change.

| ID | Follow-up | Owner direction |
|---|---|---|
| FU-REX | Rex support (a possible additional session integration) | A future feature after cutover. Rex was only a work-session tooling choice, not a `wto` requirement; Phase 1 retains `tmux`. Non-goal NG-10. |
| FU-WIN | Windows support | A post-cutover feature; excluded from Phase 1. Non-goal NG-11. The exclusion from Phase 1 is consistent with approved D9 (Linux x86_64 mandatory; macOS only after native CI passes); Windows support itself stays a follow-up that is not designed here. |

Status: BASELINE (owner direction recorded; nothing here is a decision about the follow-up features themselves).

Verification:
- T-DEC-06a · planned #8 · review check: no Phase 1 requirement, test, or implementation asserts Rex or Windows behavior; both appear only in this register, R-DEL-06, D9, and the non-goals register
- NG-10 · non-goal · Rex support (post-cutover follow-up; not Phase 1)
- NG-11 · non-goal · Windows support (post-cutover follow-up; excluded from Phase 1)

#### Scenario: Windows or Rex work proposed for Phase 1
- **WHEN** a Phase 1 task proposes Windows builds or a Rex session backend
- **THEN** it is rejected as NG-11 or NG-10 and left to the post-cutover follow-up
