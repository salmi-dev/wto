# shell-oracle-characterization Specification

## Purpose

Defines what the shell-oracle characterization suite SHALL cover for issue #10, how its tests are named and traced to the #8 parity contract, how the D1/D2/D8a baselines are stated, and the owner-decided bound (Option A) on tmux and terminal coverage. It builds on the #9 harness (`bats-binary-agnostic-harness`) and is outside the `rust-parity-*` traceability namespace.

## Requirements

### Requirement: The shell oracle is characterized for every #10-owned contract ID
The suite SHALL contain deterministic Bats tests, run against the binary selected by the harness, for each of the 43 test IDs whose verification status in `openspec/specs/rust-parity-*/spec.md` is `planned #10`. Each test name SHALL begin with its stable test ID. An ID MAY remain `planned #10` only with recorded evidence that its scenario cannot be reproduced deterministically; no ID SHALL be dropped silently.

#### Scenario: Complete coverage
- **WHEN** the IDs flipped to `existing` and the IDs still `planned #10` with recorded evidence are combined
- **THEN** they equal the set of 43 IDs derived from the `rust-parity-*` specs and no ID is missing

#### Scenario: Name traces to the contract
- **WHEN** a flipped verification entry cites a test name
- **THEN** a `@test` with exactly that name exists in `test/characterization.bats` and begins with the entry's ID

### Requirement: Characterization is deterministic and isolated
Tests SHALL use only the harness isolation, stubs, and local fixture origins: no network, no real `tmux` server, no real `gh` or `fzf`, no Rust. A call to a tool or query that no stub models SHALL fail the test at teardown. Reusable logic SHALL live in POSIX helper, stub, or fixture files; added `.bats` lines SHALL be assertions or thin glue.

#### Scenario: Unmodeled tool call
- **WHEN** a characterization test makes `wto` run an unmodeled `gh`, `fzf`, or `tmux` invocation
- **THEN** the harness teardown fails the test and lists the call

#### Scenario: No terminal
- **WHEN** the suite runs under `bats test` with piped standard streams
- **THEN** every characterization test passes without a pseudo-terminal

### Requirement: D1, D2, and D8a baselines are stated as shell facts
The suite SHALL record the shell behavior behind DIV-D1 (T-SAF-01a: `close -y` abandons dirty and unpushed worktrees and deletes the branch), DIV-D2 (T-DEL-07a: `new -y`/`create -y` without a session flag create the session and then attach or switch; `--tmux` is detached; `--no-tmux` runs no tmux command), and DIV-D8a (T-JSN-04c: documentation-only control-string characterization). It SHALL NOT change `test/divergences.txt` or add or change any divergence ID.

#### Scenario: D1 baseline
- **WHEN** `close -y` runs on a dirty worktree and on a worktree with unpushed commits
- **THEN** the shell removes the worktree and its local branch and exits 0

#### Scenario: D2 baseline
- **WHEN** `new -y` runs without `--tmux` or `--no-tmux` and `TMUX` is unset
- **THEN** the `tmux` stub records `new-session -d` followed by `attach-session -t`, and with `TMUX` set `switch-client -t` replaces the attach

#### Scenario: Allowlist unchanged
- **WHEN** the change is complete
- **THEN** `test/divergences.txt` still lists exactly `DIV-D1`, `DIV-D2`, `DIV-D8a`

### Requirement: tmux and TTY coverage follows owner decision Option A
At the time issue #10 was applied, tmux session naming, creation, attach/switch, and kill were characterized through the recording `tmux` stub, and PTY-only IDs were assigned to later parity work. The later rewrite slices SHALL be allowed to transition those IDs to `existing` after their exact owner-assigned tests pass; the characterization rule SHALL NOT freeze their status permanently.

#### Scenario: PTY-only IDs untouched
- **WHEN** a later rewrite slice implements and verifies one of the formerly planned #13/#14 IDs
- **THEN** its status and exact test name may transition to `existing`, while the original #10 ownership boundary remains historical record

#### Scenario: No real tmux
- **WHEN** a characterization test of session naming or attach runs
- **THEN** the shim `tmux` is the stub, its calls are recorded, and `$TMUX_TMPDIR` contains no `tmux-*` socket directory afterwards

### Requirement: Status-word changes are limited and backed by green tests
The only edits to `openspec/specs/rust-parity-*` SHALL be `planned #10` to `existing` (with exact test names) in the owning requirements and the matching R-TRC-04 matrix rows, for IDs whose tests pass. No requirement text, decision, divergence, or test ID SHALL change.

#### Scenario: Status-only diff
- **WHEN** the diff of `openspec/specs/rust-parity-*` is inspected
- **THEN** every changed line is a verification entry or matrix cell whose status changed from `planned #10` to `existing` for one of the 43 IDs

### Requirement: Project tooling is pinned before the work
The project `mise.toml` SHALL pin Rust `1.100.1` (equal to `rust-toolchain.toml`, whose components include `rustfmt` and `clippy`) and then the OpenSpec CLI `@fission-ai/openspec` at `2.1.1`, and validation SHALL run through `mise x --`.

#### Scenario: Pinned versions
- **WHEN** `mise x -- rustc --version` and `mise x -- openspec --version` run at the repository root
- **THEN** they report 1.100.1 and 2.1.1, and `mise x -- cargo fmt --version` and `mise x -- cargo clippy --version` succeed
