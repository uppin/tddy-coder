# Planning Phase — Shared Reference

Canonical steps for interviewing the user, analyzing the codebase, and producing PRD + changeset documents. Referenced by planning skills and commands — follow these steps exactly.

## Step 1: Interview the User

**MANDATORY** — Settle these questions before proceeding. Ask the user when the request leaves one
open, but never block on it: when no answer is available (you run under an orchestrator, or the
operator is away), take the recommended answer and record it in the PR's `## Decisions` — see
[AGENTS.md § Decisions](../../../../AGENTS.md#decisions--no-operator-approval-gates).

1. **What** — What is the feature or change? New feature or modification to existing?
2. **Why** — What problem does this solve? What is the motivation?
3. **Where** — Which packages / product areas are affected?
4. **Constraints** — Any specific requirements, performance targets, compatibility needs?
5. **UX** — Design preferences, user experience expectations?
6. **Scope** — What is explicitly out of scope?

Adapt follow-up questions based on answers. Keep interviewing until requirements are clear enough to write the PRD — or, with no one to answer, until every open question has a recorded recommended answer.

## Step 2: Analyze Existing Code

**MANDATORY** — Read the codebase before writing any documents. Persist the full exploration
in `docs/dev/1-WIP/{changeset-slug}-initial-discovery.md` before creating the PRD or changeset.
Follow `.agents/skills/planning/references/initial-discovery.md` exactly.

Pick `{changeset-slug}` (`YYYY-MM-DD-feature-name`) now — it is the upcoming changeset basename.

**How to explore**:
- **On Cursor**: launch the `explore` subagent via `Task` (`subagent_type: "explore"`) with the
  dump contract from `initial-discovery.md`.
- **On other harnesses**: use the equivalent Explore agent, or run Grep / Glob / Read yourself.

Record **every** pass: inspected files and code excerpts, grep/glob patterns, and the sequence of
the exploration. Combined conclusions go at the **top** of the discovery file; each pass is a
separate `## Exploration N` section at the **tail**. Further explorations during later steps
append a new pass and rewrite Combined Conclusions — they do not replace earlier passes.

For each affected package:
1. Read `packages/{package}/README.md`
2. Read `packages/{package}/docs/` (if exists)
3. Read relevant source files to understand current architecture, APIs, and behavior
4. Check `docs/dev/1-WIP/` for conflicting active changesets
5. Check `docs/ft/{product-area}/` for existing feature docs

Repo-wide conventions (toolchain, scripts, judgment boundaries) live in `CLAUDE.md` at the repo
root — read it when the plan touches build, test, or install workflows.

Document findings as **State A** (current state) — this becomes the baseline for the changeset.
State A in the changeset is distilled from the discovery file; do not dump grep traces into the
changeset.

## Step 2b: Cross-check the deferred-work records

**MANDATORY** — and it is now **two** records, not one. Follow
[`deferred-work/references/planning-cross-check.md`](../../deferred-work/references/planning-cross-check.md)
exactly; that reference owns the scan commands, the verdict table, the right-sizing table, the
restructure-before-green contract, and the **wait-or-proceed fork for an issue already claimed by an
in-flight PR**.

| Record | Path | One file is |
|---|---|---|
| **Code issue** | `packages/<pkg>/docs/code-issues/` | one analyzer or structural finding against one symbol or file |
| **Changeset TODO** | [`docs/dev/todo/`](../../../docs/dev/todo/) | one thing a changeset planned or discovered and could not finish |

**The code-issue scan is the one that changes how you plan.** An issue carrying
`**Claimed by:** #NNN` means a PR is already in flight to fix that exact code — this repo runs its
large refactors as background stacks, so that is the normal state. When such an issue is in your
change's path you **decide** (or your orchestrator decides) whether to proceed on today's shape and
accept the debt, wait for the named PR, or narrow the scope. Never pick one silently: proceeding grows
the diff the refactor exists to shrink, and waiting stalls shippable work — record the choice and why
in the changeset and the PR's `## Decisions`. The format is in the reference.

A package with **no** `docs/code-issues/` directory has not been analyzed, which is not the same as
clean — name it in the changeset and consider `/analyze-code-issues`.

### The TODO backlog

[`docs/dev/todo/`](../../../docs/dev/todo/) is a record of known defects, deferred
work and flagged debt, **one file per item**.
Some of it will be sitting directly in the path of what you are about to plan, and discovering that
during `/green` is late: by then the choice is between working around it, silently making it worse,
or stopping.

Scan it **after** Step 2's code analysis, when you know which files and modules the change touches.

```bash
# Items naming the areas this change touches — adapt the terms to your feature
grep -rl -iE '(host|proto|codegen|secret|stream|<your-module>)' docs/dev/todo/

# The listing is the index; the date prefix sorts it
ls docs/dev/todo/ | sort -r | head -30

# Still-open items only
grep -rL 'Status:\*\* Resolved' docs/dev/todo/
```

Read the **body** of every candidate, not just its heading. Entries state why they were deferred, and
that reason is usually what tells you whether it blocks you.

### Classify each hit

| Verdict | Meaning | Where it goes |
|---|---|---|
| ⛔ **Blocking** | The change cannot be implemented *correctly* without it | `## Prerequisites`, and an item in `## Scope` — it is work, not a note |
| ⚠ **During** | The change touches it, makes it worse, or must avoid re-introducing it | `## Prerequisites`, as a constraint on how the work is done |
| ℹ **Answered** | Planning or discovery resolved an open question the entry asks | `## Prerequisites`, stating the answer; promote to ✅ when the answer closes the whole entry |
| ✅ **Resolved here** | This change **fixes** the entry — planned now, or reclassified once the work closes it. Also the verdict for an entry the tree shows already fixed, whose wrap missed it | `## Prerequisites`, saying what closed it. `/wrap-context-docs` **deletes the entry's file** |
| — **Unrelated** | Same area, different concern | Nothing. Do not pad the document |

**Every recorded verdict names the entry's file, as a relative link** — from `docs/dev/1-WIP/` that
is `[2026-08-02-slug.md](../todo/2026-08-02-slug.md)`. The wrap happens much
later, usually in a session that never saw this scan, and `## Prerequisites` is the only memory it
has of which entries this change was answering. A quoted title is not something it can act on; a path
is. See [changeset-doc.mdc](../../../../.cursor/rules/changeset-doc.mdc) § *Prerequisites*.

**"Blocking" means correctness, not convenience.** An entry is blocking when every route around it is
wrong — for example a store that must write a new secret at rest, where the existing helper would
create it world-readable *and* the hand-rolled alternative adds to the very debt the entry records.
An entry you merely find annoying is not blocking.

### Right-size the fix

- **Small and inside this change's own files** — just do it, and say so in `## Prerequisites`.
- **Small but in shared code** — a prerequisite that lands first, in its own PR off the trunk. Name
  it in `## Prerequisites` so nobody starts the dependent work before it exists.
- **Large** — its own PR, or its own node in a stack. Do **not** absorb a large refactor into a
  feature PR: it buries a reviewable change under a mechanical one, which is exactly the trade the
  `connection_service.rs` entry records as the reason nobody has done it.

Record the verdict even when it is "recorded, not fixed here" — the value is that the next person
sees the entry was considered rather than missed.

## Step 3: Identify Product Area

Determine which product area the feature belongs to (the subdirectories of `docs/ft/`):
- `build` — Build backends and image/artifact pipelines
- `coder` — The coding agent, workflow, and TUI
- `daemon` — Session daemon, RPC surface, orchestration
- `desktop` — Desktop application
- `screen-capture` — Screen capture and streaming
- `supervisor` — Privileged supervisor and brokered child processes
- `vm` — Virtual machines and sandbox guests
- `web` — Web dashboard
- Other — create new product area directory if needed

## Step 4: Create PRD Document

**Location**: `docs/ft/{product-area}/1-WIP/PRD-YYYY-MM-DD-feature-name.md`

Follow the PRD template from `.cursor/rules/prd-doc.mdc`.

Include:
- Header metadata (date, PRD type)
- Affected features (ALL feature documents impacted)
- Summary and background
- Proposed changes (what's changing, what's staying the same)
- Impact analysis (technical + user)
- Implementation plan
- Acceptance criteria with checkboxes
- References to affected features

Update `docs/ft/{product-area}/1-OVERVIEW.md` with a reference to the new PRD.

**Self-review the PRD against the interview answers, record any choice it makes in `## Decisions`, and
proceed** — no operator approval gate ([AGENTS.md § Decisions](../../../../AGENTS.md#decisions--no-operator-approval-gates)).

## Step 5: Create Changeset Document

**Location**: `docs/dev/1-WIP/YYYY-MM-DD-feature-name.md`

Follow the changeset template from `.cursor/rules/changeset-doc.mdc`.

Include all required sections:
- Header metadata (date, status: `🚧 In Progress`, type, **complexity** — `**Complexity**: 1–5 — <signals>`, scored with the rubric in `.cursor/rules/changeset-doc.mdc` § Header Metadata)
- **Initial Discovery** — first content section after the header; link to
  `./{changeset-slug}-initial-discovery.md` (see `initial-discovery.md`). The discovery file
  must already exist from Step 2.
- **Prerequisites** — the code issues and `docs/dev/todo/` items this change runs into, with a verdict each (Step 2b). A 🚧 **Claimed** issue also records the wait-or-proceed decision taken and why.
  Omit the section entirely when the scan found nothing relevant; an empty heading is noise
- Affected packages (ALL packages with links to READMEs and docs)
- Related feature documentation (link to PRD from Step 4)
- Summary and background
- Scope (high-level deliverables with checkboxes)
- Technical changes:
  - **State A** (from Step 2 analysis)
  - **State B** (target implementation)
  - **Delta** (per-package changes)
- Implementation milestones (specific, measurable checkboxes)
- Testing plan:
  - Determine appropriate test level (E2E / Integration / Unit)
  - Testing options analysis with trade-offs
  - Coverage requirements
- Acceptance tests (per-package, with descriptive names and file paths)
- Technical debt & production readiness (empty, populated during development)
- Decisions & trade-offs (document choices made during planning)
- Refactoring needed (empty sections per validation phase)
- Validation results (empty sections per validation command)

**CRITICAL**: Take extra time on the testing strategy. This directly feeds the red phase — every acceptance test defined here becomes a real test file. Define:
- Descriptive test names that read as behavior specifications
- Exact file paths where each test will live (e.g. `packages/{package}/tests/{name}.rs` for
  integration tests, `packages/{package}/src/{module}.rs` for unit tests in a `#[cfg(test)]` module)
- What each test validates and why it matters

**MANDATORY**: Include a `## TODO` checklist in the changeset document. The calling skill/command specifies which items to check off — at minimum the first two (PRD + changeset) are checked by this phase. Once the branch has an open PR, every change to this checklist is mirrored into the PR description (`/update-context-docs` § 8).

```markdown
## TODO

- [x] Record initial discovery (`YYYY-MM-DD-feature-name-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] Decision recorded — acceptance tests self-reviewed against this changeset
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] Decision recorded — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`scripts/bazel-lint.sh //packages/{package}:all`, `scripts/bazel-lint.sh --fix-format`)
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
```

The list **ends before the wrap**. `/wrap-context-docs` deletes this document, so it can never tick
its own box, and everything after it — the CI run, readying, review, merge, deploy, a manual check in
the operator's environment — is the operator's to sequence, never an item here or in the PR body.
See `/wrap-context-docs` § *Checklists end at the wrap*.

Scope test runs to the packages you touched (`./test -p {package}`) — never a full `./test`
locally. Whole-workspace health is CI's, read after the wrap. `scripts/bazel-run.sh build //packages/{package}:all` covers
compilation when you only need to check that a package still builds.

## Rules

- Never skip the interview — requirements come from the user's request; an open question with no
  one to answer it gets the recommended answer, recorded in `## Decisions`
- Never skip code analysis — State A must reflect actual current implementation
- Never skip the initial-discovery companion — write
  `docs/dev/1-WIP/{changeset-slug}-initial-discovery.md` during Step 2 (full Explore dump, not a
  summary). Append later passes; wrap deletes the file.
- Always read existing docs/code before writing State A
- Always self-review the PRD and record its decisions before creating the changeset; never wait for approval
- Take extra time on testing strategy — don't rush
- Determine appropriate test level based on changeset scope
- List ALL affected packages, even for minor changes
- Make milestones specific and measurable
- Define acceptance tests with descriptive names and file paths
- Don't modify `packages/*/README.md` or `packages/*/docs/` directly — use the changeset workflow
- Don't create changeset without reading State A docs
- Don't include process instructions in changeset content
- Quality first — never compromise document quality
