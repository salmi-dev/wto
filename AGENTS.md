# AGENTS.md

Permanent rules for every change in this repository, for humans and agents alike. Rewrite work targets the `next` branch. Follow [`.github/PR_WORKFLOW.md`](.github/PR_WORKFLOW.md) when you create or update a pull request.

After a PR targeting `next` merges, manually link it to its issue from the issue page's **Development** section: choose **Link a pull request**, select the merged PR, and apply. `Refs #N` creates a cross-reference but is not this Development link. Verify the PR appears in the issue's Development section. Since `next` is not the default branch, GitHub will not auto-close the issue; close it manually only when its acceptance criteria are met, then update the Project status and outcome as described in `.github/PR_WORKFLOW.md`.

All commands below run from the repository root through `mise x --`, so the tool versions pinned in `mise.toml` (Bats 1.14.0, ShellCheck 0.11.0, shfmt 3.14.1) are used. Replace `wto` with the file you check; the "Result" lines describe the current `wto` and `test/wto.bats`.

## Rule 1: no new Python

- Do not add a `.py` file, a file with a Python shebang, or a Python invocation to any script or workflow you add **or modify**, including the existing root `wto` and the existing workflows. Write scripts and checks in POSIX `sh` (with `grep`, `sed`, `awk`, `perl`, as the workflows already do).
- The only exemption is the archived, immutable `openspec/changes/archive/2026-12-22-rust-parity-contract/scripts/trace-matrix.py` (it is the only existing `.py`), as long as it stays unmodified.
- This rule applies to code, not to prose: only Markdown files (`*.md`, which includes `AGENTS.md` and the `openspec/` documents that state the rule) are not scanned. Every other file is scanned, including scripts and other non-Markdown files under `openspec/`.

No-Python check (`base` is the commit the work branches from: `git rev-parse HEAD` before committing, the merge-base with the base branch afterwards). It scans every changed file in the repository, not a fixed list of directories: the lines added to tracked files, plus the full content of untracked and added files, except Markdown prose (`*.md`). It prints each finding and exits non-zero; it prints nothing and exits 0 when the tree is clean:

```sh
base=$(git merge-base HEAD origin/next)
exempt=openspec/changes/archive/2026-12-22-rust-parity-contract/scripts/trace-matrix.py
pattern='(^|[[:space:];&|(/])python[0-9.]*([[:space:]]|$)'
prose='\.md$'
status=0

# (a) only the exempt file is a .py file, and it is unmodified
found=$(git ls-files -co --exclude-standard -- '*.py' | grep -vFx "$exempt")
[ -z "$found" ] || { printf 'python file: %s\n' "$found" >&2; status=1; }
found=$(git diff --name-only "$base" -- '*.py' | grep -Fx "$exempt")
[ -z "$found" ] || { printf 'exempt file modified: %s\n' "$found" >&2; status=1; }
# (b) no file has a Python shebang (the exempt file is the only listed one)
found=$(git ls-files -co --exclude-standard | grep -vFx "$exempt" | while IFS= read -r f; do
	[ ! -f "$f" ] || grep -lI '^#!.*python' "$f"
done)
[ -z "$found" ] || { printf 'python shebang: %s\n' "$found" >&2; status=1; }
# (c) no Python invocation: lines added to any changed file, then the full content of every untracked or added file
found=$(git diff -U0 "$base" -- . | PROSE=$prose PATTERN=$pattern awk '
	/^\+\+\+ / { file = substr($0, 7); next }
	/^\+/ && file !~ ENVIRON["PROSE"] && substr($0, 2) ~ ENVIRON["PATTERN"] { print file ": " substr($0, 2) }')
[ -z "$found" ] || { printf 'python invocation added: %s\n' "$found" >&2; status=1; }
found=$({ git ls-files -o --exclude-standard; git diff --name-only --diff-filter=A "$base" --; } | sort -u | grep -vE "$prose" | while IFS= read -r f; do
	[ ! -f "$f" ] || grep -nIE "$pattern" /dev/null "$f"
done)
[ -z "$found" ] || { printf 'python invocation in new file: %s\n' "$found" >&2; status=1; }

[ "$status" -eq 0 ]
```

