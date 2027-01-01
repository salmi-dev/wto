# phase1-differential-interop Specification

## Purpose

Defines the gate evidence for issue #16: separate-fixture differential runs of the shell oracle and the Rust candidate, bidirectional shell/Rust interoperability, a divergence-only acceptance rule limited to `DIV-D1`, `DIV-D2`, and `DIV-D8a`, a reproducible audit of every `rust-parity-*` matrix entry, and a truthful gate record. It sits outside the `rust-parity-*` traceability namespace and changes no signed behavior requirement.

## ADDED Requirements

### Requirement: Separate fixtures and state per binary
Each differential scenario SHALL run once against the shell oracle and once against the Rust candidate, each in its own subshell with its own fixture root, origin, shim directory, stub directory, and tmux record, built by re-running the harness isolation and shim builders for that side. The two sides SHALL share no directory, repository, or stub state.

#### Scenario: Separate fixtures
- **WHEN** a differential scenario runs
- **THEN** the two sides have different fixture roots, bare repositories, and tmux records

#### Scenario: Candidate selected explicitly
- **WHEN** the suite runs with `WTO_TEST_BIN` and `WTO_TEST_EXPECTED_VERSION` set
- **THEN** the candidate side uses that binary and the oracle side uses the shell `wto`

### Requirement: Default run stays green
When the candidate resolves to the repository shell `wto`, every cross-binary differential and interop test SHALL skip with a named reason, and exactly one shell-versus-shell identity scenario with no declarations SHALL run and pass.

#### Scenario: Default bats run
- **WHEN** `bats test` runs with no `WTO_TEST_BIN`
- **THEN** cross-binary tests report a skip with a reason and the identity scenario passes

### Requirement: Isolation and stubs
Every run SHALL use the isolation and stubs of `bats-binary-agnostic-harness`, with no network and no real `git`, `gh`, `fzf`, or `tmux` call beyond the local fixture origin and the recording stubs.

#### Scenario: No real tmux
- **WHEN** a run finishes
- **THEN** no tmux server socket exists under that side's `TMUX_TMPDIR`

### Requirement: Comparison dimensions and normalization
For each scenario the runner SHALL compare exit status, stdout, stderr, parsed JSON when stdout is JSON, the worktree and filesystem tree, refs, upstreams of every managed branch, and the tmux, gh, and fzf call records (fzf including its standard input). Every binary run SHALL be bounded by the harness time limit, and a missing `jq` SHALL fail the run with a message naming `jq`. A dimension a scenario does not produce SHALL be recorded as not applicable with its reason.

#### Scenario: Read-only status tmux record
- **WHEN** a `status` scenario or a `status` interop consumer runs
- **THEN** only the `list-sessions` calls are dropped from the tmux record before comparison, because the number of those read-only calls is not user-visible and no contract scenario asserts it; every other tmux call, and the whole record for `new`, `create`, `tmux`, and `close` rows, stays compared

#### Scenario: Normalization
- **WHEN** comparing path-bearing output
- **THEN** each side's fixture root is replaced by a fixed placeholder in stdout, stderr, JSON, tree listings, compared file contents (including worktree `.git` pointer files), and every compared stub record (tmux, gh, fzf), `.bare` internals are excluded from the tree, and Git runs with fixed author, committer, and dates

#### Scenario: Matching run passes
- **WHEN** both sides produce the same values after normalization
- **THEN** the scenario passes with no declaration

#### Scenario: Tmux record normalized
- **WHEN** a tmux call records a path under a side's fixture root
- **THEN** the path is compared after root replacement

#### Scenario: Path-only difference
- **WHEN** outputs differ only by the fixture root
- **THEN** they compare equal after normalization

#### Scenario: Refs differ
- **WHEN** refs differ in a scenario that declares no divergence
- **THEN** the scenario fails naming the refs dimension

### Requirement: Parsed JSON comparison
JSON stdout SHALL be compared after `jq -S .` canonical re-serialization, with `jq` pinned in `mise.toml` at 1.8.1 and installed by `.github/workflows/ci.yml`. A `jq` parse failure on a side SHALL be a comparison result, expected only where a per-side expectation says so.

#### Scenario: Formatting-only difference
- **WHEN** two documents carry the same value with different whitespace
- **THEN** the parsed comparison passes

#### Scenario: Unexpected parse failure
- **WHEN** `jq` fails to parse a side's JSON stdout and no expectation says so
- **THEN** the scenario fails naming the parsed JSON dimension

### Requirement: Approved divergences by per-side expectation
A difference SHALL be accepted only for a `div` scenario that names exactly one ID listed in `test/divergences.txt`. Each binary SHALL have its own expectation file that repeats the ID and constrains every dimension it declares divergent, and every undeclared dimension SHALL still be compared across sides. No divergence ID is added, removed, or renamed.

