# bats-binary-agnostic-harness Specification

## Purpose

Defines how the Bats harness selects the binary under test, sources the expected version independently of that binary, isolates user, Git, and tool state, stubs external tools, and restricts differences from the shell oracle to the approved divergence list, so the same tests can run against shell `wto` and the future Rust binary. It consumes the #8 parity contract and is outside the `rust-parity-*` traceability namespace.

## Requirements

### Requirement: Binary under test is selectable independent of the repository path
The harness SHALL run the binary named by `WTO_TEST_BIN` when it is set, and SHALL default to the shell `wto` at the repository root when it is not. The repository path used for fixtures and the binary path SHALL be separate settings.

#### Scenario: Default binary
- **WHEN** `bats test` runs with `WTO_TEST_BIN` unset
- **THEN** the tests run the shell `wto` at the repository root and pass as before

#### Scenario: Override binary
- **WHEN** `WTO_TEST_BIN` names an executable outside the repository
- **THEN** every `wto` invocation in the suite uses that executable and the repository root is still used for fixtures

#### Scenario: Override proven by a forwarding executable
- **WHEN** the full `bats test` suite runs with `WTO_TEST_BIN` naming an out-of-tree executable that records each invocation and forwards to the shell `wto`
- **THEN** the suite passes, and the record is non-empty with invocations from fixture directories

#### Scenario: Unusable binary
- **WHEN** `WTO_TEST_BIN` names a path that does not exist or is not executable
- **THEN** setup fails with a message naming the path, before any test runs the binary

### Requirement: Expected version is sourced independently of the binary
The harness SHALL obtain the expected version from `WTO_TEST_EXPECTED_VERSION` when set, otherwise (with no override binary) from the tracked `test/expected-version`, which SHALL hold exactly one `MAJOR.MINOR.PATCH` line. It SHALL NOT derive the version from the selected binary or the shell `wto`, SHALL require `WTO_TEST_EXPECTED_VERSION` when `WTO_TEST_BIN` is set, and SHALL fail setup, naming the source, on a missing, empty, multi-line, or malformed value.

#### Scenario: Default version source
- **WHEN** neither `WTO_TEST_BIN` nor `WTO_TEST_EXPECTED_VERSION` is set
- **THEN** the expected version equals the single SemVer line of `test/expected-version`

#### Scenario: Explicit version
- **WHEN** `WTO_TEST_EXPECTED_VERSION` is set
- **THEN** version assertions compare against that value regardless of the binary

#### Scenario: Missing version for an override binary
- **WHEN** `WTO_TEST_BIN` is set and `WTO_TEST_EXPECTED_VERSION` is not
- **THEN** setup fails with a message saying the expected version must be provided

#### Scenario: Missing default version file
- **WHEN** no override is set and `test/expected-version` is missing or empty
- **THEN** setup fails with a message naming that file

#### Scenario: Wrong version fails
- **WHEN** the selected binary prints a version different from the expected version
- **THEN** the existing version tests fail

#### Scenario: Version file is exactly one line
- **WHEN** `test/expected-version` holds a version followed by a blank line, or more than one line
- **THEN** setup fails with a message naming the file and saying it must hold exactly one line

#### Scenario: Nested forwarder proof uses the shell version
- **WHEN** the self-test proves binary selection by running the existing version tests against a forwarder that targets the shell `wto`, while the outer run selects a candidate with another version through `WTO_TEST_BIN` and `WTO_TEST_EXPECTED_VERSION` (for example `0.0.0`)
- **THEN** the nested proof expects the shell version read from `test/expected-version`, independent of the outer override, and passes

#### Scenario: Version file stays current across releases
- **WHEN** the shell release bump changes `VERSION=` in `wto`
- **THEN** the same release commit updates `test/expected-version`, and a self-test run with the default binary fails if the two differ

### Requirement: Each test runs in isolated user, Git, and tool state
Each test SHALL run with `HOME`, the `XDG_*` directories, Git configuration, and tmux state confined to that test's temporary directory, so the tester's real configuration SHALL NOT affect results. Inherited Git variables that change configuration, repository location, templates, transport policy, or trace output SHALL be removed, so fixture Git commands cannot write outside the test directory or run a tester's hook.

#### Scenario: Real home is not used
- **WHEN** a test inspects `HOME` and the XDG variables
- **THEN** each points inside the test's temporary directory and not at the tester's real home

