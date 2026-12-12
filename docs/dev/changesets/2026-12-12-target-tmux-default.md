# 2026-12-12 — Target sessions run in tmux by default (daemon)

**Type:** Feature

`StartSessionRequest.run_in_tmux` is a tri-state (`google.protobuf.BoolValue`, field 47 — breaking
wire change, operator-approved): `true` runs the agent in tmux, `false` never does, and an unset
choice is the daemon's default — a start naming a target (Coder or SSH) runs in tmux, a start on
this host does not (`#target-tmux-default` 1/2). The daemon resolves the effective choice beside
the start checks and every tmux-aware path keys off it: the target preflight probes tmux for every
effectively-tmux start before any worktree is cut, the conflict refusal (`sandbox`,
`sandboxed_codebase`, a split codebase host) evaluates the effective choice — an explicit `false`
admits those placements — and the host tmux launch and the recorded `tmux_session` follow it. A
target whose login shell finds no `tmux` refuses `FAILED_PRECONDITION` naming tmux and the opt-out
(`run_in_tmux = false`); an unreachable target stays `UNAVAILABLE`. Resume is unchanged: it follows
the recorded `tmux_session`. The agent-facing `StartSession` tool exposes the same tri-state
(absent = unset). The web prompt and its default are the successor node's (`#target-tmux-default`
2/2, PR #1226). Regenerated bindings are committed for `tddy-service` (Rust) and the TypeScript
generators of `tddy-client-web` and `tddy-rust-typescript-tests`; the repo's codegen maps
`BoolValue` to `Option<bool>` (Rust) and an optional `boolean` (TypeScript).
