# wto Rust rewrite — authoritative plan

Status: **authoritative plan of record** for the `salmi-dev/wto` Rust rewrite. Last updated 2027-01-01, revision 25: the owner accepted the partial shell/Rust performance baseline from PR #34; issue #15 is closed as completed and Project #15 is Done/Delivered. Child elapsed/spawn metrics are unavailable without `strace`, and first-TUI-frame is not measured without a PTY helper; picker timing is a stub-backed proxy. Parent elapsed samples use GNU `date +%s%N` wall-clock timestamps, not a monotonic clock. No budgets or tuning were added; #22 remains the later budget gate after #19/#21. Project #16 is Ready for the Phase 1 gate. Mutating parity (#14, PR #33) is Done/Delivered. Rust CI passed both jobs; local verification passed 311 Rust tests and 183 shell/Rust-candidate Bats tests with PTY support. Project #14 is Done/Delivered; #15 baseline evidence is collected at `openspec/changes/archive/2027-01-01-shell-rust-performance-baseline/artifacts/` and is a local partial baseline accepted by the owner with caveats; Project #15 is Done/Delivered, because this host lacks `strace` child metrics and a PTY helper for `first-tui-frame`. The parent elapsed samples use GNU `date +%s%N` wall-clock timestamps (not a monotonic clock), so system clock adjustments can affect an individual sample. Revision 18 recorded owner-approved clarification D11 (optional tmux dependency for `new`/`create` is checked at point of use; if missing after successful git mutation, report missing dependency and keep artifacts per D6), resolving OQ-DEP-1 with no new divergence. Revision 17: read-only Rust parity merged in PR #32 and issue #13 closed as completed. Issues #8–#13 are closed (PRs #27–#32); #13 covers all assigned read-only test IDs, and both Rust CI jobs passed. Local verification passed 144 Rust unit tests, 83 candidate-focused Bats tests, and the 150-test shell suite (with `WTO_PTY_SCRIPT` set on this host because `script` is absent from PATH). Project #13 is Done/Delivered; #14 is Ready with no remaining blockers. The #14 PTY mutation tests are now verified locally through the existing `script` override, including T-DEL-07d and T-SAF-02d. The pre-existing `sd-wto-main` changes remain untouched. Revision 12: a final-review accuracy fix made the D8a/DIV-D8a shell-side description precise (the shell escapes only backslash, quote, tab, and CR, emits other representable controls raw, cannot reliably preserve an embedded newline, and has no NUL counterpart; the contract uses the canonical short forms; the owner-approved Rust behavior is unchanged) and added planned shell characterization T-JSN-04c (#10, documentation only). Revision 11: the owner approved, in the working conversation, the recommendation for OQ-JSON-1, recorded as the clarification D8a (JSON strings keep the short escapes `\\`, `\"`, `\t`, `\r`, `\n`, and every other control character U+0000–U+001F is encoded as lowercase `\u00xx`; D8 itself remains the owner-approved text-fidelity decision and is not conflated with D8a); no open question remains. Revision 10 recorded the OQ-SAF-1 recommendation as the clarification D1a (the interactive risky-close prompt is retained unchanged; D1 itself remains the owner-approved `-y` safety decision and is not conflated with D1a); revision 9 recorded the OQ-SES-1 recommendation as the clarification D2a, D2 itself remaining the exact directive; revision 8 recorded the owner's approval of D3–D10 "as recommended", following revision 7's D1 approval and D2 directive: `new`/`create -y` does not implicitly create a session); the setup changes were committed and pushed to `origin/next` from a separate sibling worktree. Those conversation approvals (D3–D10, D1a, D2a, and D8a) had not been recorded on the issue #8 tracker when revision 12 was written; the owner recorded them with the full parity contract sign-off in a comment on #8 (2026-12-22T06:55:28Z), and #8 was closed as completed (2026-12-22T07:27:18Z) (no open question remains: OQ-SAF-1 is resolved by D1a, OQ-SES-1 by D2a, and OQ-JSON-1 by D8a). Phase 1 retains `tmux` as the session tool. Rex support and Windows support are post-cutover follow-up features (§6.1), not Phase 1 scope; the Rex-replaces-tmux wording of revision 6 was a mistaken assumption and is withdrawn. Revision 2 reconciled the owner directive to isolate the rewrite from existing shell workflows; revision 1 added the `next` integration-branch policy.

