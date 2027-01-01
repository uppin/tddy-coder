# Work queue state — daemon-set item signals and a change log - PRD

**Date**: 2027-01-01
**PRD Type**: Enhancement
**Streak:** `#queue-truth` n1/11

## Affected Features

- **Primary Feature**: [PR stacking / work queue](../pr-stacking.md) — items gain daemon-set signals and the queue a change log; every change is announced
- **Related**: [Session notifications](../../daemon/session-notifications.md) — a new `work_queue` activity for signal changes

## Summary

The work queue gains state the daemon owns and keeps current: **signals** on each item (keyed, toned, attributed to the source that set them, never writable by an agent's badge tools) and a **change log** on the queue. Every write goes through one door in `tddy-work-queue` that diffs the item, writes only when something changed (so the revision — and with it `WatchWorkQueue` and the queue view — moves only on a real change), and publishes one `work_queue` activity per change to the queue's owner. The first source is the session lifecycle of the item's own session: waiting on a question or a permission prompt, idle after its turn, running again, ended — taken from the notification bus the daemon already publishes, for sessions on the queue's own host.

## Background

On 2027-01-01 the orchestrator learned of its workers' state from separate message, watch and PR feeds, and the operator saw none of it in the queue view. The queue is the place both look at; it must hold what is true now.

## Proposed Changes

### What's Changing

- A work item shows what tddy knows about it — starting with its session: waiting on a permission prompt or a question, idle after its turn, running, ended.
- Every change to that state is announced to the queue's owner as a `work_queue` activity, and the queue view updates at once.
- The queue keeps its last 200 changes.

### What's Staying the Same

- Agent badges, labels and explicit statuses are unchanged and stay the agent's.
- Existing watch kinds keep working.

## Impact Analysis

### Technical Impact

- New fields on the queue record (additive)
- A bus subscriber in the daemon
- One write path for daemon-set state

### User Impact

- The operator sees a worker's wait or end on its item without opening the session.
- The orchestrator is woken by a `work_queue` activity when an item's session needs attention.

## Implementation Plan

One pull request, `feature/queue-truth/state-sync` — see the changeset
[`2027-01-01-queue-truth-state-sync.md`](../../../dev/1-WIP/2027-01-01-queue-truth-state-sync.md).

## Acceptance Criteria

- [ ] A session waiting on a permission prompt shows that on its item within one bus delivery, and the owner receives one attention-kind `work_queue` activity.
- [ ] Repeating the same state writes nothing and announces nothing.
- [ ] An ended session shows `ended` with its outcome.
- [ ] Agents cannot set or clear a signal.

## Decisions

- Signals are separate from agent badges (see the changeset's Decisions).

## References

- [`docs/ft/coder/pr-stacking.md`](../pr-stacking.md)
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../../packages/tddy-session-activity/docs/session-notifications.md)
