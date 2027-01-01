# Tasks

## 1. Baseline harness scaffolding (POSIX `sh` only)

- [x] 1.1 Add repository-tracked baseline scripts (fixture generator, workload runner, metrics summarizer) as POSIX `sh` files with `#!/bin/sh`, and verify each script with `sh -n`, `mise x -- shfmt -ln posix -ci -d`, and `mise x -- shellcheck -s sh`.
- [x] 1.2 Add reusable shell helpers for common setup/teardown and command invocation so workload scripts do not duplicate logic, and verify helper reuse by running the baseline entrypoint once for shell and once for Rust with the same helper path.
- [x] 1.3 Add baseline usage documentation under the repository (inputs, required env, output location, and caveat policy) and verify the documented command runs successfully from repository root.

## 2. Deterministic fixture and stubbed environment

- [x] 2.1 Implement deterministic fixture generation for `status` scales (1, ~10, ~50 worktrees) with `gh`-stubbed data and verify repeated runs produce the same fixture identity value.
- [x] 2.2 Implement deterministic fixture states for picker and first TUI frame workloads, and verify the generated state matches expected branch/ref layout via scripted assertions.
- [x] 2.3 Implement deterministic local `new`/`close` benchmark fixtures (no network, local remotes only) and verify that baseline execution does not invoke real `gh`, real `tmux`, or network endpoints.

## 3. Workload matrix execution parity

- [x] 3.1 Implement workload execution for `version` and `--help` on both binaries with identical argv/env and verify run manifests match on non-binary fields.
- [x] 3.2 Implement `status --format json` and `status --format table` workloads for 1/~10/~50 scales with `gh` stubbed and verify artifact entries exist for all six scale/format combinations per binary.
- [x] 3.3 Implement picker workload execution for both binaries and verify artifact records deterministic input selection plus an explicit caveat that this workload is a stub-backed picker-code-path proxy (not real interactive `fzf`/TUI latency).
- [x] 3.4 Implement first TUI frame workload execution for both binaries and verify artifact records measured samples or an explicit not-measured caveat with reason (including no-PTY-helper cases).
- [x] 3.5 Implement local `new` and local `close` workloads for both binaries and verify manifests use identical fixture snapshot, cwd, env, and iteration count.

## 4. Metrics and artifact output

- [x] 4.1 Capture sample-level parent elapsed time and peak RSS for each measured workload, and capture child elapsed/spawn when available; otherwise record `unavailable` with explicit reason in raw samples and caveats.
- [x] 4.2 Compute and store p50/p95 summaries for parent elapsed per workload/binary, and store child percentiles when available or explicit `unavailable` values with status when unavailable.
- [x] 4.3 Record artifact size for each tested binary with path/context metadata, and verify shell and Rust artifact size values appear in the baseline output.
- [x] 4.4 Emit machine-readable baseline artifacts containing raw samples, summaries, provenance metadata, and caveats, and verify an independent run can be reproduced from the recorded metadata.

## 5. Scope boundary and validation

- [x] 5.1 Add an automated check that baseline artifact/schema generation introduces no budget/threshold/pass-fail/tuning fields, and verify the check fails on an injected threshold field and passes on the real artifact.
- [x] 5.2 Validate all new shell scripts against repository shell policy (including `#!/bin/sh` for executables and bashism denylist backstop) and verify all checks exit 0.
- [x] 5.3 Run `openspec validate shell-rust-performance-baseline --strict` after implementation updates and verify the change validates cleanly.
- [x] 5.4 Run the full baseline collection command for both binaries using the same inputs/env and verify the final artifact includes all required workloads plus measured-vs-unavailable metric distinctions and caveats.
