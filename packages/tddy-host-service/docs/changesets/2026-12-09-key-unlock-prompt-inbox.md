# 2026-12-09 — The prompt registry carries a prompt's context and tells a lifecycle sink

**Type:** Feature

`#key-unlock` node 2 (PR #1188). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-prompt-inbox.md).

`PendingPrompt.context` is the `tddy_ssh_key::PromptContext` the asker raised it with;
`issue_with` maps it and `HostPromptEvent` carries it as `session_id`/`operation`. The registry
gains `PromptResolution { Answered, Expired, Cancelled }` and
`PromptLifecycleSink { issued, resolved }` (no-op defaults): `with_lifecycle_sink` registers one and
is told about every prompt issued and every resolution — from `answer`, from the expiry reap the
next registration runs. The registry does no expiry timing; the sink's owner does. The default sink
leaves `new()`'s behaviour unchanged.
