# App debug tools — n2: DEBUG logs and the log mask — PRD

**Date**: 2026-12-06
**PRD Type**: Enhancement (slice of a new capability)
**Streak**: `#app-debug` — n2 of 5. The feature design of record (gate, threat model, capability
matrix, decisions D1–D10) is n1's PRD on `plan/app-debug-tools` (#1160).

## Affected Features

- **Primary**: [Managed codebase subagents / session tools](../managed-codebase-subagents.md): three more
  `AppDebug*` tools.
- [Local web dev](../../web/local-web-dev.md): the browser `debug:` mask becomes readable and settable per
  window by a tool.

## Summary

A session the operator switched on can tail an attached dashboard window's DEBUG logs and read or
change that window's `debug` mask.

## Background

The dashboard logs through `debug` namespaces (`tddy:term:*`, `tddy:rpc:*`, `tddy:workspace`,
`tddy:hosts`, …) and about 40 `console.*` calls. Nothing captures them, and only DevTools can change
the mask. So the agent that changes the dashboard cannot see the dashboard's logs.

## Proposed Changes

| Tool | What it does |
|---|---|
| `AppDebugReadLogs` | Tail a window's captured lines from a cursor: level, namespace, time, text, redacted |
| `AppDebugGetLogLevel` | The window's current mask and the namespaces seen so far |
| `AppDebugSetLogLevel` | Set or reset the window's mask (`tddy:*` namespaces only). Window-scoped and **not persisted**: a reload restores the configured mask |

- **Capture.** While a window is attached and the tools are effectively on, it captures `debug`
  output and `console.*` into a 2,000-line ring buffer with a monotonic cursor. The buffer is cleared
  on detach.
- **Redaction.** Daemon token shapes (`v2.…`) and `Bearer …` values are replaced before a line is
  stored.
- **Answers.** A request waits up to 10 s for the window's answer. An answer is accepted once, and
  only from the window the request went to. Each window's queue is bounded, and each session is rate
  limited. Every outcome, including `timed_out`, is audited.

### What's staying the same

The configured `debug:` mask, `?debug=` and `localStorage.debug` behave as before. The gate, grants
and audit are n1's, unchanged.

## Acceptance Criteria

- [ ] `AppDebugReadLogs` returns a `tddy:*` debug line logged in the window after attach, with a
      daemon token in it redacted.
- [ ] `AppDebugSetLogLevel` changes the window's mask until reload, and refuses a non-`tddy:*` namespace.
- [ ] A request the window does not answer within 10 s is refused as `timed_out` and audited.
- [ ] An answer from a different window, or a second answer, is rejected.
- [ ] A full window queue refuses new requests. A session over its rate limit is refused.

## References

- n1 `windows` (#1160): the gate, the window attach and the audit this slice uses.
