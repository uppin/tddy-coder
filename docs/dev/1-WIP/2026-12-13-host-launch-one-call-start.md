# Changeset: Start a target session in one remote call

**Date**: 2026-12-13
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — several crates, a proto field, a wire framing and start/resume semantics; the boundary is the approved streak map, not an unsettled design
**Snapshot mode:** full

## Affected Packages

- **tddy-service**: `legacy_connect` on the start and resume requests
- **tddy-agent-launch**: manifest build, one-call start and resume, legacy gate
- **tddy-remote-shell**: base64 length-framed manifest stdin for one call
- **tddy-host-roster**: installed versus cached hash read for the start gate

## Summary

A target start builds one JSON manifest, sends it base64-framed on the single
call's stdin to `~/.tddy/bin/tddy-start-session`, and reads the launched
session back from its output. Missing or stale scripts fail hard;
`legacy_connect` on the request selects the old many-call path explicitly.

## Responsibility

This PR owns the one-call start and resume, the manifest framing, the hash
gate and the `legacy_connect` request field.

## Boundaries

It does not install scripts (node 2), author them (node 1), change the
agent's messaging guidance (node 4) or add worktree scripts (node 5).

## Placement

**Streak:** `#host-launch` — n3 of 5
**Unit:** stack `host-launch` — position 3 of 5 (n1 · n2 · **n3** · n4 · n5)
**Base:** `feature/host-launch/install-probe` (n2)
**Snapshot mode:** full — this worktree builds Rust normally
**Why stacked:** it runs the scripts node 2 installs from node 1's store

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` script-store | stored scripts with cached hashes | the start reads the cached set for its host | change the model or store |
| `n2` install-probe | scripts at `~/.tddy/bin`, installed hash, `--probe` contract | the start calls that path and compares hashes | install or probe anything |

## Draft PR contract

The manifest type, the `legacy_connect` field and failing acceptance tests
that count remote calls, then the one-call implementation in this same PR.

## Green wave

**Wave:** 3 of 4
**Greenable independently:** no — its tests exercise n2's installed-script behaviour
**Concurrent with:** nothing; it waits on n2 green
**Blocks:** n4, n5

## Prerequisites

- [2026-11-22-coder-target-resume-shows-no-progress.md](../todo/2026-11-22-coder-target-resume-shows-no-progress.md)
  — ✅ RESOLVED HERE: this node is the batching half that entry leaves open.

## TODO

- [x] Record initial discovery
- [x] Create/update PRD documentation
- [x] Create changeset
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [ ] Implement to green, validate, wrap

## Green status (n3 implementation)

- [x] `launch_manifest` real framing, gate, one call, dispatch — 8 acceptance tests green
- [x] Real-pty proof (`host_launch_one_call_pty_acceptance`: `script(1)` newline translation + CRLF result line)
- [x] `legacy_connect` on start/resume/streamed-resume protos, TS regen, exhaustive initializers fixed
- [x] Refusal without a target on both start and resume paths, with unit tests
- [x] Flag threading (`CliSessionStart` → `HarnessRemote`, `ResumedSession` → `HarnessRemote`) and the launch-site gate over the session's own roster
- [x] The `OneCall` arm at both launch sites executes: the manifest is built from what the
  legacy path launches with (slot files and contents, prompt, hooks, system prompt, agent
  argv/env, worktree, session id, the gated roster's expected and installed hashes) and run
  through `launch_target_session` (start vs `--resume`), recording pid and tmux name from the
  result line. Proven by `host_launch_one_call_script_acceptance`: a real `LocalShell` runs a
  test-authored `tddy-start-session`, which places the files byte-exact before the (fake-tmux)
  agent start and prints the result. The reference script that hosts tailor is still n5's.
  Untailored hosts and `legacy_connect` keep the many-call path byte-for-byte.

The batching half of `2026-11-22-coder-target-resume-shows-no-progress.md` is resolved here per the node contract: start and resume on a target now decide through the one-call gate (`decide_target_launch` over the session's own roster) instead of unconditionally taking the ~25-round-trip many-call path — untailored hosts stay on it, tailored hosts fail hard naming `legacy_connect` until the `OneCall` arm executes. (Wrap deletes that file.)
