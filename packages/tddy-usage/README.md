# tddy-usage

Per-conversation token accounting that names no coding agent. An agent's spec declares where its
usage lives (`extensions.coding_agent.usage`); this crate evaluates that binding over the files the
agent writes and returns one `ConversationRecord` per conversation.

- `api/` — the interface: `UsageSection` and friends (the serde binding model, checked by
  `UsageSection::validate`), `UsageContext`, `ConversationRecord` and the `UsageAccounting` port.
- `FileUsage` — the port over the files on disk, which the daemon installs.
- `account_on(fs, section, ctx)` — the binding's rows: the main conversation, then its children
  recursively.
- `gather_session_usage_on(fs, section, ctx)` — `account_on` plus
  `<session_dir>/egress/accounting.json`.
- `token_accounting` — `TokenUsage`, `format_token_summary`.
- [`records/`](records/README.md) — the codecs of the files a session keeps.

Details: [docs/usage-bindings.md](docs/usage-bindings.md). Feature:
[session-token-accounting.md](../../docs/ft/coder/session-token-accounting.md).