#### Scenario: Per-side keys required
- **WHEN** an expectation file declares a dimension divergent
- **THEN** it holds that dimension'"'"'s key (exit status, an exact stream file or an explicit empty stream, the exact tmux record, or the parsed-JSON outcome), and a declared dimension without its key fails; exact stream files are compared after replacing abbreviated object names (7 or more hex digits) by `<HASH>` and control characters by `?`

#### Scenario: Line-pair declarations
- **WHEN** a difference is a single stdout or stderr line pair
- **THEN** `declare_divergence` is used for that pair only

#### Scenario: Unknown ID rejected
- **WHEN** a scenario names `DIV-D9`, names an allowlisted ID on a non-`div` row, or its expectation files do not repeat the row's ID
- **THEN** the scenario fails before any binary runs

#### Scenario: Close divergence
- **WHEN** `close -y` runs on a dirty or unpushed worktree on both sides
- **THEN** the shell side matches the `T-SAF-01a` baseline, and the candidate side refuses with exit 1, the exact error text, and no mutation: the tree, worktrees, refs, origin refs, and upstreams captured after the run equal those captured before it, and refs of untouched branches still match across sides

#### Scenario: Unconstrained stream rejected
- **WHEN** a side'"'"'s expectation file declares stdout or stderr divergent without an exact file or an explicit empty stream
- **THEN** the scenario fails, so no arbitrary output can pass

#### Scenario: Undeclared extra difference
- **WHEN** a `DIV-D1` scenario also differs in an untouched worktree
- **THEN** the scenario fails naming that dimension

#### Scenario: JSON escaping divergence
- **WHEN** `status --format json` runs on a worktree whose path holds a control character (`DIV-D8a`)
- **THEN** the shell side expects the exact stdout whose `jq` parse fails (the `T-JSN-04c` baseline) and the candidate side expects the exact stdout, and `jq -j` must decode the worktree name and path to the original raw control-character bytes, not merely contain an escape token

#### Scenario: Session divergence
- **WHEN** `new -y` runs without a session flag
- **THEN** the shell tmux record equals the recorded file with `new-session -d -s <name> -c <path>` then `attach-session -t <name>`, and the candidate record is exactly empty

### Requirement: Bidirectional interop
The suite SHALL run six interop cells on separate disposable fixtures: three transitions, each with the shell producing and the candidate consuming, and the reverse. The reference for a cell SHALL be the same sequence run entirely on the producer's binary on a third fixture, and the consumer's result SHALL match it after normalization.

#### Scenario: Cell definitions
- **WHEN** the cells are listed
- **THEN** transition (a) is `new -y --no-tmux feature/x` then `status --format json`, (b) is bare `clone -y <origin> <dir>` then `status --format json` in `<dir>`, and (c) is `new -y --no-tmux feature/y` then `close -f feature/y`; cells I-a1, I-b1, I-c1 are shell-to-candidate and I-a2, I-b2, I-c2 candidate-to-shell; `worktree clone` is not part of interop

#### Scenario: Shell-created worktree read by Rust
- **WHEN** cell I-a1 runs
- **THEN** the candidate's parsed `status --format json` matches the shell's own on the same state, and refs and upstreams are unchanged

#### Scenario: Rust-cloned repository read by shell
- **WHEN** cell I-b2 runs
- **THEN** the shell's parsed `status --format json` in the directory matches the candidate's own

#### Scenario: Rust-created worktree removed by shell
- **WHEN** cell I-c2 runs
- **THEN** final tree, refs, and upstreams match `new` then `close -f` run entirely on the candidate

### Requirement: Interop avoids divergent session behavior
Interop scenarios SHALL use only `--no-tmux` or explicit `--tmux`, so `DIV-D2` is not exercised.

#### Scenario: No implicit session
- **WHEN** an interop cell runs
- **THEN** no `new-session` call is recorded unless the cell passes `--tmux`

### Requirement: Matrix audit disposition
A POSIX `sh` audit SHALL read `openspec/specs/rust-parity-*/spec.md` and assign each unique `T-` ID one disposition: `existing` with its quoted name found as an `@test` name, `existing` without a quoted name (reported unresolved unless an `@test` name begins with the ID, then reported as resolved by prefix), `planned` (unresolved), `non-goal` with a registered `NG-` ID, or a documented exception. Counts SHALL be of unique IDs.

#### Scenario: Unknown quoted name
- **WHEN** an `existing` entry's quoted name matches no `@test` name
- **THEN** the audit fails and prints the ID and the name

