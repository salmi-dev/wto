# Tasks

## 1. Close module structure and dispatch

- [x] 1.1 Add `src/mutate/close/` modules (`mod.rs`, `summary.rs`, `steps.rs`) with focused Rustdoc, and export them from `src/mutate/mod.rs`; verify each public item has Rustdoc and no module exceeds the AGENTS.md review threshold without a clear reason.
- [x] 1.2 Wire `close` and `worktree close` in `src/cli/mod.rs`, threading programs, context cwd/color, and a `StdPrompter`; verify neither namespace returns `Not implemented yet: close`.
- [x] 1.3 Remove `close` from deferred-command unit assertions and update related parser/context tests; verify `cargo test` passes with `close` as the only formerly deferred mutator now implemented.

## 2. Selection and summary

- [x] 2.1 Implement explicit selector resolution for `main`, `#<n>`, and exact branch via shared managed-worktree/session helpers; treat an explicitly empty selector as omitted/picker flow (`[ -n "$1" ]` shell parity), and verify unmatched non-empty selectors fail before any prompt or process mutation (T-GRM-06a/06b).
- [x] 2.2 Implement omitted-selector close picker (`close> `) using recording fzf fixture; verify cancel/empty selection fails `No worktree selected.` with no mutation (T-DEL-05a/05b).
- [x] 2.3 Require `git` before mutation and `fzf` only for picker flow; tolerate missing tmux in summaries/lookups; verify R-STR-04 wording and no state change.
- [x] 2.4 Implement summary queries and exact stderr fields (relative worktree, branch, PR, date, state, unpushed, tmux, path); verify T-SAF-02a summary fixtures and T-SAF-02c exact Rust transcript.

## 3. Fresh risk and authorization

- [x] 3.1 Implement dirty and upstream/unpushed queries using argv-only runner calls; verify clean, dirty, pushed, unpushed, no-upstream, and unknown-query fixtures in focused fake-child tests.
- [x] 3.2 Implement D1: fresh-risk `-y` refusal names each detected reason, requires `-f`, and runs no tmux/worktree/branch mutation; verify T-SAF-01b, T-SAF-01c, T-SAF-01d, T-SAF-01f, and T-SAF-01g.
- [x] 3.3 Implement D1a interactive authorization: `Close this worktree?` and conditional `Abandon this worktree anyway?`, both default no; verify T-SAF-02b/02c and no-mutation on negative/EOF/other answers.
- [x] 3.4 Implement `-f` as forced authorization and force argv; verify T-SAF-01e on dirty/unpushed fixtures and both command-local/leading forms.
- [x] 3.5 Re-evaluate risk after each prompt and immediately before mutation; add a controlled fake prompt hook changing fixture state and verify T-SAF-03a observes it.

## 4. D7 session and destructive steps

- [x] 4.1 Add shared/close-specific session revalidation: re-list session/path rows, canonicalize, and collect every matching target-path session name; never use the summary-time session name; verify T-SAF-04c with a session whose path changes between summary and kill.
- [x] 4.2 Run the D7 step sequence: final non-mutating session revalidation, then fresh final risk evaluation, then revalidated `tmux kill-session` (all matching sessions), then `git worktree remove [--force]`, then local branch existence check and `git branch -D`; verify recording order and detached/no-branch behavior in T-SAF-04a/04b/04c.
- [x] 4.3 Implement tolerated absent/lookup-failure tmux behavior and best-effort kill semantics (`kill-session` nonzero ignored); verify fake-child ordering where remove still runs after kill failure.
- [x] 4.4 Implement D6 partial-failure behavior: after remove/branch-delete failure, stop, report diagnostics and recovery state, and perform no rollback; verify fixtures for each failure point.

## 5. PTY and shared Bats coverage

- [x] 5.1 Add Rust candidate PTY T-SAF-02d using the existing `script` override path: dirty, unpushed, and no-upstream fixtures; after first `y`, verify second prompt; `y`/`yes` proceeds, `n`/`no`/empty/EOF aborts; verify `-y` safe refusal and `-f` forced path.
- [x] 5.2 Add T-TTY-04c close EOF test with stdin closed: default-no close prompt aborts, `Close aborted.`, no mutation.
- [x] 5.3 Extend shared characterization to run close success/failure/selector/snapshot cases against both shell and Rust where no D1 divergence applies; include empty-selector picker parity and keep reusable close assertions in POSIX helpers; mark D1 divergence cases candidate-only where the shell baseline intentionally differs.
- [x] 5.4 Verify T-GRM-01c with `worktree close`/bare close equality on fixture copies and T-TTY-05a's final close portion with `-y`/selector/stdin closed.

## 6. Traceability and integration

- [x] 6.1 Run `cargo fmt --all -- --check`, Clippy with `-D warnings`, `cargo test --locked`, and Rustdoc missing-doc checks; verify 0 findings and no dependency changes.
- [x] 6.2 Run shell and Rust candidate Bats focused close suites plus `mise x -- bats test`; record only pre-existing PTY/self-test host caveats and prove close IDs pass on the candidate.
- [x] 6.3 Run `WTO_PTY_SCRIPT=<existing script helper>` for T-SAF-02d and T-DEL-07d; verify both PTY IDs pass locally.
- [x] 6.4 Run no-Python check, shell smoke commands, `openspec validate rust-cli-close --strict`, and single-spawn source guard; verify all pass.
- [x] 6.5 Update Verification entries for close IDs only after exact Bats names pass; update traceability matrix, leaving unrelated IDs unchanged.

## Workflow follow-up

- Archive this change after owner-approved final review.
- Update PR #33 with final close verification and mark it ready only after the owner approves the complete issue #14 result.
- Do not close issue #14 or edit Project state during implementation.
