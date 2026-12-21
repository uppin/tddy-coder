# 2026-12-21 — Heartbeat, resolution and decline frames; peer key standing

**Type:** Feature

`host.proto`: `HostPromptEvent` gains `heartbeat` (10 s keepalive) and `resolution`
(`HostPromptResolution`: answered, expired, cancelled, declined); `offered_auth_methods` leaves
as `reserved 8`; `AnswerHostPromptRequest` gains `decline`. `operator_prompts.proto`:
`OperatorPrompt` gains `host_key_fingerprint` and `standing` (`HostKeyStanding`:
first-sight, matches, changed, mismatched); new local-only `ConfirmPeerHostKey` (two steps,
operator-only).

Cross-package scope: [`2026-12-21-vault-prompt-peer-relay.md`](../../../../docs/dev/changesets/2026-12-21-vault-prompt-peer-relay.md).
