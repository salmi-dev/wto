# Design

## Context

See `proposal.md` for motivation. This change only defines the performance-baseline contract for issue #15 and does not implement runtime behavior changes. `PLAN.md` Phase 5 requires workloads (`version`/`--help`, `status` JSON/table at 1/~10/~50 with `gh` stubbed, picker/first TUI frame, local `new`/`close`) and metrics (p50/p95, parent/child time, spawn count, RSS, artifact size). `AGENTS.md` constrains future harness implementation to repository-tracked POSIX `sh` with shell-format/lint checks and no Python.

## Goals / Non-Goals

**Goals:**
- Define a complete, testable baseline methodology contract for all required workloads and metrics.
- Guarantee shell-vs-Rust comparability by enforcing identical inputs, fixture state, and environment per workload.
- Specify deterministic fixture and provenance/caveat requirements so results can be independently re-run and reviewed.
- Constrain future implementation planning to POSIX `sh` reusable scripts that satisfy repository shell rules.

**Non-Goals:**
- Setting budgets, thresholds, or pass/fail performance gates.
- Choosing optimization or tuning actions from measured results.
- Implementing benchmark scripts, fixtures, CI wiring, or code changes in this artifact step.

## Decisions

1. **One new capability captures methodology only.**
   The spec is introduced as a new capability `shell-rust-performance-baseline` and limits scope to required workloads, metrics, and evidence structure. This keeps #15 focused on reproducible measurement setup.
   *Alternative considered:* fold #15 into an existing parity capability. Rejected because performance-baseline concerns are cross-cutting and would dilute existing parity contracts.

2. **Workload coverage is explicit and complete.**
   The baseline matrix is defined to include every Phase 5 workload and status scale. If a workload cannot be measured in a revision, the artifact must mark it explicitly with a caveat rather than omitting it.
   *Alternative considered:* allow workload omission when unavailable. Rejected because silent gaps break comparability and acceptance review.

3. **Comparability is enforced via recorded run manifest fields.**
   The method requires matching argv, fixture identity, env, cwd, stub state, and iteration counts across shell and Rust runs. Divergence is recorded as invalid-for-comparison evidence, not normalized away.
   *Alternative considered:* rely on human review of ad hoc commands. Rejected because it is not reproducible at review time.

4. **Fixture/harness implementation path is constrained to POSIX `sh`.**
   Design and tasks plan repository-tracked reusable scripts (fixture generator and harness) that are POSIX-compliant and validated with repository shell checks.
   *Alternative considered:* scripting via Python or one-off local scripts. Rejected by AGENTS constraints and reproducibility needs.

5. **Evidence schema includes raw samples, summaries, provenance, and caveats.**
   The artifact contract requires machine-readable data and metadata sufficient for independent reruns and interpretation of limitations.
   *Alternative considered:* summary-only reporting. Rejected because it hides distribution details and cannot support independent verification.

6. **#22 boundary is codified in the contract.**
   Baseline artifacts are measurement-only and must not encode budgets or tuning decisions. #22 remains the place for thresholding and optimization choices.
   *Alternative considered:* include provisional thresholds now. Rejected because it conflicts with approved issue sequencing.

## Risks / Trade-offs

- **[Workload not measurable in a specific revision] →** Require explicit not-measured entries plus caveats; do not allow silent omission.
- **[Host noise affects timing comparability] →** Capture host/runtime provenance and caveats; require repeated sampling and percentile reporting.
- **[Harness scripts drift from repository shell policy] →** Task plan includes mandatory `sh -n`, `shfmt`, `shellcheck`, and shebang checks for every new script.
- **[Overreach into optimization policy] →** Keep requirement language measurement-only and reject budgets/tuning fields from this change.

## Migration Plan

1. Add this capability spec delta, `design.md`, and implementation `tasks.md` under `openspec/changes/shell-rust-performance-baseline/`.
2. Implement the fixture generator/harness and artifact writer in a later apply step using POSIX `sh` scripts and deterministic stubs.
3. Validate completed implementation against this spec with strict OpenSpec validation and task-level verification commands.
4. Archive the change once review confirms methodology completeness and #22 separation.

## Open Questions

None.
