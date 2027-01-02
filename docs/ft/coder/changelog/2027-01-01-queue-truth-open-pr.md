# 2027-01-02 — A queue tool opens an item's pull request

**Type:** Feature

`work_item_open_pr` opens an item's pull request (a draft by default) from its branch as the project's account and
assigns it to the item, so the queue knows every PR a streak opens; it is refused, with nothing opened on GitHub,
when the item already has a PR or records no branch. See
[pr-stacking.md § Opening an item's pull request](../pr-stacking.md#opening-an-items-pull-request-added-2027-01-02-queue-truth-312).
