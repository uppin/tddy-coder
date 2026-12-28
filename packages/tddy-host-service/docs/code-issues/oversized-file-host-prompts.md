# oversized-file: host_prompts

**Location:** `packages/tddy-host-service/src/host_prompts.rs`
**Category:** oversized-file
**Detected:** 2026-12-20 by `/pr-wrap` 3.5 file-length gate
**Metrics:** 441 → 565 production lines (+124 by #1271, the operator prompt store node)
**Restructure:** required — the reply type already moved out (`host_prompts/reply.rs`); the registry,
the `PromptEvent` feed and `operator_prompt_store.rs` are the seams a split would follow
**Status:** Open

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-20 | 441 → 565 | first detection, at the gate; #1271 grew it by 124 lines |
| 2026-12-21 | 565 → 571 (+6) | #1274 (`#vault-prompt` 3/5): the kind-agnostic `PromptAbout` (`about.rs`, re-exported here) generalising `PendingPrompt.context` off the key type, plus the `VaultPassphrase` kind arm. Planned scope; the split stays deferred — n4 extends the feed to peers through this file (`docs/dev/todo/2026-12-20-vault-prompt-operator-prompt-store-deferred-splits.md`) |
| 2026-12-28 | 571 → 571 | #1463 (`#flat-api` 8/9): touched by it and **unchanged by it** — the mechanical `tddy_ssh_key::` → `tddy_ssh_key_api::api::` path rename only (rustfmt reflow on the renamed lines). Still over budget, stays open |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range (`git
diff --name-status -M c6948a6d..HEAD`, lines before the first `#[cfg(test)]`).
The file was at 441 lines before this PR and now stands at 565.

## Why it matters here

The registry is the seam every later `#vault-prompt` node builds on (n3 answers vault prompts
through it, n4 extends the feed to peers). Growth here is growth in the file every successor diffs
against.

## What would close it

A deliberate split of this module (registry core vs. reply/answer surface vs. store service),
deferred to a follow-up branch after the `#vault-prompt` stack lands: n3
(`feature/vault-prompt/vault-unlock-gate`), n4 (`feature/vault-prompt/peer-prompt-relay`) and n5
(`feature/vault-prompt/mid-session-vault-unlock`) all touch this file, so a split here cascades
through their diffs. See `docs/dev/todo/2026-12-20-vault-prompt-operator-prompt-store-deferred-splits.md`.

## Verified by hand

2026-12-20: counted with `awk '/^[[:space:]]*#\[cfg\(.*test[),]/ {exit} {n++} END {print n+0}'`
on the file at HEAD (565) and at the merge-base c6948a6d (441). No `#[cfg(test)]` block exists in
the file, so the count is the whole file. The +124 lines are the registry's plaintext-answer /
decline methods, the `PromptEvent` feed and the `PromptReply` plumbing — this PR's own feature
code, not wiring.
