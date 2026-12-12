# 2026-12-12 — Target sessions run in tmux by default (daemon)

**Type:** Feature

`session.proto`'s `StartSessionRequest.run_in_tmux` (field 47) changes type from `bool` to
`google.protobuf.BoolValue` — a breaking wire change, operator-approved — so a start can leave the
choice unset and the daemon resolves it: a start naming a target (Coder or SSH) runs in tmux, a
start on this host does not; `false` is an explicit opt-out (`#target-tmux-default` 1/2). The
wrappers (`google/protobuf/wrappers.proto`) are imported and the Rust and TypeScript bindings are
regenerated and committed (the repo's codegen maps `BoolValue` to `Option<bool>` on the Rust side
and an optional `boolean` on the TypeScript side).
