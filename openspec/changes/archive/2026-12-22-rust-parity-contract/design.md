# Design

## Context

See `proposal.md` for motivation. The contract is derived from the shell oracle `wto` (`VERSION=0.1.14`, `wto:6`; commands dispatched in `main()` at `wto:1830`), its 24 Bats tests in `test/wto.bats`, and `PLAN.md` §3, §6, §10, §11. This change produces specs only, plus a `PLAN.md` synchronization (D2 directive, follow-up register, tmux wording for future Rust phases); no `wto`, test, or workflow edits.

Constraints:
- D1 and D3–D10 are owner-approved (D3–D10 "as recommended", approved in the working conversation, not yet recorded on the #8 tracker); D2 is an owner directive (exact wording only); D2a is an owner-approved clarification of D2 for explicit session requests (conversation approval, not recorded on #8; resolves OQ-SES-1); D1a is an owner-approved clarification, separate from D1, that retains the interactive risky-close prompt (conversation approval, not recorded on #8; resolves OQ-SAF-1; D1 stays about `-y` safety); D8a is an owner-approved clarification, separate from D8, that preserves the short JSON escapes and encodes every other control character U+0000–U+001F as `\u00xx` with lowercase hex (conversation approval, not recorded on #8; resolves OQ-JSON-1; D8 stays about text fidelity). No open question remains; none may be answered by inference if one is added later.
- Phase 1 retains `tmux`, as the shell oracle does. The only session divergence is D2 (with the D2a clarification), and it must be explicit.
- Rex and Windows are owner-directed post-cutover follow-ups, not Phase 1 scope.
- Each requirement needs a stable test ID or an explicit non-goal.

## Goals / Non-Goals

Goals:
- One contract that #9 (harness), #10 (characterization), #13 and #14 (Rust parity) can cite by ID.
- A decisions register and divergence register that keep approved, directive, and open items visibly separate.
- A mechanically checkable requirement→test/non-goal mapping.

Non-Goals:
- No test code, harness, or Rust code (NG-01). Test IDs marked `planned` are reservations, not tests.
- No resolution of any question on the owner's behalf (OQ-SAF-1, OQ-SES-1, and OQ-JSON-1 were resolved by the owner's D1a, D2a, and D8a clarifications), and no design of the Rex or Windows follow-ups.
- No byte-for-byte contract for help prose or table widths beyond Bats-pinned strings (D8: only Bats-pinned strings are hard).

## Decisions

### Eight capabilities, one per contract area
Specs are split into grammar, terminal-io (TTY/pipe, streams, exit codes), status-output (JSON/table), layout-naming, safety, delegation, decisions, and traceability, matching the issue's scope list. Alternative: one large `rust-parity` spec. Rejected: it would be a catch-all, hard to review, and not matched to how #13 (read-only) and #14 (mutating) split the work.

### Requirement IDs and test IDs live in the requirement text
Each requirement is `R-<AREA>-<NN>` (area codes GRM, TTY, STR, JSN, LAY, SAF, DEL, DEC, TRC) followed by a `Status:` line and a `Verification:` list. Entries are `T-<AREA>-<NN><letter> · <existing | planned #N | blocked #N <decision>> · <description>` or `NG-<NN> · non-goal · …`. Existing Bats tests are referenced by their exact name so the mapping is greppable. Alternative: a separate mapping file. Rejected: it would drift; archive only promotes specs, so the mapping must live in them.

### Status vocabulary carries decision state
`BASELINE`, `OWNER APPROVED (Dn, …)` (D1 and D3–D10), `OWNER DIRECTIVE` (D2), `OWNER CLARIFICATION` (D1a, D2a, D8a), `OPEN (OQ-…)` (none currently). Requirements that depend on an approved decision carry its label and approved behavior in the status line; behavior that depends on an open question stays `OPEN`/`blocked … OQ-…` and no answer is assumed. An earlier revision labelled D3–D10 dependents `PROVISIONAL (Dn pending)`; that label was retired when the owner approved D3–D10 as recommended (the script now rejects it).

### tmux is retained in Phase 1; Rex and Windows are post-cutover follow-ups
The contract keeps the shell's `tmux` facets as the Phase 1 baseline (command and `--tmux`/`--no-tmux` flags, `tmuxSession` JSON key, session naming, association by session path, close-time kill under D7, optional `tmux` dependency line). The only session change is D2: `new/create -y` does not implicitly create a session. D2a (the owner-approved clarification that resolves OQ-SES-1) keeps the current flags and prompt: explicit `--tmux` creates a detached session, `--no-tmux` creates none, and with no flag and no `-y` the prompt (default no) is retained and answering `y` creates the session and then attaches or switches to it, preserving the shell behavior. Rex support (a future feature after cutover; Rex was only a work-session tooling choice, not a `wto` requirement) and Windows support (a post-cutover feature, excluded from Phase 1) are recorded in the follow-up register (R-DEC-06, `PLAN.md` §6.1) and as non-goals NG-10 and NG-11; the script rejects Phase 1 test entries that mention either. Windows exclusion from Phase 1 is part of approved D9 (Linux x86_64 mandatory; macOS only after native CI passes). Alternative: specify a Rex mapping now. Rejected: it is out of scope for the parity contract and was never an owner requirement for `wto`.

