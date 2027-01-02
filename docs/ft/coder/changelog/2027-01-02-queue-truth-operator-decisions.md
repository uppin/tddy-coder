# 2027-01-02 — An item can wait on the operator's decision

**Type:** Feature

The queue's owner asks the operator about an item with `work_item_ask_operator` — a question, the options they may
choose, a recommendation and why. The item shows *waiting on you*, the queue view offers the options with the
recommended one marked, and the operator's answer is kept on the item, wakes the owner and is appended to the item's
pull request under `## Decisions`. See
[pr-stacking.md § Waiting on the operator](../pr-stacking.md#waiting-on-the-operator-added-2027-01-02-queue-truth-912).
