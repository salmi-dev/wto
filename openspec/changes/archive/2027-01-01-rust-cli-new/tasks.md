# Tasks

## 1. Dispatch and module scaffolding

- [x] 1.1 Add `src/mutate/new.rs` with Rustdoc and focused command orchestration.
- [x] 1.2 Wire `new` and `worktree new` in `src/cli/mod.rs` from deferred path to `mutate::new::run`.
- [x] 1.3 Narrow deferred-command assertions in `src/cli/tests.rs`: `new` no longer deferred; `create` and `close` remain deferred.
- [x] 1.4 Keep env reads centralized: `mutate::new` must consume injected context (`tmux_is_active`) and not read process env directly.

## 2. Grammar and argument handling

- [x] 2.1 Implement leading + command-local flag combination for `-y`/`--yes` and `-f`/`--force` per R-GRM-02.
- [x] 2.2 Implement `--from <branch>` and `--from=<branch>` parsing; reject missing/empty values with `--from requires a branch name.`
- [x] 2.3 Implement `--` termination and unknown trailing option rejection (`Unknown new option: <opt>`).
- [x] 2.4 Implement omitted-branch prompt (`New branch`) on stderr with stdin read semantics from `mutate::prompt`.

## 3. Pre-mutation safety checks and dependencies

- [x] 3.1 Require `git` dependency before mutation (`Missing dependency: git. Run 'wto version' to check dependencies.`).
- [x] 3.2 Validate target branch via `git check-ref-format --branch`; reject invalid names.
- [x] 3.3 Reject existing target path before fetch/worktree/push.
- [x] 3.4 Reject existing local branch and existing remote branch before mutation.
- [x] 3.5 Validate explicit source branch format and remote existence (`Source branch not found...` vs `Could not verify source branch ... (exit N).`).
- [x] 3.6 Resolve default source branch through shared `mutate::main_worktree::default_branch` when `--from` is omitted.
- [x] 3.7 Apply D11: check optional `tmux` dependency at session point-of-use (not as a global pre-mutation gate for `new`/`create`).

## 4. Git delegation and failure model

- [x] 4.1 Implement mutation order exactly: fetch source -> worktree add new branch -> push upstream.
- [x] 4.2 Keep all child invocations argv-only via shared process runner (`src/process/runner.rs`).
- [x] 4.3 Preserve D6 behavior: failed push reports failed step and leaves created local branch + worktree.
- [x] 4.4 Preserve stderr ordering: child stderr first (when captured), then wrapper `error` line.
- [x] 4.5 For requested session actions, if `tmux` is missing after completed git mutation, report missing dependency and retain created artifacts (D11 + D6).

## 5. Session behavior (D2 / D2a) for `new`

- [x] 5.1 Implement mode resolution for `--tmux`, `--no-tmux`, and no flag.
- [x] 5.2 `-y` without explicit session flag performs no session creation.
- [x] 5.3 Explicit `--tmux` creates/reuses session detached with no attach/switch.
- [x] 5.4 Explicit `--no-tmux` performs no session action.
- [x] 5.5 No flag and no `-y` prompts `Create tmux session for this worktree?` (default no); `y/yes` creates then attach/switches; empty/EOF/n/no/other decline.
- [x] 5.6 Attach vs switch uses injected `tmux_is_active` and shared `session` primitives.

## 6. Stream split, exits, and non-interactive behavior

- [x] 6.1 Ensure command-level stdout stays empty; prompts/progress/results/errors are stderr-only.
- [x] 6.2 Ensure success exits 0 and all failures exit 1 (no panic/exit 2 paths).
- [x] 6.3 Ensure explicit non-interactive invocation (`new -y <branch>`) needs no prompt/picker/session prompt.

## 7. Tests (existing IDs plus one approved new ID)

- [x] 7.1 Add/update Rust unit tests for `mutate::new` with fake-child + fake-prompter only (no real git/gh/tmux/fzf/network).
- [x] 7.2 Add/update candidate Bats coverage for `new` behavior without reusing unrelated IDs.
- [x] 7.3 Map grammar coverage to existing IDs: T-GRM-04a–g and the `new` portion of T-GRM-02b/02c/02d.
- [x] 7.4 Map delegation/safety coverage to existing IDs: T-DEL-01b, `new` portion of T-DEL-02c (keep status planned until `create`/`close` portions also land), T-SAF-05e, T-SAF-06a.
- [x] 7.5 Map session behavior coverage to existing IDs: T-DEL-07b, T-DEL-07c, T-DEL-07d.
- [x] 7.6 Map terminal/stream coverage to existing IDs: `new` portion of T-TTY-05a, T-STR-01b, T-STR-02a.
- [x] 7.7 Add `T-STR-04c · planned #14`: `new -y <branch> --tmux` with tmux absent after git mutation reports missing dependency and retains created branch/worktree; note `create` extension remains planned for its later slice.

## 8. OpenSpec deltas and validation

- [x] 8.1 Keep capability deltas in this change current:
  - `openspec/changes/rust-cli-new/specs/rust-cli-dispatch/spec.md` (remove `new` from deferred list)
  - `openspec/changes/rust-cli-new/specs/rust-cli-new/spec.md` (new capability)
- [x] 8.2 Add parity requirement deltas for approved D11 clarification:
  - `openspec/changes/rust-cli-new/specs/rust-parity-terminal-io/spec.md` (R-STR-04)
  - `openspec/changes/rust-cli-new/specs/rust-parity-safety/spec.md` (R-SAF-06)
  - `openspec/changes/rust-cli-new/specs/rust-parity-decisions/spec.md` (R-DEC-01, R-DEC-02, R-DEC-04)
  - `openspec/changes/rust-cli-new/specs/rust-parity-traceability/spec.md` (R-TRC-04 matrix updates)
- [x] 8.3 Run `openspec validate rust-cli-new --strict` and resolve strict findings.
- [x] 8.4 Keep bounded-scope notes explicit: this slice implements `new` only; `create` and `close` stay deferred.

## 9. Tracker hygiene for this change

- [x] 9.1 Append `.work/gh-14/LOG.md` with proposal/apply revision notes and validation evidence.
- [x] 9.2 Update `PLAN.md` to record D11 as owner-approved-in-conversation clarification; leave issue trackers and `todo.txt` unchanged.