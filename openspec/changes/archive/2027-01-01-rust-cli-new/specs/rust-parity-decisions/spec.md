# Spec Delta

## MODIFIED Requirements

### Requirement: R-DEC-01 Decisions register
The contract SHALL carry the following register, using exactly these statuses. A status SHALL change only by an owner decision, never by implementation or by inference. D1 was approved by the owner on issue #8; it is about `-y` safety only. D2 is an owner directive. The owner approved D3–D10 "as recommended" in the working conversation. The owner also approved clarifications D1a, D2a, D8a, and D11 in the working conversation.

| ID | Decision | Approved behavior | Status | Governs |
|---|---|---|---|---|
| D1 | `close -y` on dirty/unpushed work | `-y` accepts the summary only and does not authorize abandoning risky work: `-y` alone fails non-zero with no mutation, and `-f` is the explicit force. D1 does not change the interactive confirmation without `-y` or `-f`, which is retained by the separate clarification D1a. Documented intentional divergence. | **OWNER APPROVED** | R-SAF-01, R-SAF-02 |
| D1a | Clarification of D1: the interactive risky-close confirmation | Retain the interactive confirmation unchanged. Without `-y` or `-f`, a risky close (dirty, unpushed, or no upstream) prompts `Abandon this worktree anyway?` with default no; `y`/`yes` allows the operation to proceed; `n`/`no`, an empty answer, or end of input aborts with `Close aborted.` and exit 1 without mutation. `-y` alone still fails safely on risky work without mutation (D1), and `-f` is explicit force. Resolves OQ-SAF-1. | **OWNER CLARIFICATION** | R-SAF-01, R-SAF-02 |
| D2 | `new`/`create -y` without a session flag | Owner directive, exactly: `-y` does not implicitly create a session. D2 is only this exact directive; the explicit-request and prompt semantics are the separate clarification D2a. | **OWNER DIRECTIVE** | R-DEL-07 |
| D2a | Clarification of D2: explicit session flags and the interactive session prompt | Keep the current tmux flags and prompt. `--tmux` explicitly creates a detached tmux session; `--no-tmux` suppresses session creation; when neither flag is given, retain the interactive prompt `Create … session for this worktree?` with default no; answering `y` creates the session and then attaches to it (or switches the tmux client when already inside tmux), preserving the shell behavior. `-y` alone never creates a session; explicit `--tmux` (also with `-y`) creates a detached session without attaching because the explicit flag authorizes it. Resolves OQ-SES-1. | **OWNER CLARIFICATION** | R-DEL-07, R-GRM-04, R-GRM-05, R-TTY-04 |
| D3 | Usage-error exit code | Keep 1 (configure clap; do not use its default 2). | **OWNER APPROVED** (as recommended) | R-GRM-08, R-STR-02 |
| D4 | `WTO_COLOR=auto` TTY awareness | Keep shell behavior in Phase 1 (not TTY-aware). Dissent (compatibility prefers TTY-aware) was not adopted. | **OWNER APPROVED** (as recommended) | R-TTY-03 |
| D5 | Flag positions, `worktree clone`, per-subcommand `--help` | Strict superset: every valid shell invocation still works. | **OWNER APPROVED** (as recommended) | R-GRM-01, R-GRM-02, R-GRM-07 |
| D6 | Partial failure (rejected push, interrupted clone/close) | Preserve current behavior with no silent atomicity; report completed steps and how to recover. | **OWNER APPROVED** (as recommended) | R-SAF-06 |
| D7 | `close` tmux-kill ordering | Preserve, and revalidate session identity before killing. Dissent (integrations prefers killing after removal) was not adopted. | **OWNER APPROVED** (as recommended) | R-SAF-04 |
| D8 | Text fidelity | Hard contract: JSON, exit codes, stream split, layout, Bats-pinned strings. | **OWNER APPROVED** (as recommended) | R-GRM-09, R-STR-01, R-JSN-01, R-JSN-02, R-JSN-06 |
| D8a | Clarification of D8: JSON control-character escaping | Use the canonical short JSON escapes `\\`, `\"`, `\t`, `\r`, `\n`. Encode every other JSON control character, U+0000 through U+001F, as the escape `\u00xx` with lowercase hex digits. The output is valid JSON and parsing it yields the original value. Resolves OQ-JSON-1. | **OWNER CLARIFICATION** | R-JSN-04 |
| D9 | Platforms | Linux x86_64 mandatory; macOS only once native CI passes; Windows excluded from Phase 1 and a follow-up after cutover (FU-WIN, R-DEC-06, NG-11). | **OWNER APPROVED** (as recommended) | R-DEC-06 (Windows follow-up); #11, #24 |
| D10 | fetch-before-picker, `gh` gating/host fallback, `--limit 100` | Preserve all three in Phase 1. | **OWNER APPROVED** (as recommended) | R-JSN-05, R-LAY-04, R-DEL-03, R-DEL-04 |
| D11 | Clarification of optional tmux dependency timing for `new`/`create` | Optional `tmux` for requested session actions is checked at point of use. If missing after successful git mutation, fail with the standard missing dependency message and keep created git artifacts (D6 no rollback). This matches shell behavior and adds no divergence. Resolves OQ-DEP-1. | **OWNER CLARIFICATION** (approved by the owner in the working conversation) | R-STR-04, R-SAF-06 |

