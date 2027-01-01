# Tasks

## 1. Module scaffolding and dispatch wiring

- [x] 1.1 Add `src/mutate/tmux.rs` and a reusable session helper module (for example `src/mutate/session.rs`), with Rustdoc (`//!` and `///`) on public modules/items. Result: added `src/mutate/tmux.rs` and `src/mutate/session.rs` with focused module docs; wired test modules under each.
- [x] 1.2 Add `tmux_is_active: bool` to `cli::Context`, derived from `TMUX` in `main::context_from_env`. Result: `main::context_from_env` now sets `tmux_is_active` from non-empty `TMUX`; test contexts default to `false`.
- [x] 1.3 Wire `tmux` and `worktree tmux` dispatch arms in `src/cli/mod.rs` from deferred path to the new mutate entry point, threading `ctx.tmux_is_active`. Result: both dispatch tables call `tmux_outcome`, which threads `ctx.tmux_is_active` into `mutate::tmux::run`.
- [x] 1.4 Keep env reads centralized: no `std::env::var_os` calls inside `mutate` command modules. Result: env read is only in `main`; mutate modules rely on explicit inputs and shared helpers.
- [x] 1.5 Narrow deferred-command assertions in `src/cli/tests.rs`: `tmux` is no longer deferred; `new`/`create`/`close` remain deferred. Result: deferred table updated; added explicit `tmux_is_not_deferred_in_either_namespace` test.

## 2. Selector and picker behavior

- [x] 2.1 Implement explicit selector resolution for `main`, `#<n>`, and `<branch>` with shell-equivalent unmatched error `No matching worktree for: <selector>` (R-GRM-06). Result: implemented in `session::select_worktree_path`; unmatched selector returns exact error text.
- [x] 2.2 Implement omitted-selector tmux picker with `fzf` prompt `tmux> ` and session/worktree rows, matching shell cancellation behavior (`No tmux target selected.`) (R-DEL-05). Result: implemented in `mutate::tmux` (`tmux_choices` + `fzf` invocation with `--prompt=tmux> `); non-zero picker exits produce exact cancel message.
- [x] 2.3 Ensure explicit selector path never invokes `fzf` (R-DEL-05). Result: selector flow bypasses picker entirely; asserted in Rust unit tests and candidate Bats coverage.
- [x] 2.4 Preserve defensive `Invalid tmux target.` failure for unrecognized picker row kind. Result: unknown picker kind maps to exact defensive error.

## 3. Reusable session primitives (for later new/create/close)

- [x] 3.1 Implement path-identity session lookup (`tmux list-sessions -F '#S\t#{session_path}'` + canonical-path compare fallback), reusable by later mutating commands. Result: `session::session_for_path` with canonical-or-self identity.
- [x] 3.2 Implement session naming/numbering primitives from R-LAY-07 (`100+` main class, `200+` non-main, labels `Main`/`PR#<n>`/branch/basename). Result: `tmux_label` + `next_tmux_number` class/range logic added and tested.
- [x] 3.3 Implement detached session creation primitive (`tmux new-session -d -s <name> -c <path>`), reusable by later commands. Result: `resolve_or_create_for_path` issues detached `new-session` through shared runner.
- [x] 3.4 Implement attach-or-switch primitive (`attach-session` when `TMUX` unset, `switch-client` when set), reusable by later commands. Result: `session::attach_or_switch` uses explicit `tmux_is_active` input.

## 4. Dependency, stream, and exit semantics

- [x] 4.1 Ensure missing tmux dependency reports `Missing dependency: tmux. Run 'wto version' to check dependencies.` before session mutation paths (R-STR-04). Result: explicit checks in both selector and picker execution paths.
- [x] 4.2 Ensure command messages/prompts are stderr-only with empty stdout (R-STR-01) and success/failure exits are 0/1 (R-STR-02). Result: tmux outcomes keep stdout empty; errors/summaries on stderr; success/failure 0/1.
- [x] 4.3 Keep all process invocations argv-only through the shared process runner (`src/process/runner.rs` as sole spawn point). Result: all git/tmux/fzf calls are `ProcessInvocation` + `run_process`/`run_step`; no direct process spawning.
- [x] 4.4 Match shell stream policies per invocation kind: capture stdout for list/picker parse paths, suppress output for shell-silent probes, and inherit stderr where shell leaves child stderr visible. Result: list/picker paths capture parse stdout; silent probes use `OutputStream::Null`; attach/switch/new-session keep inherited stderr.

## 5. Tests (reuse existing IDs only; do not create new IDs)

- [x] 5.1 Add/update Rust unit tests for `mutate::tmux` and session primitives: selector routing, picker kind routing, path-match reuse, naming/numbering, attach/switch branching, and dependency/cancel failures, using recording fakes (`tmux`, `fzf`). Result: added `src/mutate/tmux/tests.rs` and `src/mutate/session/tests.rs` with fake-child and recording stub coverage.
- [x] 5.2 Cover Rust tmux naming parity using existing planned ID T-LAY-07b only (no new ID, no broader claim), with recording tmux stub semantics. Result: added `test/rust_candidate_worktree_tmux.bats` test `T-LAY-07b ...` covering main/non-main naming and classed increments, including main-class `100 -> 101`; updated signed `rust-parity-layout-naming` + traceability row to mark T-LAY-07b existing.
- [x] 5.3 Extend exact existing behavior mappings (without creating IDs):
  - T-GRM-06a behavior extended from close-selector resolution to explicit tmux selectors;
  - T-GRM-06b behavior extended from unmatched close selector to unmatched explicit tmux selector;
  - T-DEL-05b behavior extended from create/close picker cancel to tmux picker cancel;
  - T-DEL-05c behavior extended from explicit selector bypassing fzf in create/close to explicit selector bypassing fzf in tmux.
  Result: covered by supplemental candidate-only tests in `test/rust_candidate_worktree_tmux.bats` with descriptive names (no reused contract IDs in those test names); canonical ID ownership remains in shared characterization baselines.
- [x] 5.4 Keep T-DEL-06c as shell-characterization baseline in this slice (it still mixes create `--tmux`); do not claim a full Rust-candidate T-DEL-06c pass until deferred create/close behavior lands. Result: candidate coverage uses descriptive standalone tmux routing checks only (no T-DEL-06c reuse in candidate test names); no full mixed-ID claim.
- [x] 5.5 Keep session behavior asserted through recording stubs and unit-level fakes (aligned with T-DEL-06b baseline constraints), never a real tmux server. Result: Rust tests use fake-child + tracked `test/stubs/{tmux,fzf}` only.

## 6. OpenSpec + validation

- [x] 6.1 Add capability delta files:
  - `openspec/changes/rust-cli-tmux/specs/rust-cli-dispatch/spec.md` (remove tmux from deferred list)
  - `openspec/changes/rust-cli-tmux/specs/rust-cli-tmux/spec.md` (new capability)
  Result: both delta files present in the change.
- [x] 6.2 Run `openspec validate rust-cli-tmux --strict` and fix any strict-validation findings. Result: passing (`Change 'rust-cli-tmux' is valid`).
- [x] 6.3 Keep bounded scope explicit in final notes: `new`/`create` session-flag wiring and `close` kill ordering (D2/D7) remain deferred to later slices. Result: scope remains standalone tmux + reusable primitives only; `new`/`create`/`close` behavior unchanged.
