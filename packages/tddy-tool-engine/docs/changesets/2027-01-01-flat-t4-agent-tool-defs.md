# 2027-01-01 — The definitions an agent's tool server is given

**Type:** Refactor

`agent_tool_defs()` returns every definition a tool server registers beside the static catalog, as
`api::agent_tools::AgentToolDefs`. `StartSession`'s arguments and schema moved to
`api::start_session_args`.
