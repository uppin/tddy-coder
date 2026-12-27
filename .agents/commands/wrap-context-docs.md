---
description: Transfer knowledge from completed changesets and PRDs into permanent documentation, then delete the working documents.
---

# Wrap Context Documentation

Transfer knowledge from changesets and PRDs into permanent documentation, then clean up working documents.

## Core Principle

**"Wrapping"** means:
1. Extract the final state (State B) from the working document
2. Update the actual permanent docs with that knowledge
3. Add a changelog or changeset **index** entry (audit trail)—see merge hygiene below
4. **Clear the `docs/dev/todo/` entries this change resolved** — see [TODO backlog entries](#wrapping-todo-backlog-entries)
5. **Reconcile the `packages/*/docs/code-issues/` records this change affected** — re-measure, then
   **delete** the closed ones and **narrow** the partly-fixed ones — see [code issues](#wrapping-code-issues--delete-when-closed-narrow-when-partial)
5. Delete the working document

Wrapping is **NOT** just adding changelog entries. It is a full knowledge transfer. In particular it is **not**:
- Only adding a changelog/changesets entry
- Leaving the feature/dev docs unchanged
- Creating links to the deleted PRD/changeset files
- Leaving a backlog entry in `docs/dev/todo/` describing a defect this change fixed
- Leaving a code issue in place whose measurement this change made clean — or **deleting one it only
  partly fixed**, which destroys the only description of what is left

**State B, not delta**: the permanent docs must read as cohesive, unified documents with no trace of the change process — no "previously", "now", "changed from", or other temporal language.

## Changelog / changeset format — one file per entry

Follow [changelog-merge-hygiene.md](../../docs/dev/guides/changelog-merge-hygiene.md).

Changelogs and changeset histories are **directories**, not documents. Wrapping **creates a new
file** in each; it never opens an existing one.

| Target | Path | The entry |
|---|---|---|
| Product changelog | `docs/ft/<area>/changelog/` | `YYYY-MM-DD-<slug>.md` |
| Package changesets | `packages/<pkg>/docs/changesets/` | `YYYY-MM-DD-<slug>.md` |
| Cross-package changesets | `docs/dev/changesets/` | `YYYY-MM-DD-<slug>.md` |

- **First line** `# YYYY-MM-DD — Title`; for a changeset, `**Type:** Feature` (or `Fix`,
  `Architecture`, …) on the next line. Then the body.
- **No length rule.** The old one-bullet-one-line discipline existed only to keep git's union
  merge driver effective. That driver is gone — write what the change deserves.
- **Never edit, reorder or retitle an existing entry** while wrapping. Corrections are their own
  commit.
- **Never create an index.** There isn't one, by design: a shared append-point is precisely what
  this layout removes. The directory listing is the index.
- **Links are relative to the entry's directory** — `../../ft/coder/x.md` from
  `docs/dev/changesets/`, `../../../docs/ft/coder/x.md` from `packages/<pkg>/docs/changesets/`.
- **Slug collision** on the same day: append `-2`.

## When to wrap — scope developed, gaps decided; never CI

**The trigger is the plan, not the pipeline.** A changeset is wrapped as soon as:

1. **The planned scope is developed** — every Scope item and acceptance criterion is `[x]`, **or**
2. **each one that is not has been explicitly decided as a gap or deferral** — by the agent, or its
   orchestrator when it has one ([AGENTS.md § Decisions](../../AGENTS.md#decisions--no-operator-approval-gates)) — recorded in the changeset as `[~]`/deferred with
   the reason, in the PR's `## Decisions`, and as a `docs/dev/todo/` entry when it is work that
   remains. An undecided gap blocks the wrap; a decided and recorded one does not.

**CI is not a precondition of the wrap.** The CI build and the full-workspace test run are
**post-wrap actions**: they run against the pushed result, and their outcome is read afterwards
(`scripts/ci-status.sh`, `/fix-pr`) — on a draft, only once it has been readied or carries a
`#forcebuild` comment, since CI skips drafts otherwise. A CI failure — even one that stays red — does **not** un-wrap the
PR, does **not** postpone the wrap, and is never a reason to wait. A failure found after the wrap is a
code or test fix in a new commit; if it changes what the permanent docs state, the correction is its
own follow-up commit to those docs (never a re-opened changeset). The local, **scoped** gate of
`/pr-wrap` step 6 is the only verification the wrap itself depends on.

Do not tick or leave a box unticked "pending CI": a box is proven by a named test or a measured local
result, or it is a recorded deferral.

### Checklists end at the wrap

A checklist — in a changeset, a PRD, or a PR body's test plan — holds **the change itself**: the work
and the verification that happen **up to, and excluding, this wrap**. What happens to the code after
the wrap is the operator's, in an order they choose and track themselves, and it never becomes a box:

- **Post-wrap, never a checklist item**: the CI run and whole-workspace health, readying, review,
  merge, release and deploy, and a manual check the operator runs in their own environment
  ("restart `./web-dev`, sign in, see the prompt").
- **Pre-wrap, a checklist item**: a scope item, an acceptance criterion, a named test, and a scoped
  local gate (`./test -p <pkg>`, `scripts/bazel-lint.sh //packages/<pkg>:all`) — each `[x]` with its evidence, or a
  recorded deferral.

Every box is therefore closable before the wrap, and a wrapped change carries no unchecked ones. A
manual way to see the change working may be described in prose ("To try it: …") — it is information
about the change, not a step owed by it. Post-wrap next steps go in the agent's final report to the
operator, not into the changeset or the PR body.

**Sync the PR description one last time before deleting the changeset.** When the branch has an open
PR, mirror the changeset's final `## TODO` and `## Scope` into the body's `## Progress` section
(`/update-context-docs` § 8): every box `[x]` or annotated as deferred. Then replace the section's
changeset link with the docs it was wrapped into — the path is about to stop existing. The section
stays in the body as the record of what the change covered; the wrap adds no box of its own, and
nothing after it is ever added there.

## Decision Logic

Prerequisites for wrapping — **all** must be true:
- Every Scope checkbox marked `[x]` — or deferred by a recorded decision (see above)
- All acceptance criteria met — or deferred by a recorded decision
- Document status is Complete
- **On a stack branch**: this PR is being set ready for review and the document being wrapped is one
  this PR owns — see [Stack Mode](#stack-mode--wrapping-one-pr-of-a-stack). The state of the parent PRs
  is **not** a prerequisite: a node wraps on its own scope, whatever order its siblings finish in

**If all checkboxes are `[x]`** -> Proceed with wrapping.

**If any checkboxes are NOT `[x]`** -> Display the CRITICAL DISCLAIMER (below), skip the wrap, and keep the document for future work.

**If no working documents are found** -> Report that and stop.

## CRITICAL DISCLAIMER (wrapping blocked)

```
+------------------------------------------------------------------------+
|                                                                        |
|   !! WRAPPING BLOCKED - INCOMPLETE ITEMS DETECTED !!                   |
|                                                                        |
|   Document: <name>.md                                                  |
|                                                                        |
|   The following items are not marked complete:                          |
|                                                                        |
|   - [ ] Item 1 description                                             |
|   - [~] Item 2 description                                             |
|                                                                        |
|   IMPACT:                                                              |
|   - Knowledge stays in 1-WIP/, not transferred to permanent docs       |
|   - Technical debt accumulates                                         |
|                                                                        |
|   Wrapping incomplete work will permanently lose tracking of           |
|   unfinished items.                                                    |
|                                                                        |
+------------------------------------------------------------------------+
```

The disclaimer must:
- Be the **first** thing in your response, before any other text
- List **every** incomplete item with its current status (Not Started / In Progress)
- State the concrete impact of not wrapping
- Offer the three options below, with an effort estimate where you can give one

Then choose one of three options (you, or your orchestrator when you have one) and record the choice
in the PR's `## Decisions`:

1. **Complete All Work** (recommended when the remaining items are a few hours of work) - finish the remaining items, set the status to Complete, and re-run `/wrap-context-docs`.
2. **Accept Current State** - wrap anyway: mark the incomplete items "Deferred" or "Out of Scope", document **why** they are deferred, and set the status to Complete (Phase N). Only choose this when the current state is cohesive, deployable, and architecturally sound.
3. **Keep Working** - abort the wrap and continue development, calling `/update-context-docs` as you progress; wrap when the work is truly complete.

Do not proceed without choosing an option. Prefer *Complete All Work* — the faster safe path to master
is finishing, not deferring.

## What "Apply to the permanent docs" means

For each working document:

1. **Read and understand** the changeset/PRD completely
2. **Extract State B** - what the docs should say after wrapping (ignore deltas, rationale, and process descriptions)
3. **Find merge points** - which sections of which target docs need to change
4. **Transform the language** - "Changed to X" → "Uses X"; "Now supports Y" → "Supports Y"; strip "new", "updated", "previously"
5. **Merge intelligently** - replacement, addition, enhancement, or removal of sections
6. **Update the actual feature/dev docs** with the new content
7. **Then** add the changelog/changeset index entry as the audit trail
8. **Delete** the source document

## Wrapping Changesets

For changesets in `docs/dev/1-WIP/`:

1. **Extract State B** from the changeset document
2. **Apply to dev docs**: Update `packages/*/docs/` with the final state descriptions
3. **Update change history**:
   - Create **one new file** in each affected `packages/{package}/docs/changesets/`, named `YYYY-MM-DD-<slug>.md`.
   - If the work is cross-package, create **one new file** in `docs/dev/changesets/` too.
   - Name every backlog entry this change resolved, by title and date-slug — that entry is about to be
     deleted, and this is its audit trail.
4. **Reconcile the code issues** in every package this change touched — re-measure, then delete the
   closed ones, narrow the partly-fixed ones, and reopen anything that regressed. Record the final
   measurement in the change-history entry **before** deleting. See
   [code issues](#wrapping-code-issues--delete-when-closed-narrow-when-partial).
5. **Clear the resolved `docs/dev/todo/` entries** the changeset's `## Prerequisites` marks
   ✅ RESOLVED HERE — see [TODO backlog entries](#wrapping-todo-backlog-entries). Do this **before**
   deleting the changeset: the changeset is the list
5. **Delete** the changeset file from `docs/dev/1-WIP/` (not archived)

## Wrapping TODO backlog entries

[`docs/dev/todo/`](../../docs/dev/todo/) holds one file per known defect, deferred item and flagged
debt. A change that **fixes** one and leaves its file behind turns that file into a lie: the next
planner's Step 2b scan finds it, reads why the work was deferred, and plans around a problem that no
longer exists. So the entry leaves the backlog the same way the changeset leaves `1-WIP` — **deleted,
not archived, not marked** — and the change-history entry written a step earlier is its audit trail.

**The changeset is the instruction, and the only one.** Its `## Prerequisites` section carries each
scanned entry with a verdict and a **relative link to the entry's file**
([changeset-doc.mdc](../../.cursor/rules/changeset-doc.mdc) § *Prerequisites*). That link exists for
this moment: the wrap usually runs in a session that never saw the planning scan.

```bash
CS=docs/dev/1-WIP/YYYY-MM-DD-<slug>.md

sed -n '/^## Prerequisites/,/^## [^P]/p' "$CS"                    # read the verdicts, in full
grep -oE '\.\./todo/[0-9]{4}-[0-9]{2}-[0-9]{2}-[^)]+\.md' "$CS"   # every entry it references
```

| Verdict in `## Prerequisites` | What the wrap does |
|---|---|
| ✅ **RESOLVED HERE** | `git rm docs/dev/todo/<entry>.md` — the entry is gone from the backlog |
| ℹ **ANSWERED** | Edit the entry to record the answer, and keep the file — unless the answer *was* the whole entry, in which case it should have been promoted to ✅ before the wrap |
| ⚠ **DURING** / ⛔ **BLOCKING** not fixed | Nothing. The entry stays exactly as it is |
| Not referenced at all | Nothing. **Never** delete an entry the changeset does not name |

Rules, in the order they matter:

- **Re-read every ✅ entry before deleting it.** Confirm what the changeset claims closed it actually
  landed on this branch. If the entry has open parts the change did not cover, **downgrade it**: edit
  the entry to state precisely what remains, leave the file in place, and report the downgrade. A
  deleted entry whose problem still exists is the only failure here that destroys information.
- **A ✅ verdict in the changeset is the planned deletion, so the wrap performs it** without a
  separate confirmation, and lists every deleted path in the report. Everything else needs a recorded
  decision: if the work plainly resolved an entry the changeset never recorded, **re-verify it against
  the code, add the verdict and link to `## Prerequisites` first, and record it in `## Decisions`**,
  then wrap. Deleting a shared backlog entry on inference from a diff alone, without that check and
  record, is exactly what CLAUDE.md's *ask before deleting* forbids.
- **No changeset, no deletion.** A branch with no document in `docs/dev/1-WIP/` has no record of what
  it was answering; write the changeset, then wrap it.
- **The audit trail is the changeset/changelog entry**, which names the resolved item by title and
  date-slug. Do **not** leave a `docs/dev/todo/<entry>.md` link in permanent docs — it dangles the
  moment the entry is deleted, exactly as a `1-WIP` path does.
- **A `Status: Resolved` marker is not the wrap's tool.** That marker is for an entry that turned out
  resolved with no changeset to wrap — a flaky test that a since-landed change fixed. When a change
  wraps, its resolved entries are deleted, not annotated.

## Wrapping code issues — delete when closed, narrow when partial

`packages/<pkg>/docs/code-issues/` holds one file per analyzer or structural finding
([`deferred-work`](../skills/deferred-work/SKILL.md)). **A record whose problem this change closed
is deleted**, exactly like a resolved TODO — not archived, not marked. A file that outlives its
finding is read by the next Step 2b and planned around, which costs more than keeping it is worth.

So **the listing is the open set**: no status filter, nothing to exclude.

**The audit trail is the changeset or changelog entry, and it must carry the final measurement.**
That is what makes the deletion honest rather than lossy — the numbers survive in permanent docs
even though the file does not. Write them **before** the `git rm`, in the same wrap.

Accepted cost, stated plainly: a later regression reads as a **first detection** rather than a
recurrence, because the `Measurement history` went with the file. The changelog entry is where
somebody would find the earlier numbers if they thought to look.

### Re-measure; do not infer

A code issue carries a **reproducible measurement**, which is what makes discovery safe here even
though it is forbidden for TODOs. Do not ask *"did this PR fix it?"* — **re-run the measurement in
the record's `Detected:` line** and let the number decide.

```bash
PKG=packages/tddy-core
sed -n '/^## Prerequisites/,/^## [^P]/p' "$CS"                 # what the changeset claimed
grep -rL 'Status:\*\* Resolved' "$PKG/docs/code-issues/"        # every open issue in a touched package
grep -rl "Claimed by:.*#$PR\b" packages/*/docs/code-issues/     # issues THIS PR claimed
```

**Scan every open issue in every package this PR touched, not only the ones the changeset names.**
That is the *"did this PR address something pre-existing?"* question, and for a measured record it
is answerable objectively — a file that is now 180 production lines is under budget whether or not
anybody planned it.

### What to write

| Situation | What the wrap does |
|---|---|
| Measurement now clean | Record the final numbers in the changeset/changelog entry, then **`git rm` the record** |
| **Partially** fixed | **Keep the file.** Add the improved `Measurement history` row, set `**Status:** Open — partially fixed (<what remains>)`, and **narrow `## What would close it`** to the remainder |
| Measurement unchanged | Add a row saying so, if the PR touched that code. Silence and "unchanged" are different facts |
| Worse | `**Status:** Open — regressed <date>` with the new numbers, and say what grew it |
| The code **moved** | **Not a deletion.** Rename the record to the new location and add `**Moved:**` — the finding is not gone, it is elsewhere |
| The PR **claimed** it and finished it | Delete as above; the claim goes with the file |
| The PR claimed it and did **not** finish it | Keep the file, keep the claim, narrow the remainder, name the follow-up that owns it |
| A finding that was never real | `git rm` it, and say in the report that it was a false positive rather than a fix — those are different outcomes |

### Rules

- **Record the final measurement before deleting.** A `git rm` with no number left behind is the
  one way this loses information that was worth keeping.
- **A partial fix must never be deleted — this is the failure mode under hard delete.** A closed
  record's information survives in the changelog; a partial one's *remainder* exists nowhere else,
  so deleting it destroys the only description of what is left. The next analyzer run then
  rediscovers a smaller problem with no idea it was once bigger or who narrowed it.
  `#carve` 1/10 is the worked example: it closed two of four `move_module_to_crate` refusals, so the
  record **stays**, narrowed, with its claim moved to #490.
- **Re-measure before deleting.** Delete on a number, never on the changeset's claim that it was
  fixed — the changeset is the instruction for *where to look*, not the evidence.
- **Never resolve a `missing-tests` record by deleting the symbol.** Those symbols are referenced
  from production.
- **Append to `Verified by hand`, dated.** Never overwrite an earlier verification — it records what
  the tool got wrong, and a fresh run cannot rediscover that.
- **An issue this PR did not touch is left alone**, exactly as an unreferenced TODO is.
- **Wrap deletes only what this change closed.** An issue this PR did not affect stays, even if it
  is old and even if the directory would look tidier without it.

### Stack mode

A code issue is shared across every branch, like a TODO — so **only the PR whose own changeset
claims it** reconciles it, and in a stack that means **only that node, in whatever order the nodes
wrap**. A node that deletes a record another node claims puts that node's cleanup in its own diff, and
collides when the claimant wraps.

A record whose `**Claimed by:**` names a node **further up this stack** stays untouched: the claim
is still true and the work is still coming.

## Wrapping PRDs

For PRDs in `docs/ft/*/1-WIP/`:

1. **Extract State B** - the final feature specification
2. **Apply to feature docs**: Update `docs/ft/{area}/` with the completed feature documentation
3. **Add changelog entry**: create a **new file** `docs/ft/{area}/changelog/YYYY-MM-DD-<slug>.md` starting `# YYYY-MM-DD — Title` (see the format section above). Do not reference deleted PRD filenames.
4. **Delete** the PRD file from `docs/ft/*/1-WIP/` (not archived)

## Wrapping Superpowers Working Docs

Design specs (`docs/superpowers/specs/`) and implementation plans (`docs/superpowers/plans/`) are working documents produced by the `superpowers:brainstorming` and `superpowers:writing-plans` skills. Once the implementation is complete, their knowledge is fully captured in the code and permanent docs — they have no permanent documentation role.

For files in `docs/superpowers/specs/` and `docs/superpowers/plans/`:

1. **Verify implementation is complete** — confirm the feature was built and the relevant changesets/PRDs have already been wrapped
2. **No knowledge transfer needed** — the spec/plan content was already transferred into permanent docs via the changeset/PRD wrapping step
3. **Delete** the file (not archived) — its purpose is fulfilled

These files do **not** get their own changelog entries; the changeset/PRD wrap already captures the audit trail.

## Stack Mode — wrapping one PR of a stack

**Load the `pr-stack` skill (`.agents/skills/pr-stack/SKILL.md`) first** — it owns the document
ownership rules summarised below. Each node wraps itself; no node waits for another.

**Detect first.** This branch is in a stack when its PR is based on another open PR's branch:

  ```bash
  gh pr list --state open --json number,headRefName,baseRefName
  gh pr view --json baseRefName --jq .baseRefName      # not master/main → this branch has a stack parent
  ```

Neither matches → ordinary branch, skip this section. A match → wrap **this PR's** documentation under
the rules below. Model: the `pr-stack` skill and
the `pr-stack` skill § *Per-PR documents*.

### S1. Know which document you are wrapping, and who owns it

On a stack branch this tree contains **every predecessor's** working documents as well as this PR's,
because a stacked branch inherits their commits. Only this PR's are wrapped:

| Document | Where it lives | Wrapped by |
|---|---|---|
| A **predecessor's** changeset / PRD | `docs/dev/1-WIP/`, inherited through the branch's history | **That PR**, when it is set ready for review — before or after this one. Never wrap or delete one from here — it would show as a deletion in that PR's own diff |
| This branch's changeset | `docs/dev/1-WIP/YYYY-MM-DD-*.md` | **this PR** — the wrap this command performs |
| This branch's PRD | `docs/ft/*/1-WIP/PRD-YYYY-MM-DD-*.md` | **this PR** |
| A `docs/dev/todo/` entry | the shared backlog, present on every branch | **the one PR whose own changeset marks it ✅ RESOLVED HERE** |
| A `packages/*/docs/code-issues/` record | package docs, present on every branch | **the one PR whose own changeset claims it** — deleted when closed, narrowed when partial, bottom-up in a stack |
| Permanent docs | `packages/*/docs/`, `docs/ft/<area>/` | reached **only** through a wrap |

Consequences worth stating plainly:

- **The attached `changeset.md` is not a substitute for a branch changeset.** It never enters the repo,
  so it cannot carry State B into `packages/*/docs/`. If this PR produced knowledge that belongs in
  package or feature docs and there is no changeset for it in `docs/dev/1-WIP/`, write one on this branch
  first, then wrap it.
- **Never edit `packages/*/docs/` directly** (CLAUDE.md) — the changeset workflow via `docs/dev/1-WIP/`
  is the only path in, on a stack branch as anywhere else.
- A predecessor's documents stay untouched by the wrap. They are the boundary contract this PR was
  built against, and that PR owns their lifecycle.

**Backlog entries follow the same ownership rule.** `docs/dev/todo/` is shared, so on a stack branch
every node can see every entry:

- Delete only the entries **this PR's own changeset** marks ✅ RESOLVED HERE. An entry a *parent's*
  inherited changeset claims is that PR's to delete; removing it here puts the parent's cleanup in
  this PR's diff and collides when the parent wraps.
- If two nodes' changesets both claim the same entry, the **lowest** node deletes it and the others
  downgrade their verdict to a reference — the lowest node merges first, so its deletion lands first
  and the others never re-delete a file the base already dropped.
- An entry already deleted on the base and still present here is `/pr-stack-rebase`'s to clear, not
  this wrap's. Do not re-delete it.

### S2. Wrap only the documents THIS PR owns

A stack branch is based on its parent's branch, so its tree contains the **parents'** documents as well
as its own. They are **inherited, not this PR's to wrap.**

Separate the two by authorship, not by "what happens to be in `1-WIP`":

```bash
base=$(gh pr view --json baseRefName --jq .baseRefName)
git diff --name-only --diff-filter=A "origin/$base"...HEAD -- 'docs/dev/1-WIP/*' 'docs/ft/*/1-WIP/*'
```

Files this branch's own commits added are this PR's. Everything else in those directories is inherited.

- ❌ Never wrap or delete a **parent's** changeset or PRD — that PR wraps its own when it goes ready.
- ❌ **Never delete a parent's document to shrink this PR's diff.** A stale inherited copy — the parent
  merged and wrapped, so its `1-WIP` file is gone on the base but still present here — is
  `/pr-stack-rebase`'s to clear: the deletion arrives with the base. Re-deleting it here puts a parent's
  file in this PR's diff as a loss.
- ❌ Never wrap a **dependent's** documents — they do not exist in this tree, and a deletion inside a
  shared file would surface as loss in the dependent's diff.
- ✅ Wrap exactly the set whose scope matches this PR's `## Responsibility` — equivalently, this
  branch's own commits.

### S3. Link other nodes by PR number and URL, never by document path

Nodes wrap in whatever order they finish, so **any** `docs/dev/1-WIP/` or `docs/ft/*/1-WIP/` path to
another node's document can dangle — in either direction.

- Links to other nodes — dependents or parents — go into any document as **PR number + URL** (or the
  branch name) plus the stack name. A working-document path disappears the moment that node wraps, so it
  must never be written into permanent documentation, nor into another node's working document.
- To point at what a wrapped node produced, name the permanent doc its wrap created.
- Changelog and changeset entries follow
  [changelog-merge-hygiene.md](../../docs/dev/guides/changelog-merge-hygiene.md) — **one new file
  per directory**: `packages/*/docs/changesets/`, `docs/dev/changesets/` for cross-package work, and
  `docs/ft/<area>/changelog/`. In a stack this is what stops several branches colliding inside one
  merge window: each node adds its own file, so there is nothing to conflict over. **Give each node
  a distinct slug** — several nodes of one stack land on the same day, and `-2` suffixes make the
  history unreadable. Never rewrite another node's entry.

### S4. Each node wraps on its own scope — never on its parents' state

A node wraps and is set ready for review as soon as **its own** planned scope is developed and its own
gaps are decided and recorded (see *When to wrap*). Whether a parent has been readied, wrapped or merged is **not**
a gate: no cross-node document link exists to dangle (S3), and a node's wrap touches only its own
documents (S2).

What the order does change, and what to do about it:

- **The parent wraps later.** Its changeset is still in `1-WIP` here, inherited. Leave it (S2); when the
  parent wraps and the base moves, `/pr-stack-rebase` brings that deletion in.
- **The parent wraps first.** Nothing to do here but rebase; the deletion arrives with the base.
- **Landing is still bottom-up.** Merge order is the landing step's concern (`/merge-pr-stack`), not
  the wrap's: a node that is wrapped and ready still waits for everything below it to merge.

### S5. The wrap is not the whole readiness gate

Wrapping is what a stacked PR does when it is being **set ready for review** — not while it stays a
draft (its changeset belongs in `1-WIP` where the next session picks it up) and not after merge.

The full readiness gate, the PR title correction and `gh pr ready <N>` live in `/pr-wrap` step 8. This
command's part of it is narrow: report whether the wrap actually cleared **this PR's** documents out of
`docs/dev/1-WIP/` and `docs/ft/*/1-WIP/`, which `docs/dev/todo/` entries it deleted, and which
inherited documents and backlog entries it deliberately left in place.

**Nothing hands off.** A wrap touches only the branch it runs on: no cross-branch push, no shared
manifest, no "action required" notice. The stack-level document (`pr-stack-plan.md`) and the live
topology (`gh pr list`) needs no committed copy.

## Process

1. Identify documents to wrap:
   - Changesets: `docs/dev/1-WIP/`
   - PRDs: `docs/ft/*/1-WIP/`
   - Superpowers working docs: `docs/superpowers/specs/` and `docs/superpowers/plans/`
   - **Stack branch**: narrow this set to the documents **this PR** added — see
     [Stack Mode](#stack-mode--wrapping-one-pr-of-a-stack); inherited parent documents are excluded, and
     a predecessor's `docs/dev/1-WIP/` documents are never in this set
2. For each changeset/PRD, check completion status
3. Apply decision logic (complete vs incomplete)
4. Execute the wrap: extract -> update docs -> create the changeset/changelog entry files -> clear the
   resolved `docs/dev/todo/` entries -> delete source
5. For superpowers working docs, verify implementation complete then delete
6. Report what was wrapped and where knowledge was transferred, including every backlog entry deleted
   and every one deliberately kept

## Output Format

```markdown
## Documentation Wrap Report

### Wrapped Documents
| Source | Target | Status |
|--------|--------|--------|
| docs/dev/1-WIP/feature.md | packages/{package}/docs/ | Applied |
| docs/ft/{area}/1-WIP/PRD-....md | docs/ft/{area}/ | Applied |

### Deleted Sources
- `docs/dev/1-WIP/2026-01-22-feature.md`

### Backlog Entries Cleared (`docs/dev/todo/`)
| Entry | Verdict | Action | What closed it |
|-------|---------|--------|----------------|
| `2026-06-28-tddy-sandbox-cgroups.md` | ✅ Resolved here | Deleted | the cgroup delegation this PR ships, covered by `<test>` |
| `2026-07-01-tddy-core.md` | ℹ Answered | Edited | question answered; the rest of the entry is still open |
| `2026-08-02-test-hides-every-target.md` | ⚠ During | Kept | touched, not fixed — its own PR per the entry |

### Left in Place (stack branches only)
| Document | Why |
|----------|-----|
| docs/dev/1-WIP/2026-01-20-parent-feature.md | inherited from parent PR #412 — that PR wraps it |
| a predecessor's `docs/dev/1-WIP/` changeset | that PR's document, never wrapped from here |

### Skipped (Incomplete)
| Document | Missing |
|----------|---------|
| docs/dev/1-WIP/other.md | Testing, Code Quality |

Reason: complete the remaining work before wrapping.
```

## Common Mistakes to Avoid

- **WRONG**: only adding a changelog entry without updating the docs
- **WRONG**: linking to deleted PRD/changeset files
- **WRONG**: leaving a `docs/dev/todo/` entry in place after this change fixed the defect it records —
  the next planner's scan reads it as still open
- **WRONG**: deleting a backlog entry the changeset never marked ✅ RESOLVED HERE, or deleting one
  whose problem is only partly fixed instead of editing it down to what remains
- **WRONG**: marking a resolved entry `**Status:** Resolved` instead of deleting it, when there is a
  changeset wrapping it
- **WRONG**: leaving delta language ("changed from X to Y") in the final docs
- **WRONG**: leaving the feature/dev docs unchanged
- **WRONG** (stack): wrapping or deleting a **parent's** changeset/PRD, or deleting one to shrink this
  PR's diff — a stale inherited copy is `/pr-stack-rebase`'s to clear
- **WRONG** (stack): treating a predecessor's inherited `docs/dev/1-WIP/` changeset as the
  document to wrap — it is a read-only session artifact, not a repo file
- **WRONG** (stack): carrying a `docs/dev/1-WIP/` path for a dependent into permanent docs instead of its
  PR number and URL
- **WRONG** (stack): holding a node's wrap or `gh pr ready` back because a parent has not wrapped or
  been readied — a node's own scope is the only gate
- **WRONG** (stack): linking another node's working document by path instead of its PR number and URL
- **CORRECT**: extract from PRD/changeset → update feature/dev docs → add changelog entry → delete source

## Related

- **Rules**: [.cursor/rules/changeset-doc.mdc](../../.cursor/rules/changeset-doc.mdc), [.cursor/rules/prd-doc.mdc](../../.cursor/rules/prd-doc.mdc), [.cursor/rules/dev-doc.mdc](../../.cursor/rules/dev-doc.mdc), [.cursor/rules/feature-doc.mdc](../../.cursor/rules/feature-doc.mdc)
- **Backlog**: [docs/dev/todo/README.md](../../docs/dev/todo/README.md) — the entry lifecycle this wrap closes
- **Commands**: `/update-context-docs`, `/pr-wrap`
- **Stack**: Commands `/pr-stack-rebase`, `/pr-wrap` (step 8: readiness gate, title, `gh pr ready`) · Docs the `pr-stack` skill (`.agents/skills/pr-stack/SKILL.md`), [changelog-merge-hygiene.md](../../docs/dev/guides/changelog-merge-hygiene.md)
