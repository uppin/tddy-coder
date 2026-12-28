# 2026-12-28 — The discovery agent and subagent vocabulary gets an api

**Type:** Refactor

- `tddy-discovery` gains its `:api` (`tddy_discovery_api`, built from `api/`): the agent and
  harness-profile definitions with the parsing of text already read, the OpenAI chat wire types
  and the tool schemas the loops advertise, the permission / turn / yield / result / replacement
  / tool-argument values, `StopReason`, `PromptOutcome`, `SubagentError`, `CodebaseAccess`,
  `WarmupOptions`, `normalize_replaced_tools`, and the `SubagentSession`, `TurnCancelling` and
  `PermissionAnswering` traits. What runs — the turn loops, the OpenAI HTTP client, the codebase
  scanning, the roster and its registry, the warm-up probes and the provider queue — stays in the
  crate, which re-exports the interface at every old path.
- `tddy-discovery` gains a `library` part, `tddy-discovery-roster-seed` (`roster-seed/`): the
  roster seed codec, generic over `prost::Message` — a library may not depend on an interface,
  and the roster messages live in `tddy-service-interface`. `roster::roster_seed` keeps the
  `SessionAgentRoster` spelling of it, the env reader and its tests. `crates.json` gains the part
  row; the crate is registered in the root `BUILD.bazel` `//:workspace-cargo-files` filegroup
  (it is a nested crate with its own `Cargo.toml`).
- Two small `:api`s the discovery interface needs: `tddy-agent-backend` gains its `:api` (the
  `AcpUpdate` stream values a coding-agent session exposes through `SubagentSession::updates`)
  and `tddy-subagent-worktree` gains its `:api` (the sync / reset values a conversation's
  worktree reports). Both crates re-export the interfaces at their old paths.
- The allowlist mapping moves into the kernel: `agent_list_mapping` is now
  `tddy-daemon-kernel`'s own module (the mapping is the daemon's ListAgents vocabulary — its
  config entries and its model registry's assistants), re-exported through
  `tddy-session-lifecycle`; the copy in `tddy-discovery` is gone.
- Seven allowlist rows are cut and their `MAY_STAY` lines with them — `P107`
  (`tddy-daemon-kernel`), `P231` (`tddy-sandbox-runner`), `P250` (`tddy-session-activity`),
  `P292` (`tddy-session-lifecycle`), `P323` (`tddy-session-split`), `P367` (`tddy-tool-engine`),
  `T38` (`tddy-spawn`) — and the flat-dependency guard is green with the rows deleted. `P231`
  was stale: only a comment in `host_relay.rs` named `tddy-discovery`, and the BUILD and Cargo
  dependency is deleted outright.
- The seven callers depend on the discovery interface alone
  (`//packages/tddy-discovery/api:api` in Bazel, the re-exported `tddy_discovery::api` paths in
  Cargo); their tests changed only their `use` paths, the targets they depend on, and the
  fakes they are given.
- No behaviour change: every existing test kept its assertions and stayed green; the moved
  vocabulary's suites pass in their existing package (this node moves no tests and injects no
  port — vocabulary only).
- File-length gate (measured): no file this PR touched crossed the 500-production-line budget.
  Already at or over it and not grown: `tddy-discovery`'s `subagent.rs` (2,107 → 1,836 — the
  vocabulary left for the api; record row added), `tddy-sandbox-runner`'s `host_relay.rs`
  (1,062 → 1,055; record row added) and its `run_host_relay_inner` (301 lines, unchanged;
  record row added), and `tools/flat-dependencies`' `guard_test.py` (1,062 → 1,055, a test
  file). All three source files are stack-shared with the dependent node #1486
  (`discovery-ports`), so decomposition waits for a follow-up branch after `#flat-ports` lands.

Node p6 of `#flat-ports` (#1476), stack `discovery` position 1 of 2; #1486 (`discovery-ports`)
builds on it.
