# 2026-12-05 — `tddy-tools restructure move_item` refuses every move in a crate containing a `#[path]`-redirected module

**Category:** Engine defect — `tddy-code-restructuring` / `tddy-tools restructure`
**Source:** `#bounds` 6/13 (`feature/bounds/watch-sessions`) — decomposing `packages/tddy-agent-launch/src/session_list_feed.rs` (528 production lines) via the restructure engine
**Status:** Open — blocks the `session_list_feed.rs` decomposition; that target was stopped, not hand-moved

## Defect

A `move_item` deep check (`restructure check --deep`) in crate `tddy-agent-launch` fails during
its caller survey because the engine resolves a module file from the module's directory alone
and does not honour a `#[path = "…"]` attribute on the `mod` declaration.

The offending declaration is in
[restore_tabs.rs](../../../packages/tddy-agent-launch/src/opencode_cli_spawn/restore_tabs.rs:27):

```rust
#[cfg(test)]
#[path = "restore_tabs_tests.rs"]
mod tests;
```

`restore_tabs_tests.rs` exists beside `restore_tabs.rs` (in `src/opencode_cli_spawn/`), exactly
where the `#[path]` attribute points. The engine instead looks in the `restore_tabs/` child
directory and refuses:

```text
0: plan is malformed: `mod tests;` leads to neither `tests.rs` nor `tests/mod.rs` in packages/tddy-agent-launch/src/opencode_cli_spawn/restore_tabs
Error: 1 finding(s) — see above. Nothing was written.
```

## Reproduction

Any `move_item` whose anchor is in `tddy-agent-launch` reproduces it, regardless of the item
moved or the `reexport` mode (`none` and `glob` both fail). Minimal plan (anchors emitted by
`restructure anchors … --items PeerPacingState`, snapshot via `restructure snapshot`):

```jsonl
{"v":2,"files":{"packages/tddy-agent-launch/src/session_list_feed.rs":{"sha256":"sha256:…"}}}
{"op":"move_item","anchor":{"kind":"items","file":"packages/tddy-agent-launch/src/session_list_feed.rs","items":["tddy_agent_launch::session_list_feed::PeerPacingState"],"fingerprints":["sha256:b68e887c72bdbb566198d8896db837542d4d6cd045ec57a57d59319ab547f15b"]},"to":"tddy_agent_launch","name":"session_list_feed_task","reexport":"none"}
```

```bash
export TDDY_INDEX_SOCKET=…   # from ./run-index-daemon
tddy-tools restructure check plan.jsonl --deep
```

The same refusal blocked moving `read_and_enrich_own_sessions` out of
`session_coordinate_handlers.rs`; that file was instead brought under 500 by
`move_impl_members`, which does not run the caller survey.

## What would close it

The engine's module-file resolution (used by the `move_item` caller survey) should honour
`#[path = "…"]` on a `mod` declaration — resolving the named file relative to the declaring
file, as rustc does — instead of deriving the path only from the module directory. Until then,
no `move_item` can run in a crate that contains a `#[path]`-redirected module.
