# oversized-file: coder.rs

**Location:** `packages/tddy-remote-shell/src/coder.rs`
**Category:** oversized-file
**Detected:** 2026-11-30 — `/pr-wrap` step 3.5 file-length gate on `fix/remote-call-visibility-and-cleanup`, production lines counted to the first `#[cfg(test)]`
**Metrics:** **524 production lines** · budget 500 · **1.05× over**
**Thresholds breached:** length 524 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seams are a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-11-30 | 524 | first detection. Was exactly 500 on `master`; `fix/remote-call-visibility-and-cleanup` grew it by 24 with the observed exec (`exec_observed` and the pgid file the wrapper writes) after moving the drop guard out to `coder/remote_group.rs`. The 500-line standing was itself at the budget |
| 2026-12-03 | 524 → 546 | `fix/remote-session-ssh-key-resolution` (`#target-key` 1/3) grew it by 22: the `forwarding_agent` builder and the conditional `--forward-agent` on `command` and `interactive` — the growth the changeset planned and recorded as ⚠ DURING ("one field, one builder and one conditional argument, a few lines"). Not split: the `#target-key` stack's later nodes build on this transport |

## What would close it — candidate seams (not proven)

| Seam | Items | Out |
|---|---|---|
| A | the `output_of` marker accounting and `output_of`'s pty-merge documentation (~70) | the transport's spawn and command builders |

Prove the seam with `restructure check --deep` before applying it.
