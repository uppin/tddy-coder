# 2026-12-19 — A withdrawn passphrase prompt stays open in a dashboard that already shows it

**Category:** Future enhancement
**Source:** n125, PR #1255 — [docs/dev/changesets/2026-12-19-target-key-unlock-in-start.md](../changesets/2026-12-19-target-key-unlock-in-start.md)

n125 added `HostPromptRegistry::withdraw`: when a session start is cancelled or runs out of time
while its passphrase prompt is open, the prompt is removed from the registry and resolves
`PromptResolution::Cancelled`, so the **inbox** item (`PassphraseNoticePublisher`) shows it
cancelled and a late answer is refused `UnknownPrompt`.

`StreamHostPrompts` (`packages/tddy-host-service/src/host_prompt_stream.rs`) streams only
**issued** prompts; it carries no resolution. A browser or Desktop window already showing the prompt
dialog keeps it open until the prompt's own `expires_at_unix_ms` — for a start, at most
`KEY_PROMPT_MARGIN` (30 s) before the start's deadline — and an answer typed into it meets
`UnknownPrompt`.

**Why deferred:** retracting it needs a resolution event on the `StreamHostPrompts` wire (a proto
change consumed by the web prompt dialog), a second surface beyond n125's start fix.

**What would close it:** `StreamHostPrompts` sends a resolution (`prompt_id`, answered / expired /
cancelled) from the registry's lifecycle sink, and the web prompt dialog closes on it.
