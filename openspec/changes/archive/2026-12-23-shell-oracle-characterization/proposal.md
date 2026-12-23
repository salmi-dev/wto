# Proposal

## Why

Issue #10 (Phase 1, milestone P1) must give the Rust rewrite an executable baseline of what the shell `wto` (v0.1.14) really does in the high-risk areas that `test/wto.bats` (24 tests) never exercises: `close` (abort, dirty, unpushed, `-y`, `-f`), successful `clone` with ref deletion, `create` (branch and PR refspec), `new` with a push failure that leaves a leftover, tmux session naming and attach, and the stream behavior of prompts. Its prerequisites are done: the #8 parity contract is merged (PR #27, specs under `openspec/specs/rust-parity-*`), the #9 binary-agnostic harness is merged (PR #28: isolation, `gh`/`fzf`/`tmux` stubs, divergence allowlist), and #11 added the Rust CI whose `shell-oracle` job runs `bats test` on `next`. The #8 matrix lists exactly 43 test IDs as `planned #10`, counted from the verification entries of `openspec/specs/rust-parity-*/spec.md` (`grep -rhE '^- T-[A-Z]+-[0-9]+[a-z]* · planned #10'`) and not taken from the issue text. Accepted when the shell is green against them, or when a divergence is recorded against D1/D2.

## Owner decision (Option A, recorded)

The #10 request names "tmux naming and attach (PTY smoke)" and "TTY `version`/`status`". The owner chose **Option A**: keep the contract's test ownership as it is.

- **No new test IDs and no pseudo-terminal in #10.** The #10-owned IDs listed below are the whole scope. No `planned #10` ID is appended to R-TTY-01, R-TTY-02, or R-DEL-07, and no real pseudo-terminal helper is built.
- **tmux naming and attach are characterized through the `tmux` stub,** by recording its argument vectors: T-LAY-07a (session names and numbering), T-DEL-06c (shell tmux behavior), T-DEL-07a (implicit attach under `-y`, DIV-D2), T-SAF-04b (kill-session before removal). No real terminal and no real tmux server are needed.
- **The existing piped TTY tests suffice for #10.** The piped halves are already `existing` (T-TTY-01a, T-TTY-02a, T-TTY-02b, T-GRM-03a–b); the #10-owned prompt/stream IDs (T-TTY-04a, T-TTY-04b, T-STR-02c, T-STR-04a) are piped as well.
- **The PTY-only checks keep their owners:** T-TTY-01b (bare `status` table) and T-TTY-02c (`version` banner and dependency lines) stay `planned #13`; T-DEL-07d (attach prompt flow), T-SAF-02d (risky-close prompt), and T-LAY-07b stay `planned #14`. They are not marked `existing` or `planned #10` here, and #13/#14 run their binary-agnostic tests against the shell oracle too.
- The PR records this as the accepted reading of "PTY smoke". No spec ID changes.

## What Changes

