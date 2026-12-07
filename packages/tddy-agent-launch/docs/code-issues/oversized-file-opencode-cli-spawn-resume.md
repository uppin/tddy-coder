# oversized-file: opencode_cli_spawn/resume.rs

**Location:** `packages/tddy-agent-launch/src/opencode_cli_spawn/resume.rs`
**Category:** oversized-file
**Detected:** 2026-12-03 — `/pr-wrap` step 3.5 file-length gate on `fix/remote-session-ssh-key-resolution`, production lines counted to the first `#[cfg(test)]`
**Metrics:** **541 production lines** · budget 500 · **1.08× over**
**Thresholds breached:** length 541 > 500
**Restructure:** not designed
**Status:** Open — claimed
**Claimed by:** #1181 — `#live-truth 2/5` (the streamed resume threads a progress sink through `resume.rs`, which grows it, so its `/pr-wrap` splits the file)
**Lands after:** #1180

**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seams are a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-03 | 541 | first detection. Was 534 on `master`; `fix/remote-session-ssh-key-resolution` grew it by 7: the resume's target git-key check is one call (`require_the_resumed_git_key_on_the_target`, `#target-key` 1/3) — the wiring itself lives in `target_start_agent.rs` (214 lines). The split is deferred to a follow-up branch after the `#target-key` stack lands: node 3 (the passphrase prompt) acts on this node's typed refusal in the start and resume paths, and a restructure here would cascade through its diff |
| 2026-12-03 | 541 → 553 | #1104 (`#target-key` 3/3): the resume's prompting choice — the `AskOperator`/`FailFast` match over the daemon's askpass endpoint and the caller, before `settle_the_resumed_git_key_on_the_target` (+12). Still over budget; the split stays deferred to a follow-up branch after the `#target-key` stack lands, for the same reason |

## What would close it — candidate seams (not proven)

| Seam | Items | Out |
|---|---|---|
| A | the launch assembly after the wiring: `resume_cli_harness_session`'s `ResumedSession` construction, `remote_host_of`, `hooks_append_to_the_target_log`, `record_the_resumed_*` | ~150 |

Prove the seam with `restructure check --deep` before applying it.
