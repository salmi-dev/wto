# Design

## Context

See `proposal.md` for motivation and the recorded owner decision (Option A). Constraints:

- `test/wto.bats` (24 tests) is not edited. The #9 harness provides `test/test_helper.sh` (binary and version selection, per-test isolation under `BATS_TEST_TMPDIR`, the shim directory, a teardown that fails on unmodeled calls), the `gh`/`fzf`/`tmux` stubs in `test/stubs/`, tracked fixtures in `test/fixtures/`, and `test/divergences.txt` (`DIV-D1`, `DIV-D2`, `DIV-D8a`).
- The stubs currently model only what the #9 self-tests and the `wto status` tests need: `gh` answers the exact `wto status` PR query (plus `repo view` and `pr view` state files), `tmux` records calls and answers canned `list-sessions`/`has-session`, `fzf` is a recording stub. Anything unmodeled is appended to `unexpected.calls` and fails the test at teardown. #10 extends the stubs deliberately; it never loosens that rule.
- `AGENTS.md` applies: no Python; POSIX `sh` (`#!/bin/sh`) formatted and lint-clean for every new shell script; Bats lines added are assertions or thin glue.
- The contract (`openspec/specs/rust-parity-*`) already contains the 43 `planned #10` entries. Verification-entry status words are the only thing #10 changes there.
- Rust is pinned to 1.100.1 by `rust-toolchain.toml` (components `rustfmt`, `clippy`). `mise.toml` pins Bats, ShellCheck, shfmt, and pi, but neither Rust nor OpenSpec; the archived #11 change ran Cargo as `mise x rust@1.100.1 -- cargo ...` for that reason.

## Goals / Non-Goals

**Goals:**

- Project-pinned, reproducible tooling for the rest of the change: Rust 1.100.1, then OpenSpec 2.1.1, in `mise.toml`.
- A green, deterministic Bats characterization of the 43 `planned #10` IDs against the shell, with exact test names the matrix can reference, and D1/D2 baselines stated explicitly.
- A tmux characterization that needs no terminal and no tmux server.

**Non-Goals:**