- **Reproducible dev tooling first (prerequisite, user request).** Pin, in this order, in the project `mise.toml`: (1) Rust `1.100.1` (the version already pinned by `rust-toolchain.toml`, which also lists the `rustfmt` and `clippy` components; no change to that file), then (2) the OpenSpec CLI npm package `@fission-ai/openspec` at `2.1.1`. Later steps (validation, apply, archive) then run through `mise x --`, so they use project-pinned tools and not a global install. The OpenSpec CLI is not available through the project until this apply step adds the pin, and this proposal step installs nothing and changes no mise state. `mise.toml` is otherwise unchanged (Bats, ShellCheck, shfmt, pi keep their versions).
- Add deterministic shell-oracle characterization tests (Bats, against shell `wto` through the #9 helpers, stubs, and fixtures; no network, no real tmux server, no Rust). Each test name starts with its stable test ID so that the `existing` status in the matrix points at an exact Bats test name (R-TRC-02), as `T-DEL-06b` and `T-DEC-03a` already do in `test/harness.bats`. Reusable logic (fixture origins, hooks, stub extensions) goes to POSIX files under `test/` per `AGENTS.md`; `.bats` lines stay assertions or thin glue.
- Make the D1/D2 baselines explicit (the issue's acceptance wording). They are characterization of the shell, not new divergences; `test/divergences.txt` is not changed and keeps exactly `DIV-D1`, `DIV-D2`, `DIV-D8a`:
  - **D1 baseline (DIV-D1), T-SAF-01a:** in the shell oracle, `close -y` (and `-y` before the subcommand) on a dirty worktree and on a worktree with unpushed commits approves `Abandon this worktree anyway?`, force-removes the worktree, and deletes the local branch, exiting 0. Companions in the same group record that without `-y`/`-f` the risky prompt can be declined (`Close aborted.`, exit 1, nothing removed; T-SAF-02b) and what `-f` does in the shell. The Rust divergence (fail without mutation) belongs to T-SAF-01b–01g (#14), not here.
  - **D2 baseline (DIV-D2), T-DEL-07a:** in the shell oracle, `new -y` and `create -y` without a session flag run `tmux new-session -d` and then `tmux attach-session -t` (or `tmux switch-client -t` when `TMUX` is set), recorded by the `tmux` stub; `--tmux` is detached, `--no-tmux` runs no tmux command. The Rust divergence (no implicit session; the D2a prompt) belongs to T-DEL-07b–07d (#14).
  - **D8a baseline (DIV-D8a), T-JSN-04c:** documentation-only characterization of control strings in `status` JSON, as the contract already specifies.
- Flip exactly the 43 test IDs below from `planned #10` to `existing` with the exact Bats test name, in the owning `rust-parity-*` requirement and in the R-TRC-04 matrix, and nowhere else. This happens in the apply step, once the names exist (a MODIFIED delta per affected requirement, authored with the tests); only an `existing` status backed by a green test is allowed.

  | Area | Test IDs (all currently `planned #10`) |
  |---|---|
  | R-GRM (grammar) | T-GRM-05b, T-GRM-05c, T-GRM-05d, T-GRM-06a, T-GRM-06b, T-GRM-07d |
  | R-DEL (delegation) | T-DEL-01a, T-DEL-03b, T-DEL-03c, T-DEL-03d, T-DEL-04a, T-DEL-04b, T-DEL-05a, T-DEL-05b, T-DEL-05c, T-DEL-06c, T-DEL-07a |
  | R-LAY (layout) | T-LAY-02c, T-LAY-02d, T-LAY-03a, T-LAY-03b, T-LAY-04a, T-LAY-04b, T-LAY-04c, T-LAY-05b, T-LAY-05c, T-LAY-06c, T-LAY-07a |
  | R-SAF (safety) | T-SAF-01a, T-SAF-02a, T-SAF-02b, T-SAF-04a, T-SAF-04b, T-SAF-05e, T-SAF-06a, T-SAF-06b |
  | R-JSN (status) | T-JSN-03b, T-JSN-03c, T-JSN-04c |
  | R-TTY / R-STR | T-TTY-04a, T-TTY-04b, T-STR-02c, T-STR-04a |

  An ID may stay `planned #10` only with recorded evidence that the scenario cannot be reproduced deterministically; the evidence goes into the task notes and the PR, and no ID is silently dropped. The apply step re-derives the ID list from the specs with the `grep` above and requires it to equal this table (43 IDs).
- Synchronize `PLAN.md` and `todo.txt` (docs only) in the apply step: the #8 contract merged (PR #27) with the formal tracker sign-off still open, #9 merged (PR #28) and closed, #11 merged (PR #29) and closed, #10 in progress/results, and #14's remaining blockers kept accurate (#8 sign-off, #10, #13). Status words are taken from a read-only `gh` check at that time, not assumed. Nothing is marked done that the tracker does not show done. The priority column of `PLAN.md` is left as it is; this change does not restate it.
- No change to `wto`, the harness semantics, workflows, the `.work/` or `.temp/` content, or the Rust crate. `mise.toml` changes only by the two pins above.

## Capabilities

### New Capabilities
- `shell-oracle-characterization`: what the shell-oracle characterization suite must cover, how its tests are named and traced to the #8 IDs, how the D1/D2/D8a baselines are stated, how tmux and TTY coverage is bounded by Option A, and the isolation/determinism rules it inherits from the #9 harness. Outside the `rust-parity-*` traceability namespace (like `bats-binary-agnostic-harness`), so R-TRC-01 does not apply to it.

### Modified Capabilities
- `rust-parity-cli-grammar`, `rust-parity-delegation`, `rust-parity-layout-naming`, `rust-parity-safety`, `rust-parity-status-output`, `rust-parity-terminal-io`, `rust-parity-traceability`: only verification-entry status words (`planned #10` to `existing` with exact test names) and the matching matrix rows; no requirement text, decision, divergence, or new ID changes. These deltas are authored during apply, not in this proposal, because `existing` requires the exact Bats names (R-TRC-02) and existing specs are not altered at the propose step.

## Impact

- New tests in `test/` (a new characterization `.bats` file and POSIX helpers, stubs, and fixtures as needed; `test/wto.bats` stays untouched unless a task states otherwise); status-only edits to `openspec/specs/rust-parity-*/spec.md` and the traceability matrix; factual edits to `PLAN.md` and `todo.txt`; two tool pins in `mise.toml`. Python is not added (the archived `trace-matrix.py` stays unmodified and unused; the matrix check is a POSIX `grep`/`awk` check).
- Validation (local, with `mise x --`): `rustc --version` (1.100.1) with `cargo fmt --version` and `cargo clippy --version`, `openspec --version` (2.1.1), `openspec validate shell-oracle-characterization --strict`, `bats test`, `sh -n`, `shfmt -ln posix -ci -d`, `shellcheck -s sh` on every new or changed shell script, `shfmt -ln bats -ci -d` and `shellcheck -s bats` on `.bats` files (no new SC2314 findings), the no-Python check, and `WTO_COLOR=never ./wto --help` and `./wto version`. The same `shell-oracle` job runs on `next` through the Rust CI.

## Out of Scope

Rust behavior (#12–#14) and any Rust test; any pseudo-terminal helper and any new `planned #10` ID (Option A); changing shell product behavior (a discovered shell bug is recorded as a characterized fact, not fixed); the DIV-D1/DIV-D2 Rust behavior; adding or changing divergence IDs; performance (#15); editing, commenting on, or closing GitHub issue #10; changing `.work/` or `.temp/` content; the separate `main` worktree's own `mise.toml` edit; pinning any other tool (including Node, unless a task finds the npm backend cannot run without it, which goes to the supervisor); broad documentation cleanup.
