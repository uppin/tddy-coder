# 2027-01-01 — The exec tools' definitions are given to the server

**Type:** Refactor

`PermissionServer::new`, `advertised_tool_defs`, `run_list_tools` and `run_call_tool` take an
`AgentToolDefs`. `ExecCatalog` (`src/exec_tool_admission.rs`) holds it with the static catalog and
answers what is registered, forwarded by name and advertised.
