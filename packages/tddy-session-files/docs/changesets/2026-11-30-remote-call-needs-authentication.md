# 2026-11-30 — A remote call that waits for authentication fails at once, naming the URL

**Type:** Bug Fix

`AttachmentProgressSink::needs_authentication` sends the `StartNeedsAuthentication` event on the
start's stream, shaped like `remote_call` and ignored by a receiver that hung up.