Status: OWNER APPROVED for D1 and D3–D10; D2 is an OWNER DIRECTIVE; D1a, D2a, D8a, and D11 are OWNER CLARIFICATIONS. No open questions remain (R-DEC-04): OQ-JSON-1 is RESOLVED by D8a, OQ-SAF-1 by D1a, OQ-SES-1 by D2a, and OQ-DEP-1 by D11.

Verification:
- T-DEC-01a · planned #8 · review check: the register table lists D1–D11 and the D1a, D2a, D8a, and D11 clarifications; D1 and D3–D10 carry `OWNER APPROVED`, D2 carries `OWNER DIRECTIVE`, and D1a/D2a/D8a/D11 carry `OWNER CLARIFICATION`
- T-DEC-01b · planned #8 · review check: every `OWNER APPROVED (Dn` label in the specs names a decision whose register status is `OWNER APPROVED`, and no requirement status is labelled provisional

#### Scenario: Approved decision carries its approved behavior
- **WHEN** the owner has approved D3 as recommended
- **THEN** the register shows D3 as OWNER APPROVED with the approved behavior, and requirements that rely on it say `OWNER APPROVED (D3, …)`

### Requirement: R-DEC-02 Open questions block only the behavior that depends on them
Owner-approved decisions D1 and D3–D10, the D2 directive, and clarifications D1a, D2a, D8a, and D11 are not implementation blockers; #13 and #14 SHALL implement them as stated in the register. No open question remains (R-DEC-04), so no open-question blocker remains on any test or behavior. A question added to the open-question register in the future SHALL block only the behavior that depends on it, and no answer to an open question SHALL be assumed.

Status: PROCESS CONSTRAINT.

Verification:
- T-DEC-02a · planned #8 · review check: no PR for #13/#14 merges a behavior labelled OPEN or blocked on an `OQ-*` question without a recorded owner decision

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

### Requirement: R-DEC-04 Open decision questions
Any question listed as open here SHALL remain open until the owner makes a decision. No answer SHALL be assumed in code, tests, or docs. No question is open now: the open-question table is empty.

| ID | Question | Evidence needed |
|---|---|---|
| — | No open questions remain | — |

The following questions are RESOLVED and are kept only for traceability:

| ID | Question | Resolution |
|---|---|---|
| OQ-SAF-1 | Whether the interactive (no `-y`) confirmation for risky close is retained unchanged under D1 | RESOLVED by D1a. |
| OQ-SES-1 | Residual scope of D2 beyond its exact directive (`-y` does not implicitly create a session) | RESOLVED by D2a. |
| OQ-JSON-1 | JSON escaping of control characters other than `\\ \" \t \r \n` | RESOLVED by D8a. |
| OQ-DEP-1 | Whether optional tmux for `new`/`create` must be preflighted before mutation or checked at the requested session step | RESOLVED by D11: check at point of use; when the session step is reached after successful git mutation, fail with standard missing dependency message and keep created git artifacts (D6 no rollback). |

Status: NO OPEN QUESTIONS: OQ-JSON-1 is RESOLVED by D8a, OQ-SAF-1 by D1a, OQ-SES-1 by D2a, and OQ-DEP-1 by D11.

Verification:
- T-DEC-04a · planned #8 · review check: every `OQ-*` ID referenced by a requirement appears in this register (all in the resolved table) and the open-question table is empty

#### Scenario: No open question blocks a test
- **WHEN** a requirement depends on how control characters other than `\\ \" \t \r \n` are escaped in JSON
- **THEN** it follows D8a (`\u00xx`) and #13 asserts it as T-JSN-04b with no further decision