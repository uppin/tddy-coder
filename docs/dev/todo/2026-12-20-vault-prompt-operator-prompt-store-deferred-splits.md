# 2026-12-20 — Deferred splits: two files #1271 grew past (or further over) the 500-line budget

**Category:** Deferred refactor
**Source:** #1271 (`feature/vault-prompt/operator-prompt-store`, `#vault-prompt` 2/5) — `/pr-wrap`
step 3.5, file-length gate

#1271 grew two files to (or further past) the 500-production-line budget:

| File | Production lines | Cause |
|---|---|---|
| `packages/tddy-host-service/src/host_prompts.rs` | 441 → 565 | registry plaintext-answer / decline methods, `PromptEvent` feed, `PromptReply` plumbing |
| `packages/tddy-screen-sharing/src/screen_sharing_service_tests.rs` | 1373 → 1397 | `PromptReply` match-arm updates in the desktop sign-in tests |

**Why deferred, with the developer's consent:** n3 (`feature/vault-prompt/vault-unlock-gate`), n4
(`feature/vault-prompt/peer-prompt-relay`) and n5 (`feature/vault-prompt/mid-session-vault-unlock`)
all touch both files, so a split here cascades rename fallout through their diffs. The [W]-stage
instruction for #1271 forbids splitting a file other stack PRs also modify. Each file has a
code-issue record carrying the measurement
(`packages/tddy-host-service/docs/code-issues/oversized-file-host-prompts.md`,
`packages/tddy-screen-sharing/docs/code-issues/oversized-file-screen-sharing-service-tests.md`).

**What would close it:** after the `#vault-prompt` stack lands, split `host_prompts.rs` along the
seams #1271 opened (registry core vs. reply/answer surface vs. store service) and move
`screen_sharing_service_tests.rs` into `tests/` one scenario group per file.

**Left since #1719 (2027-01-02):** `host_prompts.rs` is at 330 production lines, and its record is
closed. The screen-sharing suite is now
`packages/tddy-screen-sharing/whole/wiring-tests/tests/host_desktop_streams_acceptance.rs`, still one
file: splitting it by scenario group is what is left.
