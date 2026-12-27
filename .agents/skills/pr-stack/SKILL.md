---
name: pr-stack
description: >-
  Principles for planning, tracking, and landing a STACK of dependent PRs — each PR based on the
  previous one's branch, not master. REQUIRES the `gh stack` extension (`github/gh-stack`): a stack
  must be registered as a real GitHub stack object, not merely a chain of base branches, and a stack
  is therefore LINEAR — `gh stack` has no representation for a branching one. Defines the stack
  model, the PR boundary contract (every node is independently reviewable and independently
  mergeable — splitting by layer is forbidden, a stubs-only PR is not a valid node), the per-PR
  documents in `docs/dev/1-WIP/` with their five headings `## Responsibility`, `## Boundaries`,
  `## Dependencies` (do not implement a predecessor's surface here) and `## Draft PR contract`, base
  tracking, doc linking by branch or PR number, the golden rules for bottom-up landing (a deleted base branch
  CLOSES its dependent PR), the worktree rules (plan in the current worktree, one branch checked out
  at a time, restore the original branch when done, delete a temporary worktree as soon as its
  branch is pushed), per-worktree rebase versus a stack-wide cascade, the in-stack implementation
  loop (`/green` rebases onto its base and checks its dependencies first, commits and pushes;
  `/validate-changes` and `/pr-wrap` rebase before any code diff), milestone pushes, the
  not-on-its-base's-latest-tip trap, recurring shared-file conflicts, approval dismissal, the
  `#automerge` / `#forcemerge` comment gate (standalone PRs only — a registered stack lands with `gh stack merge`), CI reading with `scripts/ci-status.sh`, and recovery.
  Load this whenever working a stack. `/plan-streak` and `/yolo-streak` plan and run a STREAK — a
  set of PRs where only the dependent ones are joined into stacks — and apply this skill to each
  stack in it. The `/add-to-pr-stack`,
  `/split-pr-to-stack`, `/pr-stack-rebase`, `/merge-pr-stack`, `/green`, `/validate-changes`,
  `/pr-wrap`, `/merge`, `/repoint`, `/squash-pr`, `/fix-pr`, `/follow-up-branch` and `/pr` commands
  are the operational entrypoints; this skill is the shared model they all follow. Triggers: stacked
  PRs, PR stack, gh stack, register a stack, "PR based on another branch", add a PR to a stack,
  split a PR into a stack, A→B→C split B, base branch deleted / PR auto-closed, retarget a PR base,
  repoint, follow-up branch off an open PR.
allowed-tools:
  - Bash(git *)
  - Bash(gh *)
  - Bash(scripts/ci-status.sh *)
  - Read
  - Grep
  - Glob
  - Edit
  - Write
---

# pr-stack — the stacked-PR model

Canonical mechanics for planning, tracking, and landing a **stack** of dependent PRs. The commands
`/add-to-pr-stack`, `/split-pr-to-stack`, `/pr-stack-rebase`, `/merge-pr-stack`,
`/green`, `/validate-changes`, `/pr-wrap`, `/merge`, `/repoint`, `/squash-pr`, `/fix-pr`,
`/follow-up-branch` and `/pr` are the operational entrypoints; they all follow the definitions
below, so follow them exactly and keep the commands and this skill in agreement.

**A stack is one unit of a streak.** `/plan-streak` and `/yolo-streak` work on a **streak**: a set of
PRs planned together, in which only the PRs that depend on each other are joined into stacks — one
or several, each of them linear — and every independent PR is **standalone**, based on the trunk and
registered in no stack. This skill is the principles skill for **each** of those stacks; its PR
boundary contract, per-PR documents and title rules apply to every node of a streak, stacked or not.
Where this skill says "the stack", a streak means "the stack this node belongs to".

> **Not to be confused with the `pr-stack` workflow recipe.** `tddy-coder` ships a *product* feature
> — a workflow recipe, also called `pr-stack` (legacy CLI aliases: `plan-pr-stack`,
> `orchestrate-pr-stack`) — that plans and drives a stack from inside a coding session, with its own
> orchestrator state and its own tooling. **That is a separate implementation and is documented
> separately**, in [`docs/ft/coder/pr-stacking.md`](../../../docs/ft/coder/pr-stacking.md). It is a
> thing tddy *does for its users*, shipped to whatever repository they run it on; this skill is how
> *this* repository's contributors work by hand. Nothing here describes the recipe, nothing here is
> required by it, and `packages/**` never reads anything under `.agents/`, `.claude/` or `.cursor/`.

## A stack is a GitHub object — register it

**This repo has the `gh stack` extension installed** (`github/gh-stack`), and GitHub has a
first-class stacked-PR object. Setting each PR's base to its predecessor is necessary but **not
sufficient**: base refs alone give you the right per-PR diffs and nothing else — no grouping, no
ordering, no stack view for reviewers.

```bash
gh extension list | grep gh-stack     # confirm it is available
```

So a stack is not finished until it is registered:

```bash
# Register an existing set of PRs, bottom to top. Does NOT require local tracking state,
# reuses the PRs that already exist, and never removes one.
gh stack link --base master <pr> <pr> <pr> ...
```

`link` is the right entry point whenever the branches were produced by something other than
`gh stack` itself — which is every stack this repo's commands build. Two flags matter:

- **`--base master`** — it defaults to `main`, which is not this repo's trunk.
- **never `--open`** on a stack of drafts: it marks every PR ready for review with its documents
  unwrapped. In this repo readying a PR **is** a two-step sequence — wrap its documents, then mark it
  ready — and `/pr-wrap` runs it one node at a time.

**When a node's documents are wrapped.** Once its planned scope is developed and every gap or
deferral is decided and recorded in the PR's `## Decisions` ([AGENTS.md § Decisions](../../../AGENTS.md#decisions--no-operator-approval-gates)) — never gated on CI. The CI build and full test run are post-wrap
actions: their result is read after the push, a failure is fixed in a new commit (`/fix-pr`), and a
red run neither postpones nor reverses the wrap. See `/wrap-context-docs` § *When to wrap*.

**Drafts are not built.** CI skips a draft PR until it is readied or carries a `#forcebuild` comment
(`gh pr comment <N> --body '#forcebuild'`, sticky — every later push builds too). A stack lives in
draft for most of its life, so a node that needs CI evidence before its wrap comments `#forcebuild`;
it never readies itself to get a build. A gated draft's checks read *skipped*, and skipped is not
green. See [ci.md § Draft PRs](../../../docs/dev/guides/ci.md#draft-prs).

| Command | What it does | When |
|---|---|---|
| `gh stack link` | register existing PRs as a stack on GitHub, no local state | **the default here** |
| `gh stack view` | show the stack — reads *local* tracking, so it says "not part of a stack" after a `link` | diagnostics only |
| `gh stack checkout <pr>` | adopt a GitHub stack into local tracking | when you want the navigation commands |
| `gh stack submit` | push branches, create PRs, **and update the base of existing ones** | creating a stack from scratch |
| `gh stack sync` / `rebase` | rewrite the whole stack | never on branches another worktree owns |
| `gh stack up` / `down` / `top` / `bottom` / `switch` | navigate the stack | after `checkout` |

**`submit`, `sync` and `rebase` rewrite things.** They need local tracking state, and `submit`
retargets existing PRs' bases. On a stack whose branches are already correct, reach for `link`.

### A registered stack is linear — keep the plan linear

`gh stack link` takes one bottom-to-top list. There is no way to express a branching stack, a second
root, or a node with two predecessors.

That is a **planning constraint, not just a tooling one**: decide the linear order up front and cut
each branch off the previous one. Pick an order that is a valid topological sort of the real
dependencies, so every PR's predecessors are its ancestors. Work that is genuinely **independent of
the stack** — it depends on no node of it, and no node depends on it — does not belong in it at all:
`/plan-streak` makes it a standalone PR on the trunk. Only work that shares a dependency with the
stack's nodes but not with its neighbours (two siblings on one root) still takes a position in the
line; see *Why linear* below.

If you inherit a branching shape, linearize before registering: pick the order, rebase each branch
onto its new predecessor with `git rebase --onto <new-base> <old-base> <branch>` (recording each
pre-rebase tip first — see **Keeping a branch current**), retarget the PR bases, then `link`.

Prefer the order that keeps existing `K/N` titles and planning documents correct; renumbering a
stack means re-editing every node's documents as well as its title.

## What a stack is

A stack is an **ordered line** of PRs where each one is branched on top of the previous, and only
the bottom one is branched on `master`:

```
origin/master
   └── feature/auth/token-store       (base: origin/master)               ← 1
        └── feature/auth/middleware   (base: feature/auth/token-store)    ← 2
             └── feature/auth/session-api  (base: feature/auth/middleware) ← 3
                  └── feature/auth/web-login  (base: …/session-api)        ← 4
```

- Each PR has exactly **one predecessor** — the PR whose branch it is based on — and the bottom PR's
  predecessor is the trunk.
- PRs **land bottom-up**. A PR may merge only once everything below it has merged, which is the same
  as saying only once its base has become `master`.
- The order must be a valid **topological sort of the real dependencies**: if PR 4 consumes something
  PR 2 delivers, PR 2 must be below it. Beyond that constraint the order is yours to choose — and
  **choose it**, per *Order inside a wave*: blockers ahead of leaves inside each green wave.
- Work that depends on nothing **in the stack**, and that nothing in it depends on, is not a member:
  plan it as a standalone PR (`/plan-streak` § *The streak model*). A member that is independent of
  its neighbours — a sibling of another node on one shared root — still occupies a position. It goes
  at the **back of its wave**, behind everything that other waves are waiting on — unless keeping
  numbering and documents stable matters more than throughput.

### Why linear, and what to do with work that genuinely branches

`gh stack` models a line, so a registered stack is a line. When the *logical* dependency graph
branches — two PRs that both build on PR 1 and are then integrated by PR 4 — flatten it: put the two
siblings in either order, and the integrating PR after both. Nothing is lost, because a predecessor
is an ancestor either way; what changes is that the two siblings can no longer be worked or landed in
parallel.

That is a real cost, and it is the trade for a stack reviewers can actually see. Weigh it while
decomposing: **prefer a decomposition that is naturally linear** over one that needs flattening.

Two consequences worth stating, because they are easy to get wrong:

- **Siblings become predecessor and successor.** The second one's branch now contains the first's
  commits. Its *diff* is still only its own (GitHub diffs against its base), so review is unaffected;
  only its history grows.
- **An independent root loses its independence.** A PR that could have merged against `master` on its
  own now waits for everything beneath it. If that matters, put it at the bottom.

### Order inside a wave — blockers to the front

Topological order leaves the line **underdetermined**: for most positions in it, several nodes are
eligible. Resolve that deliberately — group the nodes into **green waves** (see `## Green wave` below), then
sort *inside* each wave so that **a node other waves depend on goes ahead of a node nothing waits
on**. Leaving the intra-wave order to the sequence the nodes happened to be named in is the default
mistake, and it costs the stack throughput for nothing.

1. **Group into waves.** Wave 1 is every node that needs no predecessor *behaviour*; wave *k* is
   every node whose unmet needs are all met by the waves before it.
2. **Concatenate the waves** — all of wave 1, then all of wave 2, and so on. That much is forced by
   the real edges.
3. **Sort inside each wave by what waits on the node**: most transitive dependents first, nodes
   nothing depends on last. Break a remaining tie by **earliest dependencies first**: the node whose
   highest dependency sits lowest in the line goes first, because it can be rebased and greened
   first. Only then use the reading order you would have chosen anyway.
4. **Label the nodes by their place in the line.** Once the line is settled, node `n<k>` is the
   `k`-th from the bottom, the same `K` as in its PR title. Read bottom to top, the labels count
   up: `n1 · n2 n3 · n4 n5 n6`. Interview sketches can use working names. A label that stays from an
   earlier order is a defect. `n1 · n2 · n3 n5 n7 · n8 n4 n6` tells a planner reading it that n4
   comes before n5, and the line says otherwise. Relabel whenever the line changes (see
   [Reordering a registered stack](#reordering-a-registered-stack)).

**The waves never step back.** Read bottom to top, the line's wave numbers are non-decreasing. Wave
1 above wave 2 (`1 1 2 1 1`) is illegal even though every edge is still satisfied. The wave-1 node
can no longer merge until a node whose behaviour it never uses has merged. When a later discovery
(usually the tests) moves a node into a later wave, the node **moves up the line** to that wave's
place. It does not stay where it was just because its predecessors are still below it. See
[Reordering a registered stack](#reordering-a-registered-stack).

Step 3 is free. Every node's predecessors sit in a **strictly earlier** wave, so *any* permutation
inside a wave is still a valid topological sort — which is exactly why nothing forces the order and
why it has to be chosen.

```
edges    n1 → n2, n3, n4, n5      n2 → n4      n5 → n6, n7, n8

waves    1: n1     2: n2, n3, n5     3: n4, n6, n7, n8
                      (n4 waits on n2; n6–n8 wait on n5)

                        · marks a wave boundary; bottom of the stack is on the left

✓ line   n1 · n5, n2, n3 · n4, n6, n7, n8
         wave 2 led by its blockers — n5 (three dependents), then n2 (one), then n3 (none)

✗ line   n1 · n3, n2, n5 · n4, n6, n7, n8
         n3 blocks nothing, yet six nodes now land behind it
```

Three reasons, all consequences of the stack landing bottom-up:

- **A blocker's position is how long everything above it waits.** n5 at the foot of its wave holds
  n6–n8 behind two unrelated merges; at the head of it, it clears first and its subtree follows.
- **A dependent's ancestor set stays honest.** Every node below a dependent is in its history, so a
  leaf sorted low puts its commits in the history of nodes that consume nothing from it.
- **The PR that can merge first should be the one most work is queued behind** — not the one that
  happens to be smallest or was described first in the interview.

The `K/N` group in the PR titles is this order, so settling it at planning time is also what avoids
renumbering the whole stack later.

### Branch naming

Every branch in one stack shares a namespace: `feature/<stack-slug>/<node>` — e.g.
`feature/auth/token-store`, `feature/auth/middleware`. That is what makes a stack's branches group
together in a branch list, and it pairs with the `(#<stack-slug> K/N)` group in the PR titles so one
word identifies the stack in both places. Do not invent `pr-2-auth`.

**`<node>` names what the node delivers. It never contains a position or a node number:** not
`n4-headless`, not `2-middleware`, not `step3`. A position changes whenever the line is reordered
(step 4 of *Order inside a wave*), but a branch name stays. A number in it then contradicts
the node's current label and misleads whoever plans from it next. Worktree names follow the same
rule: `yolo-<slug>-<node>`, never `yolo-<slug>-n<k>`.

### Registering is the last planning step, not an optional extra

Setting each PR's base to its predecessor buys one thing: GitHub computes each PR's diff against its
base, so **reviewers see only that PR's own delta**. That is most of the review benefit and is why
stacking beats one giant branch. It is not the whole job.

**Register the stack with `gh stack link` once every PR exists** (see the top of this file). Until
you do, the ordering exists only in your head and in the base refs.

What GitHub still does **not** do, even for a registered stack:

- **Enforce merge order.** Nothing stops merging a PR before the one below it. Bottom-up is on you.
- **Restack anything after a merge.** A dependent left pointing at a merged predecessor's branch is a
  dead end somebody has to repair — `/repoint` is that repair, and it is **manual by design**.
- **Make a successor's CI meaningful for `master`.** Checks build the head merged into **its own
  base**, so green CI on a stacked PR says nothing about `master` until it is repointed onto it.

### Adding a layer — `/add-to-pr-stack`

`/add-to-pr-stack` adds a new PR **on top of** a named predecessor (or the stack's tip) so new work
can start without waiting for it to merge.

Cut the branch off the predecessor's branch, commit, push, and open the PR with
`gh pr create --draft --base <predecessor-branch>` (drafts until its docs are wrapped). `/draft-pr` does the
base detection for you; `/pr` is for later — it wraps the node's docs and readies it. Then **re-register
the stack** so the new PR joins it:

```bash
gh stack link --base master <pr> <pr> ... <new-pr>
```

`link` is additive — PRs already in the stack stay in it — so re-running it with the full list in
order is the way to extend a stack.

Adding **in the middle** rather than at the tip means retargeting the PR above the insertion point
(`gh api -X PATCH repos/<owner>/<repo>/pulls/<n> -f base=<new-branch>`) and rebasing it, exactly as a
repoint does. What you must not do is open a PR against `master` when it actually depends on
something unmerged.

`/follow-up-branch` is the branch-only counterpart: it creates and switches to a branch off a named
parent, never opens a PR, and never silently defaults the base to the current branch or `master`.

### Splitting a layer — `/split-pr-to-stack`

`/plan-streak` plans a set of PRs — stacks and standalone PRs — from requirements. `/add-to-pr-stack` and `/follow-up-branch`
(branch only) add a PR on top of an existing one. `/split-branch` produces **sibling** branches,
typically both off `master`. None of those carve an **existing** PR into stacked slices.

**Splitting B in `A → B → C` produces `A → B1 → B2 → C`:**

- **B1** is B's existing PR when B already has one (same number, same head branch, same parent A).
  Its diff shrinks to the bottom slice. Do not close B and open two new PRs.
- **B2** is a new PR whose base is B1. After the git split, **B2's tree equals original B**, so C
  rebases onto it without picking up a second copy of B1.
- **C** — the PR that was above B — is retargeted onto **B2**: rebase onto its new base,
  `--force-with-lease` push, re-target the open PR. That is `/repoint`.
- Everything above C keeps its own predecessor and is rebased onto that predecessor's new tip.
- **Re-register the stack afterwards** with the full list in order, so B2 takes its place in it.

Each invocation produces **exactly two PRs** (B1, B2). A third slice is another
`/split-pr-to-stack` on B1 or B2.

If B has **no PR yet**, open a two-node stack: B1 based on the resolved parent A (never silently
`master`), B2 based on B1.

**Both slices must still satisfy the boundary contract** (next section). "Split B" is not permission
to cut B into an interface half and an implementation half — if the only seam you can find is a
layer seam, B is one PR and the answer is a smaller B, not two.

**A split is a plan change, so do it surgically.** Move one PR at a time — rebase, push, retarget,
re-register — and never by discarding the stack and rebuilding it: a branch that another worktree is
mid-`/green` on cannot be recreated, and closing a PR to reopen it loses its review history.

### Reordering a registered stack

GitHub locks the base of every PR in a registered stack. `PATCH …/pulls/<N> base=…` fails with
**422** ("part of a stack"), and `gh stack link` in a new order fails the same way. Reorder in this
order:

1. In a worktree that pins none of the stack's branches, record every branch's current tip. Then
   rebuild each branch whose predecessor changes, bottom-up, with `git rebase --onto <new
   predecessor tip> <recorded old base tip> <branch>`. **Do not push yet.**
2. `gh stack checkout <top PR>`, then `gh stack unstack`. This deletes only the GitHub stack object
   and the local tracking. PRs and branches stay.
3. Repoint every moved PR to its new predecessor with `gh api -X PATCH
   repos/{owner}/{repo}/pulls/<N> -f base=<new predecessor branch>`, **before any push**. A PR whose
   base is force-pushed to contain all its head commits is auto-marked **MERGED** and cannot be
   reopened.
4. Force-push the rebuilt branches with lease, bottom-up.
5. Renumber every `K` that changed. That covers titles and also commit subjects, PR bodies and doc
   headers carrying `#<slug> K/N`. **Relabel the nodes too**: every `n<k>` in the changesets'
   `## Green wave` and `## Dependencies`, in the discovery files and in any ledger now names the
   node's new position. Branch names do not change, which is why they carry no number. See
   [Renumbering](#renumbering-when-the-stack-changes-shape).
6. `gh stack link --base <trunk> <PRs in the new order>`, then restore the borrowed worktree's
   branch.

Never reorder a branch another worktree has pinned mid-`/green`. Stop and coordinate.

## The PR boundary contract — every node is self-contained

This is the rule the whole model rests on, and it is stricter than "each PR is small". The authority
is the `pr-stack` skill § *The PR boundary contract*.

> A planned PR must be **independently reviewable and independently mergeable**: the API/schema
> change, the code implementing it, and its tests land in **one** node.

**Splitting by layer is forbidden.** These pairs are one node, never two:

| ✗ Layer split (invalid) | ✓ One self-contained node |
|---|---|
| `n1` add proto RPCs → `n2` implement them | `n1` attachment staging: proto + daemon handler + tests |
| `n1` add an endpoint → `n2` add its handler | `n1` the endpoint, serving real responses |
| `n1` add a data model → `n2` persist it | `n1` the model with its persistence |
| `n1` change a signature → `n2` fill in the body | `n1` the working function |

**A node that ships only surface is not a valid PR** — RPCs returning `unimplemented`, a field
nothing reads, a trait with stub impls. It cannot be reviewed for correctness, because there is no
behaviour to check; it cannot be tested beyond compiling; and it leaves a contract in the tree that
misrepresents what the system does.

**When a vertical slice is too large, split by capability, not by layer.** Cut along user-visible
increments where each part is still end-to-end: one source variant rather than all of them, one
enum case or scope rather than the full set, one screen or entry point, the happy path before the
edge cases. Each such PR carries its own contract *plus* behaviour *plus* tests, and the next node
extends it.

**Two narrow exceptions**, and the agent is explicitly told not to invent a third: a purely
mechanical rename / move / extraction with no behaviour change, or a regeneration of
already-committed generated code exposing no new surface. Anything else that looks like it needs an
exception goes in the node's `description` for a human to decide.

**The contract is advisory, and nothing enforces it.** No tool sees the diff at planning time, so
nothing can tell a vertical slice from a layer split; any automated check would reduce to a keyword
heuristic over a description. Which means: **it is on you to hold the line**, in planning and in
review.

### What "independently mergeable" therefore means here

A node's PR can merge with green CI without waiting on anything above it. Achieve it the boring way:

- **The node owns the whole vertical slice** it delivers — schema, code, tests.
- **Its tests exercise only what it owns.** They never assert behaviour a *descendant* will
  implement.
- **It does not implement what a parent owns.** Not even when the seam is in front of you and the
  fix looks like one line — see `## Dependencies` below.

There is no second "independently greenable" property to trade against, because there are no
stubs-as-a-deliverable to be blocked on: a parent either shipped a capability or it did not. If your
node genuinely cannot be finished until a parent's capability exists, that is a **sequencing fact**,
not a licence to build the parent's half. State it in the node's `description` and in the child's
`## Dependencies`, and schedule accordingly.

### `## Dependencies` — do not implement here

Every non-root node's `changeset.md` carries this section, so whoever runs `/green` learns the
boundary from the document they are already reading rather than from anywhere else. It is the
**duplicate-development guard**: the child agent implementing `n3` has never seen the plan's
reasoning, does not know that `n2` is already adding the trait it is about to add, and has no other
way to find out. Two children building the same abstraction in parallel is exactly the failure this
section exists to prevent, and it is not a planning failure — the plan can be perfect and the
duplication still happens.

State, **per parent node**, what that PR delivers that this one consumes:

```markdown
## Dependencies

What each parent PR delivers that this PR consumes. These surfaces are **theirs to create**;
implementing one here collides with the PR that owns it.

| Parent node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` token-store | `TokenStore::{put,get}` in `packages/tddy-github/src/token_store.rs`, persisted | middleware calls `get` on every request | add persistence, change the trait, or widen the key type |
| `n2` session-api | `SessionService::resume` RPC serving real sessions | the web client calls it | touch the proto or the daemon handler |
```

**Never implement a symbol another node owns.** Two PRs implementing the same symbol is a guaranteed
conflict, and the owning PR's tests are the ones specifying it. If a parent's surface is wrong for
you, say so upward and let the owner change it — a signature change is theirs to push (see
**Milestone pushes**).

### `## Draft PR contract` — early publication, not a stubs PR

A stacked PR blocks its dependents for as long as it is unfinished. The mitigation is to publish the
**interface early inside the PR that will still ship its own implementation**: the API surface plus
its failing tests, enough to open a **draft PR** against, so dependents can branch off a real ref and
compile against a real signature while the implementation continues in the same PR.

Read that sentence twice, because it is the one place this model is easy to misread:

| ✓ Draft PR contract | ✗ What it is not |
|---|---|
| The first push of a PR that will go on to implement the thing | A PR whose deliverable is stubs, with the implementation deferred to a later PR |
| Failing tests that this PR will make pass | Tests a *descendant* is expected to make pass |
| A ref for dependents to branch off, days before merge | A merge candidate |
| Reviewed and merged as one self-contained node | Merged half-done |

**A draft PR must never merge in that state.** The boundary contract governs what lands; the draft
contract governs only what is *visible early*.

Opening a PR as a draft is a **human act** — `gh pr create --draft`. `GithubPrApi::create_pr` has no
`draft` parameter and gains none; the document says what should be in it. Draft PRs are *read*
correctly everywhere: they map to `PrState::Draft`, and `pr_status.phase` deliberately records a
draft as `open`, so a draft node is live in the stack, not planned.

Details: the `pr-stack` skill § *Per-PR documents*.

## Per-PR documents — where stack context lives

Every PR in a stack carries **its own two documents**, committed on its own branch under
`docs/dev/1-WIP/`, plus its discovery companion:

```
docs/dev/1-WIP/
  YYYY-MM-DD-<slug>-prd.md                 what this PR delivers — behaviour, API surface, acceptance criteria
  YYYY-MM-DD-<slug>.md                     the changeset: how, and where the edges are
  YYYY-MM-DD-<slug>-initial-discovery.md   the code-discovery record behind it
```

Give every PR of a stack a **distinct slug** — several land on the same date, and each adds its own
files. Never edit a sibling's documents.

### The five required headings

`<slug>.md` carries all five, in every PR's document:

```
## Responsibility        what this PR owns
## Boundaries            what it explicitly does not do
## Dependencies          per predecessor: what that PR delivers that this one consumes
## Draft PR contract     what lands first (API + failing tests) to unblock successors
## Green wave            whether this node can be greened now, and alongside which others
```

A bottom PR still carries all five; its `## Dependencies` says it has none. A document missing any
of them is the duplicate-development hazard the documents exist to close.

A node planned by `/plan-streak` carries a sixth, **`## Placement`** — its unit (this stack and its
position in it, or standalone), its base, and why — because in a streak a node's stack membership is
a planning decision, not a given.

### `## Green wave` — the stack is a line, the dependency graph is not

`gh stack` models a **line**, so the branch order is a topological sort of the real edges — but it is
not the graph. Reading merge order off the line and concluding that implementation must also be
serial is the default mistake, and it costs the stack most of its parallelism.

What actually gates a concurrent `/green` is narrower:

> A node is **greenable now** when its own tests need only its own surface plus its predecessors'
> **published surface**. It is **not** when one of its tests exercises a predecessor's **behaviour** —
> a real integration rather than an injected double.

That distinction is decided when the tests are written, not when the stack is planned, which is why
this heading is filled in during pass 2 and revisited if the tests change. A node whose acceptance
tests mount its *own* component and inject doubles for everything else is greenable immediately, even
sitting sixth in the line. A node whose test asserts "the key is now held by the agent" needs the
node that talks to the agent to be green first.

The waves are also what **fixes the branch order**: the line is the waves concatenated, and inside
each wave the nodes other waves depend on come first — see *Order inside a wave*. So a node's
`**Wave:**` and its `K/N` are two views of one decision, not two independent facts.

```markdown
## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — every test mounts this node's own component or injects a double
**Concurrent with:** #454, #455, #456, #457, #459
**Blocks:** #458 (its add-key test needs this node's agent client to actually perform the add)

Real dependency edges, as opposed to the branch line:

    n1 → n2, n4, n5, n7      n2 → n3      n5 → n6      n7 → n8
```

State the **reason** in `Greenable independently`, not just the verdict — "no" is only actionable
when it names the behaviour that must exist first.

Two consequences worth writing down in the node that has them:

- **Every `/green` adds commits**, so finishing one node leaves every descendant stale. A wave of six
  concurrent greens is six cascades of `/pr-stack-rebase`. Recording the wave lets whoever runs the
  stack trade throughput against rebase churn deliberately — two batches of three instead of one of
  six — rather than discovering the cost.
- **A branch can only be checked out once**, so concurrency means one worktree per node, and in this
  repo a populated worktree is several GB. Six at once is a real disk decision.

### There is no shared stack manifest — and there must not be

Do **not** create a committed `docs/dev/1-WIP/STACK-*.md` with a row per PR. Three separate reasons
rule it out:

- It would have to **outlive every individual PR**, so it could not be wrapped: no State B, and a
  lifetime spanning the whole stack. It would have to be handed from each wrapping PR up to the next
  open one — a cross-branch push during what should be a self-contained wrap.
- Every PR would edit the same file to update its own row, so **every rebase produces a union
  conflict** on it, and each wrap a modify/delete conflict on top.
- Its status column would be a hand-maintained copy of what `gh pr list` and the registered GitHub
  stack already know, going stale between the moment a PR landed and the moment somebody remembered.

**A PR's document states its own row and nothing else.** Never record a sibling's status — that is
the stale-copy problem returning. Nothing hands off at wrap: `/wrap-context-docs` transfers this PR's
own changeset and PRD and deletes them, and there is no third document.

### `docs/dev/todo/` entries a node resolves

A node's changeset also carries `## Prerequisites` when the planning scan found backlog entries in
its path, each with a verdict and **a relative link to the entry's file**. An entry the node actually
fixes is marked **✅ RESOLVED HERE**, and its wrap **deletes that file** — the entry has the same
lifecycle as the changeset (see `/wrap-context-docs` § *Wrapping TODO backlog entries*).

The backlog is shared and visible from every branch, so ownership works exactly like the documents':

- **Only the node whose own changeset claims an entry deletes it.** A parent's claim is inherited in
  this tree and is that PR's to act on; deleting it from here puts a parent's cleanup in this node's
  diff and collides when the parent wraps.
- **If two nodes fix parts of one entry, the lowest one claims it** — it wraps first, and the others
  keep the reference with what their slice covered. Splitting one entry's deletion across two nodes
  guarantees one of them re-deletes a file the base already dropped.
- An entry deleted on the base but still present here is `/pr-stack-rebase`'s to clear, like any
  other inherited deletion.

### The backlog delta a stack leaves — sweep it before the stack lands

A stack does not only *resolve* backlog entries, it **writes** them: planning's out-of-scope ideas,
deferrals made during implementation, and every ⚠ DURING verdict that recorded an entry the work touched and left. By
the time the top node is ready the stack has a **backlog delta** — the entries it added, plus the ones
it edited down to what remained.

Judge that delta **while the stack is still open**, because that is the only moment the cheap fix
exists:

- the context is loaded — the surfaces, seams and tests in question are the ones this work just built;
- the top node is still a valid base, so one more node costs `/add-to-pr-stack` and nothing else;
- an entry an early node deferred **for want of something a later node then built** is often trivial
  now. The entry still states the original reason, and that reason stopped being true inside this same
  stack — nobody reading the backlog months later will notice.

Once the stack lands, the same fix costs a fresh planning cycle to re-acquire what this session
already holds.

**The question, per entry in the delta:** *could this be fixed inside the surface this stack already
owns, as one more node?*

| Verdict | When | What happens |
|---|---|---|
| **Extra node** | the fix touches only surfaces this stack's nodes own, needs no new design decision, and is self-greenable as a vertical slice | `/add-to-pr-stack` on the current top node; its changeset marks the entry ✅ RESOLVED HERE, and its wrap deletes the file |
| **Fold into an open node** | the entry belongs to a node still open, and the fix is a few lines inside that node's own diff | fix it there and promote that node's verdict to ✅ RESOLVED HERE |
| **Leave it** | different surface, needs its own design, or large enough to bury a reviewable diff under a mechanical one | the entry stays — **with the reason it stays recorded in it**, since that is what the next planner's Step 2b reads |

**"Leave it" is a normal answer**, and the sweep is not a licence to grow the stack: an extra node is
another review, another CI run and another `gh stack link` registration, and a stack that keeps
appending nodes never lands. What the sweep forbids is *not deciding* — letting an entry outlive the
stack because nobody asked the question while the answer was cheap.

Two invariants:

- **The sweep never deletes an entry itself.** It only routes. Either some node's changeset claims the
  entry ✅ RESOLVED HERE and that node's wrap deletes it, or the entry stays; there is no path where a
  file leaves `docs/dev/todo/` without a changeset naming it.
- **An extra node is a whole node.** The boundary contract does not relax for it — own documents, own
  tests, own `K/N` title, independently reviewable and mergeable. It is not a bin for odd jobs: two
  unrelated entries are two nodes, or one node and one *Leave it*.

Where the sweep runs: `/pr-wrap` on the **top** node (the stack's last chance before review),
`/merge-pr-stack` **Wave 1** (before anything merges, recorded in the merge plan), and
`/eval-changeset`, which reports the delta as part of what the changeset cost — including the extra
node that should have been added and was not.

### Where the whole-stack views come from

| You want | Read |
|---|---|
| stack order, branches, bases | the registered stack on GitHub; or `gh pr view <N> --json baseRefName` per PR |
| which PRs have landed | `gh pr list --state merged` |
| what each PR owns | that PR's `<slug>.md` → `## Responsibility` / `## Boundaries` |
| what each PR depends on | that PR's `<slug>.md` → `## Dependencies` |
| whether a PR needs a rebase | `git merge-base --is-ancestor origin/<base> origin/<branch>` — see **Not on its base's latest tip** |
| why the work was split this way | each PR's own document states its seam; the durable whole-stack rationale lands in the package docs when the bottom PR wraps |

## The in-stack implementation loop — `/green` → `/validate-changes` → `/pr-wrap`

Implementing a PR **inside a stack** is not the same as implementing a standalone branch, because
other people (and other worktrees) are building on top of what you push. Extra obligations apply to
every stack branch, on top of what
[`.agents/commands/green.md`](../../commands/green.md) already does.

0. **Rebase, then check dependencies, before writing code.** `/green` on a stack branch **always**
   runs `/pr-stack-rebase` (this branch only) first, so the branch is in sync with the latest pushed
   state of its base. Then it **MUST** read the node's `## Dependencies` and confirm that every
   capability this PR consumes actually exists at `HEAD`. If a required parent capability is not
   there, **do not implement past it**: decide how to proceed (you, or your orchestrator) — wait for
   the parent, code against its published draft signature, rescope, or route the surface back to
   its owner — and record it in `## Decisions`. Never implement the parent-owned surface, and do not
   green against a lie. (Under the boundary contract this gate fails rarely: a parent either shipped
   its slice or has not merged its work yet. When it does fail, it is a real sequencing problem, and
   the orchestrator, when there is one, is told at once.)

**Snapshot mode and a Rust-changing ancestor.** A node whose changeset says
`**Snapshot mode:** frontend-only` runs its worktree on the CI snapshot binaries: `/green` switches
it on with `./snapshot-mode on` and verifies (the recorded SHA in `.tddy/snapshot-mode`,
`TDDY_WORKSPACE_BIN_DIR` from the per-host cache, one Rust build refused with the approved guard
error) before coding. The master snapshot was built from `master`, so **a frontend-only node stacked
on an ancestor whose diff changes Rust cannot use it**: on any platform, `./snapshot-mode on` exits
2 with the build-local ask — `snapshot-only mode: the master snapshot does not contain the Rust
changes on <base>. Run ./snapshot-mode build-local to build the snapshot set with ./release into
the local cache, or decline to stay in full mode.` — and that ask is an explicit decision (the
agent's or its orchestrator's, recorded in `## Decisions`), never automatic. Run `./snapshot-mode
build-local`, or reclassify the node `full` in its changeset and run it in full mode. On darwin there
is no CI snapshot at all; the same ask appears with an empty local cache. A node that turns out to
need Rust mid-node stops and decides — never a silent build (see `/green` § Snapshot mode).

1. **Commit and push at the end of `/green`.** A stack branch's descendants are cut from it, and
   reviewers read it as part of a chain. Work that exists only in one worktree is invisible to both.
   So when the green phase of a **stacked** PR finishes, `/green` commits and pushes that branch — it
   does not stop at "tests pass locally". (For a standalone branch `/green` still leaves committing
   to the user; this obligation is stack-specific.)
2. **Validate implementation against the plan before wrapping.** Each node was planned with its own
   `PRD.md` + `changeset.md` + responsibility + boundaries + dependencies. `/validate-changes` is the
   checkpoint that the branch matches *that* plan — and, just as important, that it has not quietly
   grown into a **parent's or a child's** territory.
3. **Rebase before any code diff.** `/validate-changes` and `/pr-wrap` **always** run
   `/pr-stack-rebase` (this branch only) before they execute a code diff. A clean-looking status is
   not a skip: leaked ancestor commits can still sit in `HEAD` relative to a stale merge-base, and
   treating those as this PR's work — or deleting the "extra" files to shrink the diff — is how
   parent code gets destroyed. If the branch already contains the latest base tip and
   `origin/<base>..HEAD` is this PR's commits only, the rebase is verify-and-return (no rewrite).
   **No `git diff` until that leak check passes.** Unplanned deletions of parent-owned files are
   defects, same as implementing a parent-owned symbol.

The loop each stack worktree runs:

```
/green            → ALWAYS /pr-stack-rebase first; dependency gate (never implement past
                    a capability this PR consumes that does not exist yet — decide and
                    record how to proceed); then implement,
                    commit, push →
/validate-changes → ALWAYS /pr-stack-rebase first; then implementation vs plan;
                    commit + push the updated status; then either
                      gaps remain  → back to /green (finish them), re-run /validate-changes
                      no gaps      → /pr-wrap
/pr-wrap          → ALWAYS /pr-stack-rebase first (again); then validate/refactor cycle,
                    docs, correct the PR title, mark the PR ready
```

`/validate-changes` on a stack branch checks, beyond its normal analysis:

- **Every changeset item and PRD acceptance criterion for THIS node** is implemented, or explicitly
  deferred with a reason.
- **`## Responsibility` is fully delivered** — no `TODO` / `FIXME` stub bodies left where this node's
  own surface should be. A node that ships only surface is not a valid PR, so an unimplemented owned
  symbol is a blocker, not a follow-up.
- **`## Boundaries` held** — nothing here does what the document says this PR explicitly does not do.
- **No dependency was implemented here.** Cross-check `## Dependencies`: each listed surface must
  still be the parent's, untouched in this branch's diff. Implementing one is a defect, not a bonus.
- **No descendant behaviour crept in**, and no test asserts something a later node will implement.
- **The diff contains only this node's files** (`gh pr view <N> --json changedFiles`), against the
  right base, **after** `/pr-stack-rebase` has made `origin/<base>..HEAD` this PR's commits only. Do
  not execute that diff until the rebase/leak gate passes.
- **No unplanned deletions.** Parent-owned files still exist at `HEAD`. Extra files in the diff are
  leaked ancestor work — rebase, never `git rm` them to "clean" the PR.

Because the branch is pushed, the state a reviewer or a child sees is always the state
`/validate-changes` reported on — which is why it commits and pushes before routing.

Local gates before any push, all of them cheap next to a CI round trip:

```bash
scripts/bazel-run.sh build //packages/<pkg>:all  # the branch compiles — descendants inherit this tree
scripts/bazel-lint.sh --fix-format               # `Rust lint` format-checks with this
scripts/bazel-lint.sh //packages/<pkg>:all       # `Rust lint` runs this workspace-wide with -D warnings
./test -p <package>              # this node's own tests
```

Never `--no-verify`, on a commit or a push. If a hook blocks you, fix what it found.

### Push at every milestone — descendants are waiting on your commits

The end of `/green` is the **latest** a stack branch may be pushed, not the cadence. A child inherits
its parents' branch, so **behaviour that is not pushed does not exist for the PRs above you**. Hold a
day's work locally and every descendant keeps building against something that could already have been
real.

**A milestone is production code that already passes its tests** — a finished slice of this node's
own responsibility, not a checkpoint of work in progress. That is the whole point: a child inherits
whatever you push, so what you hand them must be behaviour they can build on and trust, verified by
the tests that specify it.

**Commit and push each such milestone as it lands**, rather than batching:

| Milestone | Why a descendant cares |
|---|---|
| A capability named in a child's `## Dependencies` goes real, **its tests green** | the child blocked on it can start against real behaviour instead of waiting |
| A **signature** of an owned symbol changes | descendants compile against it — a late signature change breaks them long after the decision, in someone else's worktree |
| A test group goes green | the behaviour it pins is now safe to depend on |
| A proto / schema field lands | wire-level consumers can generate against it |
| A wiring task completes and is verified | integration points become real |

A signature change is the urgent one. Push it on its own, immediately, ahead of the implementation
behind it — the compile-level contract is what the whole stack is built on.

**Two preconditions, both hard:**

1. **The slice's own tests pass.** Run them (`./test -p <package>`, or `./test -- <test_name>`); do
   not push production code you have not seen go green. Other tests in this PR may still be red — the
   ones covering parts you have not implemented yet — but never the ones covering what you just
   pushed.
2. **The branch builds.** `scripts/bazel-run.sh build //packages/<pkg>:all` before every push, and `scripts/bazel-lint.sh //packages/<pkg>:all` before
   you claim it is clean. Descendants inherit the tree; a broken compile stops every worktree above
   you, and a clippy error stops CI for all of them.

**Never push half-finished implementation to "share progress."** Scaffolding, commented-out branches,
a function that works for one case, code whose tests you have not run — all of it is worse for a
child than nothing at all. Half-working behaviour silently misleads every PR above you and shows up
as *their* bug. If a slice is not finished and green, leave it out and push when it is.

**Tell the people above you.** When a milestone unblocks a node whose document says it is blocked,
say so in the push report. That PR's own document is its author's to update, not yours to edit from
a sibling branch. The blocked worktree then runs `/pr-stack-rebase` to pick the behaviour
up; without the message it waits on something that is no longer missing.

**Yes, this leaves your descendants behind their base.** Every commit you push does. That is the
intended trade: frequent small rebases in each worktree (`/pr-stack-rebase`, bottom-up) beat one
enormous one at the end, and it is exactly what the per-worktree rebase path exists to make cheap.

### Planning commits each PR as it is cut

Planning happens in **one worktree**, switching branches one at a time. Under `/plan-streak`, pass 1
only drafts each node's documents and records its links; pass 2 cuts each branch from its base's
remote tip, and the PR's first commit is its own planning documents, its second its draft-PR
contract. Nothing pins a branch for longer than it takes to write them, so no layer is force-pushed
under a worktree that is mid-`/green`.

The `## Draft PR contract` section is what tells whoever implements a PR what to publish first, so
its successors can start against a real ref rather than waiting for the whole thing.

## PR titles — the delivered state, the stack slug, and the position

A PR's title is not a label on a work-in-progress branch. On squash merge it **becomes the commit
message on `master`**, permanently, and that is the only form most people will ever read. The repo's
squash defaults are `COMMIT_OR_PR_TITLE` / `COMMIT_MESSAGES`, which is what produces the
`… (#433)` subjects in `git log`.

Note the trap in `COMMIT_OR_PR_TITLE`: for a PR with **exactly one commit** GitHub uses the *commit*
subject, not the PR title. A one-commit PR therefore lands under whatever the commit message said,
silently ignoring the title the stack was careful about. Either keep the commit subject identical to
the PR title, or pass the title explicitly when merging.

### The format

```
<type>(<scope>): <what this PR delivers> (#<stack-slug> K/N)
```

Type and scope stay exactly the repo's existing conventional-commit form — look at `git log
--oneline -25` before writing one. In this repo the scope is the package short name with the
`tddy-` prefix dropped, comma-joined when a change genuinely spans packages, or a feature area when
that reads better:

```
feat(web): per-daemon RPC clients over the shared common-room connection (#420)
fix(coder,daemon,web): a planned PR started on another host stops disappearing from its own stack (#428)
feat(service,daemon): infer a peer agent session's status from its conversation (#419)
fix(web): stop a workflow session re-attaching on every list poll (#426)
ci: merge a PR on a #automerge comment (#408)
```

So a five-node stack whose slug is `attach-docs` reads:

```
feat(core): derive a session's effective base from its predecessor (#attach-docs 1/5)
feat(daemon): serve a session's worktree stats over the existing stream (#attach-docs 2/5)
feat(web): pre-populate the Start-session dialog from the selected host (#attach-docs 3/5)
fix(tools): reject a docs submit that skips a node (#attach-docs 4/5)
docs(coder): the per-PR documents and their four headings (#attach-docs 5/5)
```

All stack metadata lives in **one trailing group**, so anything that parses type and scope —
changelog tooling, release notes, a human skimming — sees what it has always seen.

**`#<stack-slug>`** identifies which stack a PR belongs to. Several stacks are usually open at once,
all touching the same packages; without it, `feat(daemon): …` on two open PRs says nothing about
whether they are related, sequenced, or independent. The slug is:

- **short** — one or two words, kebab-case, no date and no issue number;
- **associative** — it should mean something to somebody skimming a PR list six weeks later.
  `attach-docs`, `sandbox-split`, `base-sync` are good; `stack-3`, `daemon-refactor`, `phase-two`
  are not;
- **chosen once, at planning**, and **never changed** — it is how the stack is recognised, so
  renaming it mid-flight loses the association it exists to create;
- **the same slug as the branch namespace.** `feature/<stack-slug>/<node>` and `(#<stack-slug> K/N)`
  use one word, so a branch name and a PR title identify the same stack without a lookup.

**`K/N` closes the group**, always last **in the PR title**. It tells a reviewer that #428 is the
fourth of six and cannot merge before three others — which a base-branch name does not say. On a DAG,
`K` is the node's position in the plan's **reading order** (`display_order`, which is what the
Planned PRs panel shows and what move-up/move-down changes), not a claim that the stack is a line;
the real dependency edges are the base refs, and `gh pr list --json baseRefName` is where you read them.

**In a streak, the slug names the streak and `K/N` is the node's streak label.** `/plan-streak` gives
every node of a streak — in any of its stacks, or standalone — the same `#<slug>`, with `K` the node's
place in the streak order and `N` the streak's node count. Along one stack the `K`s still ascend, with
gaps where the streak's other units sit, so a reviewer reads both the order inside the stack and that
the stack belongs to a larger streak. A standalone PR carries the group too; its `K` is a label, not a
merge-order claim.

**On `master` it is not last, and that is expected.** GitHub's squash merge appends ` (#<pr>)` to the
subject, so the commit lands as:

```
feat(daemon): serve a session's worktree stats over the existing stream (#attach-docs 2/5) (#431)
```

Two groups saying different things: `(#attach-docs 2/5)` is the stack and the position, `(#431)` is
the pull request GitHub merged. Do not try to pre-empt the second by leaving it out of the first, and
do not treat its presence as the format having been broken.

### The subject states what the PR delivers, in its finished state

Write the title for the reader of `git log` on `master`, who will never know a planning phase
happened. It names the capability as shipped:

| Instead of | Write |
|---|---|
| `…: machinery and red tests (1/6)` | `feat(core): derive a node's effective base from its parents (#attach-docs 1/6)` |
| `…: stubs + red tests — attachment plumbing` | `feat(daemon): materialize a node's documents as child attachments (#attach-docs 2/6)` |
| `pr 4 production wiring` | `fix(web): send the operator's chosen base branch on spawn (#attach-docs 4/6)` |
| `…: docs honesty (3/6)` | `feat(tools): reject a docs submit that skips a node (#attach-docs 3/6)` |

**Never** put a TDD phase or a process artifact in a title: `red`, `green`, `stubs`, `failing tests`,
`WIP`, `phase 1`, `M1c`. Those describe where the work was when the branch was cut, not what the
branch delivers — and under the boundary contract, a PR whose honest title is "stubs" should not be
merging at all. **Never** let a title be a branch slug (`pr 4 production wiring`); that happens when
a tool derives one and nobody replaces it.

The node's `PRD.md` — or the changeset's Summary — is usually the best source: it already says what
this PR delivers, in delivered terms.

### Length is a readability convention here, not a hook

There is **no `commit-msg` hook** in this repo and no enforced character cap; nothing will reject a
long title. That makes it your judgement, so use the same one the existing history uses: `/pr` asks
for a title under ~70 characters, and merged subjects in `git log` run to roughly a hundred at the
outside. Budget for GitHub appending ` (#<pr>)` — about 7–8 more characters — and remember that
GitHub, `git log --oneline`, and every notification e-mail truncate. Put the load-bearing words
first; if the whole thing will not fit comfortably, the body is where the detail belongs.

### Who sets and who fixes a title

| Moment | Command / tool | Obligation |
|---|---|---|
| A PR is planned and opened | `/plan-streak` (pass 2) | Write the full format immediately. The subject states the *planned* delivery — write it as shipped. |
| The PR is opened | `/pr`, `gh pr create` | Carry the node's title through verbatim. |
| A PR is added, split, or reordered | `/add-to-pr-stack`, `/split-pr-to-stack` | **Renumber every PR in the stack** (see below), and re-register it. |
| Before ready for review | `/pr-wrap` | **Re-read the title and correct it** to what the branch actually delivered. Scope drifts during green; the title written at planning is a guess, and this is the last moment it can be fixed. |

`/pr-wrap`'s check is the load-bearing one. Everything else is a default that a green phase may have
invalidated.

Set a title with plain `gh pr edit` — no `gh api -X PATCH` workaround is needed on
`uppin/tddy-coder`:

```bash
gh pr edit <N> --title "feat(daemon): attach a node's documents at spawn (#attach-docs 2/5)"
```

Do it bottom-up in one pass, so the stack never sits half-renumbered — a partially renumbered stack
is harder to read than an un-numbered one.

### Renumbering when the stack changes shape

`K/N` is only true for one stack shape. Adding a node changes `N` for **every** PR; splitting one
changes `K` for everything after it. A stale `2/6` on a seven-node stack is worse than no number,
because it is read as fact.

So the commands that change the shape own the renumber, and must do it in the same run — bottom-up,
subject unchanged, only the trailing group moving:

```bash
# retarget one PR's title; repeat bottom-up for the whole stack
gh pr edit <pr> --title "feat(<scope>): <unchanged subject> (#<slug> <K>/<N>)"
gh pr view <pr> --json number,title --jq '"#\(.number) → \(.title)"'
```

**Do not renumber a merged PR.** Its title is already on `master` and the PR page no longer matters;
editing it creates the false impression that history was corrected. Leave it, and let `N` refer to
the stack as planned.

## Base tracking — source of truth

The authoritative base of a branch that has a PR is its **GitHub PR base** (`baseRefName`):

```bash
gh pr view <branch> --json baseRefName,number,url --jq '.baseRefName'
```

Commands MUST resolve a branch's base in this order:

1. **An explicit argument passed by the user** (e.g. `/merge some-branch`, `/repoint --onto master`).
2. **The registered stack on GitHub**, which knows the intended order — as opposed to what a base
   ref currently says. A PR whose base is not its predecessor's branch needs a repoint.
3. **The PR's own document**: `<slug>.md` → `## Dependencies` names what it consumes. Use it to
   sanity-check, not to override live state.
4. **The open PR's base** — `gh pr view <branch> --json baseRefName`.
5. **Detection from the open PRs** — `gh pr list` + `git merge-base --is-ancestor`.
6. If none resolve, **stop and report** (to your orchestrator when you have one) — never silently
   fall back to `master`.

> `/merge` brings a branch up to date with its **resolved base**, not with `master`. Only `/repoint`
> *changes* a base — and after a predecessor merges, that change is mandatory, because
> nothing performs it for you.

## Document linking rule (by branch or PR number, never by path)

Each PR carries its **own** PRD + changeset in `docs/dev/1-WIP/`. Because a stacked branch inherits
its parents' commits, a child's tree contains its parents' working documents — but the reverse is not
true. A PR's documents are **wrapped first, then the PR is marked ready for review** — never the mark
alone — and each node is wrapped and readied on
its own gate, in whatever order the nodes finish: a parent's state is not a precondition.

So that no link dangles whichever node wraps first, **a working document never links another node's
working document by path**, in either direction:

- ✅ Name another node by its **branch** (`feature/<slug>/<node>`) and, once it exists, its **PR number
  and URL** — a `## Successor PRs` section lists the next nodes that way, and `## Dependencies` names
  its parents that way.
- ❌ Never write `docs/dev/1-WIP/…` or `docs/ft/*/1-WIP/…` of another node into a document. That path
  disappears the moment that node wraps.
- ✅ A wrapped node's result is reachable through the permanent doc its wrap created; name that.

**What stays bottom-up is landing**, not wrapping: merge order is set by the base refs (golden rules
below), so a node that is wrapped and ready still merges only after everything beneath it. Wrapping
earlier than a parent costs nothing: the parent's changeset sits inherited in this tree until the
parent wraps, and `/pr-stack-rebase` brings that deletion in when the base moves.

## Golden rules for landing (read before merging anything)

The dependency is encoded in **branches**, so branch lifetime and merge order matter — get them wrong
and GitHub silently **closes** PRs.

1. **Merge bottom-up.** Land the bottom PR first and never one before its predecessor. For a
   registered stack GitHub enforces this when you merge with `gh stack merge` (a group must be
   contiguous from the bottom); a chain of plain base branches has nothing enforcing it. A PR is ready to merge only when it is
   open, everything below it has merged, and it has no conflicts — check that, rather than trusting
   the order the PRs happen to be listed in.
2. **A branch must stay intact until no open PR bases on it.** A parent's branch is its children's
   base — deleting it while a child's PR is open **closes that PR**, and a PR whose base branch no
   longer exists **cannot be reopened or re-based via the API**. This is the #1 way stacks break, and
   it is the whole reason `/repoint` exists: **repoint every dependent first, then delete the branch.**
   Never pass `--delete-branch` to `gh pr merge` while any open PR still bases on that branch, and be
   careful with a repo-level `delete_branch_on_merge` — nothing in this repo restacks a dependent for
   you.
3. **A registered stack lands with `gh stack merge`; `#automerge` and `gh pr merge` cannot land a
   stack member.** GitHub refuses both for any PR that is part of a stack — bottom, middle or top —
   with *"This pull request is part of a stack and must be merged using the asynchronous merge REST
   API"* (measured; see [ci.md § Registered stacks](../../../docs/dev/guides/ci.md#registered-stacks-automerge-does-not-apply)).
   `gh stack merge [<PR#>] --yes --squash` merges everything from the bottom up to `<PR#>`
   atomically. `#automerge` / `gh pr merge --squash` are for a **standalone PR based on `master`**
   (and for the unregistered-chain fallback below). Registering a stack does **not** make GitHub
   merge it for you — someone still runs `gh stack merge`.
4. **After a merge, repoint every dependent — nothing does it for you** (*unregistered chains only: on a registered stack `gh stack merge` retargets the next PR to the base and rewrites its head itself, so there is nothing to repoint*). The merged branch is now
   dead weight (and about to be deleted), so the next PR's base must move to `master` and its history
   must move with it. `/repoint` does `git rebase --onto <new base> <old base> <branch>`,
   `git push --force-with-lease`, and a `PATCH` on the PR base. Record the pre-rebase tip first, so
   `<old base>` is right even if the branch has moved. Every step is idempotent, so re-running a
   half-finished repoint is safe.
5. **A repoint that conflicts stops; it does not guess.** Resolve the unmerged paths **in the
   worktree that owns that branch**, then confirm a clean tree before pushing.
   `--force-with-lease=<branch>:<expected>` means a concurrent push **aborts** the repoint rather
   than clobbering somebody's work — when that happens, rebase in the worktree that pushed instead
   of retrying the force-push.
6. **Check the diff after every merge.** An inflated `changedFiles` on a dependent is the tell that
   its repoint did not really happen and it is carrying an already-merged parent's files:
   `gh pr view <N> --json changedFiles,baseRefName,mergeable`.
7. **Each PR owns only its own diff.** Don't cherry-pick a parent's commits forward, and never
   implement a symbol another node owns.
8. **Never re-plan a stack whose PRs own real work.** Reshape it one PR at a time — rebase, push,
   retarget, re-register. Discarding the stack and rebuilding it orphans branches other worktrees
   are mid-`/green` on, and closing a PR to reopen it loses its review history. **Never close a PR
   to reshape a stack.**

## Landing sequence

**`/merge-pr-stack` automates this.** Reach for it rather than driving the steps by hand; it drives
the read → merge → repoint loop below one PR at a time.

**Sweep the open review comments across the whole stack first**, before any PR merges. Reviewers
comment on whichever PR's diff showed them the code, so a thread raised on PR X often has to be fixed
in a **different** PR — the one that owns that surface, by the same ownership rule that governed
planning. The direction is asymmetric and only one case is recoverable later:

| Comment left on | Fix belongs to | Consequence |
|---|---|---|
| PR X | a **descendant** of X | fine — X merges, the fix rides in the later PR |
| PR X | a **parent** of X | **blocking** — that PR merges first, so the fix must land in it *before* it does |

A merged PR's threads are archived in practice, so a defect raised there and not triaged is lost.
Read threads with `gh pr view <N> --comments` and validate each comment against
the code **at HEAD**, never against the diff hunk quoted in it — every `/pr-stack-rebase` moves lines
under comments. Signal each verdict as a reaction on the comment itself (👍 actionable, 👎 plus an
evidence reply for not-a-defect, 🚀 fix pushed — the same protocol `/fix-pr` uses). `/merge-pr-stack`
records the triage and its progress in a living plan at `tmp/merge-pr-stack-<slug>.md`, which is
gitignored (`tmp` is in `.gitignore`) so it can never enter a PR's diff — for the same reason a
committed shared manifest was rejected above.

**Then apply the fixes in their own bottom-up pass, before any merge, gated locally only** —
`scripts/bazel-run.sh build //packages/<pkg>:all`, `scripts/bazel-lint.sh //packages/<pkg>:all`, `./test -p <package>` per node, push, next node,
**without waiting for CI**. Each push starts that PR's CI in the background — provided the PR is ready
for review or carries a `#forcebuild` comment; a plain draft builds nothing — so the merge loop below
consumes runs that are already warm; each node rebases onto its just-pushed parent first, with the
recorded-tip `--onto` mechanics from `/pr-stack-rebase` cascade mode.

Then the merge loop: bottom-up, one PR at a time — never start the next before the current one
reports merged:

1. **Confirm the shape** — `gh pr list --state open --json number,headRefName,baseRefName` — that
   this PR is the lowest unmerged one and that its base is what it should be. Re-sweep this PR's threads (reviewers comment while CI runs) and apply
   any comment fixes the plan still assigns to this PR, including ones raised on another PR's thread.
2. **Wait for CI, and read it properly.**

   ```bash
   scripts/ci-status.sh --watch <PR#>       # block until the run finishes, then report
   scripts/ci-status.sh --failures <PR#>    # failing test names, files, assertions, log tails
   ```

   The required checks are `Rust lint`, `Rust build`, `Rust tests`, and the web checks
   `Web build`, `Web lint` and `Web tests shard 1/3`…`3/3` (`docs/dev/guides/ci.md` § Web checks). **Do not treat
   *skipped* as green** — that is what a never-built draft reports. A web test shard that ran nothing on a *ready* PR had no affected package in its share and is green. **Do not treat
   "zero pending checks" as green** — a check is registered on the rollup a moment *after* a push, so
   "no checks pending" is true before CI has even started. That false positive is worst right after a
   force-push, which is exactly when a stack is being repaired. `--watch` exists so you do not have
   to invent your own polling.

   Remember what the gate deliberately does **not** cover: VM-backed tests, cgroups sandbox tests,
   Cypress e2e, `tddy-desktop`. Green CI is not a substitute for `./vm-tests` when you touched that
   area — see [`docs/dev/guides/ci.md`](../../../docs/dev/guides/ci.md).
3. **Merge.** **If the stack is registered (`gh stack view` shows it), this is the command, run by
   the orchestrator or operator — never a worker:**

   ```bash
   gh stack merge <N> --yes --squash   # N and everything below it, atomically; omit <N> for the whole stack
   ```

   It takes the PRs contiguously from the bottom (a mid-stack PR cannot be merged alone), refuses
   drafts (PRs that `gh stack link` creates are drafts — ready them first), has no bypass for
   requirements (the required checks must already be green on every PR in the group), makes one
   squash commit per PR, and leaves the remaining PRs retargeted to the base with their heads
   rewritten by GitHub. Because of that, **skip step 4 (repoint) for a registered stack** — and
   re-verify the remaining PRs' `baseRefName` and `changedFiles` instead. Do not use `#automerge`
   below on a registered stack: it fails.

   The rest of this step is for a **standalone PR based on `master`**, and the unregistered-chain
   fallback. The repo's merge gate there is a **comment**, handled by `.github/workflows/automerge.yml`:

   | Comment | Effect | Reaction |
   |---|---|---|
   | `#automerge` | merge — squashed — as soon as the four required checks pass | 🚀 |
   | `#automerge-cancel` | disarm it again | 👀 |
   | `#forcemerge` | merge **now**, past red or still-running checks | 🎉 |

   ```bash
   gh pr comment <N> --body '#automerge'
   ```

   Only commenters with `write`, `maintain` or `admin` are obeyed; an unauthorised comment gets **no
   reaction at all**, so "nothing happened" can mean "not permitted", not "not seen". A malformed or
   failed request gets 😕.

   > **The trap that is specific to stacks.** On a **registered** stack member `#automerge` does not
   > merge anything: GitHub rejects the merge ("part of a stack … asynchronous merge REST API") and the
   > workflow reacts 😕. Measured on a scratch stack: the same on the middle PR, on the bottom PR, and
   > for a hand-run `gh pr merge --squash` / `--auto`. On an **unregistered** chain of base branches
   > `#automerge` merges a PR into its own base — its parent's branch, not `master` — which folds the
   > node's work into its parent's PR. Either way: arm `#automerge` on a node **only** when it is not a
   > registered stack member **and** its base is `master`.

   `#forcemerge` is held to the same `write` bar as `#automerge` and leaves a durable trace: after
   the merge succeeds, the workflow comments naming who asked, linking their comment, and quoting the
   check state read just before it; before merging it completes each required check that has not passed with a
   run titled *Forced by @actor* (no bypass actor needed — see `docs/dev/guides/ci.md` § Automerge);
   a failed force merge posts a ❌ comment with the error instead. **No agent posts it** — never
   `#forcemerge` is a hard safety rule
   ([AGENTS.md § Decisions](../../../AGENTS.md#decisions--no-operator-approval-gates)); it is the
   operator's own tool.
4. **Repoint every dependent** (unregistered chain only — skip for a registered stack, see step 3) — `/repoint` per dependent PR. Then verify: each
   dependent should now report the new base, be mergeable, and show **only its own file count**
   (`gh pr view <N> --json changedFiles,baseRefName,mergeable`). If it does not, repair it (below).
5. **Only now delete the merged branch**, and only if nothing else bases on it.
6. Repeat from 1 with the next PR up.

A red check is work, not a stop: pull the failure (`scripts/ci-status.sh --failures <PR#>`), fix it
**in the PR that broke it**, push, wait again. Never `#forcemerge`, and never patch it in a
descendant.

**`/merge-pr-stack` does not pause for the user while CI runs.** A `gh stack merge` that GitHub is still
evaluating, an armed `#automerge` (standalone PR) that has not fired yet, a repoint in progress, a check still queued — those are the command's job; stay in the
loop until the requested PRs report merged. Yield only for a hard stop: an unresolvable conflict,
unpushed work on a stack branch, a check still red after a third push, or anything that would delete
a branch or a file somebody else owns. Everything else is decided and recorded
([`/merge-pr-stack`](../../commands/merge-pr-stack.md)).

#### Repairing a failed repoint

```bash
# The dependent may NOT descend from the parent's final tip — its implementer
# may have rebased or amended after it was cut. Find the real fork point: the
# parent commit of the dependent's first OWN commit. Do not assume.
git log --oneline origin/master..origin/<dependent>       # where its own work starts
git log --format='%h parent=%p' -1 <first-own-commit>

git checkout -B <dependent> origin/<dependent>
git rebase --onto origin/master <that-parent> <dependent>
# resolve, then
git push --force-with-lease origin <dependent>
gh pr edit <N> --base master
```

`--onto` is **required**. A plain `git rebase master` replays the parent's commits too, because a
squash merge lands their content under a commit unrelated to theirs — and the result is a dependent
PR whose diff contains its parent's whole delta a second time.

When a conflict is two branches bumping the same literal — a count, an enumeration, a proto field
number — **neither side is right**. Compute the value from the source of truth (and for a proto field,
pick the next genuinely free number), then ask whether an assertion that merely restates its own
computed input is worth keeping at all.

Documents are **not** wrapped here — each PR's changeset and PRD were wrapped just before that PR
was marked ready for review. By the time a PR merges its documents have left `1-WIP`.

Between steps, re-read the live PR state. If it disagrees with a PR's document, **live status is
right** and the document needs updating.

### Two consistent repoint strategies

`/merge` keeps a branch current with its **still-open** base mid-flight; `/repoint` **changes** the
base to `master` (and rebases the history to match) after the predecessor lands. Pick one strategy
and hold to it:

- **Strategy A — repoint the whole chain to `master` up front.** Before merging anything, `/repoint`
  every PR except the bottom one onto `master`. Now each PR is independent, branch deletes cannot
  cascade, and you merge bottom-up resolving conflicts per PR. Prefer this when the chain is short
  and the PRs are nearly independent anyway. It also dissolves the registered stack, so do it only
  when you are committed to landing.
- **Strategy B — just-in-time.** Merge the bottom PR **without deleting its branch**, `/repoint` its
  dependents onto `master`, verify each dependent is still open and mergeable, and only then delete
  the merged branch and move on. More steps, easier to get wrong, but it keeps each PR's diff honest
  for reviewers right up until it lands.

Per PR, bottom-up, **for an unregistered chain** (a registered stack lands with `gh stack merge <N>`,
which retargets the next PR itself — nothing below applies): `/repoint` onto `master` (if not already) →
`/merge` (bring `origin/master` in) → resolve → push → `gh pr comment <N> --body '#automerge'` (or
`gh pr merge <N> --squash`) → wait for merged → **then** delete the branch, once no open PR still bases
on it.

Wrapping is not part of this sequence: each PR's documents were wrapped when it was set ready for
review.

## Worktrees pin branches — plan around it

**Git refuses to update a branch that is checked out in another worktree.** This is a git invariant,
not a tooling quirk, and it constrains every stack-wide operation:

```
fatal: cannot force update the branch 'feature/auth/token-store'
       checked out at '/path/to/worktree'
```

Consequences:

- A stack-wide rebase **cannot rewrite a branch pinned by a worktree**, and cannot fast-forward the
  trunk if the trunk is checked out somewhere (typically the primary clone). Free the branch first,
  or delegate the rewrite into the worktree that owns it (`git -C`), which is what
  `/pr-stack-rebase` cascade mode does.
- A repoint should rebase in a worktree that **owns** the dependent branch, or a scratch one, so it
  does not fight a live checkout — and its `--force-with-lease` will still abort if that worktree
  pushed in the meantime. That abort is the feature.
- `pull_base_into_node_branch` (the row's "pull the base in" control) operates in the node's **own**
  worktree and **refuses** when there is no worktree for the branch. It deliberately does not fall
  back to checking the branch out in the main repo.

So: **use one working tree for stack-wide operations**, with the stack's branches free. Per-branch
worktrees are fine for *editing* a branch — `/green` never needs a stack-wide tool to move a branch —
but free or delegate them before anything that rewrites several branches at once.

**Plan in the current worktree**, not one worktree per PR. Record the starting **named** branch
(refuse a detached HEAD), do the work, and **restore the original branch** when done — if that branch
was `master`, this worktree ends on `master` (`git checkout master`, not a detached `origin/master`).
Do not keep a checkout of a node between visits: it pins the branch and blocks whoever should be
greening it.

A worktree in this repo is expensive — a populated `target/` plus `node_modules` runs to several
gigabytes, and half a dozen of them will exhaust a disk. Create per-node worktrees only when a child
session actually runs, and only for the nodes being worked. A node's worktree can always be
recreated later from its branch.

Under `/yolo-streak`, `/fix-pr` runs in **one reusable worktree** that `git switch`es from node to
node in streak order and `rm -rf target`s between nodes. A branch checked out in another worktree cannot be switched to, so
a node's per-node worktree is freed (clean and fully pushed) before the fixer needs it.

### Delete a temporary worktree as soon as its branch is pushed

**Default: once a branch is pushed and the work in that worktree is finished, remove it immediately**
— unless the user has asked to keep it. "Finished" means the in-stack loop has run its course:
`/green` pushed, `/validate-changes` found no gaps, and `/pr-wrap` is done. A push at the end of
`/green` is not by itself the signal to delete — the same worktree still runs `/validate-changes` and
`/pr-wrap`.

Nothing is at risk once the branch is on the remote: the worktree holds no unique state, and
everything untracked in it (`target/`, `node_modules`, `dist`, `.nix-profile`) is regenerable.

**Verify before removing** — cheap, and the only thing standing between "reclaim disk" and "lose
work":

```bash
W=<worktree-path>; B=<branch>
git -C "$W" status --porcelain | grep -v '^?? '        # must be empty: no tracked-file changes
git -C "$W" rev-list --count "origin/$B..HEAD"          # must be 0: nothing unpushed
git rev-parse "$B" && git rev-parse "origin/$B"         # must match
```

If anything is unpushed or uncommitted, **push first**. Never discard tracked work to reclaim space.

Then:

```bash
git worktree remove --force <worktree-path>   # --force: untracked build artifacts are expected
git worktree prune
scripts/bazel-cache-gc.sh release <worktree-path>   # its Bazel output base, 10–65 GB outside the worktree
```

Removal can take minutes while `target/` is deleted — reasonable to run in the background.

**Never delete the branch.** `git worktree remove` does not, and must not: a node's branch is its
children's base, and deleting it closes their PRs (golden rule 2). It is also the **durable link key**
for the whole stack — a node is bound to its branch, and a deleted session leaves the node orphaned
but recoverable precisely because the branch survived.

**Keep the worktree when:**

- The in-stack loop is still running in it — `/green` has pushed but `/validate-changes` or
  `/pr-wrap` has not finished. Remove it after `/pr-wrap`.
- The user asked to keep it, or is still working in it.
- It was handed to a human to continue in — e.g. opened in an editor. Removing that destroys their
  session; leave it.
- The branch has unpushed commits or uncommitted tracked changes. Push, then remove.

Per CLAUDE.md, **ask before deleting** anything you are not certain about.

To come back later: `git fetch origin <branch>` then `git worktree add <path> <branch>`, and
reinstall dependencies. Recreating is cheap; losing unpushed work is not.

## Keeping a branch current — per-worktree rebase vs a cascade

There are two ways to bring stack branches back onto their bases, and picking the wrong one is how
concurrent `/green` work gets clobbered.

| | `/pr-stack-rebase` (single) | `/pr-stack-rebase` (cascade) |
|---|---|---|
| Scope | **the current worktree's branch only** | **the nodes you named**, bottom-up |
| Where the rewrite runs | here | **in a worktree that owns each branch** — delegated via `git -C`, or borrowed here when nothing pins it |
| Pushes | that one branch, `--force-with-lease` | each branch individually, stopping at the first failure |
| Needs branches free | no — only the current one | no — pinned branches are delegated to, not fought |
| Use from | a per-PR `/green` worktree | any clean worktree |

**During concurrent implementation, each worktree rebases itself with single-mode
`/pr-stack-rebase`.** That is the shape that works when every stack branch is checked out somewhere,
and it is the mode every hard-gate caller (`/green`, `/validate-changes`, `/pr-wrap`) uses.

**Cascade mode covers the case single mode cannot**: several nodes went stale at once — typically
because a parent was greened and force-pushed — and nobody is sitting in each of those worktrees. It
rebases **only the named nodes**, runs each **inside a worktree that owns that branch**, refuses
outright when such a worktree has uncommitted or unpushed work, and pushes **one branch at a time**,
stopping at the first conflict.

**A ready lineage stays clean.** Each rewritten layer re-runs its CI and makes every layer above it
stale, so a cascade that starts at the bottom rebuilds the whole stack. Keep the rewrite as short as the
change needs:

- **Start the cascade at the lowest layer that is actually stale.** A layer is stale when it doesn't
  contain its parent's current head:
  `git merge-base --is-ancestor origin/<parent> origin/<layer> || echo STALE`.
  Layers below that are left alone.
- **A ready, green layer is not rewritten to absorb a fix found higher up.** The fix goes into the open
  layer that exposed it, or into a later node. Pushing it down is the orchestrator's decision (the
  agent's when there is none), recorded with the layers it would rebuild named.
- **Rebase onto a moved trunk only when a layer conflicts with it or can't build on it, or when the
  orchestrator decides to.** A moved trunk alone is no reason to rebuild every ready PR.
- **After any force-push, check the PR's own checks, not the run list.** A force-push can cancel the
  `pull_request`-event run through the concurrency group. A passing `workflow_dispatch` run on the
  same SHA doesn't count: the merge gate reads the PR-event checks, and a cancelled one leaves the PR
  BLOCKED and every layer above it "Blocked downstack". Re-run the cancelled run
  (`gh run rerun <id>`), then read
  `gh pr view <N> --json mergeStateStatus,statusCheckRollup` or `scripts/ci-status.sh <N>`.

Its load-bearing mechanic is `--onto` with each node's **recorded pre-rebase tip**: once node K has
been rewritten, node K+1's merge-base no longer exists on K, and a plain `git rebase origin/<base>`
there would replay **K's old commits** as K+1's own — silently duplicating a parent's work into its
child's diff. That is exactly what running single mode N times by hand gets wrong.

`/green`, `/validate-changes` and `/pr-wrap` **always** invoke `/pr-stack-rebase` on a stack branch
before they run implementation or a code diff — not only when something looks stale. Already-current
is verify-and-return (leak check, no rewrite). A leaked `origin/<base>..HEAD` is a stop: do not
analyze those files as this PR's work and do not delete them.

Rules for the per-worktree path:

- **Bottom-up.** A node is only worth rebasing once its parents' worktrees have rebased and pushed.
  Otherwise you rebase onto a tip that is about to move and pay for it twice.
- **Rebasing your branch leaves your children behind.** Expected, not a defect: each child clears it
  by running `/pr-stack-rebase` in its own worktree. Say so in your output so the next worktree knows
  it is their turn.
- **Never `git rebase --update-refs`** from a per-node worktree — it rewrites sibling stack branches
  all at once, which is the atomic, all-branches behaviour this path deliberately does not have.
- **A branch is only ever rewritten from a worktree that owns it.** Cascade mode delegates to the
  worktree that pins a branch and borrows the current one only when nothing pins it — restoring the
  original branch afterwards, including after a failure.
- **Cascade stops at the first conflict or failure**, and never continues onto a half-resolved or
  stale parent. Report which nodes completed, which stopped, and which were not attempted.
- **Never implement a parent-owned surface while resolving conflicts.** If the base's version of a
  file conflicts with your code, the base wins for anything the base owns.

### The gentler alternative: pull the base in

Rebasing is not the only way to catch up, and on a **reviewed** PR it is the expensive way (it
rewrites SHAs, force-pushes, and can dismiss approvals). A node that is cleanly behind its base can
instead **pull the base in** — `PullBaseIntoBranch` / the row's control, `merge` by default and
`rebase` on request. Its ordering is the safety design, and it is worth knowing before you reach for
a manual rebase:

1. Node absent, node owns no branch, or no base named → refused.
2. No worktree for the branch → refused, naming the branch.
3. **Worktree cleanliness is checked before the fetch and before anything touches git state.** Dirty
   refuses, unless the caller opted into committing first — in which case tracked changes are
   committed and pushed before anything else.
4. Fetch — **scoped to the base ref**, not a bare `git fetch origin`, so a rebase's
   `--force-with-lease` still sees the remote as it was.
5. Apply; a conflict is **aborted** and reported with its paths. Already-up-to-date changes nothing.
6. Push — plain for a merge, `--force-with-lease` for a rebase. A failed push is a **successful call
   reporting `pushed = false`** with the reason, not an error.

The gate is a clean tree, **not** session activity: an active session with a clean tree is the normal
case. Untracked files are deliberately ignored — git refuses loudly rather than clobbering one, and
blocking on them would make the control permanently dead in any real agent worktree.

## Not on its base's latest tip — the commit-after-branching trap

A branch is stale when **it does not contain the tip of its base**. The usual cause: a commit was
added to a parent after its child was already cut from it.

It is easy to miss because GitHub's PR diff still looks correct — the diff is computed from the
merge-base, so each PR keeps showing only its own delta. Nothing is visibly broken; the branch is
just built on a stale parent, and it will surface later as a conflict during landing.

Detect it, parent by parent:

```bash
git fetch origin <base> <branch>
git merge-base --is-ancestor "origin/<base>" "origin/<branch>" \
  && echo "OK: <branch> contains <base>" \
  || echo "STALE: <branch> is not on <base>'s latest tip"

# how far behind, and how far ahead, in one process:
git rev-list --left-right --count "origin/<base>...origin/<branch>"   # behind<TAB>ahead
```

To ask whether a rebase would conflict **without touching anything**, use
`git merge-tree --write-tree`: it writes a tree into `.git/objects` but touches no index, working
tree, `HEAD` or ref, so it is safe to run against a live checkout in another worktree.

One caveat: **none of this fetches.** The counts are only as fresh as your last `git fetch`, so fetch
the base ref first or you will be reasoning about yesterday's tip.

Fix it with `/pr-stack-rebase` in the worktree that owns the branch, bottom-up, or with the pull-in
path above when the branch is cleanly behind. Rebasing rewrites SHAs and force-pushes — harmless on a
draft with no reviews, but on a reviewed PR it can dismiss approvals (see below), so **record it in
the PR's `## Decisions` and re-request review after the push**.

## Recurring shared-file conflicts

When every PR in a stack edits the **same file**, merging each onto the growing `master` conflicts on
that file every time. Resolve by **union** — keep every PR's contribution — not `ours` / `theirs`.
In this repo the usual suspects are:

| File | Why it conflicts | How to resolve |
|---|---|---|
| `Cargo.lock` | any dependency change touches it | resolve by hand, the crate versions from [bazel.md § Adding or upgrading a crate](../../../docs/dev/guides/bazel.md#adding-or-upgrading-a-crate) — never take one side whole |
| `bun.lock` (repo root) | same, for the JS workspace | regenerate with `./dev bun install` from the root |
| `packages/tddy-service/proto/*.proto` | two nodes each claiming "the next" field number | **not a union merge**: renumber so every field number is unique and never reuse a retired one |
| a registry / match arm listing every variant | each node adds its own arm | union, then check the exhaustive matches still compile |

**Changelogs and changeset histories are deliberately not in this table.** They used to be the worst
offenders — every node of a stack prepending to the same `changesets.md` inside one merge window,
with git's `union` driver papering over it until it stranded a block mid-file. They are now
directories of one file per entry (`docs/dev/changesets/`, `packages/*/docs/changesets/`,
`docs/ft/*/changelog/`), so each node adds its own file and there is nothing to conflict on. Give
each node a **distinct slug** — several nodes of one stack land on the same date — and never edit a
sibling's entry. See [changelog-merge-hygiene.md](../../../docs/dev/guides/changelog-merge-hygiene.md).

Planning documents are **not** in this category either: each PR carries its own PRD and changeset in
`docs/dev/1-WIP/` under its own slug, and there is no shared stack manifest. The stack itself
contributes no shared file to conflict on.

## Approval dismissal after resolution commits

If branch protection dismisses stale approvals, a conflict-resolution commit — or any rebase
force-push — drops a prior approval. Re-trigger the gate **after** that commit, not before:

```bash
gh pr comment <N> --body '#automerge'
gh pr view <N> --json reviewDecision,mergeStateStatus,statusCheckRollup
scripts/ci-status.sh --watch <N>
```

Two things to know about arming it again:

- `#automerge` asks the **checks API** (`gh pr checks --required`), not `mergeStateStatus`, because
  that field answers "is this blocked *for you*", not what the ruleset requires. So re-arming
  it after a force-push is safe: it will queue rather than merge while checks are re-running.
- It is still a merge **into this PR's base**, and it only exists for a PR that is **not** a registered
  stack member — on one it fails (golden rule 3). On a registered stack, after a conflict-resolution
  push, re-prove the checks (`scripts/ci-status.sh --watch <N>`) and run `gh stack merge` instead.
  On an unregistered non-bottom PR the base is a parent's branch; re-read golden rule 2 first.

## Recovery — a PR closed because its base branch was deleted

The **head branch is usually still intact** (only the base was deleted). You cannot reopen or re-base
the closed PR — recreate it against `master` from the surviving head branch:

```bash
git push -q origin <head-branch>
gh pr create --base master --head <head-branch> --title "<same title>" \
  --body "Recreated after #<N> auto-closed when its stacked base branch was deleted."
```

Add `--draft` when the closed PR was a draft: its docs are not wrapped yet, and a PR is opened ready
only after its docs are wrapped.

Then **re-register the stack** with the recreated PR in place of the closed one:

```bash
gh stack link --base master <pr> <pr> ... <recreated-pr> ...
```

**This entire section is the thing `/repoint` exists to prevent.** Repoint every dependent *before*
deleting a merged predecessor's branch and none of the above ever happens.

## Recovery — the stack is real but not local

Worktrees deleted, or a different machine. Nothing is lost: a stack's durable state is its
**branches and its PRs**, both of which live on the remote.

Recover the shape from the open PRs, then recreate only the worktrees you actually need:

```bash
git fetch origin
gh pr list --state open --json number,headRefName,baseRefName   # read the chain off the bases
git worktree add <path> <branch>                                # per PR you intend to work
```

If the GitHub-side stack registration was lost along the way, `gh stack link --base master <prs…>`
restores it — it reuses the existing PRs and creates nothing.
