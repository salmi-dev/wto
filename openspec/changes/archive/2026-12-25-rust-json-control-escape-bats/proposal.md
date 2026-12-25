# Proposal

## Why

Issue #13's `rust-cli-status-json` capability implements D8a's exhaustive JSON control-character escaping (every control character U+0000–U+001F other than `\\ \" \t \r \n` is encoded as the lowercase six-character `\u00xx` escape). That behavior is verified today by one Rust unit test, `status::json::tests::every_remaining_control_character_uses_lowercase_u00xx_and_round_trips`. The two most recent #13 slices (`rust-cli-status-json-discovery`, `rust-cli-terminal-status-version`) both deliberately left the matching contract test ID, T-JSN-04b, at `planned #13` rather than `existing`, because the project's `existing` status (R-TRC-02) denotes a current Bats test, and the existing shared parity suites pass identically against the shell `wto` and the Rust candidate — but this scenario cannot: the shell oracle (`json_escape`) emits these same control characters raw instead of `\u00xx` (DIV-D8a), an intentional, owner-approved divergence, not a shared-behavior case. Shell-only characterization suites are separately excluded from Rust-candidate runs while #14 mutating commands remain deferred. The discovery-change proposal's own traceability note said as much: "no single Bats test can pass against both the shell `wto` and the Rust candidate for this scenario."

That note undersells what is possible: a Bats test can target the Rust candidate only and explicitly `skip` whenever the resolved binary under test is the repository's shell `wto`. This follows the harness's binary-specific skip pattern, but checks the resolved path rather than merely whether `WTO_TEST_BIN` is set: `test/harness.bats` has a nested self-test that sets `WTO_TEST_BIN=./wto` while still selecting the shell oracle. Closing T-JSN-04b this way gives the contract an integration-level (not just unit-level) regression test for D8a, run through the real `status --format json` pipeline (discovery, worktree enumeration, `gh` enrichment, JSON assembly) rather than only through `escape_json_string` in isolation, while being honest that it is a candidate-only regression test, not a shell/Rust parity test.

This change is test/traceability-only: it documents and closes out a `Verification:`/matrix gap, it does not change any `status --format json` behavior requirement. `rust-cli-status-json`'s own requirements (and `rust-parity-status-output`'s R-JSN-04 prose and `Status:` line) are untouched; the new test is documented in its own small capability instead of being folded into the signed `status --format json` requirement text.

## What Changes

- Add one new Rust-candidate-only Bats test (new file, plus a POSIX sourced helper for its setup and assertions) that runs the built Rust `status --format json` pipeline against: a fake `.bare` directory (so base-directory discovery succeeds via the filesystem walk, with no `git` call); the tracked `test/fixtures/fake-child` fixture in `FAKE_CHILD_MODE=record`, swapped in as the `git` shim via `harness_replace_shim` (defined in `test/test_helper.sh`), with one canned `git worktree list --porcelain` response describing a single fictional (never created on disk) worktree whose path embeds every representable D8a control character (U+0001–U+0008, U+000B, U+000C, U+000E–U+001F); the existing `gh` Bats stub, given a `gh-pr-list.tsv` fixture row whose PR URL embeds a NUL (U+0000); and the existing `tmux` Bats stub's default (no session). The test's `setup()` calls `harness_setup` only — never `characterization_helper.sh`'s `characterization_setup`, which runs two real `git config --global` calls before any shim swap — so no real `git`, `gh`, `fzf`, or `tmux` call occurs at any point in the test, no network or credential is touched, and no shell script is generated at test run time.
- The test asserts the emitted JSON contains the lowercase `\u00xx` escape for every one of those characters (including `\u0000` for the PR URL's NUL) and no uppercase variant; it does not re-implement a JSON decoder — the round-trip (decode-and-compare) proof for this exact character set is already the job of the existing Rust unit test named above, so this Bats test's only new contribution is exercising the full candidate binary/process path, not re-proving the escaping algorithm.
- The test `skip`s outright (not a false pass) whenever the resolved binary under test is the repository's own shell `wto` — whether by default or via a `WTO_TEST_BIN` override that still resolves to that binary — because the shell oracle cannot produce this output by design (DIV-D8a); it never runs as a shared parity assertion and is never added to a file whose header claims shell/Rust equivalence.
- Add a new capability, `rust-cli-json-escape-test`, that documents this candidate-only regression test by name and explains why it `skip`s for the shell oracle (DIV-D8a). `rust-cli-status-json`'s own requirements are unchanged by this change.
- Update T-JSN-04b's `Verification:` entry in `rust-parity-status-output` (R-JSN-04) from `planned #13` to `existing "<exact Bats test name>"`, and the corresponding cell in the `rust-parity-traceability` matrix, with no other requirement prose, `Status:` line, or matrix cell touched.

Out of scope: any other T-JSN-04* entry; the status table renderer or any other deferred #13/#14 behavior; the tracker, PR, `PLAN.md`, or `todo.txt`.

## Capabilities

### Added Capabilities

- `rust-cli-json-escape-test`: documents the new Rust-candidate-only Bats regression test for D8a's exhaustive JSON control-character escaping (T-JSN-04b) — what it exercises, its fixture shape, and why it `skip`s for the shell oracle. Kept as its own small capability, separate from `rust-cli-status-json`, because it is test/traceability documentation, not a change to any `status --format json` behavior requirement.

### Modified Capabilities

- `rust-parity-status-output`: R-JSN-04's `Verification:` list changes only its T-JSN-04b entry, from `planned #13` to `existing "<exact Bats test name>"`. The requirement's `Status:` line, prose, and scenarios are unchanged.
- `rust-parity-traceability`: the traceability matrix's R-JSN-04 row changes only its T-JSN-04b cell to match. No other row changes.

## Impact

- Code: none. No `src/` file changes. No `rust-cli-status-json` or `rust-parity-status-output` requirement prose changes (test/traceability-only change).
- Tests: one new Bats file under `test/` holds the single candidate-only test, plus one new POSIX sourced helper file (loaded with `load`) holds its setup (fake `.bare` directory, `fake-child` git-shim swap and recorded response, `gh-pr-list.tsv` fixture row) and its escape assertions; its `setup()` calls `harness_setup` (never `characterization_setup`) so no real `git config` call happens; no existing Bats file is changed, and no new entries are added in `test/stubs/` or `test/fixtures/` (the existing `fake-child`, `gh`, and `tmux` fixtures are reused unmodified).
- Dependencies: none added.
- Users: none. The shell `wto` remains the released tool; this is Rust-candidate-only internal test coverage.

## Traceability

| Contract requirement | Test IDs addressed by this change |
|---|---|
| R-JSN-04 | T-JSN-04b (becomes `existing`; T-JSN-04a and T-JSN-04c are unchanged, already `existing`) |

No other requirement's verification list changes.
