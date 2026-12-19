# PRD — A forward timeout names the daemon that did not answer; project-home caller confirmation asks the owner first, on a shorter deadline

**Date**: 2026-12-19
**PRD Type**: Bug Fix
**Streak**: `#deaf-peer` 3/5 (standalone)

## Affected features

- [livekit-peer-discovery.md](../livekit-peer-discovery.md) — forward deadline and its error text
- [project-concept.md](../project-concept.md) § Project-home tools — the caller, confirmed at its owner

## Summary

2026-12-19: forwards to `mantas-udoo-ros` failed with *"timed out after 30s: the peer is in the
common room but its RPC participant did not answer"* — but udoo was answering; the silent party
was a third daemon. udoo's project-home handler confirms the caller by asking **every** peer
`ListSessions`, one after the other, each with the full 30 s deadline, so the caller's own 30 s
forward always expired first and blamed udoo.

## Proposed changes

- The timeout says what is known and nothing more:
  `forwarding <service>/<method> to daemon <peer>: no answer within <N> s`.
- Caller confirmation asks the **daemon that forwarded the call** first (the transport's sender
  identity — a hint; the owner's own `ListSessions` row stays the authority). If it does not
  confirm, every other peer is asked **at once**, and the first confirmation wins.
- The whole confirmation is bounded at **half** this daemon's forward timeout, so it answers before
  the caller gives up; the refusal names each daemon that did not answer in time.

## Acceptance criteria

- [ ] A forward nobody answers says "no answer within N s" and names the daemon
- [ ] The forwarding daemon is asked first, and alone when it confirms
- [ ] A silent peer does not delay a confirmation another peer gives
- [ ] Confirmation gives up at half the forward deadline and names the silent daemons
- [ ] A forwarding daemon that does not list the caller leads to asking every peer
- [ ] A row a peer reports for another daemon is still not believed
