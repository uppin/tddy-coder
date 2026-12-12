# 2026-12-12 — Target sessions run in tmux by default (daemon)

**Type:** Feature

The `StartSession` exec tool's `run_in_tmux` argument is an optional boolean (`Option<bool>`,
`#[serde(default)]`): absent leaves the choice unset for the daemon's default — a session on a
target (Coder or SSH) runs in tmux, one on this host does not — and `false` is an explicit opt-out
(`#target-tmux-default` 1/2). The value maps through to `StartSessionRequest.run_in_tmux` unchanged
(`Some`/`None`), and the schema text states the target default and the opt-out. The mapping tests
(`start_session_schema.rs`) pin absent ⇒ unset and `false` ⇒ `false`.
