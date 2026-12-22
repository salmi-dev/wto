# Proposal

## Why

The Rust rewrite of `wto` (Project #3, issues #8–#26) has no authoritative statement of what "parity" with the shell `wto` means. The only spec is `new-branch-worktree`; most behavior is pinned only by `PLAN.md` prose and 24 Bats tests that skip `close`, `create`, `clone`, tmux, `fzf`, and PR data. Phase 1 issues (#9 harness, #10 characterization, #13/#14 parity implementation) need a stable contract, with a test ID or an explicit non-goal for every row, and a decisions register that separates owner-approved choices from open ones. Issue #8 is that contract.

## What Changes

- Add a set of behavior specs (grammar, terminal I/O and exit codes, status output/JSON, layout and naming, safety, delegation, decisions register, traceability) that define the parity contract for the Rust CLI against the shell oracle `wto` (v0.1.14 at `wto:6`).
- Every requirement carries a stable requirement ID (`R-<AREA>-NN`) and either one or more stable test IDs (`T-<AREA>-NN<letter>`, marked `existing` or `planned #<issue>`) or an explicit non-goal ID (`NG-NN`). A traceability matrix lists them all.
- Record the decisions register exactly as the owner has settled it (D3–D10 approved by the owner "as recommended" in the working conversation; not yet recorded on the issue #8 tracker):
  - **D1 — OWNER APPROVED:** `close -y` alone never abandons dirty/unpushed work; it fails non-zero without mutation, and `-f` is the explicit force. D1 is about `-y` safety only.
  - **D1a — OWNER CLARIFICATION** (separate from D1; approved by the owner in the working conversation, not recorded on #8; resolves OQ-SAF-1): the interactive risky-close prompt is retained unchanged. Without `-y` or `-f`, a risky close prompts `Abandon this worktree anyway?` (default no); `y`/`yes` allows the operation, and `n`/`no`, an empty answer, or end of input aborts with `Close aborted.` and exit 1 without mutation; `-y` alone still fails safely on risky work without mutation; `-f` is explicit force.
  - **D8a — OWNER CLARIFICATION** (separate from D8; approved by the owner in the working conversation, not recorded on #8; resolves OQ-JSON-1): JSON string values use the canonical short escapes `\\`, `\"`, `\t`, `\r`, `\n`, and every other JSON control character U+0000–U+001F is encoded as `\u00xx` (lowercase hex), producing valid JSON that parses back to the original value. The shell oracle escapes only backslash, double quote, tab, and carriage return, emits other representable control characters raw, cannot reliably preserve an embedded newline in its line-oriented awk pipeline (so newline serialization as `\n` diverges from shell line-record behavior), and has no NUL counterpart; this is a registered divergence (`DIV-D8a`), characterized in the shell by the planned #10 test T-JSN-04c (documentation only). D8 (text fidelity) itself is unchanged.
  - **D2 — OWNER DIRECTIVE:** `new`/`create -y` does not implicitly create a session. D2 is only that exact directive. The owner separately approved, in the working conversation (not recorded on #8), the clarification **D2a** (resolving OQ-SES-1): keep the current tmux flags and prompt; `--tmux` explicitly creates a detached session (also with `-y`), `--no-tmux` creates none, with neither flag (and no `-y`) the interactive prompt is retained with default no and answering `y` creates the session and then attaches or switches to it (preserving the shell behavior), and `-y` alone never creates a session.
  - **D3–D10 — OWNER APPROVED (as recommended):** the `PLAN.md` §6 recommendations (meaning unchanged) are the approved behavior. D9: Linux x86_64 mandatory, macOS only after native CI passes, Windows excluded from Phase 1 and a follow-up after cutover. Requirements that depend on them are labelled `OWNER APPROVED (Dn, …)`.
- Phase 1 retains `tmux` as the session tool, exactly as the shell oracle does (R-DEL-06); the contract adds no other session integration.
- Record the owner's post-cutover follow-ups as durable notes (R-DEC-06, `PLAN.md` §6.1): **Rex support** (a future feature after cutover; Rex was only a work-session tooling choice, not a `wto` requirement) and **Windows support** (a post-cutover feature, excluded from Phase 1). Non-goals NG-10 and NG-11 carry them in the traceability matrix. Windows exclusion from Phase 1 is part of approved D9.
- Record intentional divergences from the shell oracle (`DIV-D1`, `DIV-D2`, `DIV-D8a`) so the harness (#9) and differential tests (#16) can treat them as expected.

Not changing: `wto`, `test/wto.bats`, CI workflows, and no Rust code or harness is written. `PLAN.md` is synchronized in the apply step (D2 directive; follow-up register; tmux retained for Phase 1 and later phases).

## Capabilities

### New Capabilities
- `rust-parity-cli-grammar`: commands, aliases, flags, flag positions, selectors, usage errors, help/agent text.
- `rust-parity-terminal-io`: TTY vs pipe behavior, color control, prompts/stdin, stdout/stderr split, exit codes, error format.
- `rust-parity-status-output`: `status` table and JSON schema and value semantics.
- `rust-parity-layout-naming`: base-dir discovery, directory layout, path sanitization, PR/main naming, default-branch detection, tmux session naming baseline.
- `rust-parity-safety`: `close` risk handling (D1), confirmations, pre-mutation validation, partial failure, ordering of destructive steps.
- `rust-parity-delegation`: boundaries with `git`, `gh`, `fzf`, and `tmux` (D2), argv-only invocation.
- `rust-parity-decisions`: decisions register D1–D10, owner directives, divergence register, open-question register, post-cutover follow-up register, sign-off rules.
- `rust-parity-traceability`: requirement→test/non-goal rules, status vocabulary, non-goals register, and the traceability matrix.

### Modified Capabilities
<!-- None. `new-branch-worktree` is referenced, not changed. -->

## Impact

- New files were authored only under the original change path `openspec/changes/rust-parity-contract/` (now archived at `openspec/changes/archive/2026-12-22-rust-parity-contract/`); the specs are now the canonical `openspec/specs/rust-parity-*/spec.md` (the issue's "merged under `openspec/specs/`" criterion).
- Downstream: #9 and #10 consume the test IDs; the approved decisions D1, D3–D10, the D2 directive and the D1a, D2a, and D8a clarifications no longer block #13/#14 (R-DEC-02); no open question remains (OQ-JSON-1, OQ-SAF-1, and OQ-SES-1 are resolved by D8a, D1a, and D2a); T-SAF-02d is `planned #14` and T-JSN-04b is `planned #13` and T-JSN-04c (shell characterization of control strings) is `planned #10`; D9 informs #11 and #24 and no longer blocks them; #23 consumes the non-goals. D1 is already recorded on #8; formal recording of the remaining D2–D10 approvals, D1a, D2a, and D8a on #8, and full contract sign-off remain owner actions (R-DEC-05); #8 and #14 stay blocked in the tracker until then, and #9's acceptance handoff (task 4.1) remains open.
- No code, dependency, or workflow change. `PLAN.md` is edited only in the apply step, for the D2 directive, the follow-up register, and tmux wording in future-phase text.

## Out of Scope

Implementing the Rust CLI or harness; changing shell behavior; resolving any open question on the owner's behalf (OQ-SAF-1, OQ-SES-1, and OQ-JSON-1 were resolved by the owner's D1a, D2a, and D8a clarifications); Rex support and Windows support (post-cutover follow-ups, not designed here); editing or commenting on GitHub issue #8.