- A pseudo-terminal, `script(1)`, or a real tmux server in tests, and any new `planned #10` ID (Option A; see decision 1).
- Changing `wto`, harness semantics, workflows, divergence IDs, or any Rust code.
- A differential runner (#13/#14) or performance work (#15).

## Decisions

1. **Option A is the contract reading of "PTY smoke".** The owner confirmed the contract ownership as written. tmux naming and attach are characterized by the recording `tmux` stub (argument vectors for `new-session`, `has-session`, `list-sessions`, `attach-session`, `switch-client`, `kill-session`); `TMUX` set or unset selects attach versus switch. The #10 TTY IDs (T-TTY-04a, T-TTY-04b, T-STR-02c, T-STR-04a) and the already-`existing` piped TTY tests run with piped stdin/stdout, as every other Bats test does. T-TTY-01b, T-TTY-02c (`planned #13`), T-DEL-07d, T-SAF-02d, and T-LAY-07b (`planned #14`) stay with their owners and are neither renumbered nor claimed. *Alternative (Option B):* new `planned #10` PTY IDs appended to R-TTY-01, R-TTY-02, R-DEL-07 with a POSIX pseudo-terminal helper; rejected by the owner because it extends the contract's inventory and needs a tool the environment does not guarantee (`script(1)` absent; no Python by AGENTS.md).
2. **Tooling pins come first, in this order.** `mise.toml` gains `rust = "1.100.1"` and then the OpenSpec CLI, `"npm:@fission-ai/openspec" = "2.1.1"` (the package version was confirmed to exist on the npm registry with a read-only `npm view`). The Rust pin must equal `rust-toolchain.toml` (`channel = "1.100.1"`, already with `rustfmt` and `clippy`); that file and `Cargo.toml` are untouched. The pins are dev-tooling prerequisites, not product behavior, so they are the only `mise.toml` change and they come before any test work so that every later command (`openspec validate`, `bats`, `shfmt`, `shellcheck`, Cargo for the Rust CI job's local check) runs through `mise x --`. This is also the first apply task because the OpenSpec CLI cannot be used through the project until the pin exists. *Alternatives:* a global `npm install -g` or `mise use -g` (rejected: not reproducible, changes machine state, and the user asked for project pinning); a floating `latest` (rejected: not reproducible); folding the pins into a separate change (deferred by the user's explicit request to pin first, here).
   - The mise npm backend needs Node. If `mise install` for the OpenSpec pin fails only because Node is not available to the project, that is a decision for the supervisor (pin Node, or rely on the user's Node); the worker does not choose.
   - Verification runs with the pin in place: `mise x -- rustc --version` reports 1.100.1, `mise x -- cargo fmt --version` and `mise x -- cargo clippy --version` run, `mise x -- openspec --version` reports 2.1.1 (not a global shim's version).
3. **One new Bats file, helpers in POSIX files.** Tests go to `test/characterization.bats`; `setup()`/`teardown()` only `load` and call the helper. Reusable logic goes into `test/characterization_helper.sh` (POSIX; fixture builders for a bare origin with `main`, feature branches, and `refs/pull/<n>/head`; a dirty/unpushed worktree builder; an origin hook or `file://`-path trick that makes a push fail; assertion helpers over `tmux.calls`, `fzf` stdin capture, and `gh` argument vectors) and into new stubs or stub extensions in `test/stubs/` and `test/fixtures/`. Execution under `WTO_TEST_BIN` keeps working because tests call `"$WTO"`.
4. **Test names start with the stable ID.** For example `@test "T-SAF-01a close -y on a dirty worktree abandons it (shell baseline, DIV-D1)"`. The matrix and the owning requirement then cite the full exact name (R-TRC-02, as for `T-DEL-06b`). One test may cover several IDs only when its name lists each ID and each ID's exact scenario text is asserted; otherwise one test per ID.
5. **Stub extensions are explicit and minimal.** Each new modeled call (the open-PR chooser `gh pr list --state open ... updatedAt` shape used by `create`, fixed `gh pr view`/`repo view` answers for T-LAY-04/05, an `fzf` that returns a fixture row or exits 130 and records its stdin, a `gh`-less PATH for T-DEL-03d) is added with a self-test in `test/harness.bats` only if the existing harness requirement demands it; otherwise it is covered by the characterization test that needs it. Unmodeled calls still fail at teardown. Extensions stay POSIX and are linted per AGENTS.md.
6. **Network-free origins.** Remotes are local bare repositories (path or `file://`). PR heads are `refs/pull/<n>/head` in the fixture origin, and `gh` answers come from stub state files. A push failure for `new` is produced by a hook or a read-only ref in the fixture origin, not by network manipulation.
7. **D1/D2/D8a are baselines, not divergences.** The D1/D2 tests assert the shell's current behavior verbatim (T-SAF-01a approves the prompt, removes the worktree, deletes the branch, exit 0; T-DEL-07a records `new-session -d` then `attach-session -t` or `switch-client -t`). No test uses `declare_divergence`; the Rust-side difference is owned by #14. `test/divergences.txt` is unchanged.
8. **Status flips are a separate, last-authored delta.** Delta specs `MODIFIED` the verification entries of the affected `rust-parity-*` requirements (and the R-TRC-04 matrix rows) once test names exist and pass, not before. A script check (POSIX `grep`/`awk`) proves: the set of IDs flipped equals the 43-ID table; no other line of those specs changed; every cited name matches a `@test` name in `test/characterization.bats` exactly; no other status word changed. An ID that cannot be deterministic stays `planned #10` with recorded evidence.
9. **Docs sync from read-only facts.** `PLAN.md` and `todo.txt` edits take their status words from `gh pr view`/`gh issue view` run read-only at that time, per the proposal. No GitHub mutation is made.

## Risks / Trade-offs

- [The npm backend cannot install the OpenSpec CLI without Node] → treated as a supervisor decision (decision 2); the Rust pin is applied and verified independently and first.
- [mise's Rust support may not install `rustfmt`/`clippy` from the pin alone] → verify with `mise x -- cargo fmt --version` and `cargo clippy --version`; `rust-toolchain.toml` already lists both components, and a mismatch is reported rather than worked around.
- [A global `openspec` shim exists on some machines] → verification always runs `mise x -- openspec --version` and compares to 2.1.1, so a global install cannot mask a missing pin.
- [Some of the 43 scenarios (a push failure leaving a leftover, a failing `gh` stub) may be hard to make deterministic] → one scenario at a time; evidence-backed `planned #10` is allowed (proposal), silent drop is not.
- [Extending stubs could loosen unmodeled-call detection] → every extension models an exact argument vector; the teardown rule is unchanged.
- [Locale/terminal/color variance] → tests run with `WTO_COLOR=never`, piped streams, and the harness isolation; no test depends on a terminal.
- [Matrix flips drift from the tests] → decision 8's script check, rerun at validation.

## Migration Plan

Additive: new test, helper, stub, and fixture files; two `mise.toml` pins; status-word edits in specs; docs sync. Rollback is reverting those files and the pins; no user-facing behavior changes and `wto` is untouched.

## Open Questions

None for the owner. Option A is decided. Only the Node-for-npm-backend case above would be escalated at apply time.