Result: every check prints nothing (the first listing of (a) holds only the exempt file, which the filter removes) and the final line exits 0. Run it from the repository root. To prove it still detects a violation, run it in a scratch clone (`git clone -q . "$tmp/clone"`) after adding a `python3 x.py` line to a tracked file outside `wto`, `test/`, and `.github/`, or after adding an untracked script containing one: it must print the finding and exit non-zero.

## Rule 2: every shell script is POSIX `sh`, formatted, and lint-clean

- Every shell script (first line a shell shebang, or a name ending in `.sh`) is POSIX `sh`, with **no exception**; the root `wto` is covered. There is no shell-script exception in this repository.
- Every executable shell script has first line exactly `#!/bin/sh` (not `#!/bin/bash`, `#!/usr/bin/env sh`, `#!/bin/dash`, nor a trailing argument). A non-executable sourced helper needs no shebang.
- Every shell script passes all of these with no findings (run on `wto` as the example; each prints nothing and exits 0):

```sh
mise x -- sh -n wto
mise x -- shfmt -ln posix -ci -d wto
mise x -- shellcheck -s sh wto
[ "$(head -n 1 wto)" = '#!/bin/sh' ]
```

- `shellcheck -s sh` is the authoritative detector of Bash-only constructs (`printf %q` SC3050, `[[ ]]` SC3010, `local` SC3043, `source` SC3046, `function` SC2113, arrays SC3030, `echo -e` SC3037, `${var//a/b}` SC3060, `<( )` SC3001, `$'...'` SC3003). Also run `dash -n FILE` or `busybox sh -n FILE` when one is installed, because `/bin/sh` is Bash on some machines.
- The syntax-anchored bashism denylist is only a backstop. It never matches the `awk` `function` definitions, the words "local branch"/"source branch" in strings, `${url#*://}`, or the awk regular expression `[[:space:]]`, and so needs no exemption; `function` and arrays are left to ShellCheck. It prints nothing and exits 0 when the file is clean (comment lines are excluded):

```sh
! grep -nE -e '^[[:space:]]*(local|source)[[:space:]]' -e '(;|&&|\|\||\{|\(|then|do|else)[[:space:]]*(local|source)[[:space:]]+[A-Za-z_./"$]' -e '\[\[[[:space:]]' -e 'printf[^|;]*%q' -e '[[:space:]]<\(' -e 'echo[[:space:]]+-e' -e "[\$]'" -e '\$\{[A-Za-z_][A-Za-z_0-9]*/' wto | grep -vE '^[0-9]+:[[:space:]]*#'
```

- Shell added to a workflow `run:` block is extracted (added lines only, against the same `base` as Rule 1), de-indented by the block's YAML indentation, and checked with the same commands. The extracted lines are not a complete script: variables assigned by earlier lines of the same `run:` block would be reported as unassigned (SC2154), so the extraction needs a prelude of one assignment per such variable. For the release bump step of `.github/workflows/auto-release.yml` (indentation 10, earlier lines assign `next`) the reproducible check is below; it prints nothing and exits 0 when the added lines are clean (and also when the workflow has no added lines):

```sh
base=$(git merge-base HEAD origin/next)
workflow=.github/workflows/auto-release.yml
indent=10
prelude='export next=0.0.0'
tmp=$(mktemp -d)
status=0

git diff -U0 "$base" -- "$workflow" | grep '^+' | grep -v '^+++ ' | sed "s/^+//; s/^ \{$indent\}//" >"$tmp/added.sh"
{ echo "$prelude"; cat "$tmp/added.sh"; } >"$tmp/run-block.sh"
sh -n "$tmp/run-block.sh" || status=1
mise x -- shfmt -ln posix -ci -d "$tmp/run-block.sh" || status=1
mise x -- shellcheck -s sh "$tmp/run-block.sh" || status=1
! grep -nE -e '^[[:space:]]*(local|source)[[:space:]]' -e '(;|&&|\|\||\{|\(|then|do|else)[[:space:]]*(local|source)[[:space:]]+[A-Za-z_./"$]' -e '\[\[[[:space:]]' -e 'printf[^|;]*%q' -e '[[:space:]]<\(' -e 'echo[[:space:]]+-e' -e "[\$]'" -e '\$\{[A-Za-z_][A-Za-z_0-9]*/' "$tmp/added.sh" | grep -vE '^[0-9]+:[[:space:]]*#' || status=1

rm -rf "$tmp"
[ "$status" -eq 0 ]
```

  Another workflow needs its own `workflow`, `indent`, and `prelude` values. Each prelude assignment is written as `export name=value`, so ShellCheck does not report it as unused when the added lines do not read it.

