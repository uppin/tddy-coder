# 2026-12-28 — Harness profiles and the warm-up gate ride the session host's ports

**Type:** Refactor

- `LaunchSessions` resolves a start's harness profile and runs the specialized-agent warm-up gate
  through the discovery ports the session host carries (`HostPorts.harness_profiles`,
  `HostPorts.agent_warmup`), injected by the composition root with `with_harness_profiles` /
  `with_agent_warmup` — the host's established port convention. The crate's production edge to
  `tddy-discovery`'s implementation is gone (allowlist row `P15`); it edges the `:api` alone.
- The unwired `No*` defaults refuse: a start on a host without a wired profile source fails with
  the wiring named (an empty list would read exactly like "this name is no profile"), and a
  sandboxed start whose seeded roster is warmed by nothing refuses rather than waving the agents
  through unwarmed. A host with nothing to warm is still answered `Ok(())`.
- No behaviour change: production always wires both ports; the suites that seed agents wire an
  answering gate fixture and keep their assertions.

Node p14 of `#flat-ports` (#1486).
