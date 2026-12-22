# Pull request workflow for agents

Use this checklist whenever you create or update a pull request in `salmi-dev/wto`.

## 1. Find and link the work item

- Identify the primary GitHub issue before opening the PR. If work has no issue, ask the owner whether to create one rather than inventing a tracking number.
- Include a non-closing reference in the PR body, for example `Refs #8`. Mention additional related issues with `Refs #N` as appropriate.
- Rewrite PRs normally target `next`. The sole exception is the Phase 6 cutover PR for #26, which targets `main` after its gates are approved. Never target `main` for ordinary rewrite work.
- **Do not use `Closes #N` for a PR targeting `next`.** GitHub's closing keywords only auto-close issues when merged into the repository's default branch. After a successful merge into `next`, verify the issue is linked and close it manually only when its acceptance criteria are met; set the Project Outcome and status as required. For a PR targeting `main`, use a closing keyword only if the issue is genuinely complete and the owner-authorized workflow permits automatic closure.

## 2. Add and verify project tracking

For Rust rewrite work (#8–#26):

- Ensure both the issue and the PR appear in **Project #3: wto Rust rewrite**. Adding the PR does not replace the issue item; keep both linked to the same work.
- Set/verify the PR's milestone to the same phase milestone as its primary issue (P1–P6). The #26 cutover PR uses P6 and targets `main` only after approval.
- Set Project fields consistently with the issue: **Phase**, **Priority**, **Kind**, **Gate**, and **Size**. For the PR item, mirror the issue's values and use **In Review** status while awaiting review. Do not overwrite the issue's workflow status just because a PR exists; use In Review where appropriate.
- Confirm the issue's dependency links and milestone remain intact.

## 3. Apply labels

- Every Rust rewrite issue and associated PR should have the repository label **`rust-rewrite`**.
- Copy applicable subject labels from the issue to the PR: use existing `bug`, `enhancement`, or `documentation` labels only when they genuinely describe the work. Do not add a generic label just to duplicate the native GitHub issue type.
- Keep phase, priority, gate, size, and work-kind classification in Project #3 fields and milestones, not duplicated as labels. Do not create labels such as `P1`, `P0`, `gate`, or `kind:impl`.
- For work outside the Rust rewrite, use the existing repository labels (`bug`, `enhancement`, `documentation`, etc.) according to their descriptions; do not apply `rust-rewrite`.
- Before opening, check the issue's type and labels. Use GitHub issue types as broad classification: **Bug** for broken behavior, **Feature** for user-visible new behavior, and **Task** for contracts, tests, refactors, infrastructure, ADRs, release operations, and gates. The Project **Kind** field captures the more specific work category.

## 4. PR creation checklist

Before requesting review, verify all of the following:

- [ ] Correct base branch (`next`, except approved #26 cutover to `main`).
- [ ] PR body has `Refs #N` and a concise summary, tests, and risks.
- [ ] PR appears in Project #3, alongside—not instead of—the issue.
- [ ] PR milestone matches the issue's phase.
- [ ] Project fields are present and consistent; PR status is In Review.
- [ ] `rust-rewrite` and applicable subject labels are set.
- [ ] Issue remains open until acceptance criteria pass (or an authorized default-branch merge closes it).

## 5. Example

For a P1 contract PR:

```md
Refs #8

## Summary
- ...

## Verification
- ...
```

Set base `next`, milestone `P1 — Delegated feature parity`, add the PR and issue to Project #3, mirror the issue's Phase/Priority/Kind/Gate/Size fields, set the PR item to In Review, and apply `rust-rewrite` plus `documentation` when appropriate.
