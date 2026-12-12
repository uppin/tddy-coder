# PRD: Target sessions run in tmux by default (daemon)

**Date**: 2026-12-12
**Streak**: `#target-tmux-default` — n1 of 2
**Branch**: `feature/target-tmux-default/daemon-default` (planned)

## Summary

A session started on a Coder or SSH target runs its agent in tmux on the target by default, so a dropped connection leaves the agent running and a later start re-attaches — the behaviour `#target-tmux` already built for an explicit opt-in. Today that opt-in is off at every layer, so most target sessions never get it. An explicit opt-out is honoured. When the target has no tmux, a start made by a person is prompted (the successor node's web surface, answering this node's refusal) and a start made by an agent tool errors to that agent, naming tmux and the opt-out.

## Proposed changes

- `StartSessionRequest.run_in_tmux` becomes `google.protobuf.BoolValue`: unset = caller's default, `true` = run in tmux, `false` = explicitly do not. Breaking proto change, approved by the operator 2026-12-12.
- The daemon resolves the effective choice at start: a start naming a target (Coder or SSH) with the field unset runs in tmux; unset with no target keeps today's host behaviour (no tmux unless `true`); `false` never runs in tmux.
- The existing target tmux preflight probes every effectively-tmux target start before any worktree is cut. Missing tmux refuses `FAILED_PRECONDITION` naming tmux and the explicit opt-out; unreachable stays `UNAVAILABLE`.
- The agent `StartSession` tool exposes the same tri-state: unset by default, so an agent's target session runs in tmux, and a missing tmux returns the refusal to the agent (no prompt is attempted for an agent-made start).
- Resume is unchanged: it follows the recorded `tmux_session`.

## Acceptance criteria

- [ ] A CLI-harness start naming a Coder or SSH target with `run_in_tmux` unset runs its agent in a tmux session named `tddy-<session id>` on the target.
- [ ] The same start with `run_in_tmux = false` runs the agent directly on the target (no tmux session), as today.
- [ ] The same start with `run_in_tmux = true` behaves exactly as today's opted-in start.
- [ ] A target start whose target's login shell finds no tmux, with the field unset or `true`, is refused before any worktree is cut: `FAILED_PRECONDITION` naming tmux and how to opt out; an unreachable target is `UNAVAILABLE`, never reported as missing tmux.
- [ ] A start with no target and the field unset does not run in tmux; with `true` it does, as today.
- [ ] An agent-tool (`StartSession` exec tool / `spawn_conversation`) target start with the field unset runs in tmux, and on a tmux-less target the tool's caller receives the refusal — no operator prompt is raised.
- [ ] Existing conflicts still refuse: `run_in_tmux` (explicit or effective) with `sandbox`, `sandboxed_codebase` or a split `codebase_daemon_instance_id` is `INVALID_ARGUMENT` naming the conflict. An explicit `false` with those placements is admitted (it asks for no tmux).
