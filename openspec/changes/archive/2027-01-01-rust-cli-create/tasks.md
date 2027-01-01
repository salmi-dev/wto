# Tasks

## 1. Dispatch and module scaffolding

- [x] 1.1 Add a focused `src/mutate/create/` tree (`mod.rs`, `picker.rs`, `targets.rs`) with orchestration + helpers and Rustdoc.
  - Addendum (review fix): split the former monolithic `create.rs` by responsibility while preserving `crate::mutate::create::run` and behavior/argv parity.
- [x] 1.2 Wire `create` and `worktree create` in `src/cli/mod.rs` from deferred path to `mutate::create::run`.
- [x] 1.3 Narrow deferred-command assertions in `src/cli/tests.rs`: `create` no longer deferred; `close` remains deferred.
- [x] 1.4 Keep env reads centralized: `mutate::create` uses injected context (`tmux_is_active`) and shared helpers, not direct env reads.

## 2. Grammar and argument handling

- [x] 2.1 Implement leading + command-local option handling for `-y`/`--yes`, `-f`/`--force`, `--tmux`, `--no-tmux`, and `--`.
- [x] 2.2 Implement explicit target parsing (`main`, `<branch>`, `#<n>`) and omitted-target picker path.
- [x] 2.3 Reject invalid PR selectors with exact `Invalid PR selector: <target>`.
- [x] 2.4 Reject an unsupported first post-target option with exact `Unknown create option: <opt>`; after a recognized optional session flag, ignore later tokens to match the shell oracle. The shared T-GRM-05c test covers both the error and ignored-trailing-token behavior without renaming or reusing an ID.

## 3. Dependency and picker prerequisites

- [x] 3.1 Require `git` and `gh` before create target handling, including explicit target paths.
- [x] 3.2 Require `fzf` only for omitted-target picker flow.
- [x] 3.3 Implement fetch-before-picker (`git fetch origin --prune`) and continue picker flow even when that fetch fails.
- [x] 3.4 Implement open-PR listing for picker via `gh pr list --state open --limit 100` with chooser fields and `--repo` derivation parity.
  - Addendum (review fix): when sort keys tie, mirror shell `sort -r` by sorting the full chooser row (`sort_key`, target value, display/head, PR, date) descending.
- [x] 3.5 Implement picker cancel/non-zero handling as `No target selected.` with no mutation.

## 4. Target mutation paths

- [x] 4.1 Implement `create main` via shared `mutate::main_worktree::create_main_worktree`.
- [x] 4.2 Implement branch target fetch + worktree add flow with preflight existing-path refusal before fetch.
- [x] 4.3 Implement PR target flow: numeric selector, `<repo>-PR<n>` local branch, `gh pr view` head fallback `PR<n>`, sanitized `pr/<head>` path, preflight path refusal before fetch, fetch refs/pull refspec, then worktree add.
- [x] 4.4 Emit success message using created path with shell-equivalent wording and ordering.

## 5. Session behavior (D2 / D2a / D11)

- [x] 5.1 Implement session mode resolution: detached (`--tmux`), none (`--no-tmux` or implicit with `-y`), prompt (no flag and no `-y`).
- [x] 5.2 Ensure `-y` alone creates no session and performs no attach/switch.
- [x] 5.3 Ensure explicit `--tmux` creates/reuses detached session and does not attach/switch.
- [x] 5.4 Ensure explicit `--no-tmux` performs no session action.
- [x] 5.5 Ensure prompt mode uses shared prompt text `Create tmux session for this worktree?` with default no.
- [x] 5.6 Apply D11: check optional `tmux` dependency at session point-of-use; when missing after git mutation, fail with standard message and keep created artifacts (D6 no rollback).

## 6. Stream split, error text, and exits

- [x] 6.1 Keep command stdout empty; keep command messages/prompts/errors on stderr.
- [x] 6.2 Preserve step-failure wording and child-stderr-first ordering conventions.
- [x] 6.3 Ensure success exits 0 and all failures exit 1.

## 7. Tests and traceability mapping

- [x] 7.1 Add/update Rust unit tests for `mutate::create` with fake-child fixtures and fake prompter/session helpers only.
  - Addendum (review fix): add an equal-sort-key unit test pinning full-row descending tie-break ordering for picker choices.
- [x] 7.2 Add/update candidate Bats coverage for create-specific behavior without inventing/reusing incorrect IDs.
- [x] 7.3 Map create grammar/delegation/layout coverage to existing IDs (for example T-GRM-05*, T-DEL-03*/04*/05*, T-LAY-04*/05*, create portions of D2/D2a IDs).
- [x] 7.4 Keep mixed-ID status truthful during this slice:
  - `T-DEL-02c` remains planned until `close` portion lands;
  - `T-TTY-05a` remains planned until all listed command portions (including `close`) land;
  - `T-DEL-07b/c/d` and `T-STR-04c` remain planned in proposal state and only move when all applicable `new`+`create` evidence is complete in apply;
  - `T-DEL-06c` remains treated as shell-characterization mixed behavior text, not a standalone Rust-completion claim for this slice.

## 8. OpenSpec deltas and validation

- [x] 8.1 Maintain capability deltas in this change:
  - `openspec/changes/rust-cli-create/specs/rust-cli-dispatch/spec.md` (remove `create` from deferred list)
  - `openspec/changes/rust-cli-create/specs/rust-cli-create/spec.md` (new capability)
- [x] 8.2 Run `openspec validate rust-cli-create --strict` and resolve strict findings.
- [x] 8.3 Keep bounded scope explicit: this slice implements `create` only; `close` remains deferred.

## 9. Working-log update

- [x] 9.1 Append `.work/gh-14/LOG.md` with this apply-step implementation and validation evidence for the `create` slice (keeping `close` deferred).