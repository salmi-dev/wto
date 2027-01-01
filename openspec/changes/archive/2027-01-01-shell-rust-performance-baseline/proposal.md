# Proposal

## Why

Issue #15 needs a reproducible way to measure shell `wto` versus Rust `wto` behavior before any performance budgets or optimization work starts. Today we have parity and harness coverage, but no contract for how baseline measurements are produced, repeated, and compared under identical fixture and harness conditions.

## What Changes

- Add a new OpenSpec capability that defines a reproducible shell-vs-Rust performance-baseline methodology for this repository.
- Define the required baseline method as same-scenario, same-fixture, same-harness runs for both binaries, with deterministic setup and explicit run metadata (tool versions, host/runtime context, command set, and fixture identity).
- Define fixture and harness requirements for baseline collection, including isolated local fixtures, deterministic external-tool stubs where applicable, and a repeatable command path that can be run from the repository root.
- Define baseline outputs as recorded measurement artifacts suitable for later review and re-run verification, without introducing acceptance thresholds or optimization goals.
- Keep this change strictly separate from issue #22: no performance budgets, pass/fail limits, regression gates, or tuning directives are introduced here.

## Capabilities

### New Capabilities

- `shell-rust-performance-baseline`: Defines the reproducible methodology and fixture/harness requirements for collecting shell-vs-Rust performance baselines in issue #15, and the required baseline evidence format.

### Modified Capabilities

- None.

## Impact

- OpenSpec scope (this step): proposal for a new capability only; no implementation, no code-path behavior change, and no edits to existing specs in this step.
- Planned follow-on work under this change: a new capability spec delta and task/design artifacts that codify baseline methodology and fixture/harness constraints.
- Out-of-scope by contract: #22 performance budgets, optimization targets, and tuning strategy.