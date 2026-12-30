# oversized-file: main.rs

**Location:** `packages/tddy-sandbox-app/src/main.rs`
**Category:** oversized-file
**Detected:** 2026-10-22 by `/pr-wrap` step 3.5 file-length gate on PR #670 (`#provider-route` 9/9)
**Metrics:** **1,031 production lines** (2026-12-29, #1545; 1,027 before it) (counted to the first test module) · budget 500
**Thresholds breached:** length 1027 > 500
**Restructure:** required — not designed, `/code-restructuring` territory
**Status:** Open — regressed 2026-12-28 (1,021 → 1,027 in #1484, `#flat-ports` 12/16; split deferred, see the PR) — **unclaimed**
    
## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-10-22 | 976 | first record; 973 at PR #670's merge-base (`655970c72`), already over budget. +3 in #670: the `--agent-kind` doc and the `agent_home_banner` arm for the two kinds the app does not start. |
| 2026-11-03 | 957 | **better** by 19 in PR #799 (`#agent-tools` 10/12): `--agent <spec id>` replaces `--agent-kind`, `--claude-binary`, `--cursor-binary`, `--claude-home-dir` and `--cursor-home-dir`. The Linux path refuses an agent other than claude (+9) |
| 2026-12-26 | 1014 | unchanged (1014): touched by `#flat-deps` 1/15 (#1371), not grown |
| 2026-12-26 | 1,015 | **worse** by 1 (1,014 → 1,015): `#flat-deps` 10/15 (#1380), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-28 | 1,015 | **unchanged** (1,015): touched by #1471 (`#flat-ports` 1/16) — the LSP registry wiring line now casts the registry to `Arc<dyn tddy_task::Tasks>` — not grown. Still over budget; stays open |
| 2026-12-28 | 1,021 | **worse** by 6 (1,015 → 1,021) in #1479 (`#flat-ports` 9/16): `main` injects the session-actions task source at startup. Split deferred: #1487 (`#flat-ports` 15/16) also modifies this file |
| 2026-12-30 | 1,037 → 1,044 | **worse** by 7 in #1592 (`#flat-t4` 27): `main` injects the action runtime. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-flat-t4-actions-injection-grew-oversized-files.md) |
**Worse by 1:** 957 → 958 production lines (#825, `#agent-tools` 19/19): the banner names a `home: { kind: path }` home (`HomeSection::Path`). Not split: restructuring deferred to the `#agent-tools` sweep node (n20) by the developer. **Status:** Open — regressed 2026-11-06 by #825.

**Worse by 6 (2026-12-28, #1484, `#flat-ports` 12/16):** 1,021 → **1,027 production lines**: the wiring hands the lsp executor the injected build engine (one `TddyBuildEngine::plain` construction with its task-registry factory). Split deferred, see the PR.

**Worse by 4 (2026-12-29, #1545, `#flat-t4` 6):** 1,027 → **1,031 production lines**: the wiring builds the LSP registry itself and hands it to the executor. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-29-lsp-registry-wiring-grew-oversized-files.md).

## What the tool found

The awk count to the first `#[cfg(test)]`, the one `/pr-wrap` step 3.5 uses. Complexity, nesting and
CRAP were not measured (no `analyze coverage` run: the disk on the measuring host was too tight for an
instrumented build).

## Why it matters here

The file was over budget before #670 and is a little further over now. Every PR that adds a few lines
here looks fine in review, which is how a file gets this size.

## What would close it

Not designed. `main.rs` holds the CLI `Args` and the run loop; the banner and home-directory helpers are the likely first seam.

## Verified by hand

2026-10-22 — Confirmed both counts with the gate's awk, and read #670's diff of the file. Not
decomposed in #670: the orchestrator scoped that PR's decomposition to files it pushed past 500.

**Regressed 2026-11-11 by #890 (`#usage-binding` 1/5):** 966 → **973 production lines** (+7): the two `print_token_summary` call sites build a `tddy_usage::UsageContext`. Decomposition attempted at wrap with `tddy-tools restructure` (`move_item` of `host_home` + `print_token_summary` into a new `token_summary` module): `check --deep` reported no findings, but `apply` declared the module in **`lib.rs`** — the engine resolves `tddy_sandbox_app::` to the library root even for an anchor in the binary's `main.rs` — and the tree no longer compiled (`E0433 unresolved crate tddy_sandbox_app` in the moved file). Rolled back; not moved by hand. Engine defect: `move_item` cannot target a binary crate root in a package that also has a `lib.rs`. **Status:** Open — regressed 2026-11-11 by #890.

**Regressed 2026-12-30 by #1590 (`#flat-t4` 25):** 1,033 -> **1,035 production lines** (+2): `main.rs` builds the LSP executor and registers it in the relay's slot. Split deferred.

**Worse by 2 (2026-12-30, #1595, `#flat-t4` 58):** 1,035 -> **1,037 production lines**: the LSP executor is registered with the tool engine as well as the relay. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-engine-executor-registration-grew-oversized-files.md).
