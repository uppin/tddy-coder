# oversized-file: svc_terminal_ports.rs

**Location:** `packages/tddy-session-lifecycle/src/connection_service/svc_terminal_ports.rs`
**Category:** oversized-file
**Detected:** 2026-12-30 — `/pr-wrap` step 3.5 on PR #1622 (`#flat-t4` 45); whole file, no `#[cfg(test)]` block
**Metrics:** **510 production lines** · budget 500
**Thresholds breached:** length 510 > 500
**Restructure:** `extract_module --to_file` — `/code-restructuring` territory
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-30 | 502 → 510 | first detection; already over on `origin/master`. +8 in #1622: the `with_login_shells` builder. Not split: a dependency cut does not restructure the files it wires |

## What would close it

A measured count at or below 500. The host's builders (`with_tab_jail_spawn`, `with_tab_target_shell`,
`with_login_shells`) are one seam beside the port assembly and the roster.
