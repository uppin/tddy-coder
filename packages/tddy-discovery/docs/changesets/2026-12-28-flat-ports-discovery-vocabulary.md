# 2026-12-28 — The discovery vocabulary moves into the crate's api

**Type:** Refactor

- The crate gains its `:api` (`tddy_discovery_api`, built from `api/`): the agent and
  harness-profile definitions, the OpenAI chat wire types, the permission / turn / yield /
  result / replacement / tool-argument values, `StopReason`, `PromptOutcome`, `SubagentError`,
  `CodebaseAccess`, `WarmupOptions`, `normalize_replaced_tools`, and the `SubagentSession`,
  `TurnCancelling` and `PermissionAnswering` traits. The implementation re-exports the interface
  at every old path; what runs stays here.
- A `library` part, `tddy-discovery-roster-seed`, holds the roster seed codec, generic over
  `prost::Message`; `roster::roster_seed` keeps the `SessionAgentRoster` spelling and the env
  reader. Registered in the root `BUILD.bazel` `//:workspace-cargo-files` filegroup.
- `agent_list_mapping` moved to `tddy-daemon-kernel` (the mapping is the daemon's own ListAgents
  vocabulary); the module is gone from this crate.
- Allowlist rows `P107`, `P231`, `P250`, `P292`, `P323`, `P367` and `T38` — the seven callers'
  edges into this crate — are cut with their `MAY_STAY` lines; the callers now reach this crate
  through the interface, and the guard is green without the rows.
- No behaviour change: every suite kept its assertions and passed unchanged.
- File-length gate (measured): `subagent.rs` measures 1,836 production lines, down from 2,107 —
  the vocabulary left for the api — still over budget; its `oversized-file-subagent` record
  carries the row. Stack-shared with #1486, decomposition deferred to a follow-up branch.

Node p6 of `#flat-ports` (#1476).