- This file is the single source of truth for implementation. If it disagrees with a raw artifact in `.work/` or `.temp/`, this file wins. Raw advisor and council reports stay in `.work/` and are referenced below rather than copied.
- GitHub tracking already exists: [Project #3 "wto Rust rewrite"](https://github.com/orgs/salmi-dev/projects/3), milestones P1–P6, and issues #8–#26 (mapping in §7). A local view of those issues is in root `todo.txt`, in standard todo.txt format for Tuxedo (§8.1).
- **D1 is owner-approved:** `close -y` alone does not authorize abandoning dirty/unpushed work; it fails without mutation, and explicit `-f` is the force. The interactive confirmation without `-y` or `-f` is retained unchanged by the separate owner-approved clarification **D1a** (approved in conversation; recorded in the owner's sign-off comment on #8): a risky close prompts `Abandon this worktree anyway?` (default no). **D2 is an owner directive** (§6): `new`/`create -y` does not implicitly create a session (D2 is only that exact directive); the owner-approved clarification **D2a** (approved in conversation; recorded in the sign-off comment on #8) covers explicit `--tmux`/`--no-tmux` and the retained prompt. Phase 1 retains `tmux`; Rex support and Windows support are post-cutover follow-ups (§6.1). **D3–D10 are owner-approved as recommended** (recorded in the owner's sign-off comment on issue [#8](https://github.com/salmi-dev/wto/issues/8)). Clarifications **D8a** (JSON control-character escaping) and **D11** (optional tmux dependency timing for `new`/`create`: check at session point of use; no rollback of completed git state) are owner-approved in conversation and tracked in this plan/spec revision. No open question remains (including OQ-DEP-1 resolved by D11). Tracker state (read-only check, 2027-01-01): #8–#14 are closed. PR #33 merged all #14 mutating commands and parity evidence; Project #14 is Done/Delivered, and #15 has local partial baseline evidence pending owner review; tracker status remains unchanged in this branch because child metrics (`strace`) and interactive first-TUI capture (PTY helper) are unavailable on this host. See §6 and §11.

Labels: **[F]** fact verified in the repo, a live read-only GitHub query, or a cited note · **[P]** planner proposal · **[A]** assumption or unknown · **[D]** preserved dissent · **[O]** owner directive.

## 0. Source artifacts (kept in `.work/` and `.temp/`, not copied here)

| Artifact | What it contributes |
|---|---|
| `.work/rust-rewrite-final-plan.md` | Planner synthesis: phases, decisions register, issue set, dissent. This PLAN.md carries it forward. |
| `.work/rust-rewrite-council-brief.md` | Council scope, the user's phase order, and non-scope. |
| `.work/advisor-{architecture,compatibility,integrations,quality-release,adoption,skeptic}.md` | Six independent advisor reports (raw). |
| `.temp/rust-rewrite-planner.md` | Planner's checks of disputed facts against `wto` and `test/wto.bats`. |
| `.work/project-execution-report.md`, `.temp/project-execution-audit.md` | What was actually created on GitHub (Project #3, milestones, issues #8–#26, fields, views). |
| `.temp/next-branch-plan-update.md` | Log of the branch-policy updates (revisions 1 and 2): workflow and ruleset facts checked, commands run, and the workflow-isolation recommendation. |
| `todo.txt` (repo root) | Execution artifact: one standard todo.txt line per GitHub issue #8–#26 (§8.1). |
| `.temp/tuxedo-format-research.md` | Scout research on the Tuxedo/todo.txt format used for `todo.txt`. The file was not present in this checkout on 2026-12-22. Its finding (standard todo.txt) was cross-checked against the Tuxedo README (§8.1). |
| `.temp/council-research.md`, `.work/council-model-allocation-balanced.md` | GitHub Projects best-practice guidance, plus the model and data-policy disclosure. |

## 1. Scope and non-scope

- **Scope [F, brief]:** rewrite `wto` from scratch in Rust, in the user's phase order:
  1. Delegated parity.
  2. Purpose-based libraries plus an app.
  3. Replace system/tool calls with Rust libraries.
  4. ratatui.
  5. Performance.
  6. Council-proposed must-have phase: release, migration, and cutover.
- **Non-scope [F]:** repository issues #1, #3, #4 (open) and #2, #5 (closed). These are not rewrite work and are not in Project #3. Any behavior change they imply for the rewrite goes through the decisions register (§6).
- **Post-cutover follow-ups (not Phase 1) [O]:** Rex support and Windows support (§6.1).
- **Not asserted:** that every external call must disappear. Phase 3 is evidence-gated, and "retained with documented reason" is a valid outcome.

## 2. Branch policy: `next` integration branch

### 2.1 Policy [O]

The owner directive has three parts:
1. Create the `next` branch.
2. Update the README so the Rust rewrite stays outside the existing shell workflows (§2.2).
3. Include the final execution artifacts: this plan and root `todo.txt`.

All Rust-rewrite work, meaning every Project #3 issue (#8–#26), targets an integration branch named **`next`** until cutover.

- **Issue PRs target `next`.** PR base = `next`, never `main`. The repo's default branch is `main` [F], so `gh pr create` and the web UI default to `main`. Pass `--base next` explicitly.
- **`main` stays on the current shell `wto`** and keeps its current CI and auto-release behavior until Phase 6 sign-off (#26). No Rust code, Cargo files, harness changes, or workflow changes reach `main` before cutover.
- **One cutover merge.** `next` is merged into `main` exactly once, at the Phase 6 GA cutover (#26). That happens only after the release-workflow gate (#24), the install/upgrade/rollback gate (#25), and the Phase 5 close (#22) are signed off, and after the parity contract sign-off, which is done (the owner recorded the D2–D10 approvals and signed off the contract on #8, now closed).
- **Execution status:** the existing `sd-wto-main` worktree stays on `main` for hotfixes; `next` is checked out in the sibling `sd-wto-next` worktree. Setup changes in `.github/workflows/ci.yml`, `README.md`, `PLAN.md`, and `todo.txt` are committed and pushed to `origin/next`; `origin/main` is unchanged. Project #3's README and issue #8 recorded D1 approval; D2–D10 and the parity contract were open on GitHub at that time (historical: the later D2 directive, D3–D10 approvals, and contract sign-off were recorded on #8 on 2026-12-22, and #8 is now closed), and #14 was blocked by #10 and #13 (both open) in that historical tracker snapshot; PR #30 has since closed #10, leaving #13 as the only current blocker. The pre-existing `mise.toml` modification remains untouched and unstaged in `sd-wto-main`.

**Interpretation [P]:** the policy covers rewrite work only.
- Out-of-scope shell fixes on `main` (e.g. issues #1/#3/#4, if anyone works them) remain possible.
- Auto-release `chore(release):` commits keep landing on `main`.
- Anything that lands on `main` must be merged forward into `next` (§2.4).

If the owner instead wants a full `main` freeze, that is an owner call. It does not change any phase gate.

### 2.2 Existing workflows and the isolation change

#### 2.2.1 Current triggers after isolation (facts from `.github/workflows/`, read 2026-12-22)

On `next`, `ci.yml` now excludes pull requests whose base is `next` with `pull_request.branches-ignore: [next]`. Its existing push filter remains `main`, so shell CI runs on main pushes and PRs, but not on PRs into or pushes to `next`. The `main` branch's existing workflow remains unchanged until cutover. `auto-release.yml` and the Copilot setup workflow are unchanged.

| Workflow | Triggers [F] | PR with base `next` | Push to `next` (incl. merging a PR) | Notes |
|---|---|---|---|---|
| `ci.yml` ("CI", job "Shell validation and Bats tests") | On `next`, `pull_request.branches-ignore: [next]`; `push.branches: [main]`. `main` remains unchanged and has the same job/check name. | **Does not run** for base `next`; PRs to `main` still run the main-branch shell CI. | **Does not run.** | Tag pushes do not trigger it, because the push trigger has only a `branches` filter. The `next` exclusion leaves main's required check unchanged. |
| `auto-release.yml` ("Auto Release") | `workflow_run` on workflow **named** `CI`, `completed`; `workflow_dispatch` (`part`) | No CI run for a PR into `next`, so no `workflow_run` release run is started. | Not triggered, because pushes to `next` do not run CI. | **Main-only.** Manual dispatch from any ref still checks out `ref: main`, bumps `VERSION=` in `wto`, pushes `HEAD:main`, and publishes `./wto`. Never dispatch it "for `next`". `workflow_run` uses the default-branch workflow file, so edits to `auto-release.yml` on `next` have no effect until cutover. |
| `copilot-setup-steps.yml` (OpenSpec CLI setup, not a shell workflow) | `workflow_dispatch`. `push` and `pull_request`, each with `paths: [.github/workflows/copilot-setup-steps.yml]` and no branch filter | Runs only if the PR changes that file. | Runs only if the pushed commits change that file. | Unrelated to the rewrite and does not test `wto`. Leave untouched. |

**Rulesets [F, live read-only `gh api`, 2026-12-22]:**
- Ruleset `protect-main` (active) targets only `~DEFAULT_BRANCH` (`main`). It blocks deletion and non-fast-forward pushes, requires a PR with 1 approving review, and requires the status check **"Shell validation and Bats tests"**. Repository admins can bypass it.
- No ruleset targets `next`. Once created, `next` will be **unprotected** unless the owner adds a ruleset. Excluding `next` from the shell CI therefore blocks no merge into `next`.

#### 2.2.2 Isolation on `next` [O; committed to `origin/next`]

The owner-directed isolation change is committed on `next`; the `main` branch is unchanged.

| Workflow | Prepared change | Effect |
|---|---|---|
| `ci.yml` (shell CI) | On `next`, `pull_request.branches-ignore: [next]`; leave `push: branches: [main]`, the job name "Shell validation and Bats tests", and every step unchanged. | Shell CI does not run for PRs into `next` or pushes to `next`. PRs into `main` and pushes to `main` still run shell CI. The required check on `main` is unaffected. |
| `auto-release.yml` | **No change.** Its release logic, guards, `workflow_dispatch` input, and main-only gating stay exactly as they are. | Main-only already: the job runs only for a successful `push` CI run on `main`, or a manual dispatch that releases `main`. Once shell CI stops running for `next`, no skipped Auto Release runs appear for `next` either. |
| `copilot-setup-steps.yml` | No change. | Not a shell workflow; fires only when its own file changes. |
| Dedicated Rust CI (new file, owned by **#11**) | Add it under Phase 1 issue #11, on `next`. Trigger on `pull_request` with `branches: [next]` and `push` with `branches: [next]`. **Do not name the workflow `CI`**, because Auto Release's `workflow_run` listens for a workflow named `CI`. Use a job name other than "Shell validation and Bats tests". It must not touch `auto-release.yml`. | `next` regains automated CI, including push CI, which today's shell CI never had for `next`. |

**Explicit consequence: `next` has no automated CI until #11 merges.** The legacy shell CI does not run automatically on PRs into `next` or pushes to `next`; #11's dedicated Rust CI fills this gap when it lands on `next`. For that window:
- **#11 merges before any Rust implementation.** The dependency graph already enforces this: #12 depends on #11, and #13–#16 depend on #12 directly or indirectly.
- **Recommended order:** merge #11 into `next` first, or as early as practical.
- **Every PR merged into `next` before #11 has to attach local validation output to the PR description.** That validation is `sh -n wto`, `shellcheck wto`, `bats test`, plus the help/version smoke test, run with the `mise.toml` tool versions. The likely PRs in this window are #8 (contract docs), #9 (harness), and #10 (characterization).
- **#11's workflow also runs the shell oracle** [P]: `sh -n wto`, `shellcheck wto`, the help/version smoke test, and the Bats harness against shell `wto`. This keeps "shell path unchanged and green on `next`" automated without the legacy CI. Once #9 lands, the harness also runs against the Rust binary.

**Landing and verification:** the filter and README change are committed on `next`, not `main`. This avoids a main push and its Auto Release side effect. [A] The actual GitHub event behavior has not been verified with a throwaway PR; once practical, open a throwaway PR into `next` and confirm that no "CI" run and no "Auto Release" run appear. For `pull_request`, GitHub evaluates the workflow from the PR's merge ref, which contains `next`'s filtered `ci.yml`. Close the PR without merging.

**README text committed alongside the `ci.yml` filter [O]:** the README says the legacy shell CI runs on pushes to `main` and pull requests except those into `next`; the Rust rewrite lives on `next`, has no automated CI until the separately named #11 workflow merges, and remains outside main-only Auto Release. Manual Auto Release dispatch checks out `main`. These edits are published on `origin/next`; the actual GitHub Actions event behavior still awaits a PR-based verification.

### 2.3 Consequences for implementation [P unless marked]

1. **No automated gate on `next` until #11.** After the §2.2.2 isolation change, neither PRs into `next` nor pushes to `next` run CI until #11's dedicated Rust CI lands. In that window, PRs carry local validation output (§2.2.2). After #11, its workflow runs on PRs into `next` and on pushes to `next`. Update each PR onto the current `next` before merging, so two individually green PRs do not combine into a broken `next`.
2. **Shell-oracle evidence on `next` moves to #11's workflow.** The legacy shell CI no longer validates `next`. The Phase 1 "shell path unchanged and green" evidence on `next` comes from #11's shell-oracle job (`sh -n`, ShellCheck, smoke, Bats against shell `wto`). `main` keeps its own legacy shell CI.
3. **Workflow edits made by rewrite issues land on `next`.** #11's dedicated Rust CI takes effect for PRs into `next` and pushes to `next` as soon as it merges there. The release migration (#24) takes effect for `main` only at cutover, because `workflow_run` and `workflow_dispatch` use the default-branch file.
   - **#24 must design its prerelease dry-run to work from `next`** without the existing `auto-release.yml` and without touching `main` or "latest". For example, a push/tag-triggered prerelease workflow that lives on `next`. [A] Verify GitHub's default-branch requirement for `workflow_dispatch` of new workflows when doing this.
   - Rewrite workflows must never use the workflow name `CI`. Auto Release's `workflow_run` matches on that name.
4. **Issue auto-close does not fire.** GitHub closing keywords (`Closes #N`) work only for PRs merged into the default branch. Rewrite issues merged into `next` must be closed manually, with the Project `Outcome` field set. Link PRs to issues anyway.
5. **Cutover merge triggers `main`'s release path.** Merging `next` into `main` is a push to `main`. It runs CI, and then `workflow_run` runs whatever `auto-release.yml` `main` has *after* the merge, which is #24's version. #26 must make the cutover produce exactly the intended GA release (or a deliberate guarded skip followed by explicit promotion). It must not produce an unplanned patch bump.
6. **Required check name at cutover.** `main`'s ruleset requires "Shell validation and Bats tests". The cutover PR has base `main`, so the `branches-ignore: [next]` filter does not apply to it. `ci.yml` on `next` still produces that check as long as the job keeps its name. If #26 retires or renames the shell CI job on `next` before the merge, the cutover PR cannot satisfy the check. The owner must update the ruleset as part of #26 first; using admin bypass is not the plan.

### 2.4 Sync and merge mechanics [P]

- Create `next` from current `main` (execution agent, §2.5).
- **Forward-merge `main` into `next`** whenever `main` moves (release bumps, out-of-scope shell fixes). Use a merge, not a rebase, because `next` is shared. This keeps the shell oracle on `next` identical to what users run. Validate forward-merges with #11's push CI on `next`; before #11 lands, validate them locally. The `ci.yml` filter exists only on `next`, so forward-merges do not conflict with it unless `main` edits `ci.yml`.
- Do not rebase or force-push `next`. **Never merge `next` into `main` before #26 sign-off.**
- Issue PRs into `next` may use squash merges. For the single cutover PR (`next` → `main`), use a **merge commit** so rewrite history and the revert point stay legible. The ruleset currently allows merge, squash, and rebase.
- **Rollback after cutover:** revert the cutover merge on `main`, or re-release the last shell tag. #25 rehearses the `wto-sh` legacy path.

### 2.5 Execution record

- Created local `next` from `origin/main` at `fc50e9d57c3e66ad3bb0f161165d128d7868b2b4` and initially published `origin/next` at the same commit.
- Committed the first-PR setup changes to `.github/workflows/ci.yml`, `README.md`, `PLAN.md`, and `todo.txt`, then pushed them to `origin/next`. The workflow filter excludes PRs based on `next` while retaining `push: branches: [main]` and the existing job/check name.
- Updated Project #3's README and issue #8 for owner approval of D1. D2–D10 and the parity contract were open on GitHub at that time (historical; later D2 directive and D3–D10 approvals: §6). This revision does not change the tracker: #8 and #14 stay Blocked there until the owner records the approvals and sign-off; #14's native blocked-by set was #8, #10, and #13 in that historical snapshot; #8 and #10 are now closed and #13 is the only remaining blocker.
- `auto-release.yml`, `copilot-setup-steps.yml`, unrelated issues, milestones, rulesets, and unrelated project fields were not changed. The pre-existing `mise.toml` modification was not edited, staged, or committed. `todo.txt` remains standard todo.txt syntax and `@next` context.
- Detailed local and GitHub verification is recorded in `.work/d1-approval-next-push-report.md` and `.temp/d1-approval-next-push-audit.md`.

## 3. Key facts the plan depends on (verified; details in `.temp/rust-rewrite-planner.md`)

- [F] **Shape of `wto`.** `wto` is a single POSIX `sh` file (~1,947 lines) with `VERSION=0.1.14` at `wto:6`.
  - Commands: `status` (default), `init`, `clone`, `new`, `create`, `tmux`, `version`, `close`, `agent`, plus a `worktree` alias namespace.
  - Flags: `-y`, `-f`, `--tmux`/`--no-tmux`, `--from`, `--format table|json`.
- [F] **Observable contracts.**
  - Piped `status` defaults to JSON. Piped `version` prints the bare semver.
  - JSON keys: `baseDir`, plus `worktrees[]` with `current,name,branch,remoteBranch,pr,prState,prUrl,tmuxSession,state,ahead,behind,path` (`wto:876-925`).
  - Errors print to stderr and exit 1.
  - Color is controlled by `WTO_COLOR`, `NO_COLOR`, and `TERM=dumb`. `auto` does not check for a TTY (`wto:24-36`).
  - Layout: `.bare`, `<repo>-main`, `pr/<head>`, `<ctx>/<name>`, `br/<branch>`. PR branches are named `<repo>-PR<n>`.
  - tmux sessions are named `<num>| <basedir> | <label>` (100+ for main, 200+ for others).
- [F] **Side effects.**
  - `clone` deletes local heads in the bare repo (`wto:1454`).
  - `new` pushes with `-u` and has no rollback (`wto:1199`).
  - `create` fetches `refs/pull/<n>/head` and runs `fetch --prune` before the picker.
  - `close` kills the tmux session before `worktree remove`, then runs `branch -D`.
  - `gh pr list` uses `--limit 100`.
- [F] **Safety discrepancy (D1/D2).**
  - `confirm` auto-approves when `ASSUME_YES=1`. So `close -y` on dirty or unpushed work also approves "Abandon anyway?" and removes the worktree with `--force`. This contradicts `wto agent`, which says `--force` is what abandons (`wto:214-221`, `1708-1711`, `1763-1810`). Rust fixes the `-y` behavior (D1) but retains the interactive `Abandon this worktree anyway?` prompt without `-y` or `-f` unchanged (D1a, §6).
  - Shell oracle: `new`/`create -y` without a tmux flag auto-attaches a tmux session (`wto:1513-1521`, `1580-1589`). The Rust rewrite diverges by owner directive D2: `-y` does not implicitly create a session; explicit `--tmux` (detached)/`--no-tmux` and the retained prompt (default no; `y` creates the session then attaches/switches, as in the shell) follow the D2a clarification (§6).
- [F] **Tests.**
  - `test/wto.bats` has 24 tests. None cover successful `close`, `create`, `clone`, `tmux`, `fzf`, or PR data.
  - `WTO` is hard-coded to `$REPO_ROOT/wto`, and `VERSION` is read by running `sed` on that file. The harness must be parameterized (#9); "unmodified Bats" is incorrect.
  - `openspec/specs/` covers only `new-branch-worktree`.
- [F] **CI, release, and toolchain.**
  - CI runs on Linux only (`ubuntu-latest`): `sh -n`, ShellCheck, a help/version smoke test, and Bats.
  - `auto-release.yml` patch-bumps after every green CI push to `main` and publishes `./wto` as the only asset. There are no prereleases.
  - No Rust toolchain or MSRV is declared.
  - `mise.toml` has an unrelated uncommitted change, which must be preserved.

## 4. Phase plan (user order preserved; Phase 6 is a council proposal)

All phase work lands on `next` (§2).

### Phase 1 — Delegated feature parity (first gate: contract + characterization)
- **Purpose:** a single Rust binary that delegates to `git`/`gh`/`fzf`/`tmux` through one argv-only process runner (no `sh -c`). Phase 1 retains `tmux`, as the shell oracle does. `awk`/`sed`/`mktemp` are not carried forward; `std` does that work.
- **First gate (inside Phase 1, not a "Phase 0"):** the parity contract, the decisions register, a binary-agnostic harness, and characterization tests run against the shell oracle.
- **Exit evidence:**
  - Every parity-matrix cell is either covered by a test or listed as a non-goal.
  - The harness is green against both shell and Rust; the only Bats edits are binary/version parameterization.
  - Differential runs on separate fixture copies match exit code, stdout/stderr, parsed JSON, the filesystem tree, and refs/upstreams.
  - Shell↔Rust interop works in both directions.
  - Divergences are signed off.
  - `close` destructive-path tests pass: abort, dirty, unpushed, `-y`, `-f`.
  - Baseline evidence for #15 is merged via PR #34. Owner accepted the partial baseline; issue #15 is closed and Project #15 is Done/Delivered. Child metrics and first-TUI capture remain unavailable on this host and are caveated in the artifacts.
  - The shell release path on `main` is unchanged and green.
- **#16 gate record (2027-01-01, local, NOT PASSED; change `phase1-differential-interop-gate`):**
  - Evidence added: 28 differential rows, 6 interop cells, and a divergence-guard self-test (GATE-16-01c) on separate per-side fixtures (`test/phase1_differential.bats`, `test/phase1_interop.bats`, `test/differential_helper.sh`), and a POSIX matrix audit (`test/phase1_matrix_audit.sh`, `test/phase1_audit.bats`). `jq` 1.8.1 is pinned in `mise.toml` for canonical JSON comparison.
  - Run against the Rust candidate (`target/debug/wto` 0.0.0, PTY via `WTO_PTY_SCRIPT`, because `script` is absent from this host's `PATH`): 38 of 39 new tests pass and 1 fails (the `init-plain` row). One difference, not on the divergence allowlist, causes it:
    - **Correction (tmux record of `status`):** the shell runs `tmux list-sessions` once per worktree and the candidate once. That count of read-only calls is not user-visible and no contract scenario asserts it, so only `list-sessions` calls are dropped from the `status` tmux record before comparison (every other tmux call, and the whole record of session-behavior rows, is still compared; DIV-D2 by exact per-side record); no divergence was added. The earlier 30 of 38 result counted this as a failure.
    - **F2, `init` stdout:** the shell prints git's `Initialized empty Git repository in <dir>/.bare/` on stdout; the candidate prints nothing on stdout.
  - Default shell run (`mise x -- bats test`, PTY via `WTO_PTY_SCRIPT`): 222 tests, 0 failed, 63 skipped (cross-binary and candidate-only tests skip with a reason). Candidate-selected suites (`rust_candidate_*`, `status_json_discovery`, `cli_dispatch`, `terminal_output`, `harness`): 111 passed, 0 failed. Rust: `cargo fmt`, Clippy, 311 tests, and Rustdoc pass.
  - Matrix audit (unique IDs): 160 `T-` IDs; 142 existing with a matching quoted `@test` name, 4 existing resolved by name prefix, 13 `planned` (11 `planned #8`: T-DEC-01a/01b/02a/04a/05a/06a, T-TRC-01a/01b/02a/03a/04a; 2 `planned #9`: T-DEC-03a, T-DEL-06b, which have exact-named tests in `test/harness.bats`), and 1 existing without a name or own test (T-SAF-06c). Signed `rust-parity-*` specs and the matrix were not edited. The matrix-coverage criterion is therefore **not met**.
  - Destructive `close` evidence: abort, dirty, unpushed, `-y`, `-f` are covered by `T-SAF-01a`–`01g` and `T-SAF-02*`/`T-SAF-04*` (`test/rust_candidate_close.bats`, `test/characterization.bats`) and by the gate rows `close-*`; DIV-D1 is checked by per-side expectation (exact streams and tmux record, and the candidate refusal is proven not to mutate by a before/after snapshot of tree, worktrees, refs, origin refs, and upstreams).
  - #15 baseline (`openspec/changes/archive/2027-01-01-shell-rust-performance-baseline`), caveats unchanged: child metrics and first-TUI capture unavailable on this host, picker timing is a stub proxy, parent clock is non-monotonic; no budgets or tuning (#22).
  - Criteria: matrix cells covered — not met (13 planned, 1 unnamed); separate-fixture differential runs — run, not met (F2); interop both directions — run, 6 of 6 cells pass; divergences reviewed — DIV-D1, DIV-D2, DIV-D8a checked by per-side expectation, no unlisted difference accepted, sign-off pending the owner's decision on F2; destructive close and #15 evidence linked — met; CI and shared tests — met locally. The full contract sign-off (R-DEC-05 still reads OPEN in the decisions spec while this plan records the #8 comment) remains an owner action.

### Phase 2 — Purpose-based libraries + app
- **Approach:** mechanical extraction with zero user-visible diff. The minimal split:
  - `core`: layout, naming, target parsing, status model, close-risk policy.
  - process runner: the single spawn point.
  - `git` adapter: separate read and write traits.
  - `app` use cases: no I/O to the terminal.
  - `cli`: parsing, rendering, prompts.

  `github`, `tmux`, and `picker` stay modules unless a second backend exists.
- **Exit evidence:** the Phase 1 suite is identical; libraries have fake-based unit tests; CI checks dependency direction and the single spawn point.

### Phase 3 — Evidence-gated replacement of system/tool calls
- **Approach:** start with an inventory of every external invocation, classified as retained, std, or candidate, with one ADR per boundary.
  - Retain `git` for writes and network operations, plus `gh` and `tmux`.
  - At most **one bounded read-only git slice** via `gix`/`git2`, behind a backend selector with a rollback flag.
- **Exit evidence:**
  - ADRs exist.
  - The parity matrix plus an odd-repo corpus pass on both backends.
  - Safety tests are unchanged.
  - The `version` dependency report and README match reality.
  - The license/audit gate passes.
- **Valid close:** "all retained with reasons".

### Phase 4 — ratatui
- **Scope:** TTY-only pickers for `create`, `close`, and `tmux`, replacing `fzf` for interactive selection. An optional status view requires an explicit opt-in.
  - Bare TTY `wto` stays a static table.
  - Piped, JSON, `-y`, explicit-target, and `agent` paths never enter raw mode.
- **Exit evidence:**
  - The non-interactive suite is unchanged.
  - `TestBackend` snapshots pass.
  - PTY tests cover select, filter, Esc/Ctrl-C (exit 1, no mutation, terminal restored), resize, and panic restore. The terminal is restored before tmux handoff.
  - The `fzf` role is documented.
- **Waiver:** waiving this phase requires an owner decision recorded on #20.

### Phase 5 — Measured performance
- **Approach:** take baselines in Phase 1 (#15) and re-measure after Phases 3 and 4.
  - Baseline artifacts and methodology are in `openspec/changes/archive/2027-01-01-shell-rust-performance-baseline/`. PR #34 merged two reproducible runs; The owner accepted the partial baseline; issue #15 is closed and Project #15 is Done/Delivered. Child metrics require `strace` and `first-tui-frame` requires a PTY helper, both unavailable on this host; picker timings are a stub-backed proxy. Parent elapsed samples use GNU `date +%s%N` wall-clock timestamps (not monotonic), so clock adjustments can affect a sample.
  - **Workloads:** `version`/`--help`; `status` JSON and table for 1, ~10, and ~50 worktrees with `gh` stubbed; picker and first TUI frame; local `new`/`close`.
  - `picker-create` is treated as a deterministic picker-code-path proxy with explicit caveats, not as real interactive `fzf`/TUI latency equivalence.
  - **Metrics:** p50/p95, parent vs child time, spawn count, RSS, artifact size; unavailable metrics remain explicitly marked unavailable with reasons.
  - **Budgets** are pre-registered before tuning in #22.
- **Exit evidence:** budgets met with no output drift, **or** the phase closes with no change.
- **Constraint:** destructive pre-flight checks never use a cache.

### Phase 6 (council proposal, must-have) — Release, migration & cutover
- **Why it is needed:** the shell-only release path, Linux-only CI, and the missing install, upgrade, and rollback path mean a binary cannot replace the shell without this phase.
- **Sequencing:**
  - The distribution contract (#23) runs parallel to the Phase 1 contract.
  - The release workflow and `wto-rs` prerelease track (#24, #25) run from `next` in parallel with Phases 2–5. Prereleases never become "latest".
  - **GA = the single `next` → `main` merge at #26**, after Phase 5 closes.
- **Exit evidence:**
  - `Cargo.toml` is the single version source, and the tag equals the crate version.
  - The release guards are preserved: `chore(release):` skip, main-moved skip, concurrency group, tag created by the release step.
  - Per-target archives and SHA256SUMS are published.
  - The prerelease dry-run is done.
  - Clean-runner installs pass without Rust.
  - Upgrade (shell → RC) and rollback (→ `wto-sh`) are rehearsed with no data conversion.
  - The docs list the divergences, and the RC soak, shell EOL policy, and cutover checklist (§2.3 items 5–6) are complete.
- **Optional, not GA blockers:** Homebrew/crates.io, completions, man page, SBOM/signing. Windows support is a post-cutover follow-up (§6.1).

## 5. Dependencies

- **Phase gates:** #16 (P1 gate) → #17 (P2) → #18 → #19 / #20 → #21 → #22 (P5 close) → #26 (GA).
- **Release track:** #8 → #23 → #24 (also needs #11) → #25 (also needs #16) → #26.
- **Parallelizable:** #8/#9/#11 first, then #12 (now complete via PR #31). #23 runs alongside Phase 1. #24 and #25 run alongside Phases 2–5.
- **Owner gates:**
  - D1 is approved on #8.
  - D3–D10 are approved by the owner as recommended; D2 is an owner directive; D1a, D2a, D8a, and D11 are owner clarifications. D1, D2–D10, D1a, D2a, and D8a, with the full parity contract sign-off, are recorded on #8 (owner comment, 2026-12-22T06:55:28Z), and #8 is closed. No open question remains (OQ-SAF-1 is resolved by D1a, OQ-SES-1 by D2a, OQ-JSON-1 by D8a, and OQ-DEP-1 by D11). #13 is closed (PR #32), and #14 is closed as completed via PR #33, and Project #14 is Done/Delivered. PR #34 merged #15's partial baseline; the owner accepted it with child and first-TUI metrics unavailable on this host; issue #15 is closed and Project #15 is Done/Delivered. Project #16 is Ready for the Phase 1 gate.
  - A Phase 4 waiver needs an owner decision on #20.
  - The cutover merge needs Phase 6 sign-off on #26.

## 6. Decisions register (sign-off on #8)

| ID | Decision | Approved behavior [P] | Status | Affects |
|---|---|---|---|---|
| **D1** | `close -y` on dirty/unpushed work (**safety**) | `-y` accepts the summary only and does not authorize abandoning risky work: `-y` alone fails non-zero with no mutation, and `-f` is the explicit force. D1 does not change the interactive confirmation without `-y` or `-f` (retained by D1a below). This is a documented intentional divergence. | **OWNER APPROVED** | #14 |
| D1a | Clarification of D1: the interactive risky-close confirmation | Retain the interactive confirmation unchanged. Without `-y` or `-f`, a risky close (dirty, unpushed, or no upstream) prompts `Abandon this worktree anyway?` with default no (`wto:1808`); `y`/`yes` allows the operation to proceed; `n`/`no`, an empty answer, or end of input aborts with `Close aborted.` and exit 1 without mutation. `-y` alone still fails safely on risky work without mutation (D1), and `-f` is explicit force. Resolves OQ-SAF-1. | **OWNER CLARIFICATION** (approved by the owner in the working conversation; recorded on #8; D1 itself is unchanged and is about `-y` only) | #14 (T-SAF-02d) |
| D2 | `new`/`create -y` without a session flag | **Owner directive:** `-y` does not implicitly create a session. Exactly that; D2 is only this directive, and the explicit-request and prompt semantics are the separate clarification D2a below. Shell oracle behavior (creating and attaching a tmux session under `-y`) is unchanged and recorded as an intentional divergence. | **OWNER DIRECTIVE** (recorded in the owner's sign-off comment on #8 with the #8 contract sign-off) | #14 |
| D2a | Clarification of D2: explicit session flags and the interactive session prompt | Keep the current tmux flags and prompt. `--tmux` explicitly creates a detached tmux session; `--no-tmux` suppresses session creation; with neither flag, retain the interactive prompt `Create … session for this worktree?` with default no; answering `y` creates the session and then attaches to it (switches the tmux client when already inside tmux), preserving the shell behavior (`wto:1251-1261`, `1513-1521`). `-y` alone never creates a session; explicit `--tmux` (also with `-y`) creates a detached session without attaching because the explicit flag authorizes it. Resolves OQ-SES-1. | **OWNER CLARIFICATION** (approved by the owner in the working conversation; recorded on #8; D2 remains the exact directive) | #14 (T-DEL-07c, T-DEL-07d) |
| D3 | Usage-error exit code | Keep 1 (configure clap; do not use its default of 2) | **OWNER APPROVED** (as recommended) | #13 |
| D4 | `WTO_COLOR=auto` TTY awareness | Keep shell behavior in Phase 1. [D] Compatibility prefers TTY-aware (not adopted). | **OWNER APPROVED** (as recommended) | #13 |
| D5 | Flag positions, `worktree clone`, per-subcommand `--help` | Strict superset: every valid shell invocation still works | **OWNER APPROVED** (as recommended) | #13 |
| D6 | Partial failure (rejected push, interrupted clone/close) | Preserve current behavior with no silent atomicity. Report completed steps and how to recover. | **OWNER APPROVED** (as recommended) | #14 |
| D7 | `close` tmux-kill ordering | Preserve, and revalidate session identity before killing. [D] Integrations prefers killing after removal (not adopted). | **OWNER APPROVED** (as recommended) | #14 |
| D8 | Text fidelity | Hard contract: JSON, exit codes, stream split, layout, Bats-pinned strings | **OWNER APPROVED** (as recommended) | #13 |
| D8a | Clarification of D8: JSON control-character escaping | Use the canonical short JSON escapes `\\`, `\"`, `\t`, `\r`, `\n`. Encode every other JSON control character, U+0000 through U+001F, as the escape `\u00xx` with lowercase hex digits (for example U+0001 as `\u0001`). The output is valid JSON and parsing it yields the original value. The shell oracle (`json_escape`) escapes only backslash, double quote, tab, and carriage return; it emits other representable control characters raw, cannot reliably represent or preserve an embedded newline (its line-oriented awk pipeline drops or splits it, so newline serialization as `\n` diverges from the shell's line-record behavior), and has no NUL counterpart (shell strings and paths cannot contain NUL). This is a registered divergence (DIV-D8a). Resolves OQ-JSON-1. | **OWNER CLARIFICATION** (approved by the owner in the working conversation; recorded on #8; D8 itself is unchanged) | #13 (T-JSN-04b); #10 (T-JSN-04c, shell characterization, documentation test plan only) |
| D9 | Platforms | Linux x86_64 is mandatory. macOS only once native CI passes. Windows is excluded from Phase 1 and is a follow-up after cutover (§6.1). | **OWNER APPROVED** (as recommended) | #11, #24 |
| D10 | fetch-before-picker, `gh` gating/host fallback, `--limit 100` | Preserve all three in Phase 1 | **OWNER APPROVED** (as recommended) | #13 (status `gh` enrichment), #14 |
| D11 | Clarification of optional tmux dependency timing for `new`/`create` | Optional `tmux` for requested session actions is checked at point of use. If missing after successful git mutation, fail with the standard missing dependency message and keep created git artifacts (D6 no rollback). This matches shell behavior and adds no divergence. Resolves OQ-DEP-1. | **OWNER CLARIFICATION** (approved in the working conversation; tracked in this revision) | #14 (R-STR-04, R-SAF-06, T-STR-04c planned) |
| — | Branch policy (`next`) | §2 | **[O] Owner directive, adopted** | all |
| — | Rewrite stays outside the existing shell workflows | §2.2.2: on `next`, `ci.yml` ignores PRs into `next`, a dedicated Rust CI arrives in #11, and `auto-release.yml` is unchanged | **[O] Owner directive.** Isolation edits are committed on `next`; `main` is unchanged. | #11 and all PRs into `next` |

**Approval status [O].** D1 was approved on #8. D2 is an owner directive (exact scope only). D1a (the clarification of D1 that resolves OQ-SAF-1), D2a (the clarification of D2 that resolves OQ-SES-1), D8a (the clarification of D8 that resolves OQ-JSON-1), D11 (the clarification that resolves OQ-DEP-1), and D3–D10 ("as recommended") were approved by the owner in the working conversation; D1/D2–D10/D1a/D2a/D8a were recorded in the owner's sign-off comment on #8 (2026-12-22T06:55:28Z), after which #8 was closed; this revision records D11 in plan/spec text without changing tracker state. These decisions no longer block #13/#14 implementation. **No open question remains:** OQ-SAF-1 is resolved by D1a, OQ-SES-1 by D2a, OQ-JSON-1 by D8a, and OQ-DEP-1 by D11; all remain in the specs' resolved table for traceability. Nothing on #8 is open: the recording of D2–D10, D1a, D2a, and D8a and the full contract sign-off are on the issue, which is closed.

### 6.1 Post-cutover follow-ups [O]

Owner direction, explicit. These are not decisions about Phase 1 and are not designed here; Phase 1 behavior, tests, and implementation must not assert them (non-goals NG-10 and NG-11; `rust-parity-decisions` R-DEC-06 in change `rust-parity-contract`).

| ID | Follow-up | Direction |
|---|---|---|
| FU-REX | Rex support | A future feature after cutover. Rex was only a work-session tooling choice, not a `wto` requirement. Phase 1 retains `tmux`. |
| FU-WIN | Windows support | A post-cutover feature, excluded from Phase 1. Consistent with approved D9 (Linux x86_64 mandatory; macOS only after native CI passes); Windows itself is not designed here. |

## 7. Issue set and GitHub mapping

Every PR for these issues targets **`next`**. Milestone = phase. Dependencies are native "blocked by" links (`.work/project-execution-report.md`).

| Plan # | GitHub | Title | Depends on (GitHub #) | Priority |
|---:|---|---|---|---|
| 1 | [#8](https://github.com/salmi-dev/wto/issues/8) | [P1] Rust parity contract and decisions register | — | P0 |
| 2 | [#9](https://github.com/salmi-dev/wto/issues/9) | [P1] Binary-agnostic parity harness | — | P0 |
| 3 | [#10](https://github.com/salmi-dev/wto/issues/10) | [P1] Characterize untested and destructive behavior against the shell oracle | #8, #9 | P0 |
| 4 | [#11](https://github.com/salmi-dev/wto/issues/11) | [P1] Cargo scaffold and Rust CI job | — | P0 |
| 5 | [#12](https://github.com/salmi-dev/wto/issues/12) | [P1] Process runner and error model | #11 (closed: PR #29); closed via PR #31 | P0 |
| 6 | [#13](https://github.com/salmi-dev/wto/issues/13) | [P1] Read-only parity: grammar, help/agent/version, status, base-dir discovery | #8, #9, #12 (closed); completed via PR #32 | P0 |
| 7 | [#14](https://github.com/salmi-dev/wto/issues/14) | [P1] Mutating parity: init, clone, new, create, tmux, close | #8 (closed: PR #27), #10 (closed: PR #30), #13 (closed: PR #32); completed via PR #33 | P0 |
| 8 | [#15](https://github.com/salmi-dev/wto/issues/15) | [P1] Capture performance baseline (shell vs Rust) | #13, #14; completed via PR #34 with owner-accepted partial baseline and documented caveats | P0 |
| 9 | [#16](https://github.com/salmi-dev/wto/issues/16) | [P1] Phase 1 gate: differential and interop sign-off | #10, #14, #15 | P0 |
| 10 | [#17](https://github.com/salmi-dev/wto/issues/17) | [P2] Extract purpose-based libraries + app | #16 | P1 |
| 11 | [#18](https://github.com/salmi-dev/wto/issues/18) | [P3] External-invocation inventory and per-boundary ADRs | #17 | P1 |
| 12 | [#19](https://github.com/salmi-dev/wto/issues/19) | [P3] Bounded trial: library-backed git read backend (ADR-gated) | #18 | P2 |
| 13 | [#20](https://github.com/salmi-dev/wto/issues/20) | [P4] ratatui scope ADR and non-interactive guard | #17, #18 | P2 |
| 14 | [#21](https://github.com/salmi-dev/wto/issues/21) | [P4] ratatui pickers for create/close/tmux with PTY tests | #20 | P2 |
| 15 | [#22](https://github.com/salmi-dev/wto/issues/22) | [P5] Pre-register budgets; optimize or close with no change | #15, #19, #21 | P2 |
| 16 | [#23](https://github.com/salmi-dev/wto/issues/23) | [P6] Distribution and transition contract | #8 | P0 |
| 17 | [#24](https://github.com/salmi-dev/wto/issues/24) | [P6] Release workflow migration with prerelease dry-run | #11, #23 | P1 |
| 18 | [#25](https://github.com/salmi-dev/wto/issues/25) | [P6] Preview packages, clean-runner install, coexistence and rollback rehearsal | #16, #24 | P1 |
| 19 | [#26](https://github.com/salmi-dev/wto/issues/26) | [P6] GA cutover: docs, RC soak, promotion, legacy policy (**performs the single `next` → `main` merge**) | #22, #25 | P2 |

Full goals and acceptance criteria are in the issue bodies and in `.work/rust-rewrite-final-plan.md` §5.

**Branch-policy additions to acceptance [P]:**
- #11 is the dedicated Rust CI for `next` (§2.2.2), and it merges **before any Rust implementation** (#12 onward):
  - It is a new workflow file, not named `CI`, with a job name other than "Shell validation and Bats tests".
  - It triggers on `pull_request` and `push` for `branches: [next]`.
  - It runs cargo fmt, clippy, and test, plus a shell-oracle job (`sh -n`, ShellCheck, smoke, Bats against shell `wto`).
  - `auto-release.yml` and `ci.yml` are untouched by #11.
- #8, #9, #10: if they merge into `next` before #11, the PR description carries local validation output (§2.2.2).
- #24: the dry-run works from `next` without `main`'s `auto-release.yml` (§2.3 item 3).
- #26: includes the cutover checklist in §2.3 items 5–6 and §2.4.

## 8. Project tracking (as executed; `.work/project-execution-report.md`)

- **Project:** [Project #3](https://github.com/orgs/salmi-dev/projects/3), linked to `salmi-dev/wto`. Closed Project #2 was not reused; Project #1 (sd-vpnc) was not touched.
- **Milestones:** six repository milestones P1–P6 (9/1/2/2/1/4 issues).
- **Fields:**
  - Status: Todo, Ready, In Progress, Blocked, In Review, Done.
  - Phase, Priority, Kind, Gate, Size.
  - Outcome, set on close: Delivered / Retained-with-reason / Closed-no-change / Waived-by-owner.
- **Views:** Board (P1), Table (roadmap), Blocked & decisions, Gates. The API could not set group-by or sort, so those remain UI follow-ups.
- **Current Phase 1 issue and Project #3 fields (re-read on 2027-01-01):** #8–#13 are closed; #14 is closed completed via PR #33 and Project #14 is Done/Delivered. #15 is closed completed via PR #34; Project #15 is Done/Delivered after owner accepted the partial baseline with caveats. #16 is Ready. PR #33 passed both Rust CI jobs; local validation passed 311 Rust tests and 183 Bats tests. D3–D10 remain recorded as approved on #8.
- **Closing a phase:**
  - Link the gate evidence.
  - Every item is Done, or closed with an Outcome.
  - Update the divergences register.
  - Post a project status update.
  - Close the milestone.

  Close issues **manually**, because merges into `next` do not auto-close them (§2.3 item 4).

- **Issue PR procedure [O/P]:** every issue in #8–#26 follows the same steps.
  1. Branch from the current `next`.
  2. Open the PR with `--base next` and link it to the issue.
  3. Get CI green: #11's Rust CI once it exists, otherwise local validation output in the PR (§2.2.2).
  4. Update the PR onto the current `next`, then merge it.
  5. Close the issue manually and set its Outcome.

  No issue PR targets `main`. The only `next` → `main` merge is the Phase 6 cutover in #26 (§2.1, §2.4).

### 8.1 `todo.txt` execution artifact (Tuxedo input)

Root `todo.txt` lists the 19 rewrite issues for local tracking in [Tuxedo](https://github.com/webstonehq/tuxedo).

- **Format.** It is **standard [todo.txt](https://github.com/todotxt/todo.txt)**, not a Tuxedo-specific custom format. Tuxedo's README says it "reads and writes the standard format" and uses `./todo.txt` in the current directory by default; `$TODO_FILE` and `$TODO_DIR` are also supported. Sources: `.temp/tuxedo-format-research.md` (scout note, absent from this checkout on 2026-12-22), https://github.com/webstonehq/tuxedo/blob/main/README.md, https://github.com/todotxt/todo.txt.
- **Lines.** One task per issue, in plan order: `(A|B|C) 2026-12-22 [Pn] <issue title> - GitHub #N <issue URL> [- after #…] +wto-rust +phaseN @next`.
  - Priority mapping: (A) = P0, (B) = P1, (C) = P2 (§7).
  - `+wto-rust` and `+phaseN` are todo.txt projects. `@next` is a context naming the PR target branch.
- **Closed issues are completed lines.** An issue the tracker shows closed starts with `x <completion date> <creation date>` and keeps its priority as a `pri:` tag (#8–#12 as of the read-only check on 2026-12-24); every other line is open.
- **No dependency syntax.** todo.txt has no native dependency syntax, so "after #…" and "blocked in tracker by #…" are **free text only**.
- **GitHub is authoritative.** Dependencies, status, and Outcome live in the GitHub issues and Project #3. If `todo.txt` disagrees with GitHub, GitHub wins.
- **No comment or header lines.** todo.txt has no comment syntax, so any header would be read as a task. This note lives here instead.
- **URLs.** Some clients may render `https://…` as `key:value` metadata. This is harmless.

## 9. Council findings and preserved dissent (summary; raw reports in `.work/advisor-*.md`)

- **All six advisors:** the contract and characterization come first, and a release/migration phase is a must-have.
- **Skeptic:** Phases 2, 4, and 5 are not must-haves. Phase 3 as "replace git/gh" is dangerous. GA should not wait for Phases 4/5.
  - Plan response: Phase 3 ceiling, waiver and no-change closes for Phases 4/5, and a parallel preview track.
- **Compatibility:** fix safety and flag bugs rather than copying them (adopted as D1 and D5). Prefers a TTY-aware `auto` color mode (not adopted; D4 approved as recommended: keep shell behavior).
- **Integrations:**
  - Require explicit force for automation (adopted, D1).
  - Kill tmux after removal (not adopted; D7 approved as recommended: preserve the shell order and revalidate session identity).
  - Retain `git` writes and network operations, `gh`, and `tmux`; at most one read-only slice (adopted as the Phase 3 ceiling).
- **Architecture:**
  - Up to ~7 crates. Not adopted: split only at seams that Phases 3 and 4 use.
  - Phase 4 in parallel with Phase 3. Not adopted, to keep the user's order.
  - **Preferred trunk-based development on `main` with an isolated Rust CI job over a long-lived integration branch** (`.work/advisor-architecture.md`, risk on auto-release). **Superseded by the owner's `next` directive (§2).** The concern it raised, auto-release shipping from `main`, is handled by keeping all rewrite work off `main` until cutover. Its isolated-Rust-CI idea survives in #11's dedicated workflow on `next` (§2.2.2).
- **Quality-release vs adoption:** four targets now vs Linux-first. The plan advertises only natively tested targets (D9). "Bats unmodified" is corrected to "harness parameterization only".

## 10. Data and safety risks

| Risk | Severity | Mitigation |
|---|---|---|
| `close -y` abandons dirty/unpushed work (D1) | **High** (data loss) | D1 is owner-approved: fail without mutation unless explicit `-f` is given. D3–D10 are approved (as recommended) and no longer block #14; #14's only remaining native blocker is #13; this is tracker state, not a statement that every open question blocks the whole issue. The retained interactive risky-close prompt is covered by D1a and T-SAF-02d (`planned #14`); D8a and T-JSN-04b (`planned #13`) specify the JSON control-character escaping, and T-JSN-04c (`existing`, #10) characterizes the shell oracle for control strings (raw non-newline controls, newline loss/splitting, NUL impossibility); no open question blocks any dependent behavior (R-DEC-02). #10 characterizes current behavior. Destructive tests are a Phase 1 gate. |
| `close` kills tmux before removal and runs `branch -D` | High | D7 identity revalidation. Destructive pre-flight checks never use cached state. |
| `new` push failure leaves a partial state. `clone` deletes local heads. | Medium | D6 reporting and recovery. Characterization in #10. |
| Rewrite work accidentally merged to `main` (default PR base), triggering auto-release | Medium | §2.1 explicit `--base next`. Reviewers check the base. Optional `next` ruleset. |
| `workflow_dispatch` of Auto Release while working on `next` publishes a `main` shell release | Medium | §2.2.1 hazard note. Never dispatch it for rewrite work. |
| `next` is unprotected (force-push or deletion could lose integrated work) | Medium | No force-push or rebase of `next` (§2.4). Optional `next` ruleset: a future owner choice, not assumed. |
| **`next` has no automated CI** until #11's workflow merges | Medium | Merge #11 first or early. #12 onward already depend on #11. PRs in the window attach local `sh -n`/ShellCheck/Bats and smoke output. |
| `next` breaks between green PRs | Medium | Update each PR to the current `next` before merging. #11's workflow includes push CI on `next`. |
| A rewrite workflow named `CI` would trigger Auto Release's `workflow_run` | Medium | #11 acceptance: the workflow is not named `CI` (§7). Auto Release's job also skips non-`main` runs. |
| README claims isolation that `ci.yml` does not implement | Low | The README text and the `ci.yml` filter ship in the same PR, then the throwaway-PR check verifies it (§2.2.2). |
| Isolation change landed on `main` publishes an unplanned patch release | Low | Recommended landing is the first PR into `next`. Landing on `main` is an explicit owner choice (§2.2.2). |
| Shell oracle on `next` drifts from `main` | Medium | Forward-merge `main` into `next` (§2.4). |
| Cutover merge triggers an unintended release, or is blocked by the required check | High at cutover | #26 checklist (§2.3 items 5–6). Rollback rehearsed in #25. |
| TUI leaks into automation. Mixing git library and CLI access causes lock contention. Over-splitting crates. Performance claims made without a baseline. | Medium | Phase 4 guard, Phase 3 ceiling and ADRs, Phase 2 minimal split, #15 baseline. |

## 11. Owner decisions and open questions

- **D1 — `close -y` on dirty/unpushed work. OWNER APPROVED on #8.** `close -y` alone does not authorize abandoning dirty/unpushed work; it fails without mutation, and explicit `-f` is the force. D1 is about `-y` safety only.
- **D1a (OWNER CLARIFICATION, separate from D1)** retains the interactive risky-close confirmation unchanged: without `-y` or `-f`, a risky close prompts `Abandon this worktree anyway?` (default no); `y`/`yes` allows the operation, `n`/`no`/empty/EOF aborts; resolves OQ-SAF-1; approved in conversation and recorded on #8.
- **D2 is an owner directive** (§6); **D2a** (explicit `--tmux` detached, `--no-tmux`, and the retained prompt where `y` creates the session then attaches/switches; resolves OQ-SES-1) was approved in conversation and recorded on #8. **D3–D10 are OWNER APPROVED as recommended** (approved in conversation and recorded on #8; D9: Linux x86_64 mandatory, macOS only after native CI, Windows excluded from Phase 1 and a follow-up after cutover). **D11** is an OWNER CLARIFICATION for optional tmux dependency timing in `new`/`create` (point-of-use check, no rollback of completed git state; resolves OQ-DEP-1).
- **D8a (OWNER CLARIFICATION, separate from D8)** specifies JSON control-character escaping: the short escapes `\\`, `\"`, `\t`, `\r`, `\n` are preserved and every other control character U+0000–U+001F is encoded as lowercase `\u00xx`, giving valid JSON that parses back to the original value; resolves OQ-JSON-1; approved in conversation and recorded on #8.
- **No open question remains** (OQ-SAF-1 resolved by D1a, OQ-SES-1 by D2a, OQ-JSON-1 by D8a, OQ-DEP-1 by D11). **Still open:** nothing on #8, which is closed with the owner's sign-off of the contract and the recorded D2–D10, D1a, D2a, and D8a approvals (D1 was recorded earlier). Rex support and Windows support are post-cutover follow-ups (§6.1), not open Phase 1 decisions. #14's only open prerequisite and native blocker is #13; stale blocked-by links to closed #8 and #10 have been removed.
- Non-blocking, at the owner's discretion (not decided here):
  - full `main` freeze vs the §2.1 interpretation;
  - the isolation change is committed on `next`, not landed on `main` (§2.2.2);
  - a separate `next` ruleset (optional future choice, not assumed by this plan);
  - Phase 4 waiver (only via #20).

No further council round is needed. The branch policy and workflow isolation are owner directives, and the user owns branch policy. Setup execution committed the `ci.yml` PR filter to `next`, leaves `auto-release.yml` unchanged, assigns future Rust CI to #11, and documents the no-CI window before #11. D1 and D3–D10 are owner-approved (D3–D10 as recommended); D2 is an owner directive and D1a, D2a, D8a, and D11 are owner clarifications; D1/D2–D10/D1a/D2a/D8a with contract sign-off are recorded on #8 (closed 2026-12-22), and D11 is recorded in this plan/spec revision; no open question remains.

## 12. Assumptions and disclosure

- **[A] Unknowns:**
  - The user base and OS mix.
  - Minimum `git`, `gh`, and `tmux` versions.
  - The capability of Rust git libraries for linked worktrees.
  - Whether RC soak testers are available.
  - GitHub `workflow_dispatch` constraints for new workflows that exist only on `next` (verify in #24).
  - That a `pull_request` trigger filter on `next`'s `ci.yml` suppresses shell CI for PRs into `next` while `main`'s `ci.yml` stays unfiltered. GitHub evaluates `pull_request` workflows from the PR merge ref. Verify with the throwaway PR in §2.2.2.
- **Disclosure:** the advisor roster and models are described in `.work/council-model-allocation-balanced.md`. The synthesis and this update were produced by `claude-opus-5.5` via the `github-copilot` provider. Which models actually ran the advisor seats was not verified.
