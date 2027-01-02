# 2027-01-02 — the roster and the conversation runtime left; `DefinedAgents` is a port

**Type:** Refactor

- `roster` and `subagent_runtime` are `tddy-tools`' (`session_agents`, `subagent_runtime`).
- The provider queue is `provider_queue`.
- `DefinedAgents` (`api/subagent/defined_agents.rs`) opens a conversation with a defined agent; `QueuedDefinedAgents` implements it.
