# 2026-12-28 — The discovery ports cut the flat-dependency rows P5, P15, P78 and P211

**Type:** Refactor

- `tddy-discovery`'s `:api` gains the ports its callers reach it through — `ChatCompletions` (and
  a factory by base URL, credential and transport budget), `AgentDefSource`,
  `HarnessProfileSource`, `AgentWarmup` — implemented in the crate, injected by the wiring crates
  (`tddy-daemon`, `tddy-coder-cli`, `tddy-demo`).
- The callers move onto the ports: `tddy-acp` reaches the provider through the chat-completions
  port (P5), `tddy-agent-launch` resolves harness profiles and warms agents through the session
  host's `HostPorts` (P15), `tddy-coder` reaches its specialized agents through a
  `SpecializedAgentPorts` parameter wired by both coder binaries (P78), and
  `tddy-model-registry` chats through the port and reads the name guard's sources through the
  canonical readers (P211).
- Rows `P5`, `P15`, `P78` and `P211` are deleted from `tools/flat-dependencies/allowlist.json`
  and from `guard_test.py`'s `MAY_STAY`; the guard passes without them, and `lines_test` stays
  green.
- The unwired `No*` defaults refuse a start with the missing wiring named — an unwired host
  fails its starts loudly instead of running them against made-up answers (an empty profile list
  reads exactly like "this name is no profile"; a waved-through seeded roster is the stall the
  warm-up gate exists to catch). Every host that serves starts wires the ports; the composition
  roots already did, and this change wired the test hosts of the daemon stack's suites the same
  way, with an answering gate fixture where a suite seeds agents.
- No behaviour change: every suite kept its assertions; the wire-level assertions the callers
  used to make against a real endpoint (the bearer header, the transport budget cutting a stalled
  provider off) moved to the OpenAI client's and the specialized backend's own tests in
  `tddy-discovery`, which own them, with the same expected values.
- File-length gate (measured): `tddy-coder/src/run.rs` (+16), `tddy-model-registry/src/store.rs`
  (+12), `tddy-model-registry/src/acp_service.rs` (+10) and
  `tddy-daemon/src/runtime/mount_host.rs` (+6) were all already over the 500-production-line
  budget; the growth is port-threading parameters, and a no-behaviour-change refactor node does
  not restructure its callers. Each file's `oversized-file-*` record carries the measured row;
  all stay open, unclaimed.

Node p14 of `#flat-ports` (#1486), stacked on p6 (#1476, `feature/flat-ports/discovery-vocabulary`).