## Rust code, tests, and Rustdoc

- Use the pinned toolchain in `rust-toolchain.toml` and keep its version aligned with `Cargo.toml`'s `rust-version`. Do not add a dependency or change the MSRV/toolchain without a focused reason and lockfile/CI verification.
- Keep `src/main.rs` as a thin entry point. All child-process creation goes through `src/process/runner.rs`; never add another `Command::new`, shell command string, or `sh -c` path. Preserve the runner's explicit argv, cwd, environment, stream, cancellation, and redaction contracts in `openspec/specs/process-runner/spec.md` and `process-error-model/spec.md`.
- Prefer focused modules over monolithic files. Split by responsibility (types/validation, execution, error model, command adapter) rather than accumulating unrelated logic. Treat roughly 300 lines of production code as a review prompt—not a hard limit—to consider splitting when the file contains separable concerns. Do not split mechanically just to satisfy a number; avoid expanding existing large modules without considering a scoped split.
- Keep tests organized by behavior. `src/process/tests.rs` is already large; put new test groups in focused child modules/files instead of continually appending unrelated cases. Use the tracked fake child for process tests; do not make tests depend on real `git`, `gh`, `fzf`, or `tmux`, the network, credentials, or shell scripts generated at runtime.
- Document Rust modules with `//!` and every public item with `///`. Rustdoc should explain observable behavior, invariants, error/cancellation semantics, security/redaction guarantees, and important edge cases—not merely restate the signature. Add intra-doc links for related types; include examples only when they are stable and useful. Keep docs consistent with the OpenSpec requirements.
- Run all Rust checks with the pinned toolchain:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc --locked --no-deps
```

  The current Rust CI enforces fmt, Clippy, and tests; Rustdoc is a required local check and should be added to CI when the workflow is next deliberately updated.
- When an issue changes a contract, architecture, toolchain, or milestone status, update the relevant OpenSpec and keep `PLAN.md`/`todo.txt` accurate. GitHub issues and Project #3 remain authoritative for tracker state.

## Bats files

`.bats` files are not POSIX shell, so they are checked in Bats mode:

```sh
mise x -- shfmt -ln bats -ci -d test/wto.bats
mise x -- shellcheck -s bats test/wto.bats
```

- Result: `shfmt` prints nothing; `shellcheck` reports exactly the 8 pre-existing SC2314 findings of `test/wto.bats` (`!` without `run`) and nothing else. The change must not add findings. Do not fix them inside an unrelated change; a dedicated change replaces them with `run !`.
- Every line you add or modify in a `.bats` file is Bats syntax (`@test`, `run`, `$status`, `$output`, `[[ ]]`), an assertion, or thin glue (`load`, a helper call, a `setup()`/`teardown()` that only calls the helper). New or changed reusable logic (isolation, stubs, comparison, fixtures) lives in POSIX files such as `test/test_helper.sh`, `test/stubs/*`, and `test/fixtures/*`.
- The existing functions `make_managed_repo` and `make_new_branch_fixture` in `test/wto.bats` are grandfathered while untouched: they stay byte-identical, and editing either first requires moving its logic to a POSIX helper.
- Generated throwaway `.bats` probes inside self-tests are exempt; any executable they use is a tracked, linted fixture rather than a heredoc.

## Validation

Run the suite with `mise x -- bats test` (all tests must pass), and the smoke commands of `.github/workflows/ci.yml`: `WTO_COLOR=never ./wto --help` and `WTO_COLOR=never ./wto version`. These rules are enforced manually until CI automation is added (tracked separately with #11).
