# Session progress reports on the work item - PRD

**Date**: 2027-01-01
**PRD Type**: Enhancement
**Streak:** `#queue-truth` n11/12

## Affected Features

- **Primary Feature**: [PR stacking / work queue](../pr-stacking.md) — sessions report to their own item


## Summary

A worker session writes its progress to **its own** item instead of sending messages: `work_item_report { status?, note?, badges? }` (and `tddy-tools report`) — offered to a session the item addresses, for that item only. The write becomes `report.*` signals and a change-log note through n1's door, reaches a queue on another host through n4's route, and the call returns only when the queue's host has the write or exits non-zero naming why.

## Background

Reports went as messages through a relay that dropped them for nine hours.

## Proposed Changes

### What's Changing

- Workers report status, notes, badges to their item; the report is delivered or the worker is told.

### What's Staying the Same

- Session messages.

## Impact Analysis

### Technical Impact

- Access rule, tool, CLI.

### User Impact

- Progress is on the item, live.

## Implementation Plan

One pull request, `feature/queue-truth/session-reports` — see the changeset
[`2027-01-01-queue-truth-session-reports.md`](../../../dev/1-WIP/2027-01-01-queue-truth-session-reports.md).

## Acceptance Criteria

- [ ] Own-item reports succeed locally and across hosts; failures are loud; other items refused.

## Decisions

- Own item only.

## References

- [`docs/ft/coder/pr-stacking.md`](../pr-stacking.md)
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../../packages/tddy-session-activity/docs/session-notifications.md)
