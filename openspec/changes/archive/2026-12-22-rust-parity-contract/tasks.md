## 1. Spec review against the shell oracle

- [x] 1.1 Re-read `wto` (`main`, `cmd_*`, `status_*`, `close_*`, `create_*`) and `test/wto.bats` and confirm each baseline statement in the `rust-parity-*` specs; fix any inaccuracy. Verify: reviewer checklist in the PR lists each spec file with "checked against wto@<commit>". (✓ Independent review checked shell/oracle baseline facts.)
- [x] 1.2 Confirm every `existing` test entry names a real Bats test. Verify: `grep -c` of each quoted name in `test/wto.bats` returns 1 (script check in 5.1). (✓ Tracked verifier checked all existing test names.)

## 2. Decisions register and follow-up record

- [x] 2.1 Confirm `rust-parity-decisions` shows D1 OWNER APPROVED, D2 OWNER DIRECTIVE (exact wording only), D3–D10 OWNER APPROVED as recommended (`PLAN.md` §6 meaning unchanged; D9 = Linux x86_64 mandatory, macOS only after native CI, Windows excluded from Phase 1 and a post-cutover follow-up), and the follow-up register R-DEC-06 (Rex, Windows). Verify: `python3 openspec/changes/archive/2026-12-22-rust-parity-contract/scripts/trace-matrix.py` reports 0 errors.
- [x] 2.2 Confirm no Phase 1 requirement, test, divergence, or open question depends on Rex or Windows; the `.work/gh-8/rex-research.md` note records that the Rex capability research is out of scope, and `.work/gh-8/FOLLOWUPS.md` carries the Rex and Windows entries. Verify: the script's Rex/Windows checks pass; `grep -ri rex openspec/changes/archive/2026-12-22-rust-parity-contract` matches only the follow-up register, R-DEL-06, NG-10, and these notes.
- [x] 2.3 D3–D10 approved by the owner as recommended in the working conversation (not yet recorded on #8). Verify: `rust-parity-decisions` R-DEC-01 shows D3–D10 OWNER APPROVED and R-DEC-05 states the tracker recording is not made.
- [ ] 2.4 Present OQ-JSON-1 to the owner for decision, and ask the owner to record the remaining D2–D10 approvals and the D1a and D2a clarifications (D1 is already recorded on #8; D3–D10, D1a, and D2a were approved in conversation; D2 is a directive) and the contract sign-off on #8. Verify: owner decisions are recorded by the owner on #8 (this task does not edit #8). (⏳ OQ-JSON-1 and tracker recording still outstanding.)
- [x] 2.5 Record the owner's conversation approval of the OQ-SES-1 recommendation as the D2a clarification (keep the current tmux flags and prompt: `--tmux` explicitly creates a detached session, `--no-tmux` creates none, no flag and no `-y` keeps the interactive prompt with default no and answering `y` creates the session then attaches/switches as the shell does, `-y` alone never creates a session, `-y --tmux` creates a detached session); mark OQ-SES-1 RESOLVED, and change T-DEL-07c/T-DEL-07d to `planned #14`. D2 remains the exact directive. Verify: `rust-parity-decisions` shows D2a OWNER CLARIFICATION and OQ-SES-1 RESOLVED; the verifier reports 0 errors; the approval is not recorded on #8 (this task does not edit #8). (✓ Applied; tracker recording remains an owner action under 2.4.)
- [x] 2.6 Record the owner's conversation approval of the OQ-SAF-1 recommendation as the D1a clarification, kept separate from D1 (D1 stays OWNER APPROVED and about `-y` safety; D1a is an OWNER CLARIFICATION, not recorded on #8): the interactive risky-close prompt is retained unchanged — without `-y` or `-f`, a risky close prompts `Abandon this worktree anyway?` (default no); `y`/`yes` allows the operation, `n`/`no`/empty/EOF aborts with `Close aborted.` and exit 1 without mutation; `-y` alone still fails safely on risky work without mutation; `-f` is explicit force. Mark OQ-SAF-1 RESOLVED (kept in the resolved table for traceability), change T-SAF-02d from `blocked #14 OQ-SAF-1` to `planned #14` covering those semantics, and remove OQ-SAF-1 from R-DEC-02 blockers (only OQ-JSON-1 blocks behavior). Verify: `rust-parity-decisions` shows D1a OWNER CLARIFICATION and OQ-SAF-1 RESOLVED; the verifier reports 0 errors; the approval is not recorded on #8 (this task does not edit #8). (✓ Applied; tracker recording remains an owner action under 2.4; formal tracker sign-off is not recorded.)

## 3. PLAN.md synchronization (done in this change's apply step; owner review at the approval gate)

- [x] 3.1 Update `PLAN.md` to revision 7: D2 as OWNER DIRECTIVE, no Rex row, D7 back to tmux kill ordering, D9 annotation, the §6.1 post-cutover follow-up register, and tmux wording for future Rust phases. Verify: `git diff PLAN.md` shows no Rex integration remaining outside the follow-up register. (Revision 8 later updated the register to D1 and D3–D10 OWNER APPROVED; see 3.3.)
- [x] 3.2 Keep `PLAN.md` §3/§10 tmux mentions as shell-oracle and Phase 1 facts. Verify: tmux mentions in the diff are labelled shell-oracle or Phase 1.

- [x] 3.3 Update `PLAN.md` to revision 8: D3–D10 OWNER APPROVED as recommended (D9 included), D1 approved, D2 directive, Rex/Windows follow-ups preserved, and gates/risks/open-decisions text aligned. Verify: `grep -n -i 'pending' PLAN.md` shows only historical statements marked as such.

## 4. Test-ID hand-off

- [ ] 4.1 Provide #9 the list of `planned #9` and the `DIV-*` register so its harness can mark expected divergences. Verify: the traceability matrix is linked in the PR description; T-DEC-03a is listed in #9's acceptance. (⏳ PR handoff pending.)
- [x] 4.2 Provide #10 the `planned #10` list (shell-oracle characterization incl. T-SAF-01a, T-DEL-06c, T-DEL-07a). Verify: every `planned #10` ID appears in the matrix with its description. (✓ PR #27 contains the full `planned #10` test-ID list.)

## 5. Consistency and validation

- [x] 5.1 Regenerate and check the matrix: `python3 openspec/changes/archive/2026-12-22-rust-parity-contract/scripts/trace-matrix.py --write && python3 openspec/changes/archive/2026-12-22-rust-parity-contract/scripts/trace-matrix.py`. Verify: `0 errors` and no diff after the second run.
- [x] 5.2 Validate the change: `mise x npm:@fission-ai/openspec@2.1.1 -- openspec validate rust-parity-contract`. Verify: "is valid" (length warnings accepted; see design Risks).
- [x] 5.3 Reviewer check T-DEC-01a/01b, T-DEC-02a, T-DEC-04a, T-DEC-06a: D1 and D3–D10 read OWNER APPROVED and D2 OWNER DIRECTIVE; every `OWNER APPROVED (Dn` label names an approved decision; no #13/#14 PR merges OPEN or `OQ-`-blocked behavior without a recorded owner answer. Verify: review checklist ticked in the PR. (✓ Final reviewer checked T-DEC-01/02/04/06 consistency.)

## Workflow follow-up

- Verify and archive per the OpenSpec loop; owner approval gate before archive.
- D1 is already recorded on issue #8. Formal recording of the remaining D2–D10 approvals and the D1a and D2a clarifications (D3–D10, D1a, and D2a approved in conversation; D2 a directive) and the full contract sign-off on issue #8 is required for issue completion; implementation agents do not edit #8. OQ-JSON-1 remains open; OQ-SAF-1 is resolved by the D1a clarification and OQ-SES-1 by the D2a clarification (approved in conversation, not recorded on #8).

## LOG

- 2026-12-22: Tasks 1.1, 1.2, 5.3 marked complete by independent review (shell/oracle baseline facts), tracked verifier (existing test names), and final reviewer (T-DEC-01/02/04/06 consistency). Tasks 2.4, 4.1, 4.2 left unchecked due to outstanding owner decisions on tracker recording and PR handoff requirements.
- 2026-12-22: Owner approved the OQ-SES-1 recommendation in conversation (not recorded on #8): recorded as D2a (OWNER CLARIFICATION), OQ-SES-1 marked RESOLVED, T-DEL-07c/T-DEL-07d changed to `planned #14`; task 2.5 added and marked complete; task 2.4 reduced to OQ-SAF-1/OQ-JSON-1 and tracker recording and left unchecked; task 4.1 unchanged and unchecked.
- 2026-12-22: Owner approved the OQ-SAF-1 recommendation in conversation (not recorded on #8): recorded as D1a (OWNER CLARIFICATION, separate from D1 which stays OWNER APPROVED and about `-y` only), OQ-SAF-1 marked RESOLVED, T-SAF-02d changed from `blocked #14 OQ-SAF-1` to `planned #14`, R-DEC-02 now lists only OQ-JSON-1 as a blocker; task 2.6 added and marked complete; task 2.4 reduced to OQ-JSON-1 and tracker recording and left unchecked; task 4.1 unchanged and unchecked. Formal tracker sign-off remains unrecorded.
