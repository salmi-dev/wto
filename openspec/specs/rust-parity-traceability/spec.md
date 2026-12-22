# rust-parity-traceability Specification

## Purpose

TBD - created by archiving change rust-parity-contract. Update Purpose after archive.

## Requirements

### Requirement: R-TRC-01 Every requirement maps to a test or a non-goal
Every requirement in the `rust-parity-*` specs SHALL list at least one stable test ID or one non-goal ID under `Verification:`, and SHALL appear in the traceability matrix below. A requirement without either SHALL be rejected at review.

Status: BASELINE.

Verification:
- T-TRC-01a · planned #8 · script check in the tasks: each `### Requirement: R-…` block has a `Verification:` list with ≥1 entry of form `T-…` or `NG-…`
- T-TRC-01b · planned #8 · script check: each matrix row equals the spec's requirement ID, status, and verification list

#### Scenario: Missing mapping
- **WHEN** a requirement has no `T-` or `NG-` entry
- **THEN** the consistency check fails

### Requirement: R-TRC-02 Test ID and status vocabulary
Test IDs SHALL be `T-<AREA>-<NN><letter>` where `<AREA>` is the requirement's area (GRM, TTY, STR, JSN, LAY, SAF, DEL, DEC, TRC) and `<NN>` its number. IDs SHALL be stable: never renumbered or reused; a retired test keeps its ID marked `retired`. Entry status SHALL be one of: `existing` (a current Bats test, referenced by its exact name), `planned #<issue>` (to be written by that Phase 1 issue; #8 means a review check, #9 the harness, #10 shell-oracle characterization, #13 read-only parity, #14 mutating parity), `blocked #<issue> <decision>` (cannot be written until the named decision or open question is resolved), or `non-goal` (`NG-<NN>`).

Status: BASELINE.

Verification:
- T-TRC-02a · planned #8 · script check: IDs are unique, follow the pattern, and use only the listed status words

#### Scenario: Reused ID
- **WHEN** two verification entries share a test ID with different descriptions
- **THEN** the consistency check fails

### Requirement: R-TRC-03 Non-goals register
The following non-goals SHALL be honored by this contract and its implementation issues. An undecided question SHALL NOT be recorded here.

