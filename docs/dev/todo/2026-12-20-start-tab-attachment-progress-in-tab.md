# Attachment materializing progress in the start's Progress tab

**Date**: 2026-12-20
**Category:** Feature gap
**Source:** `#start-tab` n8 pane-handoff (#1281)

## What

Once the create pane hands a start off on `started` (`#start-tab` 8/8), the form no longer shows the
per-attachment *materializing* progress the host streams after `started`
(`StartSessionEvent.attachmentProgress`). The operator decided (2026-12-20) that this progress is
rendered in the start's Progress tab, in its log or steps, rather than lost.

## Why it is open

The Progress tab (n5) reads the start task's log (`ReadTaskOutput` / `WatchTask`). The start log's tags
(n1: `start.step`, `start.clone`, `start.call`, `start.worktree`, `start.end`) carry no attachment
progress. The stream's `attachmentProgress` events reach only the browser that handed the start off,
through n7's store.

## Options

1. **Host:** the start task writes a `start.attachment` tagged line per attachment (basename, bytes
   done, bytes total). n5's fold shows it under the steps, and every viewer sees it. This reopens n1's
   tag set (Rust and the wire).
2. **Browser:** n7's store keeps the latest `attachmentProgress` per basename on the `HandedOff`, and the
   tab shows it for the handing browser only.

n8's `/green` picks one and asks before taking option 1, because it changes n1's surface.
