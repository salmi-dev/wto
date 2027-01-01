# Baseline Harness Usage

Run from the repository root.

## Prerequisites

- Shell oracle binary: `./wto`
- Rust binary: `./target/release/wto` (build with `cargo build --locked --release`)
- Required tools on `PATH`: `git`, `awk`, `sed`, `sha256sum`, `/usr/bin/time`
- Parent elapsed precision:
  - preferred: GNU `date +%s%N` (auto-detected)
  - fallback: `/usr/bin/time %e` with centisecond resolution
- Optional tools:
  - `strace` for child elapsed/spawn metrics
  - `script` (or `WTO_PTY_SCRIPT`) for PTY-only workloads

## Collection command

```sh
WTO_BASELINE_RUN_ID=run-1 \
WTO_BASELINE_ITERATIONS=5 \
WTO_BASELINE_WARMUP=1 \
./openspec/changes/shell-rust-performance-baseline/scripts/collect.sh \
  openspec/changes/shell-rust-performance-baseline/artifacts/run-1
```

Run a second time for reproducibility:

```sh
WTO_BASELINE_RUN_ID=run-2 \
WTO_BASELINE_ITERATIONS=5 \
WTO_BASELINE_WARMUP=1 \
./openspec/changes/shell-rust-performance-baseline/scripts/collect.sh \
  openspec/changes/shell-rust-performance-baseline/artifacts/run-2
```

Compare both runs:

```sh
./openspec/changes/shell-rust-performance-baseline/scripts/compare-runs.sh \
  openspec/changes/shell-rust-performance-baseline/artifacts/run-1 \
  openspec/changes/shell-rust-performance-baseline/artifacts/run-2 \
  openspec/changes/shell-rust-performance-baseline/artifacts/reproducibility.md
```

## Inputs and output

Inputs:

- `WTO_BASELINE_SHELL_BIN` (default: `./wto`)
- `WTO_BASELINE_RUST_BIN` (default: `./target/release/wto`)
- `WTO_BASELINE_ITERATIONS` (default: `5`)
- `WTO_BASELINE_WARMUP` (default: `1`)
- `WTO_BASELINE_BINARIES` (default: `shell,rust`)
- `WTO_BASELINE_RUN_ID` (default: `manual`)

Output files in each artifact directory:

- `fixture-identities.tsv`
- `fixture-identity-check.tsv`
- `metadata.tsv`
- `command-manifest.tsv`
- `workloads.tsv`
- `raw-samples.tsv`
- `summary.tsv`
- `caveats.tsv`

## Caveat policy

When a workload or metric cannot be measured defensibly, the harness records it as
`not-measured` or `unavailable` and writes the reason in `workloads.tsv`,
`raw-samples.tsv`, and `caveats.tsv`. The harness never fabricates estimates.

`picker-create` is intentionally a deterministic stub-backed proxy for picker code
path coverage; it is not a measurement of real interactive `fzf`/TUI latency.
If GNU `date +%s%N` is unavailable and fallback mode is used, parent elapsed
values come from `/usr/bin/time %e`; in that mode, `0.00` indicates values
below timer resolution.
