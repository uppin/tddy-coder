# oversized-file: operator_prompt_store

**Location:** `packages/tddy-host-service/src/operator_prompt_store.rs`
**Category:** oversized-file
**Detected:** 2026-12-21 by `/pr-wrap` 3.5 file-length gate
**Metrics:** 285 → 573 production lines (+288 by #1276, the peer prompt relay node)
**Thresholds breached:** 573 > 500 production-line budget
**Restructure:** required — the follow spawning + peer answer/decline paths (`answer_peer_prompt`,
`decline_peer_prompt`, `confirm_peer_host_key`) move out of the local-store service impl into a
peer-answer module; the feed pump (`pump_operator_prompts`, `as_shown`) stays
**Status:** Open

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-21 | 285 → 573 | first detection, at the gate; #1276 adds `spawn_peer_follows`, the peer answer and decline forwards, and `ConfirmPeerHostKey` (+288 lines of this PR's own feature code) |
| 2026-12-28 | 594 → 594 | #1456 (`#flat-api` 1/9): touched by it and **unchanged by it** — the mechanical `tddy_service::` → `tddy_service_interface::` path rename only (rustfmt reflow on the renamed lines). Still over budget, stays open |
| 2026-12-28 | 594 → 594 | #1463 (`#flat-api` 8/9): touched by it and **unchanged by it** — the mechanical `tddy_ssh_key::` → `tddy_ssh_key_api::api::` path rename only. Still over budget, stays open |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range (`git
diff --name-status -M 7e58e5a7..HEAD`, lines before the first `#[cfg(test)]` — the file has no
test module, so the count is the whole file). The file stood at 285 lines at the base and stands
at 573 after this PR.

## Why it matters here

The store is the seam every `#vault-prompt` node builds on: n2 opened it, n4 teaches it peers,
and n5 (`feature/vault-prompt/mid-session-vault-unlock`, open) answers a peer's vault prompt
from the local UI through these same paths. Growth here is growth in the file two stack nodes
diff against.

## What would close it

A deliberate split of this module (local-store service vs. peer-answer surface), deferred to a
follow-up branch after the `#vault-prompt` stack lands: n5 touches this file too
(`answer_encryption.rs`, `host_key_pins.rs` and this store are all in its range), so a split
here cascades rename fallout through its diff. Planned together with `host_prompts.rs`, which is
within budget since #1719 (see
`docs/dev/todo/2026-12-20-vault-prompt-operator-prompt-store-deferred-splits.md`): registry
core vs. reply/answer surface vs. store service vs. peer answers.

## Verified by hand

2026-12-21: counted with `awk '/^[[:space:]]*#\[cfg\(.*test[),]/ {exit} {n++} END {print n+0}'`
on the file at HEAD (573) and at the merge-base 7e58e5a7 (285). The +288 lines are
`spawn_peer_follows`, `answer_peer_prompt`, `decline_peer_prompt` and `confirm_peer_host_key` —
feature code, not wiring.
