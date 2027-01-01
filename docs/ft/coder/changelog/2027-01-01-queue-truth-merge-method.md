# 2027-01-01 — Merging through the work queue squashes by default

**Type:** Fix

`work_item_merge`, `work_queue_land` and a firing merge schedule sent `merge_method: merge` to GitHub, so the
queue made merge commits. They now squash unless `merge_method` (`squash`, `merge`, `rebase`) says otherwise; an
armed merge stores the method and fires with it, and the schedules view shows it. See
[pr-stacking.md § Merge method](../pr-stacking.md#merge-method-added-2027-01-01).
