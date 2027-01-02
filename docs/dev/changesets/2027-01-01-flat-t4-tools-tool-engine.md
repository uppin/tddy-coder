# 2027-01-01 — `tddy-tools` is given the exec tools' definitions

**Type:** Refactor (#1711, `#flat-t4` 31b)

- `tddy-tools` names the interface of `tddy-tool-engine` only. Allowlist row P383 is cut.
- `StartSession`'s arguments and schema are in `tddy-tool-engine/api` (`api::start_session_args`), because
  `spawn_conversation` takes exactly them. Its callers in `tddy-agent-launch`, `tddy-daemon-rpc`,
  `tddy-session-lifecycle` and `tddy-tools` name that path.
- The definitions an agent's tool server registers beside the static catalog are a value,
  `AgentToolDefs` (`api::agent_tools`). The engine fills it (`agent_tool_defs()`) and `tddy-tools-cli`
  passes it to `PermissionServer`, `list-tools` and `call-tool`. The definitions stay in the engine's
  modules.
- The suites that read the real definitions are in `tddy-tools/whole`. No tool, schema or answer changes.

To add a queue tool: define it in the engine, add its builder to `stack_tool_defs()` (or
`stack_git_tool_defs()`) and its name to `is_stack_tool`, decide who is offered it in
`work_queue_access.rs`, and add the name to the full list in
`packages/tddy-tools/whole/tests/exec_tool_admission_acceptance.rs`. Nothing in `tddy-tools/src` changes.
