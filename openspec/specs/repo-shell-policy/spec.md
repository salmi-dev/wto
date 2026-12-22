# repo-shell-policy Specification

## Purpose

Records, in root `AGENTS.md`, the permanent repository rules that no new Python is added and that every shell script is POSIX `sh`, formatted, and lint-clean, and defines the checks that demonstrate it. It is outside the `rust-parity-*` traceability namespace.

## Requirements

### Requirement: Root agent instructions state the permanent rules
The repository SHALL contain a root `AGENTS.md` stating that no new Python scripts may be added and that every shell script SHALL be POSIX `sh`, formatted, and lint-clean, and listing the exact check commands, the `.bats` reconciliation, and the only documented exceptions (the archived Python file and the pre-existing `wto.bats` SC2314 baseline). It SHALL NOT list any shell script as an exception.

#### Scenario: Instructions exist and are complete
- **WHEN** the repository root is inspected
- **THEN** `AGENTS.md` states both rules, lists `sh -n`, `shfmt -ln posix -ci -d`, `shellcheck -s sh`, `shfmt -ln bats -ci -d`, `shellcheck -s bats`, and the bashism denylist, names the exceptions (archived `trace-matrix.py`, pre-existing `wto.bats` SC2314 findings) and no shell-script exception (in particular none for `wto`), and links `.github/PR_WORKFLOW.md`

#### Scenario: Instructions run as written
- **WHEN** each command in `AGENTS.md` is run against the repository
- **THEN** it runs with the tool versions pinned in `mise.toml` and gives the documented result

### Requirement: No new Python scripts
A change SHALL NOT add a `.py` file, a file with a Python shebang, or an invocation of Python in any script or workflow it adds **or modifies**, including the existing root `wto` and existing workflows. The archived `openspec/changes/archive/2026-12-22-rust-parity-contract/scripts/trace-matrix.py` is the only existing `.py` and is exempt as immutable history, as long as the change leaves it unmodified.

#### Scenario: Clean tree
- **WHEN** the no-Python check lists tracked and untracked non-ignored `.py` files, and scans the lines the change adds to any tracked file anywhere in the repository (`wto`, `test/`, `.github/`, and every other path except Markdown files `*.md`) plus the full content of every untracked or added non-Markdown file, including scripts and other non-Markdown files under `openspec/`
- **THEN** only the exempt archived file is listed, no file has a Python shebang, no added line invokes Python, and the documented command prints nothing and exits 0

#### Scenario: Violation detected
- **WHEN** a new `.py` file exists, or a new Python invocation is added to a new script anywhere in the repository, to the existing `wto`, to an existing workflow, or to any other tracked non-Markdown file, including one under `openspec/`
- **THEN** the check prints the finding and exits non-zero

### Requirement: Shell scripts are POSIX, formatted, and lint-clean
Every shell script in the repository, tracked or new, with no exception (for this change: the existing `wto`, `test/test_helper.sh`, `test/stubs/*`, `test/fixtures/*`), SHALL pass `sh -n`, `shfmt -ln posix -ci -d`, `shellcheck -s sh`, and the bashism denylist with no findings. The first line of every executable shell script SHALL be exactly `#!/bin/sh`.

#### Scenario: Conforming script
- **WHEN** the checks run over a conforming script
- **THEN** every check passes

#### Scenario: Unformatted script rejected
- **WHEN** a script is not formatted as `shfmt -ln posix -ci` would write it
- **THEN** `shfmt -ln posix -ci -d` reports a diff and fails

#### Scenario: Wrong shebang rejected
- **WHEN** an otherwise POSIX-clean executable script starts with `#!/bin/bash` or `#!/usr/bin/env sh`, or an executable shell script has no shebang
- **THEN** the shebang check fails

#### Scenario: Whole shell inventory checked
- **WHEN** the shell scripts are enumerated from `git ls-files -co --exclude-standard` (first line is a shell shebang, or the name ends in `.sh`; `.bats` files and the archived Python file excluded)
- **THEN** the enumerated set equals the set checked by `sh -n`, `shfmt -ln posix -ci -d`, `shellcheck -s sh`, the denylist, and the exact-shebang check, it includes `wto`, `test/test_helper.sh`, `test/stubs/*`, and `test/fixtures/*`, and every check passes for every member

### Requirement: Bashism detection is syntax-aware
`shellcheck -s sh` SHALL be the authoritative detector of Bash-only constructs (`printf %q`, `[[ ]]`, `local`, arrays, `source`, `function`, `echo -e`, process substitution, `$'..'`, `${var/…}`). The denylist `grep` SHALL be a backstop of syntax-anchored patterns that accepts the formatted `wto` without any exemption, so it SHALL NOT match an `awk` `function` definition, the words "local branch" or "source branch" inside a string, `${url#*://}`, or the awk regular expression `[[:space:]]`.

