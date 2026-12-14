# Changeset: Give target agents tddy-tools send and monitor

**Date**: 2026-12-13
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — shim script, back-channel guidance and a message delivery path across crates
**Snapshot mode:** full

## Affected Packages

- **tddy-agent-launch**: target `BackChannel` choice, guidance, message-file delivery
- **tddy-host-roster**: the embedded `tddy-tools` shim as a standard script
- **tddy-agent-backend**: worktree message file path, shared with the daemon and the shim
- **tddy-session-lifecycle**: posting a followed message under the shim's own `message_id`
- **tddy-tools**: the Desktop `send` and `monitor` contract the shim mirrors

## Summary

The daemon installs a standard `tddy-tools` bash shim into `~/.tddy/bin` with
the host scripts and puts that directory on the launched agent's `PATH`.
`send` writes the existing remote message event with a generated
`message_id`; `monitor` polls the worktree message file the daemon appends
orchestrator messages to. Target guidance names `tddy-tools send`.

## Responsibility

This PR owns the shim, its `send` and `monitor` contract, the worktree
message file and the target guidance change. It also owns the daemon's
delivery to a target child: a `TargetInboxSubscriber` on the daemon's
notification bus (registered where `DaemonSessionHost` builds that bus),
which appends a posted message to the child's worktree messages file through
the shell its hook log is followed through, and posting a followed shim
message under the `message_id` the shim printed.

## Boundaries

No other Desktop subcommand is promised. The hook-log follower stays as the
delivery mechanism under `send`; what changes is the agent-facing contract.

## Placement

**Streak:** `#host-launch` — n4 of 5
**Unit:** stack `host-launch` — position 4 of 5 (n1 · n2 · n3 · **n4** · n5)
**Base:** `feature/host-launch/one-call-start` (n3)
**Snapshot mode:** full — this worktree builds Rust normally
**Why stacked:** the shim is installed and launched by node 3's one call

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n3` one-call-start | one-call start, manifest, agent `PATH` seam | the manifest carries the shim path and orchestrator data | change the manifest framing or the legacy gate |

## Draft PR contract

The shim script and the message-file path with failing acceptance tests,
then the guidance and delivery changes that make them pass in this same PR.

## Green wave

**Wave:** 4 of 4
**Greenable independently:** no — its tests exercise n3's one-call launch
**Concurrent with:** n5 (flattened behind it in the stack line)
**Blocks:** nothing

## TODO

- [x] Record initial discovery
- [x] Create/update PRD documentation
- [x] Create changeset
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] Implement to green
- [ ] Validate, wrap

## Green notes

- The shim installs per session into `<worktree>/.tddy/bin/tddy-tools`, not the
  shared `~/.tddy/bin`: the baked hook token is per session, so a shared copy
  could only carry one session's. One install exec (mkdir, cat from stdin,
  chmod) also reports the target's login `PATH`, which the launch prepends the
  shim dir to — in the manifest environment for the one-call path, in the remote
  command env for the legacy path.
- `LaunchManifest` gains no field: the install rides a direct exec, and `n5`
  extends the manifest with `worktree_scripts` later.
- The daemon's bus carries `TargetInboxSubscriber` (built in `open_shared` from
  the one follower registry the host adopts), so a posted message for a followed
  target session lands in its worktree messages file, and a shim `send` keeps the
  `message_id` it printed all the way to the orchestrator.
