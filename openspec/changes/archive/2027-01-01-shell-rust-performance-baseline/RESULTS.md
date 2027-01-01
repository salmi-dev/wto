# Results

The baseline was collected twice:

- `artifacts/run-1`
- `artifacts/run-2`

See `artifacts/reproducibility.md` for fixture/workload/manifest comparison.

## Reproducibility checks

`artifacts/reproducibility.md` confirms that run-1 and run-2 have identical:

- fixture identities
- workload inventory
- command manifest

Timing and RSS naturally vary across runs.

## Environment and caveats

From `artifacts/run-1/metadata.tsv`:

- `has_strace=no`
- `pty_script=unavailable`
- `parent_elapsed_mode=gnu-date-epoch-ns`
- `rustc_version=rustc 1.100.1 (20ddd0171 2026-11-25)`
- `cargo_version=cargo 1.100.1 (3acc79c0c 2026-11-05)`
- `mise_version=2026.12.8 linux-x64 (2026-12-14)`
- shell artifact size: `47,810` bytes (`wto`)
- rust artifact size: `1,571,384` bytes (`target/release/wto`)

Implications:

- Child elapsed/spawn metrics are `unavailable` for measured workloads because
  `strace` is unavailable on this host.
- `first-tui-frame` is explicitly `not-measured` for both binaries because no
  PTY helper (`script` or `WTO_PTY_SCRIPT`) was available.
- `picker-create` is measured only as a deterministic stub-backed
  picker-code-path proxy; it is not equivalent to real interactive `fzf`/TUI
  latency.

## Parent elapsed p50 snapshot (run-1)

| workload | shell p50 (s) | rust p50 (s) |
|---|---:|---:|
| version | 0.008995008 | 0.004908501 |
| help | 0.023193878 | 0.004723811 |
| status-json-1 | 0.084688589 | 0.019092767 |
| status-json-10 | 0.612543338 | 0.079145939 |
| status-json-50 | 2.902467296 | 0.379516421 |
| status-table-1 | 0.070319429 | 0.019154411 |
| status-table-10 | 0.359576923 | 0.079867675 |
| status-table-50 | 1.594977522 | 0.375866008 |
| picker-create | 0.068237063 | 0.050673765 |
| local-new | 0.067190272 | 0.051404990 |
| local-close | 0.071435531 | 0.042091083 |

Authoritative data remains in each run directory:

- `raw-samples.tsv`
- `summary.tsv`
- `metadata.tsv`
- `workloads.tsv`
- `command-manifest.tsv`
- `caveats.tsv`