#### Scenario: Formatted wto is accepted
- **WHEN** the checks, including the denylist, run over the formatted `wto`, which contains `awk` `function` definitions and strings such as "local branch"
- **THEN** every check passes with no match and no exemption

#### Scenario: Bash-only construct rejected
- **WHEN** a script uses `printf %q`, `local`, `[[ ]]`, `source`, a `function` keyword, an array, `echo -e`, `${var//a/b}`, process substitution, or `$'..'`
- **THEN** `shellcheck -s sh` fails for each (SC3050, SC3043, SC3010, SC3046, SC2113, SC3030, SC3037, SC3060, SC3001, SC3003) and the denylist matches each construct it covers

### Requirement: Shell added to workflows is checked as extracted, de-indented text
The shell lines a change adds to a workflow `run:` block SHALL be extracted, have the YAML indentation removed, and pass `sh -n`, `shfmt -ln posix -ci -d`, `shellcheck -s sh`, and the denylist. Because the extracted lines are not a complete script, the documented check SHALL prepend an `export name=value` line for each variable assigned by earlier lines of the same `run:` block (for the Auto Release bump step, `next`), so the check is reproducible and not defeated by SC2154.

#### Scenario: Workflow shell addition checked
- **WHEN** the lines added to a workflow `run:` block are extracted and de-indented, with the documented prelude for variables assigned earlier in the block
- **THEN** `sh -n`, `shfmt -ln posix -ci -d`, `shellcheck -s sh`, and the denylist pass on the extracted lines, the documented command exits 0 silently (also when the workflow has no added lines), and an unformatted extracted line, a Bash-only construct, or a read of an undeclared variable makes it fail

### Requirement: Recorded argument vectors use a POSIX-safe encoding
Stubs and helpers SHALL record argument vectors with an encoding producible in POSIX `sh`, such as one argument per line, and SHALL NOT use `printf %q`.

#### Scenario: Argument boundaries preserved
- **WHEN** a stub records a call whose argument contains spaces
- **THEN** the record holds that argument on one line, and the stub source contains no `printf %q`

### Requirement: New or changed Bats logic is thin glue
Every line a change adds or modifies in a `.bats` file SHALL be Bats-required syntax (`@test`, `run`, `$status`, `$output`, `[[ ]]`), an assertion, or thin glue (`load`, a helper call, a `setup()`/`teardown()` that only calls the helper). New or changed reusable logic, stubs, and fixtures SHALL live in POSIX shell files.

#### Scenario: New Bats file defines no logic
- **WHEN** `test/harness.bats` is checked
- **THEN** it defines no function other than thin `setup()`/`teardown()` that only load and call the helper

### Requirement: Existing Bats helper functions are grandfathered while untouched
The existing `make_managed_repo` and `make_new_branch_fixture` in `test/wto.bats` SHALL remain byte-identical, and editing either SHALL first require moving its logic to a POSIX helper.

#### Scenario: Grandfathered helpers untouched
- **WHEN** `test/wto.bats` is compared with its state before the change
- **THEN** every changed hunk lies inside `setup()`, and the bodies of `make_managed_repo` and `make_new_branch_fixture` are byte-identical

### Requirement: Bats files are formatted and linted in Bats mode
Every `.bats` file a change adds or changes SHALL pass `shfmt -ln bats -ci -d` and `shellcheck -s bats`, except that the pre-existing `test/wto.bats` findings (8 SC2314) are tolerated provided the change adds none.

#### Scenario: New Bats file
- **WHEN** `test/harness.bats` is checked
- **THEN** both Bats-dialect checks pass with no findings

#### Scenario: Existing Bats file not made worse
- **WHEN** `test/wto.bats` is checked after the `setup()` edit
- **THEN** `shfmt -ln bats -ci -d` passes and `shellcheck -s bats` reports no more than the 8 existing SC2314 findings

### Requirement: Existing `wto` is formatted without behavior change
The existing `wto` SHALL be formatted with `shfmt -ln posix -ci` in this change, SHALL NOT be listed as an exception anywhere, and the rewrite SHALL change formatting only. `wto` SHALL pass `sh -n`, `shfmt -ln posix -ci -d`, and `shellcheck -s sh`.

#### Scenario: wto checks
- **WHEN** the checks run over `wto`
- **THEN** `sh -n`, `shfmt -ln posix -ci -d`, and `shellcheck -s sh` all pass with no findings

#### Scenario: Reformat is format-only
- **WHEN** `wto` before and after the reformat are compared
- **THEN** their `shfmt -ln posix -mn` minified forms are byte-identical, their comment lines are identical apart from leading whitespace, the file mode and the `VERSION=` line are unchanged, and the full `bats test` suite passes
