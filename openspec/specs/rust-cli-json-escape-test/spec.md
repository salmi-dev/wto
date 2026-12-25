# rust-cli-json-escape-test Specification

## Purpose

Documents the one Rust-candidate-only Bats regression test for T-JSN-04b (R-JSN-04, D8a): an integration-level check, run through the real `status --format json` pipeline, that the Rust candidate escapes every representable D8a control character as the lowercase `\u00xx` form, including a NUL in a `gh` PR URL field. Kept as its own small capability, separate from `rust-cli-status-json`, because it is test/traceability documentation of a candidate-only regression test, not a change to any `status --format json` behavior requirement.

## Requirements

### Requirement: Candidate-only D8a control-escape regression test
A Bats integration test SHALL exist that exercises the Rust candidate's `status --format json` pipeline end-to-end, asserting the lowercase `\u00xx` escape for every representable D8a control character. This test SHALL run only when the binary under test is not the repository's own shell `wto` and SHALL `skip` (not pass or fail) under the shell oracle, per DIV-D8a; it is not a shared shell/Rust parity test and changes no `status --format json` behavior requirement.

#### Scenario: Candidate-only Bats regression exercises the full status pipeline
- **WHEN** the Bats suite runs with `WTO_TEST_BIN` selecting the Rust candidate, against a fake worktree path holding every representable D8a control character (U+0001–U+0008, U+000B, U+000C, U+000E–U+001F) and a PR URL holding an embedded NUL (U+0000), in the test named `T-JSN-04b the Rust candidate's status --format json escapes every remaining D8a control character as lowercase u00xx, including a NUL in the PR URL, and skips entirely for the shell oracle` (`test/rust_candidate_control_escape.bats`)
- **THEN** `status --format json`'s output contains the lowercase `\u00xx` escape for each of those characters, including `\u0000` for the NUL, with no uppercase variant; the decode-and-compare round trip for this character set stays the job of the existing Rust unit test `status::json::tests::every_remaining_control_character_uses_lowercase_u00xx_and_round_trips`, not duplicated here

#### Scenario: Shell oracle skip
- **WHEN** the identical test runs against the repository's own shell `wto` (whether selected by default or by a `WTO_TEST_BIN` override that still resolves to that binary)
- **THEN** the test reports `skip`, not a pass or a failure, because DIV-D8a (R-JSN-04 of `rust-parity-status-output`) makes this scenario impossible for the shell oracle by design
