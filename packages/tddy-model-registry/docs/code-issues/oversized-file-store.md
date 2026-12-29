# oversized-file: store.rs

**Location:** `packages/tddy-model-registry/src/store.rs`
**Category:** oversized-file
**Detected:** 2026-09-22 — `/pr-wrap` step 3.5 file-length gate (#493, which edited one doc-comment line only)
**Metrics:** **1,139 production lines** (no `#[cfg(test)]` module; tests live in `tests/`) · budget 500 · **2.3× over** · `impl ModelRegistryStore` alone is **~668 lines** (L98–765)
**Thresholds breached:** length 1139 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**
**Verified:** ⚠ **not hand-verified** — line counts are machine-measured; the seam table is a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-09-22 | 1139 | 1139 → 1139 in #493 — a one-line doc-comment path fix; not grown |
| 2026-12-26 | 1173 | **better** by 5 (1178 → 1173): `#flat-deps` 12/15 (#1382), the `DiskFs` wrappers are deleted and the port is passed in. Still over budget |
| 2026-12-26 | 1178 | **worse** by 5 (1173 → 1178): `#flat-deps` 13/15 (#1383), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-28 | 1178 → 1180 | #1456 (`#flat-api` 1/9): touched by it and grown by 2 — rustfmt reflow of the mechanical `tddy_service::` → `tddy_service_interface::` rename, no content added. Not split: a no-behaviour-change refactor node may not restructure its callers, and dependent #1478 shares files of this streak. Still over budget, stays open |
| 2026-12-28 | 1180 → 1192 | #1486 (`#flat-ports` 14/16): touched by it and grown by 12 — the chat-completions port is threaded through the store's ACP entry points (P211). Not split: a no-behaviour-change refactor node does not restructure its callers. Still over budget, stays open |

## What would close it — candidate seams (not proven)

| Seam | Items | Out |
|---|---|---|
| A | schema and migration: `ensure_schema`, `add_column_if_missing` (L1021–1125) | ~105 |
| B | file permissions: both `precreate_owner_only` and `restrict_to_owner` variants, `io_failure` (L951–1020) | ~70 |
| C | validation: `reject_an_oversized_system_prompt`, `validate_base_url`, `validate_tools`, `kind_slug` (L766–940, minus the query helpers) | ~100 |
| D | `impl ModelRegistryStore` split by entity (providers / models / assistants) | ~668 in total |

Seams A–C together leave the file at around 860 lines, so seam D is needed to get under budget.
Prove the seams with `restructure check --deep` before applying them.
| 2026-09-28 | 1,152 | +13 in PR #555 (`#subagent-control` 3/5): the `usage_notes` column + migration and the `update_assistant` signature widening (with a `too_many_arguments` allow, why-commented) |
| 2026-11-05 | 1,165 | +13 in PR #822 (`#agent-tools` 16/19): `reserved_coding_agent_ids` and `reserving_coding_agent_ids`, replacing the `tddy_coder::run::BUILTIN_BACKEND_AGENT_IDS` read. **Regressed, split deferred** to the `#agent-tools` sweep node (n20) |
