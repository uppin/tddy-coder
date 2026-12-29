# flat-t4 HA1: session-files through the session-files api (#flat-t4 22)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-agent-launch` stops naming `tddy-session-files` implementation items (attachment progress/materialization, attachment prompt constants, `list_session_attachments_on`). The values join `tddy-session-files/api` (created by #1570); listing becomes the `SessionContextDocs`-style port or a sibling `SessionAttachments` port in that api, implemented by session-files and injected by the daemon wiring.
- This also removes the interim wiring #1570 recorded (agent-launch building `SessionContextDocsOn` directly).

## Rows cut

P28 `tddy-agent-launch` -> `tddy-session-files`.

## Boundaries

- Classes: `tddy-agent-launch` and `tddy-session-files` are deep modules; `tddy-daemon` is wiring. New edge: `tddy-agent-launch` -> `//packages/tddy-session-files/api` only.
- This change **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.
- Out of scope: P26/P303/P331 (other session-activity/files callers).

- Size: `tddy-agent-launch` 35,950 production lines (over the limit before this change; this change only removes uses). Treatment: none.

## Prerequisites

- [2026-12-25 — flat-dependencies split order](../todo/2026-12-25-flat-dependencies-split-order.md) — considered: targets over 10,000 lines state treatment `none` in `## Boundaries`; their splits are separate planned work, not absorbed here. No entry is claimed or deleted by this node.


## Placement

**Streak:** `#flat-t4` — node 22 of the tranche planned 2026-12-29 (nodes 15-25)
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/agent-launch-session-files`
**Snapshot mode:** full — the implementer worktree builds Rust normally
**Why standalone:** depends on no node of this tranche, and no node of this tranche depends on it (placement rule 2). Sequencing facts on already-open PRs outside the tranche are in `## Dependencies`; they order `/green`, they do not stack this branch.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1570 SE1 (open) | `tddy-session-files/api` (`SessionContextDocs`, context-docs values), `SessionContextDocsOn` | extends that api with the attachment values/port | cut P254 (SE1's row) |
Sequencing fact (behaviour need): implementation starts only after #1570 lands. Standalone on `master`, not stacked on #1570's branch.

## Draft PR contract

Pass 1 (this document, commit 1) publishes the plan. Pass 2 (commit 2, stacked on this branch) deletes the allowlist row files named in `## Rows cut`, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. The contract an executor compiles against is the guard failure plus the signatures named in `## Plan` — no stub code is published, and this PR must never merge before `/green` implements it. Labelled `ready-for-impl` when both commits are pushed.

## Green wave

**Wave:** 1 of 1 in this tranche
**Greenable independently:** yes — every test mounts this node's own crates or injects a double for the new port; no test needs another tranche node's behaviour
**Concurrent with:** every other node of nodes 15-25 (each touches a different target api; shared manifest lines are neighbouring-line conflicts resolved by whoever lands second)
**Blocks:** nothing in this tranche

## Plan

1. Inventory `tddy_session_files::` uses in `packages/tddy-agent-launch/src` (`attachment_progress::{AttachmentProgressSink, AttachmentMaterialization}`, `attachment_prompt::TARGET_ATTACHMENTS_DIR`, `session_attachments::list_session_attachments_on`, `session_context_docs::SessionContextDocsOn` interim construction).
2. Add the attachment values + port to `tddy-session-files/api`; implement in session-files.
3. Repoint agent-launch; take the port from wiring instead of constructing `SessionContextDocsOn`.
4. Inject in `tddy-daemon`; delete the interim construction.
5. Delete the row file (pass 2). Guard, scoped builds, `tddy-agent-launch` tests.

## Decisions

- Named HA1 in #1570's plan (its step 8 interim wiring points here); the label is kept for traceability.

- Draft PRs for this tranche are labelled `ready-for-impl` so an executor session can pick a node up with `/green` (which rebases onto its base and checks `## Dependencies` first).
- One borderline call, recorded for the orchestrator to overrule: the tranche stays standalone-per-node (the pattern nodes 1-14 landed with) rather than registering a `gh stack`, because no node consumes another tranche node's surface.

## TODO

- [x] Record initial discovery (companion file)
- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut` (stacked contract commit)
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds + tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap` (wrap docs, correct the title, ready the PR)
