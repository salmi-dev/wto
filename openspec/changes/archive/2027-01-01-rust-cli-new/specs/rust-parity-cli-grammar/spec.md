# Spec Delta

## MODIFIED Requirements

### Requirement: R-GRM-04 New grammar
`new` SHALL accept `[-y] <branch> [--from <origin-branch>|--from=<origin-branch>] [--tmux|--no-tmux]` with options before or after the branch name, SHALL prompt for the branch when omitted (stdin), SHALL fail with `Unknown new option: <opt>` for other trailing options, and SHALL fail with `--from requires a branch name.` for a missing or empty `--from` value. `--from` semantics SHALL satisfy the existing `new-branch-worktree` capability. The explicit session flags keep the shell spelling `--tmux`/`--no-tmux` in Phase 1 (spelling only: they are accepted by the grammar). D2 (R-DEL-07) governs that `-y` does not implicitly create a session, and the owner-approved clarification D2a governs the flags: `--tmux` explicitly creates a detached session (also under `-y`), `--no-tmux` suppresses session creation, and with neither flag the interactive prompt is retained with default no.

Status: BASELINE for grammar. Session semantics are D2 (`-y` alone creates no session) and D2a (OWNER CLARIFICATION: explicit `--tmux`/`--no-tmux` and the retained prompt), verified through R-DEL-07 as T-DEL-07b, T-DEL-07c, and T-DEL-07d (planned #14).

Verification:
- T-GRM-04a · existing · "new without --from starts from the default branch and pushes it"
- T-GRM-04b · existing · "new --from starts from the selected origin branch and pushes it"
- T-GRM-04c · existing · "new accepts --from=<branch> and --from before the branch name"
- T-GRM-04d · existing · "worktree new accepts --from"
- T-GRM-04e · existing · "new --from rejects a missing, empty, or invalid value without creating anything"
- T-GRM-04f · existing · "new still rejects unknown trailing options"
- T-GRM-04g · existing · "T-GRM-04g omitted new branch prompts on stderr and reads stdin on the Rust candidate"

#### Scenario: Unknown trailing option
- **WHEN** the user runs `wto new feat/x --bogus`
- **THEN** the command fails with exit 1 and stderr contains `Unknown new option: --bogus`