| ID | Non-goal |
|---|---|
| NG-01 | Implementing the Rust CLI or the parity harness in this change (issues #9–#16) |
| NG-02 | Changing the shell `wto`, `test/wto.bats`, or CI/release workflows in this change |
| NG-03 | Replacing `git`/`gh` with Rust libraries or evaluating backends (Phase 3, #18/#19) |
| NG-04 | Performance budgets and optimization (Phase 5; baseline in #15) |
| NG-05 | Release, distribution, install, and cutover (Phase 6, #23–#26) |
| NG-06 | TUI/raw-mode behavior and replacing `fzf` with ratatui (Phase 4, #20/#21) |
| NG-07 | `tmux` features beyond the session facets in the contract: naming, association, create, attach, kill (windows, panes, layouts, scripting) |
| NG-08 | Editing, commenting on, or closing issue #8 or any tracker item without owner approval |
| NG-09 | Shell completions, man pages, and Homebrew/crates.io packaging |
| NG-10 | Rex support: a post-cutover follow-up feature, not a Phase 1 requirement (FU-REX, R-DEC-06) |
| NG-11 | Windows support: a post-cutover follow-up feature, excluded from Phase 1 (FU-WIN, R-DEC-06) |

Status: BASELINE.

Verification:
- T-TRC-03a · planned #8 · script check: each `NG-` ID cited by a requirement appears in this table
- NG-01 · non-goal · this requirement documents non-goals only

#### Scenario: Out-of-scope request
- **WHEN** a task proposes `tmux` pane management in `wto`
- **THEN** it is rejected as NG-07 unless the owner amends the contract

### Requirement: R-TRC-04 Traceability matrix is authoritative and current
This capability SHALL contain a matrix with one row per requirement (ID, title, status, decision/open-question references, verification entries). Changing a requirement, its status, or its tests SHALL update the matrix in the same change. If the matrix and a requirement disagree, the requirement wins and the matrix is a defect.

Matrix (generated from the requirement blocks; see tasks 5.1):

<!-- matrix:start -->
| Requirement | Title | Status | Decisions / open items | Verification |
|---|---|---|---|---|
| R-GRM-01 | Command set and worktree namespace | BASELINE; additions (`worktree clone`) are OWNER APPROVED (D5, approved as recommended: strict superset of the shell grammar). | D5 | T-GRM-01a (existing); T-GRM-01b (planned #13); T-GRM-01c (planned #14); T-GRM-01d (planned #13) |
| R-GRM-02 | Automation flag positions | OWNER APPROVED (D5, approved as recommended: strict superset — every valid shell invocation still works). | D5 | T-GRM-02a (planned #13); T-GRM-02b (planned #14); T-GRM-02c (planned #14); T-GRM-02d (planned #14) |
| R-GRM-03 | Status grammar | BASELINE. | — | T-GRM-03a (existing); T-GRM-03b (existing); T-GRM-03c (planned #13); T-GRM-03d (planned #13) |
| R-GRM-04 | New grammar | BASELINE for grammar. Session semantics are D2 (`-y` alone creates no session) and D2a (OWNER CLARIFICATION: explicit `--tmux`/`--no-tmux` and the retained prompt), verified through R-DEL-07 as T-DEL-07b, T-DEL-07c, and T-DEL-07d (planned #14). | D2, D2a | T-GRM-04a (existing); T-GRM-04b (existing); T-GRM-04c (existing); T-GRM-04d (existing); T-GRM-04e (existing); T-GRM-04f (existing); T-GRM-04g (planned #14) |
| R-GRM-05 | Create grammar | BASELINE for grammar. Session semantics are D2 (`-y` alone creates no session) and D2a (OWNER CLARIFICATION: explicit `--tmux`/`--no-tmux` and the retained prompt), verified through R-DEL-07 as T-DEL-07b, T-DEL-07c, and T-DEL-07d (planned #14). | D2, D2a | T-GRM-05a (existing); T-GRM-05b (planned #10); T-GRM-05c (planned #10); T-GRM-05d (planned #10) |
| R-GRM-06 | Worktree selector grammar | BASELINE. | — | T-GRM-06a (planned #10); T-GRM-06b (planned #10) |
| R-GRM-07 | init, clone, version, and agent grammar | BASELINE; `worktree clone` is OWNER APPROVED (D5, approved as recommended). | D5 | T-GRM-07a (existing); T-GRM-07b (existing); T-GRM-07c (existing); T-GRM-07d (planned #10); T-GRM-07e (planned #13) |
| R-GRM-08 | Unknown command errors | OWNER APPROVED (D3, approved as recommended: keep exit 1; configure the argument parser so it does not use clap's default exit 2). | D3 | T-GRM-08a (existing); T-GRM-08b (existing) |
| R-GRM-09 | Help and agent text | OWNER APPROVED (D8, approved as recommended: the Bats-pinned strings are a hard contract and the rest of the prose is free to change). | D8 | T-GRM-09a (existing); T-GRM-09b (existing); T-GRM-09c (planned #13) |
| R-DEC-01 | Decisions register | OWNER APPROVED for D1 and D3–D10 (D3–D10 approved as recommended); D2 is an OWNER DIRECTIVE (exact wording only); D2a is an OWNER CLARIFICATION of D2, D1a is an OWNER CLARIFICATION of D1, and D8a is an OWNER CLARIFICATION of D8, all approved in the working conversation (not recorded on #8). No open questions remain (R-DEC-04): OQ-JSON-1 is RESOLVED by D8a, OQ-SAF-1 is RESOLVED by D1a, and OQ-SES-1 is RESOLVED by D2a. | D1, D10, D1a, D2, D2a, D3, D4, D5, D6, D7, D8, D8a, D9, OQ-JSON-1, OQ-SAF-1, OQ-SES-1 | T-DEC-01a (planned #8); T-DEC-01b (planned #8) |
| R-DEC-02 | Open questions block only the behavior that depends on them | PROCESS CONSTRAINT. | D1, D10, D1a, D2, D2a, D3, D8a, D9 | T-DEC-02a (planned #8) |
| R-DEC-03 | Divergence register | BASELINE rule; D3–D10 were approved as recommended and add no divergence from the shell oracle. A row is added only if the owner approves a non-baseline option (D1, D2/D2a, and the D8a clarification of JSON control-character escaping each add one). | D1, D10, D2, D2a, D3, D8a, DIV-D1, DIV-D2, DIV-D8a | T-DEC-03a (planned #9) |
| R-DEC-04 | Open decision questions | NO OPEN QUESTIONS: OQ-JSON-1 is RESOLVED by D8a, OQ-SAF-1 is RESOLVED by D1a, and OQ-SES-1 is RESOLVED by D2a (owner conversation approvals, not recorded on #8). | D1, D1a, D2, D2a, D8, D8a, OQ-JSON-1, OQ-SAF-1, OQ-SES-1 | T-DEC-04a (planned #8) |
| R-DEC-05 | Sign-off | OPEN (D1 recorded on #8; D3–D10 approved in conversation, D2 a directive, and D1a, D2a, and D8a clarifications approved in conversation, with formal #8 tracker recording of D2–D10, D1a, D2a, and D8a not made; no open questions remain; full contract sign-off outstanding). | D1, D10, D1a, D2, D2a, D3, D8a, OQ-JSON-1, OQ-SAF-1, OQ-SES-1 | T-DEC-05a (planned #8); NG-08 |
| R-DEC-06 | Post-cutover follow-up register | BASELINE (owner direction recorded; nothing here is a decision about the follow-up features themselves). | D9 | T-DEC-06a (planned #8); NG-10; NG-11 |
| R-DEL-01 | External tools and argument safety | BASELINE behavior (shell uses quoted arguments); the argv-only runner is a design constraint recorded in PLAN §4 Phase 1. | — | T-DEL-01a (planned #10); T-DEL-01b (planned #14); NG-03 |
| R-DEL-02 | git delegation and pass-through | BASELINE. | — | T-DEL-02a (existing); T-DEL-02b (existing); T-DEL-02c (planned #14); T-DEL-02d (existing) |
| R-DEL-03 | gh delegation | OWNER APPROVED (D10, approved as recommended: preserve the `gh` gating, host fallback, and `--limit 100`). | D10 | T-DEL-03a (planned #13); T-DEL-03b (planned #10); T-DEL-03c (planned #10); T-DEL-03d (planned #10) |
| R-DEL-04 | Fetch before the create picker | OWNER APPROVED (D10, approved as recommended: preserve fetch-before-picker). | D10 | T-DEL-04a (planned #10); T-DEL-04b (planned #10) |
| R-DEL-05 | fzf pickers | BASELINE. | — | T-DEL-05a (planned #10); T-DEL-05b (planned #10); T-DEL-05c (planned #10); NG-06 |
| R-DEL-06 | Phase 1 retains tmux as the session tool | BASELINE (tmux retained in Phase 1). D2 (R-DEL-07) and D7 (R-SAF-04) qualify specific behavior. | D2, D7, DIV-D2 | T-DEL-06b (planned #9); T-DEL-06c (planned #10); NG-10 |
| R-DEL-07 | new/create session creation: -y does not create one implicitly (D2); explicit requests (D2a) | OWNER DIRECTIVE (D2: `-y` does not implicitly create a session) with OWNER CLARIFICATION (D2a: explicit `--tmux`/`--no-tmux` and the retained interactive prompt; approved in conversation, not recorded on #8; resolves OQ-SES-1). Intentional divergence from the shell oracle, which creates and attaches a tmux session under `-y` without `--tmux`/`--no-tmux` (DIV-D2). | D2, D2a, DIV-D2, OQ-SES-1 | T-DEL-07a (planned #10); T-DEL-07b (planned #14); T-DEL-07c (planned #14); T-DEL-07d (planned #14) |
| R-DEL-08 | Session read-only lookups | BASELINE. | — | T-DEL-08a (planned #13); T-DEL-08b (planned #13) |
| R-LAY-01 | Base directory discovery | BASELINE. | — | T-LAY-01a (planned #13); T-LAY-01b (planned #13); T-LAY-01c (planned #13) |
| R-LAY-02 | Directory layout and branch paths | BASELINE. | — | T-LAY-02a (existing); T-LAY-02b (existing); T-LAY-02c (planned #10); T-LAY-02d (planned #10) |
| R-LAY-03 | Path sanitization | BASELINE. | — | T-LAY-03a (planned #10); T-LAY-03b (planned #10) |
| R-LAY-04 | PR worktree naming | OWNER APPROVED (D10, approved as recommended: preserve the `refs/pull/<n>/head` fetch and `gh` gating). | D10 | T-LAY-04a (planned #10); T-LAY-04b (planned #10); T-LAY-04c (planned #10) |
| R-LAY-05 | Main worktree and default-branch detection | BASELINE. | — | T-LAY-05a (existing); T-LAY-05b (planned #10); T-LAY-05c (planned #10) |
| R-LAY-06 | init and clone layout effects | BASELINE (`clone` head deletion is characterized in #10; changes need the decisions register). | — | T-LAY-06a (existing); T-LAY-06b (existing); T-LAY-06c (planned #10) |
| R-LAY-07 | Session naming baseline (tmux) | BASELINE (tmux is retained in Phase 1). | — | T-LAY-07a (planned #10); T-LAY-07b (planned #14) |
| R-SAF-01 | close -y never abandons risky work (D1) | OWNER APPROVED (D1, about `-y` only; the separate OWNER CLARIFICATION D1a retains the interactive confirmation, R-SAF-02). This is an intentional divergence from the shell oracle, which approves "Abandon this worktree anyway?" under `-y` (DIV-D1). | D1, D1a, DIV-D1 | T-SAF-01a (planned #10); T-SAF-01b (planned #14); T-SAF-01c (planned #14); T-SAF-01d (planned #14); T-SAF-01e (planned #14); T-SAF-01f (planned #14); T-SAF-01g (planned #14) |
| R-SAF-02 | Close summary and interactive confirmations | BASELINE for the summary, the `Close this worktree?` prompt, and the shell characterization; OWNER CLARIFICATION (D1a: the interactive risky-work confirmation is retained unchanged in Rust; approved in conversation, not recorded on #8; resolves OQ-SAF-1). | D1, D1a, OQ-SAF-1 | T-SAF-02a (planned #10); T-SAF-02b (planned #10); T-SAF-02c (planned #14); T-SAF-02d (planned #14) |
| R-SAF-03 | Risk is evaluated fresh | BASELINE (PLAN §10 destructive pre-flight rule). | — | T-SAF-03a (planned #14) |
| R-SAF-04 | Close step order and branch deletion | OWNER APPROVED (D7, approved as recommended: preserve the shell order — tmux session killed before removal — and revalidate session identity before killing; the integrations advisor's preference for killing after removal was not adopted). | D7 | T-SAF-04a (planned #10); T-SAF-04b (planned #10); T-SAF-04c (planned #14) |
| R-SAF-05 | Validation before mutation | BASELINE. | — | T-SAF-05a (existing); T-SAF-05b (existing); T-SAF-05c (existing); T-SAF-05d (existing); T-SAF-05e (planned #10) |
| R-SAF-06 | Partial failure reporting | OWNER APPROVED (D6, approved as recommended: preserve current behavior with no silent atomicity; report completed steps and how to recover). | D6 | T-SAF-06a (planned #10); T-SAF-06b (planned #10); T-SAF-06c (planned #14) |
| R-SAF-07 | No hidden mutation in read-only commands | BASELINE. | — | T-SAF-07a (planned #13); T-SAF-07b (planned #13) |
| R-JSN-01 | JSON document shape | OWNER APPROVED (D8, approved as recommended: JSON is part of the hard contract). | D8 | T-JSN-01a (existing); T-JSN-01b (planned #13); T-JSN-01c (planned #13) |
| R-JSN-02 | Worktree object keys and types | OWNER APPROVED (D8, approved as recommended). The key `tmuxSession` is the shell name and the Phase 1 baseline. | D8 | T-JSN-02a (planned #13); T-JSN-02b (existing); T-JSN-02c (planned #13) |
| R-JSN-03 | Value semantics | BASELINE. | — | T-JSN-03a (existing); T-JSN-03b (planned #10); T-JSN-03c (planned #10); T-JSN-03d (planned #13) |
| R-JSN-04 | String escaping and validity | BASELINE for the shell's escaping of backslash, double quote, tab, and carriage return; OWNER CLARIFICATION (D8a: the contract's canonical short forms `\\`, `\"`, `\t`, `\r`, `\n`, with newline serialized as `\n` even though the shell's line-record pipeline cannot preserve it, and every other control character U+0000–U+001F encoded as `\u00xx`; approved in conversation, not recorded on #8; resolves OQ-JSON-1; D8 itself is unchanged). | D8, D8a, DIV-D8a, OQ-JSON-1 | T-JSN-04a (planned #13); T-JSN-04b (planned #13); T-JSN-04c (planned #10) |
| R-JSN-05 | PR enrichment | OWNER APPROVED (D10, approved as recommended: preserve `gh` gating, host fallback, and `--limit 100`). | D10 | T-JSN-05a (planned #13); T-JSN-05b (planned #13); T-JSN-05c (planned #13) |
| R-JSN-06 | Table output | OWNER APPROVED (D8, approved as recommended: Bats-pinned strings are hard, exact column widths are free). | D8 | T-JSN-06a (existing); T-JSN-06b (existing); T-JSN-06c (existing) |
| R-TTY-01 | Status format default follows stdout | BASELINE. | — | T-TTY-01a (existing); T-TTY-01b (planned #13); T-TTY-01c (planned #13) |
| R-TTY-02 | Version output follows stdout | BASELINE. | — | T-TTY-02a (existing); T-TTY-02b (existing); T-TTY-02c (planned #13) |
| R-TTY-03 | Color control | OWNER APPROVED (D4, approved as recommended: keep shell behavior in Phase 1, i.e. `auto` is not TTY-aware; the compatibility advisor's TTY-aware preference was not adopted). | D4 | T-TTY-03a (planned #13); T-TTY-03b (planned #13); T-TTY-03c (planned #13); T-TTY-03d (existing) |
| R-TTY-04 | Prompts and standard input | BASELINE, with `-y` qualified by D1/D1a (`close`, R-SAF-01, R-SAF-02; T-SAF-02d) and D2/D2a (`new`/`create` session creation, R-DEL-07; T-DEL-07b–07d). | D1, D1a, D2, D2a | T-TTY-04a (planned #10); T-TTY-04b (planned #10); T-TTY-04c (planned #14) |
| R-TTY-05 | Explicit non-interactive invocations never need a terminal | BASELINE. | — | T-TTY-05a (planned #14); NG-06 |
| R-STR-01 | Stream split | OWNER APPROVED (D8, approved as recommended: the stream split is part of the hard contract). | D8 | T-STR-01a (planned #13); T-STR-01b (planned #14); T-STR-01c (existing) |
| R-STR-02 | Exit codes | OWNER APPROVED (D3, approved as recommended: usage errors keep exit 1). | D3 | T-STR-02a (existing); T-STR-02b (existing); T-STR-02c (planned #10); T-STR-02d (planned #13) |
| R-STR-03 | Error line format | BASELINE. | — | T-STR-03a (existing); T-STR-03b (planned #13) |
| R-STR-04 | Missing dependency | BASELINE. | — | T-STR-04a (planned #10); T-STR-04b (planned #13) |
| R-TRC-01 | Every requirement maps to a test or a non-goal | BASELINE. | — | T-TRC-01a (planned #8); T-TRC-01b (planned #8) |
| R-TRC-02 | Test ID and status vocabulary | BASELINE. | — | T-TRC-02a (planned #8) |
| R-TRC-03 | Non-goals register | BASELINE. | — | T-TRC-03a (planned #8); NG-01 |
| R-TRC-04 | Traceability matrix is authoritative and current | BASELINE. | — | T-TRC-04a (planned #8) |
<!-- matrix:end -->

Status: BASELINE.

Verification:
- T-TRC-04a · planned #8 · script check in tasks 5.x (generated from the specs; re-run before sign-off)

#### Scenario: Stale matrix
- **WHEN** a requirement's verification list changes but the matrix row does not
- **THEN** the consistency check fails
