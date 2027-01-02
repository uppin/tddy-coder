# 2027-01-02 — A session reports its progress to its own work item

**Type:** Feature

A worker writes a status line, a note for the change log and badges to **its own** item with `work_item_report` or
`tddy-tools report` — for that item only, on this host or across hosts. The call answers when the queue's host has the
report; when it does not, the command fails naming why and the report is kept and delivered later. See
[pr-stacking.md § A session reports to its own item](../pr-stacking.md#a-session-reports-to-its-own-item-added-2027-01-02-queue-truth-1112).
