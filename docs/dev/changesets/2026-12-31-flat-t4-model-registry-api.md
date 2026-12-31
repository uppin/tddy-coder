# 2026-12-31 — The model registry behind an api (#flat-t4 48)

**Type:** Architecture

- `tddy-model-registry` has an `api/` with one port, `RegistryAssistants`: the registry's assistants, as rows (`assistants`) and as the agent defs they stand for (`agent_defs`, `agent_def_with_credential`). It answers `tddy_rpc::Status`. The store implements it, and `tddy-daemon` injects the store into the session host.
- `tddy-session-agents`, `tddy-session-lifecycle` and `tddy-daemon-rpc` name only that api (flat-dependency rows P141, P265, P297). A host with no registry lists the config entries alone.
- `ProviderAcpAgent` is in `tddy-model-registry`, its only user; `tddy-acp` holds `mapping` alone (row P209).
- `registry_assistant_as_agent_acceptance` runs over the real store in `tddy-daemon-rpc/whole/wiring-tests`. No behaviour changes.
