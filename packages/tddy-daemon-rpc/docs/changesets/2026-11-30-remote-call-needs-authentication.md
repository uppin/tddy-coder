# 2026-11-30 — A remote call that waits for authentication fails at once, naming the URL

**Type:** Bug Fix

The start ledger the project home begins starts with is armed with the attention hook
(`NotifyOperatorOfStart`): a start that ends needing authentication publishes one `warning`
operator notification — the host, the url and the advice — through the home session's
`NotifyOperator` port, spawned so the recording never waits on the publish.