#### Scenario: Git global configuration is isolated
- **WHEN** the tester's global Git configuration sets a value such as `init.defaultBranch`
- **THEN** that value does not change the outcome of any test

#### Scenario: Injected Git command-scope configuration does not leak
- **WHEN** the environment carries `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_*`, `GIT_CONFIG_VALUE_*`, `GIT_CONFIG_PARAMETERS`, `GIT_CONFIG`, `GIT_DIR`, `GIT_WORK_TREE`, or `GIT_INDEX_FILE` before harness setup, for example `GIT_CONFIG_COUNT=1` with a distinctive key
- **THEN** a Git child process started afterward does not see that key or value, and fixture commits are unaffected by an injected `commit.gpgSign=true`

#### Scenario: Git object and common directory overrides do not escape
- **WHEN** `GIT_OBJECT_DIRECTORY` and `GIT_COMMON_DIR` name a scratch directory outside the test repository before harness setup (a control commit without the isolation does write there)
- **THEN** after the isolation a fixture repository and commit leave that directory empty and write only inside the fixture repository

#### Scenario: Git template directory and trace outputs do not leak
- **WHEN** `GIT_TEMPLATE_DIR` names a scratch template holding a `post-commit` hook (a tracked static fixture that reports through an exported marker path, so no path is written into hook source, also under a temporary directory whose name holds shell syntax), and `GIT_TRACE`, `GIT_TRACE2`, and `GIT_TRACE_SETUP` name a scratch file, before harness setup (a control commit without the isolation runs the hook and writes the trace)
- **THEN** after the isolation the fixture repositories run no hook and create no trace file

#### Scenario: Restrictive Git protocol policy does not block fixtures
- **WHEN** `GIT_ALLOW_PROTOCOL=https` is exported before harness setup (a control local clone fails with the `file` transport forbidden)
- **THEN** after the isolation the managed fixture builds through local-file clone and fetch

#### Scenario: Inherited user-protocol marker does not block fixtures
- **WHEN** `GIT_PROTOCOL_FROM_USER=0` is exported before harness setup (a control local clone fails with the `file` transport forbidden)
- **THEN** after the isolation the managed fixture builds through local-file clone and fetch

#### Scenario: Ambient tmux session
- **WHEN** the tests run inside a tmux session (`TMUX` set)
- **THEN** no test reads or changes that session

### Requirement: External tools are deterministic stubs
The harness SHALL place fake `gh`, `fzf`, and `tmux` executables first on `PATH`, in a per-test shim directory that also holds a `git` link to the real Git, so tests that rebuild `PATH` from `dirname "$(command -v git)"` still resolve the stubs. The shim builder SHALL be idempotent. No stub SHALL use the network or contact a real tmux server.

#### Scenario: Stubs survive PATH rebuilding
- **WHEN** an existing test runs `env PATH="$(dirname "$(command -v git)"):/usr/bin:/bin" "$WTO" status`
- **THEN** that run uses the stub `gh` and `tmux`, not any real tool, and the run records no unexpected call

#### Scenario: Shim rebuild keeps the real Git link
- **WHEN** the shim directory is rebuilt repeatedly after setup (so `git` already resolves to the shim link)
- **THEN** after each rebuild the `git` link still targets the real Git (not itself), `git --version` succeeds, and a `PATH` rebuilt from `dirname "$(command -v git)"` still resolves `tmux` to the shim

### Requirement: The gh stub models only the `wto status` PR query
The `gh` stub SHALL model the tab-separated `headRefName`, `#number`, `state`, `url` lines of the exact `wto status` query (`pr list [--repo <name>] --state all --limit 100 --json number,headRefName,state,url` with the status `--template`) and default to an empty list. Any other `pr list` query `wto` issues, such as the open-PR chooser query selecting `updatedAt`, SHALL be an unmodeled call until it has its own fixture.

#### Scenario: Stubbed gh
- **WHEN** a test runs `wto` with the stubs on `PATH` and a canned PR list
- **THEN** the exact `wto status` `gh pr list` query returns that list in the tab-separated format and no network call occurs

#### Scenario: Default empty list
- **WHEN** `wto status` runs with no canned PR list
- **THEN** `gh pr list` succeeds with empty output

