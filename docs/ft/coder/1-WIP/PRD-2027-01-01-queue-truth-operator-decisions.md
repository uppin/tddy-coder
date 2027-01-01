# Waiting on the operator — decisions in the work queue - PRD

**Date**: 2027-01-01
**PRD Type**: Enhancement
**Streak:** `#queue-truth` n9/12

## Affected Features

- **Primary Feature**: [PR stacking / work queue](../pr-stacking.md) — items can wait on an operator decision answered in the queue view


## Summary

The owner asks with `work_item_ask_operator { item_id, question, options[{id,label,detail}], recommendation, rationale }`; the item shows *waiting on you* with the question in the queue view, which offers the options with the recommended one marked. The answer (`AnswerWorkItemQuestion`) records an `ItemDecision` on the item, clears the question, announces the answer to the owner as an attention `work_queue` activity, and appends it to the item's PR body under `## Decisions` as the project's account.

## Background

Decisions the operator had to take were asked in the orchestrator's terminal, which the operator may not be watching.

## Proposed Changes

### What's Changing

- A waiting item shows the question, options and recommendation; the operator answers in the view.

### What's Staying the Same

- Decisions the agents take themselves (AGENTS.md § Decisions).

## Impact Analysis

### Technical Impact

- Model, tools, RPC, PR body mirror, web dialog.

### User Impact

- The operator answers where they look.

## Implementation Plan

One pull request, `feature/queue-truth/operator-decisions` — see the changeset
[`2027-01-01-queue-truth-operator-decisions.md`](../../../dev/1-WIP/2027-01-01-queue-truth-operator-decisions.md).

## Acceptance Criteria

- [ ] Ask → waiting shown; answer → recorded, announced, mirrored.

## Decisions

- PR body `## Decisions` mirror.

## References

- [`docs/ft/coder/pr-stacking.md`](../pr-stacking.md)
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../../packages/tddy-session-activity/docs/session-notifications.md)
