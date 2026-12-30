# 2026-12-30 — cutting `tddy-spawn` off `tddy-core` grew two files already over budget

**Category:** Deferred — decided at PR #1603 wrap, step 3.5 (`#flat-t4` 50)

Production lines as `tools/flat-dependencies/lines.py` counts them, before → after (budget 500):

| File | Lines |
|---|---|
| `packages/tddy-spawn/src/spawner.rs` | 1020 → 1026 |
| `packages/tddy-agent-launch/src/session_acting_identity.rs` | one `use` line more; about 800 before the test module |

**Why deferred:** the added lines are longer paths to the same items. Splitting either file here
would hide the dependency cut in moved code.

**What closing it would take:** for `spawner.rs`, the seams of
[the `tddy-spawn` modules entry](2026-09-10-tddy-spawn-modules-are-over-budget-and-not-yet-reusable.md).
