# Design

## Context

`cmd_new` (`wto`) parses leading options, takes one positional branch, then accepts at most one trailing `--tmux`/`--no-tmux` via `${2}`; any other trailing token is an error. `create_new_branch_worktree` resolves `default_branch`, fetches `refs/heads/<default>` from `origin`, runs `git worktree add -b <branch> <path> origin/<default>`, then pushes with `-u`. `worktree new` dispatches to the same `cmd_new`, so both entry points share the change. `test/wto.bats` already has a local `make_managed_repo` fixture (bare origin plus managed `.bare` layout) that new tests extend.

## Goals / Non-Goals

**Goals:**
- Parameterize the source branch of `create_new_branch_worktree`, defaulting to `default_branch`.
- Parse `--from` in the same places existing options are accepted, including combined with `--tmux`/`--no-tmux`.
- Validate the source up front and give a clear error.

**Non-Goals:**
- Accepting tags, commit SHAs, or local-only branches as the source.
- Stripping an `origin/` prefix or other ref normalization.
- Changing default-branch detection, push/upstream behavior, or other commands.

## Decisions

- **Source is an `origin` branch name only.** Matches the issue wording ("origin branch") and the existing fetch refspec `+refs/heads/<name>:refs/remotes/origin/<name>`. Alternative of arbitrary refs rejected: it would need a different fetch path and widens scope.
- **Option forms.** Support `--from <branch>` and `--from=<branch>`, in the leading option loop and after the branch. Replacing the single `${2}` check with a small loop over trailing options is required so `--from` can be combined with `--tmux`/`--no-tmux`; unknown trailing options still fail with `Unknown new option: <arg>`.
- **Validation order.** Reuse the existing `check-ref-format --branch` for the `--from` value, and check existence with `git ls-remote --exit-code --heads origin refs/heads/<from>` (an exact ref, so a nested `feature/<from>` is not a match) (the same style as the existing remote-branch-exists check) before the fetch step, so failures leave nothing behind. Only `ls-remote` exit status 2 (ref absent) is reported as `Source branch not found on origin: <from>`; any other status is reported as `Could not verify source branch '<from>' on origin (exit N)` without echoing git's output or the remote URL. When `--from` is omitted, `default_branch` is resolved as today.
- **Variable naming.** Rename the local `remote` in `create_new_branch_worktree` to a source-branch name and pass the optional value as a third positional argument; step labels change from "default branch" to "source branch" in the fetch message only when needed for accuracy.
- **Tests.** Bats tests extend the existing `make_managed_repo` fixture with an origin `next` branch at a different commit, run `wto new` with `--no-tmux`, and assert the new branch's commit equals `origin/main` or `origin/next` and that error cases create nothing. The fixture sets `origin/HEAD` so default-branch detection stays local (no `gh`).

## Risks / Trade-offs

- [Extra fixture state for a second origin branch] → Extend the existing `make_managed_repo` fixture with a small helper that adds `next` and sets `origin/HEAD`, keeping tests local (no network, no `gh`).
- [Generalizing trailing option parsing could change which invalid inputs error] → Keep the same `Unknown new option` error and add a test for it.
- [Branch names beginning with `-` or equal to `--from` as positional] → Existing `--` handling retained; no new behavior.
