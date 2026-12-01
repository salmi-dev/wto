# Proposal

## Why

`wto new` always branches from the repository's detected default branch. Teams that integrate work on another long-lived branch (for example `next`) must create the worktree and branch by hand. Issue #5 asks for `wto new <branch> --from <origin-branch>` while keeping today's default behavior.

## What Changes

- Add an optional `--from <branch>` option (also `--from=<branch>`) to `wto new` and `wto worktree new`, naming the `origin` branch the new branch starts from.
- When `--from` is omitted, keep using the detected default branch exactly as today.
- Fail before any fetch, worktree, or push step, with a clear message, when the `--from` value is empty, not a valid branch name, or does not exist on `origin`.
- Keep the existing push-to-origin and upstream-tracking behavior for the new branch unchanged.
- Update `wto --help`, `wto agent` guidance, and `README.md` to document `--from` and the default.
- Add Bats tests for explicit and default source-branch selection and for the error cases.

Not changing: source selection for `create`, `close`, or any other command; push/upstream behavior of `new`; default-branch detection.

## Capabilities

### New Capabilities
- `new-branch-worktree`: behavior of `wto new` (and `wto worktree new`) when creating a new branch, its worktree, and its pushed upstream, including how the starting branch is selected.

### Modified Capabilities
<!-- None: the repository has no existing OpenSpec specs. -->

## Impact

- `wto`: `usage()`, `cmd_agent()`, `cmd_new()` argument parsing, and `create_new_branch_worktree()`.
- `README.md`: usage list and the paragraph describing `new`.
- `test/wto.bats`: help assertion for `new` usage plus new tests extending the existing local fixture.
- No new dependencies. `mise.toml` is untouched.