#### Scenario: Planned entries listed
- **WHEN** entries are still `planned #8` or `planned #9`
- **THEN** the audit lists them as unresolved and does not count them as covered

### Requirement: Help and agent output use contract assertions
Differential rows for `help`, `--help`, and `agent` SHALL assert exit status, stream placement, and the R-GRM-09 pinned strings on each binary, not stdout byte equality.

#### Scenario: Wording differs outside pinned strings
- **WHEN** the candidate help text differs from the shell text outside the pinned strings
- **THEN** the row passes

### Requirement: Documented exceptions
Documented exceptions SHALL be limited to PTY-only IDs, candidate-only IDs (`T-JSN-04b`, the D5 `worktree clone` addition), and shell-only documentation IDs (`T-JSN-04c`). Each SHALL be reported with its reason and any skip SHALL be reported as skipped, never as passed.

#### Scenario: PTY prerequisite
- **WHEN** the gate is run
- **THEN** it runs on a host or CI with `script` or `WTO_PTY_SCRIPT` set, with no red-suite exception; if none is available the PTY-only cells are recorded not run and the gate is not passed

#### Scenario: Candidate-only skip
- **WHEN** the shell is the binary under test
- **THEN** `T-JSN-04b` and the `worktree clone` test report a skip with their reason

### Requirement: Gate identifiers stay outside the signed contract
Gate test labels SHALL use the form `GATE-16-NN<letter>` (not a `T-` ID, so R-TRC-02 stays intact) and SHALL appear only in this capability, not in `rust-parity-*`, the traceability matrix, or R-TRC-02's area list.

#### Scenario: Matrix unchanged by gate IDs
- **WHEN** the matrix is regenerated under R-TRC-04
- **THEN** no row changes because of a gate label

### Requirement: Gate record is truthful
The gate result SHALL be recorded in `PLAN.md` and `todo.txt` only after the runs executed and their output is linked, with each #16 acceptance criterion stated as met, not met, or not run. The record SHALL NOT claim full coverage or that all criteria are met while any planned or unresolved entry, PTY gap, or owner action remains.

#### Scenario: Sign-off outstanding
- **WHEN** R-DEC-05 is still OPEN
- **THEN** the record states full contract sign-off is an outstanding owner action

#### Scenario: Unresolved entries remain
- **WHEN** planned entries remain
- **THEN** the record marks the matrix-coverage criterion not met and the gate not passed

### Requirement: Performance caveats carried unchanged
The record SHALL cite the accepted #15 baseline with its caveats unchanged (unavailable child timing and spawn metrics, unavailable first-TUI capture, picker stub proxy, non-monotonic parent clock) and set no budget value.

#### Scenario: Caveats quoted
- **WHEN** the record cites the baseline
- **THEN** it quotes the four caveats and defines no budget

### Requirement: Tracker untouched
This change SHALL NOT edit, comment on, or close issue #16 or #8, and SHALL NOT push, merge, or open a pull request before owner approval.

#### Scenario: No tracker write
- **WHEN** the gate record is written
- **THEN** no GitHub write has been made by the change

### Requirement: Gate test identifiers
Gate tests SHALL carry the labels below, all planned for #16 and outside the signed matrix.

#### Scenario: Identifier list
- **WHEN** the gate tests are listed
- **THEN** they are:
- GATE-16-01a · planned #16 · separate fixtures, per-side stub state, and normalization (differential helper self-check)
- GATE-16-01b · planned #16 · shell-versus-shell identity scenario passes in the default run; cross-binary tests skip with a reason
- GATE-16-01c · planned #16 · divergence guards reject an unlisted ID, a class mismatch, a declared dimension without a per-side key, an exact stream mismatch, a mutation in a no-mutation run, a wrongly decoded control name, and a non-`list-sessions` tmux difference on `status`
- GATE-16-02a · planned #16 · differential scenarios over status and JSON for the read-only cells, and contract assertions (not byte equality) for help, version, and agent
- GATE-16-02b · planned #16 · differential scenarios for mutating cells (`new`, `create`, `clone`, `init`, `tmux`, `close`) including the close destructive paths (abort, dirty, unpushed, `-y`, `-f`)
- GATE-16-02c · planned #16 · per-side divergence scenarios for DIV-D1, DIV-D2, DIV-D8a
- GATE-16-03a · planned #16 · six interop cells (I-a1, I-a2, I-b1, I-b2, I-c1, I-c2) with producer reference runs
- GATE-16-04a · planned #16 · matrix audit script dispositions and unresolved list
- GATE-16-04b · planned #16 · every scenario-table row has a matching `@test`

#### Scenario: Labels outside the matrix
- **WHEN** the traceability matrix is regenerated
- **THEN** no row lists a `GATE-16-` label
