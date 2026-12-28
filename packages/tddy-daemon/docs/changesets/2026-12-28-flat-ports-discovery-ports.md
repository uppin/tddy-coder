# 2026-12-28 — The composition root wires the discovery ports

**Type:** Refactor

- The daemon's runtime build wires the two discovery ports a session start consumes:
  `with_harness_profiles(DirectoryHarnessProfiles)` — the canonical `<tddyhome>/agents` read —
  and `with_agent_warmup(WarmupProbes)` — the implementation's start-time readiness probes —
  beside the model registry's `OpenAiClientFactory` and the shared `DirectoryAgentDefs` the
  name guard reads. Wiring only; the crate holds no port implementation.
- The unwired `No*` defaults refuse a start with the missing wiring named, so an accidentally
  unwired host fails its starts loudly instead of running them against made-up answers.

Node p14 of `#flat-ports` (#1486).
