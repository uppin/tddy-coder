# Initial discovery — host-launch tddy-tools shim (n4)

## Exploration 1 — whole work

See the whole-work conclusions: `BackChannel::HookLog` in
`packages/tddy-agent-launch/src/back_channel.rs` is today's target channel,
and its own comment records that a target child has no `tddy-tools`. The
Desktop contract is `packages/tddy-tools/src/send_cli.rs` (`--to`, `--host`,
`--reply-to`, `-` for stdin, `message_id` in the JSON reply).

## Exploration 2 — node seams

- The shim is bash with no dependency beyond `sh`, a JSON writer for one
  object and the session's hook token and log path baked in at install time
  from the manifest, never hard-coded per host.
- `monitor` keeps a byte offset in the worktree, prints whole new lines and
  advances the offset; the daemon appends one JSON line per orchestrator
  message to that file when it delivers a message to a target session.
- Guidance for a target child becomes the `ToolsSend` wording with the
  target's `--host` routing where the Desktop contract needs it.
