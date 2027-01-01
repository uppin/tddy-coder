# 2026-12-31 — A host opens its model loops through a port

**Type:** Refactor (#1666, `#flat-t4` n61)

- `tddy-discovery`'s interface holds `ModelLoops` and the `ModelLoop` it opens, and
  `refuse_blank_system_prompt`. `SpecializedModelLoops` is the implementation.
- `tddy-session-agents` names `tddy-discovery:api` only. A conversation with a model agent is opened
  through the port its host installs (`DaemonSessionHost::with_model_loops`); the daemon installs
  `SpecializedModelLoops`. A host with none refuses the open by name, before a worktree is cut.
- `tddy-discovery` names the owner of each item it took from `tddy-core`.
- `DirectoryHarnessProfiles::profiles_in` is the read that never refuses.
- Allowlist rows P172 and P262 are cut. P374 (`tddy-tools` to `tddy-discovery`) stands; it is a node of
  its own (n61b), since `tddy-tools` keeps its conversations in the process-wide tables of the
  implementation.
- Two suites of `tddy-daemon-rpc` name the implementation to install the port, over row P133.