#### Scenario: Other PR list queries are unexpected
- **WHEN** `gh pr list` is called with the open-PR chooser query, a different template, or a changed argument
- **THEN** the stub returns no canned data, records the call as unexpected, and exits 97

### Requirement: Harness support code is POSIX shell
The harness helper, the `gh`/`fzf`/`tmux` stubs, and the fake-binary and sentinel fixtures SHALL be POSIX `sh` scripts that pass the repository shell policy, and SHALL NOT use Bash-only constructs such as `printf %q`.

#### Scenario: Support files conform
- **WHEN** the shell policy checks run over `test/test_helper.sh`, `test/stubs/*`, and `test/fixtures/*` (including the failing `tmux` sentinel)
- **THEN** every check passes

### Requirement: Unsupported stub invocations fail the test
Any invocation a stub does not support SHALL be recorded per test and exit with a distinct non-zero status, and the test SHALL fail at teardown if any such call was recorded, even when the caller ignores the child's exit status.

#### Scenario: Unsupported invocation fails the test
- **WHEN** a stub receives arguments it has no canned response for and the caller ignores the exit status (for example `gh … || true`)
- **THEN** the call is recorded, the stub prints a message to stderr and exits non-zero, and the test fails at teardown listing the call

#### Scenario: Supported invocation passes
- **WHEN** a test performs only supported stub invocations
- **THEN** teardown passes

### Requirement: Recording tmux stub supports session assertions
The `tmux` stub SHALL append each invocation to a per-test record that tests can read, as a `call` line followed by one `arg=<value>` line per argument, preserving argument boundaries without any non-POSIX shell feature such as `printf %q`. Session behavior SHALL be asserted against this record and never against a real tmux server (T-DEL-06b).

#### Scenario: Recorded invocation
- **WHEN** a test invokes the stub as `tmux new-session -d -s "name with spaces"`
- **THEN** the record contains one entry with exactly `call`, `arg=new-session`, `arg=-d`, `arg=-s`, `arg=name with spaces`, with the spaced name on a single line

#### Scenario: Actual status operation uses the recording stub
- **WHEN** a test runs `"$WTO" status` through the existing `env PATH="$(dirname "$(command -v git)"):/usr/bin:/bin"` pattern against a managed fixture
- **THEN** the record contains the `list-sessions` call (with its `arg=` lines) issued by `wto status`

#### Scenario: No real server
- **WHEN** the suite finishes
- **THEN** no tmux server was started and the tester's tmux sessions are unchanged

#### Scenario: Negative proof never reaches a real tmux
- **WHEN** the recorded-call assertions of T-DEL-06b are proven to fail by replacing the shim `tmux` with a tracked failing sentinel executable
- **THEN** the shim directory still holds a `tmux` entry first on `PATH` (the stub is never removed), the sentinel records that it was called and exits non-zero, the assertions fail; the shim entry is always resolved first, so a real `tmux` is never run and no server starts

### Requirement: Divergences are limited to the contract's list
The harness SHALL keep a divergence allowlist whose IDs equal exactly the divergence IDs listed in the `rust-parity-decisions` divergence register, currently `DIV-D1`, `DIV-D2`, and `DIV-D8a`. An output comparison SHALL accept a difference between oracle and candidate stdout only when it exactly matches a declared difference carrying an allowlisted ID, and SHALL fail on any other difference, including an additional difference beside a listed one (T-DEC-03a).

#### Scenario: Listed difference accepted
- **WHEN** oracle and candidate outputs differ in one line, exactly as declared with `DIV-D1`
- **THEN** the comparison passes

#### Scenario: Unknown ID rejected
- **WHEN** a difference is declared with an ID such as `DIV-X9`, or with no ID
- **THEN** the declaration fails and names the ID as unlisted

#### Scenario: Unlisted difference rejected
- **WHEN** the outputs differ in a line no declaration covers
- **THEN** the comparison fails

#### Scenario: Additional stdout difference rejected
- **WHEN** the outputs contain a declared, listed difference and also a second unlisted difference
- **THEN** the comparison fails

#### Scenario: Allowlist drifts from the contract
- **WHEN** the allowlist has an ID the contract does not list, or lacks one it lists
- **THEN** the allowlist self-test fails, naming the difference