### Divergences are registered, not hidden in test skips
`DIV-D1` and `DIV-D2` each cite shell behavior, Rust behavior, authority, and tests. The harness (#9) fails on any unlisted difference. Shell-oracle characterization tests for the divergent behavior (T-SAF-01a, T-DEL-07a) stay in #10 so the baseline remains documented.

### Traceability matrix is generated and checked
The matrix in `rust-parity-traceability` is generated from the requirement blocks by the tracked script `openspec/changes/archive/2026-12-22-rust-parity-contract/scripts/trace-matrix.py` (run from the repo root: `python3 openspec/changes/archive/2026-12-22-rust-parity-contract/scripts/trace-matrix.py [--write]`; it reads `test/wto.bats` and the active change specs when `openspec/changes/rust-parity-contract/specs` exists, otherwise the canonical `openspec/specs/rust-parity-*/spec.md`). The script lives in the archived change directory; the matrix lives in `openspec/specs/rust-parity-traceability/spec.md`, which `--write` updates after archive; #9 may adopt the script. The script also checks: every requirement has Status, a scenario, SHALL, and ≥1 `T-`/`NG-` entry; ID patterns and areas; every cited `NG-`/`OQ-` exists in its register; D1 and D3–D10 are exactly the `OWNER APPROVED` decisions; D2 is an `OWNER DIRECTIVE`; no `PROVISIONAL`/`PENDING` wording remains; every `OWNER APPROVED (Dn` label points at an approved decision; `blocked` test entries name only open questions; D2a is an `OWNER CLARIFICATION` that mentions attach and switch; D1a is an `OWNER CLARIFICATION` (never `OWNER APPROVED`) that states the `Abandon this worktree anyway?` prompt semantics and that T-SAF-02d is `planned #14`; D8a is an `OWNER CLARIFICATION` (never `OWNER APPROVED`) that states the canonical short escapes, the `\u00xx` lowercase encoding of U+0000–U+001F, and valid-JSON round-trip, with R-JSN-04 and T-JSN-04b (`planned #13`) matching, T-JSN-04c (`planned #10`, shell characterization of raw non-newline controls, newline loss/splitting, and NUL impossibility) present, and DIV-D8a registered with the precise shell description; the R-DEC-04 open-question table is empty (no OQ remains open) and OQ-JSON-1 (D8a), OQ-SAF-1 (D1a), and OQ-SES-1 (D2a) are exactly the RESOLVED list; R-DEC-02 names no `OQ-*` blocker and states that no open question remains; no test is `blocked`; NG-10 and NG-11 exist and are cited; no `T-` entry mentions Rex or Windows. Alternative: manual review only. Rejected: 56 requirements make drift likely.

## Risks / Trade-offs

- [Long requirement bodies trigger `openspec validate` length warnings] → Accepted: bodies hold ID/status/verification metadata; validation passes without `--strict`. Splitting would multiply IDs without improving traceability.
- [Behavior that waits on an open question could be mistaken for decided behavior] → No open question remains. If one is added, its status is `OPEN`/`blocked … OQ-…`; R-DEC-02 blocks #13/#14 acceptance of that behavior until the owner decides (formal recording on #8 is separate, R-DEC-05).
- [Existing Bats test names may be edited by #9 parameterization] → Test IDs are stable; #9 updates the `existing` descriptions in the same PR if names change.
- [Candidate shell quirks surfaced while reading (`-f` implying `-y` only in certain positions; raw non-newline control characters in JSON; newline lost or split by the line-oriented awk pipeline; NUL impossible in shell strings)] → Flag positions are covered by approved D5 (R-GRM-02); JSON control-character escaping is resolved by D8a (`\u00xx`, DIV-D8a) and is not decided here.
- [Planned test IDs may be implemented differently] → IDs are reservations; #9/#10 adjust descriptions but not IDs.

## Migration Plan

1. Review and accept this change (specs-only).
2. Apply step (done): update `PLAN.md` (D2 directive, post-cutover follow-up register, tmux wording for future Rust phases, tool boundaries, and risks).
3. Archive: specs become `openspec/specs/rust-parity-*/spec.md`.
4. Register statuses already reflect the owner's approvals (D1; D2 directive; D1a, D2a, and D8a clarifications and D3–D10 approved in the working conversation). Remaining owner actions: formally recording D2–D10, D1a, D2a, and D8a on #8 (D1 is already recorded) and full contract sign-off; no open question remains. A follow-up change edits statuses only if an answer changes them.
Rollback: delete the change directory before archive; after archive, revert the archive commit. No runtime impact.

## Open Questions

None. The open-question table in `rust-parity-decisions` is empty; OQ-JSON-1 (D8a), OQ-SAF-1 (D1a), and OQ-SES-1 (D2a) are kept in the resolved table for traceability.
