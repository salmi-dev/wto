# shell-rust-performance-baseline Specification

## Purpose

Defines a reproducible shell-vs-Rust performance baseline method for issue #15 so both binaries are measured under the same scenarios, fixture state, and execution environment before any budget or optimization work starts.

## Requirements

### Requirement: Baseline workload matrix covers all Phase 5 workloads
The baseline method SHALL define and execute a workload matrix that includes `version`, `--help`, `status --format json`, `status --format table`, picker interaction, first TUI frame render, local `new`, and local `close`. `status` workloads SHALL run at three fixture scales: 1, approximately 10, and approximately 50 worktrees, with `gh` behavior stubbed.

#### Scenario: Complete workload inventory
- **WHEN** a baseline run completes
- **THEN** its artifact contains entries for every required workload and each required `status` scale

#### Scenario: Missing workload is explicit
- **WHEN** a required workload cannot be measured in a given binary revision
- **THEN** the artifact marks that workload as not measured and includes a caveat explaining why

### Requirement: Picker proxy caveat is explicit when deterministic stubs are used
If picker interaction is implemented with deterministic stubs, the artifact SHALL label it as a picker-code-path proxy and SHALL NOT claim equivalence to real interactive `fzf`/TUI latency.

#### Scenario: Stub-backed picker caveat recorded
- **WHEN** `picker-create` is collected through deterministic stubbed selection
- **THEN** the artifact includes a caveat that this result is a picker-code-path proxy and excludes interactive latency claims

### Requirement: Shell and Rust runs use identical inputs and environment
For each workload, the harness SHALL execute shell and Rust binaries with identical argv, fixture snapshot, working directory, environment variables, stub state, and iteration count. The method SHALL prohibit network calls and external mutable dependencies during baseline collection.

#### Scenario: Comparable run manifest
- **WHEN** shell and Rust results are compared for one workload
- **THEN** the recorded manifest fields show identical non-binary inputs and environment

#### Scenario: Environment divergence is reported
- **WHEN** any run uses different fixture or environment inputs between binaries
- **THEN** the run is marked invalid for comparison and the artifact records the divergence

### Requirement: Fixture and harness are deterministic and repository-tracked
Baseline fixture generation and execution harness logic SHALL be implemented as repository-tracked POSIX `sh` scripts, with reusable helpers checked to repository shell rules. The fixture SHALL deterministically create all required repository states for the workload matrix, including status scales, picker inputs, and local `new`/`close` scenarios.

#### Scenario: Deterministic fixture identity
- **WHEN** the fixture generator is run repeatedly from the same commit and config
- **THEN** it produces the same declared fixture identity for workload execution

#### Scenario: Script compliance for harness assets
- **WHEN** new or changed harness scripts are validated
- **THEN** they pass the repository POSIX `sh` syntax, formatting, and lint checks

### Requirement: Baseline captures sample-level metrics with availability markers
Each measured workload entry SHALL include sample-level parent elapsed time and sample-level peak RSS. Child elapsed time and child spawn count SHALL be recorded when the local toolchain supports collection; otherwise those fields SHALL be set to `unavailable` with an explicit reason in raw samples and caveats.

#### Scenario: Measured versus unavailable metrics are explicit
- **WHEN** baseline results are inspected
- **THEN** each measured workload contains parent elapsed and RSS samples, and child metrics are either measured values or `unavailable` values with explicit reasons

### Requirement: Baseline summaries mirror metric availability
The artifact SHALL include p50 and p95 summaries for parent elapsed time. Child elapsed/spawn summaries SHALL be either computed values or explicit `unavailable` values with status. The artifact SHALL report artifact size for each tested binary.

#### Scenario: Summary mirrors metric availability
- **WHEN** baseline summaries are inspected
- **THEN** parent elapsed percentiles are present for every measured workload, and child metric percentiles are either present or marked `unavailable` with availability status

#### Scenario: Binary artifact size recorded
- **WHEN** shell and Rust baselines are published
- **THEN** each includes a recorded artifact size value with path/context metadata

### Requirement: Baseline artifacts include provenance and caveats
Baseline output SHALL include machine-readable raw samples, computed summaries, run metadata (commit, tool versions, host/runtime context, fixture identity, and command mapping), and a caveats section. Caveats SHALL describe any not-measured workload, unstable signal, or known comparability limitation.

#### Scenario: Provenance supports re-run
- **WHEN** a reviewer re-runs baseline collection using artifact metadata
- **THEN** the reviewer can reproduce the same workload definitions and fixture setup

#### Scenario: Caveats are mandatory for limitations
- **WHEN** any workload result has known limitations
- **THEN** the artifact lists those limitations in caveats with affected workload identifiers

### Requirement: Baseline scope excludes budgets and tuning decisions
The baseline contract SHALL define measurement methodology and evidence only. It SHALL NOT define performance budgets, thresholds, pass/fail regression gates, optimization decisions, or tuning directives; those belong to issue #22.

#### Scenario: No budget fields in baseline contract
- **WHEN** the capability spec, design, and tasks are reviewed
- **THEN** they contain no required budget value, threshold, or optimization target

#### Scenario: Baseline remains decision-neutral
- **WHEN** baseline artifacts are produced
- **THEN** they present measured values and caveats without declaring optimization actions