### Requirement: Output comparison inputs are checked and exactly represented
The comparison SHALL fail on a missing or unreadable output file, on an output file that is not a regular file (a FIFO or directory, rejected before any read so it can never block), on any failure to read an output or declaration file (never treating a read error as empty output), and on a final-newline mismatch; it SHALL compare lines as strings, never as numbers; and a declaration SHALL be stored without an in-band separator (U+001C is representable) and reject any newline.

#### Scenario: Missing output file rejected
- **WHEN** the oracle file or the candidate file does not exist, while the other file is empty or also missing
- **THEN** the comparison fails naming the missing file

#### Scenario: Scratch file never aliases an input
- **WHEN** the oracle is a nonempty file at the former fixed scratch path `last-byte` in the test directory and the candidate is empty
- **THEN** the comparison fails and the oracle content is unchanged

#### Scenario: Read failure rejected
- **WHEN** an output file cannot be read (for example it is a directory or has no read permission) while the other file is empty, or a declaration file cannot be read
- **THEN** the comparison fails naming that file

#### Scenario: Numeric-looking lines compare as strings
- **WHEN** the oracle line is `01` and the candidate line is `1` with no declaration, or the lines are `1.0` and `2` against a declared pair `1` and `2`
- **THEN** the comparison fails as an unlisted difference (and, for the declaration, a stale declaration), while a declaration of the exact pair `01`, `1` passes

#### Scenario: Final newline difference rejected
- **WHEN** one output ends with a newline and the other does not, with otherwise identical lines
- **THEN** the comparison fails in both directions

#### Scenario: Control character in a declaration
- **WHEN** a difference is declared with a line containing U+001C, and the outputs differ by exactly that pair
- **THEN** the comparison passes, and a near miss that would split the same bytes differently (oracle `a`, candidate `b<U+001C>c` against the declared pair `a<U+001C>b`, `c`) fails as an unlisted difference with a stale declaration

#### Scenario: Newline in a declaration rejected
- **WHEN** a declaration ID, oracle line, or candidate line contains a newline (including an ID that embeds an allowlisted ID on another line)
- **THEN** the declaration fails and nothing is recorded

### Requirement: Filesystem paths are never parsed as shell source
The harness SHALL pass checkout, temporary, and fixture paths to evaluated snippets, generated probe files, and child shells through environment variables or positional arguments, and SHALL keep the evaluated or generated source text static, so a path containing spaces or shell syntax neither breaks nor executes.

#### Scenario: Checkout and temporary directory with spaces and shell syntax
- **WHEN** the harness runs from a checkout and a temporary directory whose names contain spaces, quotes, `$(...)`, backticks, and `;`
- **THEN** setup, the stub and tmux assertions, and a real `wto status` run succeed, and no command embedded in a path runs

### Requirement: Harness changes preserve existing test behavior
The harness changes SHALL NOT change the behavior of shell `wto` (its only change is `shfmt` formatting, required by the repository shell policy) or the existing assertions in `test/wto.bats`; only binary and version selection in `setup()` and the loading and calling of the harness helper may change there. All existing tests SHALL pass against the shell `wto`.

#### Scenario: Existing suite
- **WHEN** `bats test` runs with no environment overrides
- **THEN** all pre-existing tests pass, and `wto` differs from its state before this change only in formatting (its `shfmt -ln posix -mn` minified form is byte-identical before and after)

#### Scenario: Later second-binary run
- **WHEN** the Rust binary exists and `WTO_TEST_BIN` and `WTO_TEST_EXPECTED_VERSION` are set
- **THEN** the same test files run against it without being copied or edited

#### Scenario: Relative binary override in the whole suite
- **WHEN** the whole suite runs from the repository root with `WTO_TEST_BIN=./wto` and `WTO_TEST_EXPECTED_VERSION` set, including the nested checkout-path probe that starts from another directory
- **THEN** every test passes, because nested runs receive the already-resolved absolute binary and expected version

### Requirement: Harness tests map to the existing contract matrix
The harness SHALL provide Bats tests whose names begin with `T-DEC-03a` and `T-DEL-06b`, matching the planned entries of the existing R-DEC-03 and R-DEL-06 rows of the #8 traceability matrix. The harness change SHALL NOT edit the `rust-parity-*` specs.

#### Scenario: Names resolve to matrix rows
- **WHEN** the acceptance check runs
- **THEN** `test/harness.bats` contains tests named with `T-DEC-03a` and `T-DEL-06b`, and the matrix rows for R-DEC-03 and R-DEL-06 name those IDs
