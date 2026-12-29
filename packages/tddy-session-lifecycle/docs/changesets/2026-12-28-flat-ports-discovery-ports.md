# 2026-12-28 — The session host carries the discovery ports

**Type:** Refactor

- `HostPorts` gains `harness_profiles` and `agent_warmup` — where a start resolves its harness
  profiles from and what runs its seeded agents' warm-up gate — with the api's unwired defaults
  until the composition root installs the real ones with `with_harness_profiles` /
  `with_agent_warmup`. The unwired defaults refuse a start that needs them (the missing wiring is
  named in the refusal), the host's refuse-or-no-op convention.
- The test hosts this crate's suites build wire the canonical readers, and the suites that seed
  agents wire an answering gate fixture — the gate's own behavior stays `tddy-discovery`'s suite.

Node p14 of `#flat-ports` (#1486).
