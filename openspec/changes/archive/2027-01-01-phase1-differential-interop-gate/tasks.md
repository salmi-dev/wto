# Tasks

Sequence (work agreement): apply, verify, then stop at the owner approval gate. Every task is planned; none is done.

## 1. Pins and helpers

- [x] 1.1 Pin `jq` 1.8.1 in `mise.toml`; verify `mise x -- jq --version`; add `jq` to the apt install in `.github/workflows/ci.yml` (unconditional).
- [x] 1.2 Add `test/differential_helper.sh` (POSIX `sh`): per-side subshell fixtures with their own isolation, shims, and stub directories; fixed Git identity and dates; root-path normalization of output, tree contents, and stub records; capture exit, stdout, stderr, `jq -S .` JSON, tree, refs, upstreams, and tmux record; compare across sides; per-side expectation checks for divergent rows (divergence ID enforced against `test/divergences.txt` and the row class, every declared dimension needs its per-side key, exact stream and tmux-record files, `unchanged all` snapshot for the DIV-D1 candidate, `jq -j` decoding for DIV-D8a); gh, fzf, and fzf-stdin records compared; `status` drops only `list-sessions` calls; every run bounded by `harness_run_bounded`; a missing `jq` fails clearly.
- [x] 1.3 Add `test/fixtures/phase1-differential-scenarios.txt` and the per-side expectation files for DIV-D1, DIV-D2, DIV-D8a rows (exact per-side stream files, tmux records, and the DIV-D8a decode expectation). Every row names its matrix IDs and its divergence ID or `-`. Help/agent rows use contract assertions.

## 2. Differential and interop suites

- [x] 2.1 Add `test/phase1_differential.bats` (thin glue, one `@test` per row, `GATE-16-…` names): identity scenario always runs; cross-binary rows skip with a reason when the candidate is the shell.
- [x] 2.2 Add `test/phase1_interop.bats` with the six cells of the design table and producer reference runs.
- [x] 2.3 Run both suites on the shell (default) and with `WTO_TEST_BIN`/`WTO_TEST_EXPECTED_VERSION` on the candidate, on a PTY-capable host or CI; record pass/fail/skip per side. Result: shell default run green (222 ok, 0 failed, 63 skipped with reasons); candidate run of the three new files 38 ok, 1 not ok (F2, `init-plain`: the shell prints git'"'"'s `Initialized empty Git repository` line on stdout, the candidate prints nothing), an unlisted difference recorded in PLAN.md and not weakened in the comparator. Review fixes (P1-1..P1-4, P2-1..P2-5) are implemented and self-tested by GATE-16-01c; per the owner decision only `list-sessions` calls are dropped from the `status` tmux record (design D5), and no divergence was added.

## 3. Matrix audit

- [x] 3.1 Add `test/phase1_matrix_audit.sh` (POSIX `sh`, `grep`/`awk`): one disposition per unique ID, unresolved list (planned; unquoted without prefix match), failure on a quoted name matching no `@test`; plus the row-to-`@test` check (GATE-16-04b).
- [x] 3.2 Run it and record the output. Do not edit `rust-parity-*` specs or the matrix; list the 13 planned entries, the five unquoted entries, and the sign-off conflict as open items. Result: 160 unique IDs, 13 planned, T-SAF-06c unresolved, no unknown quoted name.

## 4. Verification

- [x] 4.1 `mise x -- openspec validate phase1-differential-interop-gate --strict`.
- [x] 4.2 `mise x -- bats test` (shell default, PTY-capable host) and the suites against the candidate.
- [x] 4.3 `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc --locked --no-deps`.
- [x] 4.4 No-Python check; `sh -n`, `shfmt -ln posix -ci -d`, `shellcheck -s sh` on added shell files; `shfmt -ln bats` and `shellcheck -s bats` on the new `.bats` files.

## 5. Gate record and owner gate

- [x] 5.1 After 4.x passes, link the destructive close evidence (`T-SAF-01b`–`01g`, `T-SAF-02*`, `T-SAF-04*`) and the #15 baseline (`openspec/changes/archive/2027-01-01-shell-rust-performance-baseline`, caveats unchanged). Update `PLAN.md` and `todo.txt` with each criterion met / not met / not run, the open items, the PTY status, and the outstanding R-DEC-05 owner action. Never claim all criteria met while any remain. Re-run 4.x.
- [x] 5.2 Owner approved archiving, commit, push, and draft PR creation despite the NOT PASSED gate result; keep `Refs #16`, not `Closes #16`.
