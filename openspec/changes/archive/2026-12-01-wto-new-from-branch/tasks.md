# Tasks

## 1. Source-branch selection in `wto new`

- [x] 1.1 Parameterize `create_new_branch_worktree` with an optional source branch (default `default_branch`), validate it with `check-ref-format` and `ls-remote --exit-code --heads origin` before any fetch/worktree/push step, and verify a missing source fails with a message naming the branch and creates nothing
- [x] 1.2 Parse `--from <branch>` / `--from=<branch>` in `cmd_new` before and after the branch name, allow combining with `--tmux`/`--no-tmux`, error on a missing value, keep `Unknown new option` for other tokens; verify via `sh -n wto` and `shellcheck wto`
- [x] 1.3 Add Bats tests in `test/wto.bats` with a local origin fixture covering: default source (`origin/main`), explicit `--from next`, `--from=next` and leading position, `--from` with `--no-tmux`, missing-branch error, unreachable-origin error (not reported as not-found), missing-value error, unknown option error, and push/upstream of the new branch; verify `bats test` passes

## 2. Documentation

- [x] 2.1 Update `usage()` (`new [-y] <branch> [--from <branch>]` and the `worktree new` line) and `cmd_agent()` in `wto`, and update the help assertion in `test/wto.bats`; verify `WTO_COLOR=never ./wto --help` and `./wto agent` show the option and `bats test` passes
- [x] 2.2 Update the `new` usage line and paragraph in `README.md` to describe `--from` and the default-branch fallback; verify the text matches `--help`

## 3. Integration check

- [x] 3.1 Run `sh -n wto`, `shellcheck wto`, `WTO_COLOR=never ./wto --help`, `WTO_COLOR=never ./wto version`, `bats test` (mirroring `.github/workflows/ci.yml`) and `openspec validate wto-new-from-branch --strict`; verify all pass

## Workflow follow-up

- Archive the change after user approval, then commit with a Conventional Commit referencing `#5`, push, and open a draft PR containing `Closes #5`.
